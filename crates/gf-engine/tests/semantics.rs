//! End-to-end semantics over the versioned fixtures: every scenario, determinism, out-of-order
//! input, restart and replay, authorization, the static and runtime safety invariants, policy
//! bounds, cancellation ordering, export/reimport, and property tests over adversarial noise.

use gf_engine::adapters::{apply_intents, sync_log, MemoryStore, OutboxSink, Store};
use gf_engine::eval::{evaluate, evaluate_with, Event, Intent, Request, Trace};
use gf_engine::sim::{parse_scenario, run, run_until, Act, Scenario, SimEvent};
use gf_model::crypto::{sign_statement, test_signing_key, verify_statement};
use gf_model::evidence::duress_statement;
use gf_model::time::{format_instant, parse_instant, parse_span, DAY, HOUR};
use gf_model::validate::{authorize, parse_and_validate, validate, AuthState, Issue};
use gf_model::*;
use proptest::prelude::*;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn plan(id: &str) -> Plan {
    let text =
        std::fs::read_to_string(root().join(format!("fixtures/plans/{id}.plan.json"))).unwrap();
    let (p, r) = parse_and_validate(&text);
    assert!(r.ok, "{id}: {:?}", r.errors);
    assert_eq!(r.authorization, AuthState::Valid, "{id} must be signed");
    p.unwrap()
}

fn scenario(id: &str) -> Scenario {
    parse_scenario(
        &std::fs::read_to_string(root().join(format!("fixtures/scenarios/{id}.scenario.json")))
            .unwrap(),
    )
    .unwrap()
}

fn all_scenarios() -> Vec<Scenario> {
    let mut v: Vec<_> = std::fs::read_dir(root().join("fixtures/scenarios"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".scenario.json"))
        .collect();
    v.sort();
    v.iter()
        .map(|p| parse_scenario(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect()
}

fn first(p: &Plan) -> i64 {
    match &p.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap(),
        _ => unreachable!(),
    }
}

fn rules(t: &Trace) -> Vec<&str> {
    t.events.iter().map(|e| e.rule.as_str()).collect()
}

#[test]
fn every_fixture_scenario_meets_its_expectation() {
    let all = all_scenarios();
    assert!(all.len() >= 12, "the fixture set shrank");
    for s in all {
        assert!(s.expect.is_some(), "{} declares no expectation", s.id);
        let r = run(&plan(&s.plan), &s);
        assert!(r.failures.is_empty(), "{}: {:?}", s.id, r.failures);
        assert!(
            r.unmaterialized.iter().all(|u| !u.contains("tamper")),
            "{}: {:?}",
            s.id,
            r.unmaterialized
        );
    }
}

/// Every window that elapsed did so on enough channels with a healthy report received when the
/// window was over: no report is taken at its word about time that had not passed (I0204).
fn vouched(p: &Plan, t: &Trace, log: &[LogEntry]) -> bool {
    let elapsed = t
        .events
        .iter()
        .filter(|e| e.rule == "window.elapsed_healthy");
    elapsed.into_iter().all(|e| {
        let node = e.node.as_deref().unwrap();
        let NodeSpec::Window {
            min_healthy_channels,
            ..
        } = &p.node(node).unwrap().spec
        else {
            unreachable!()
        };
        let cycle = t.cycles.iter().find(|c| Some(c.cycle) == e.cycle).unwrap();
        let end = &cycle.deadlines[&format!("{node}.window_end")];
        let channels: std::collections::BTreeSet<&String> = log
            .iter()
            .filter(|l| l.at.as_str() >= end.as_str() && l.at <= e.at)
            .filter_map(|l| match &l.evidence {
                Evidence::ChannelHealth {
                    channel,
                    status: HealthStatus::Healthy,
                    complete: true,
                    ..
                } => Some(channel),
                _ => None,
            })
            .collect();
        channels.len() >= *min_healthy_channels as usize
    })
}

#[test]
fn every_scenario_with_verified_silence_has_reports_from_after_the_window() {
    let mut seen = 0;
    for s in all_scenarios() {
        let p = plan(&s.plan);
        let r = run(&p, &s);
        assert!(vouched(&p, &r.trace, &r.log), "{}", s.id);
        seen += rules(&r.trace).contains(&"window.elapsed_healthy") as usize;
    }
    assert!(seen > 5, "only {seen} scenarios reach a verified silence");
}

const MINUTE: i64 = HOUR / 60;
const CHANNELS: [&str; 3] = ["ch.email", "ch.sms", "ch.git"];

/// One report: the channel, when it was received, and the span it covers, from the first opening.
type Said = (&'static str, i64, i64, i64, HealthStatus);

/// The journalist plan's first window (7 days, 2 of 3 channels healthy) over these reports and
/// nothing else, `at` after it opened.
fn window_over(said: &[Said], at: i64) -> Trace {
    let p = plan("journalist");
    let t0 = first(&p);
    let mut said = said.to_vec();
    said.sort_by_key(|s| s.1);
    let log: Vec<LogEntry> = said
        .iter()
        .enumerate()
        .map(|(i, (channel, received, from, to, status))| LogEntry {
            seq: i as u64,
            at: format_instant(t0 + received),
            source: "simulator".into(),
            evidence: Evidence::ChannelHealth {
                channel: channel.to_string(),
                from: format_instant(t0 + from),
                to: format_instant(t0 + to),
                status: *status,
                complete: *status == HealthStatus::Healthy,
            },
        })
        .collect();
    evaluate(&p, &log, t0 + at)
}

/// The window's decision and how long after the opening it was made, if it was.
fn decided(t: &Trace) -> Option<(&str, i64)> {
    let e = t.events.iter().find(|e| e.rule.starts_with("window."))?;
    Some((
        e.rule.as_str(),
        parse_instant(&e.at).unwrap() - first(&plan("journalist")),
    ))
}

const WEEK: i64 = 7 * DAY;
const LAST: i64 = WEEK + HOUR;
const ELAPSED: &str = "window.elapsed_healthy";
const UNKNOWN: &str = "window.unknown_observation";

/// A report of the whole window, received at `at`.
fn whole(channel: &'static str, at: i64) -> Said {
    (channel, at, 0, WEEK, HealthStatus::Healthy)
}

#[test]
fn a_report_vouches_for_no_moment_after_it_was_received() {
    let promise: Vec<Said> = CHANNELS.iter().map(|c| whole(c, 0)).collect();
    let t = window_over(&promise, LAST);
    assert_eq!(decided(&t), Some((UNKNOWN, LAST)));
    assert_eq!(t.status.state, "paused");
    assert!(t.intents.iter().all(|i| i.kind == "simulated_challenge"));
    // Until then the window says what it waits for, and decides nothing.
    let waiting = window_over(&promise, LAST - 1);
    assert_eq!(decided(&waiting), None);
    assert_eq!(waiting.status.state, "awaiting");
    assert_eq!(
        waiting.status.next_deadline,
        t.cycles[0].path.last().map(|s| s.at.clone())
    );
    // The same words said when the window has ended are evidence, and nobody waits.
    let honest: Vec<Said> = CHANNELS.iter().map(|c| whole(c, WEEK)).collect();
    assert_eq!(decided(&window_over(&honest, WEEK)), Some((ELAPSED, WEEK)));
    // A report cut at its receive time still counts up to it.
    let halves = CHANNELS.iter().flat_map(|c| {
        let rest = (*c, WEEK, 3 * DAY, WEEK, HealthStatus::Healthy);
        [(*c, 3 * DAY, 0, WEEK, HealthStatus::Healthy), rest]
    });
    assert_eq!(
        decided(&window_over(&halves.collect::<Vec<_>>(), WEEK)),
        Some((ELAPSED, WEEK))
    );
}

#[test]
fn a_shorter_window_is_still_vouched_for_by_the_simulated_monitors() {
    // What a visitor does first in the editor: shorten the window of a plan and sign it.
    let mut seen = 0;
    for s in all_scenarios() {
        let p = plan(&s.plan);
        if !rules(&run(&p, &s).trace).contains(&ELAPSED) {
            continue;
        }
        let mut short = p.clone();
        for n in &mut short.nodes {
            if let NodeSpec::Window { duration, .. } = &mut n.spec {
                // An hour is the shortest window a plan may have.
                let minutes = parse_span(duration).unwrap() / MINUTE * 5 / 7;
                *duration = format!("{}m", minutes.max(60));
            }
        }
        let short = authorize(short, &test_signing_key(&p.principal.verifier));
        let r = run(&short, &s);
        let rs = rules(&r.trace);
        assert!(rs.contains(&ELAPSED), "{}: {rs:?}", s.id);
        assert!(!rs.contains(&UNKNOWN), "{}: {rs:?}", s.id);
        assert!(vouched(&short, &r.trace, &r.log), "{}", s.id);
        seen += 1;
    }
    assert!(seen > 5, "only {seen} scenarios reach a verified silence");
}

#[test]
fn a_window_that_fills_the_period_is_reported() {
    let fills = |window: &str| {
        let mut p = plan("journalist");
        for n in &mut p.nodes {
            if let NodeSpec::Window { duration, .. } = &mut n.spec {
                *duration = window.into();
            }
        }
        let r = validate(&p);
        assert!(r.ok, "{:?}", r.errors);
        r.warnings
            .iter()
            .any(|w| w.code == "window_fills_the_period")
    };
    // The journalist plan's cycle is 14 days.
    assert!(!fills("335h"));
    assert!(fills("336h"));
    assert!(fills("20d"));
}

#[test]
fn a_channel_without_reports_is_named_with_the_time_they_stop() {
    let until = |c, to| (c, to, 0, to, HealthStatus::Healthy);
    let said = [until("ch.email", 3 * DAY), whole("ch.sms", WEEK)];
    let t = window_over(&said, LAST);
    let e = t.events.iter().find(|e| e.rule == UNKNOWN).unwrap();
    assert!(
        e.detail
            .contains("ch.email has no report from 2027-01-07T09:00:00Z on"),
        "{}",
        e.detail
    );
    assert!(
        e.detail
            .contains("ch.git has no report from 2027-01-04T09:00:00Z on"),
        "{}",
        e.detail
    );
    assert!(!e.detail.contains("ch.sms has no report"), "{}", e.detail);
}

#[test]
fn the_same_report_said_again_after_the_window_counts() {
    // A monitor whose clock is a minute ahead, and which repeats its report.
    let early = whole("ch.sms", WEEK - MINUTE);
    let again = whole("ch.sms", WEEK + MINUTE);
    let down = ("ch.email", DAY, DAY, 2 * DAY, HealthStatus::Down);
    let git = whole("ch.git", WEEK);
    let t = window_over(&[down, git, early, again], LAST);
    assert_eq!(decided(&t), Some((ELAPSED, WEEK + MINUTE)));
    assert!(!rules(&t).contains(&"evidence.duplicate"));
    assert_eq!(
        decided(&window_over(&[down, git, early], LAST)),
        Some((UNKNOWN, LAST))
    );
    // Said twice at once it says nothing more.
    let twice = window_over(&[down, git, again, again], LAST);
    assert_eq!(decided(&twice), Some((ELAPSED, WEEK + MINUTE)));
}

#[test]
fn reports_in_pieces_must_leave_no_gap() {
    let pieces = |gap: i64| -> Vec<Said> {
        CHANNELS
            .iter()
            .flat_map(|c| {
                (0..28).map(move |i| {
                    let from = i * 6 * HOUR + if i == 10 { gap } else { 0 };
                    (
                        *c,
                        (i + 1) * 6 * HOUR,
                        from,
                        (i + 1) * 6 * HOUR,
                        HealthStatus::Healthy,
                    )
                })
            })
            .collect()
    };
    assert_eq!(
        decided(&window_over(&pieces(0), WEEK)),
        Some((ELAPSED, WEEK))
    );
    assert_eq!(
        decided(&window_over(&pieces(MINUTE), LAST)),
        Some((UNKNOWN, LAST))
    );
}

#[test]
fn the_window_waits_for_every_channel_and_at_most_an_hour() {
    let two = [whole("ch.email", WEEK), whole("ch.sms", WEEK)];
    assert_eq!(decided(&window_over(&two, LAST - 1)), None);
    assert_eq!(decided(&window_over(&two, LAST)), Some((ELAPSED, LAST)));
    let late = WEEK + 20 * MINUTE;
    let mut three = two.to_vec();
    three.push(whole("ch.git", late));
    assert_eq!(decided(&window_over(&three, LAST)), Some((ELAPSED, late)));
    // One channel down is accounted for; with two down silence cannot be verified any more.
    let down = |c| (c, 3 * DAY, 2 * DAY, 3 * DAY, HealthStatus::Down);
    let mut one_down = two.to_vec();
    one_down.push(down("ch.git"));
    assert_eq!(
        decided(&window_over(&one_down, WEEK)),
        Some((ELAPSED, WEEK))
    );
    let two_down = [whole("ch.email", WEEK), down("ch.sms"), down("ch.git")];
    assert_eq!(
        decided(&window_over(&two_down, WEEK)),
        Some((UNKNOWN, WEEK))
    );
    // What was decided on a shorter log stays decided on a longer one.
    let whole_log = window_over(&three, LAST);
    for at in [WEEK, WEEK + MINUTE, late] {
        let known: Vec<Said> = three.iter().filter(|s| s.1 <= at).copied().collect();
        let t = window_over(&known, at);
        assert_eq!(t.events[..], whole_log.events[..t.events.len()]);
    }
}

/// `base` with one more report: `channel` was down on day 2, said `received` after the opening.
fn with_late_outage(base: &Scenario, channel: &str, received: &str) -> Scenario {
    let mut s = base.clone();
    let event = format!(
        r#"{{"cycle": 0, "after": "2d", "do": "health", "channel": "{channel}", "span": "1d",
            "status": "down", "complete": false, "received": "{received}"}}"#
    );
    s.events.push(serde_json::from_str(&event).unwrap());
    s.expect = None;
    s
}

const WITHDRAWN: &str = "pause.silence_withdrawn";
const LATE_OUTAGE: &str = "evidence.accepted.late_outage";

fn released(t: &Trace) -> usize {
    t.intents
        .iter()
        .filter(|i| i.kind == "simulated_release")
        .count()
}

#[test]
fn an_outage_reported_at_any_hour_before_the_effect_pauses_the_cycle() {
    let p = plan("journalist");
    let silent = scenario("silent-release");
    let before = run(&p, &silent).trace;
    let effect = before
        .intents
        .iter()
        .find(|i| i.kind == "simulated_release")
        .unwrap();
    let effect = (parse_instant(&effect.at).unwrap() - first(&p)) / MINUTE;
    let mut nodes = std::collections::BTreeSet::new();
    let hours = (WEEK / MINUTE + 1..effect).step_by(60);
    // The last minute of the hold and the very instant it ends are still in time.
    for m in hours.chain([effect - 1, effect]) {
        // Two of three channels are enough, so the first outage is written down and changes nothing.
        let one = with_late_outage(&silent, "ch.sms", &format!("{m}m"));
        let t = run(&p, &one).trace;
        assert_eq!(released(&t), 1, "one outage at +{m} min");
        assert!(rules(&t).contains(&LATE_OUTAGE), "+{m} min");
        let two = with_late_outage(&one, "ch.email", &format!("{m}m"));
        let t = run(&p, &two).trace;
        assert_eq!(released(&t), 0, "two outages at +{m} min");
        assert_eq!(t.status.state, "paused", "+{m} min");
        let stop = t.events.iter().find(|e| e.rule == WITHDRAWN).unwrap();
        assert_eq!(stop.at, format_instant(first(&p) + m * MINUTE));
        // Nothing follows it, and everything before the first report is as it was.
        assert_eq!(t.events.last().unwrap().rule, WITHDRAWN);
        let same = t.events.iter().take_while(|e| e.at < stop.at).count();
        assert_eq!(t.events[..same], before.events[..same], "+{m} min");
        let last = t.cycles[0].path.last().unwrap();
        assert_eq!(
            (last.outcome.as_str(), &last.at, Some(&last.node)),
            ("paused", &stop.at, t.status.node.as_ref())
        );
        nodes.insert(last.node.clone());
    }
    assert_eq!(
        nodes.into_iter().collect::<Vec<_>>(),
        ["friends", "release"]
    );
}

#[test]
fn an_outage_reported_after_the_effect_is_recorded_and_changes_nothing() {
    let p = plan("journalist");
    let silent = scenario("silent-release");
    let mut s = with_late_outage(&silent, "ch.sms", "20d");
    s = with_late_outage(&s, "ch.email", "20d");
    // Said twice, it is one fact.
    s = with_late_outage(&s, "ch.email", "20d1h");
    s.until = "21d".into();
    let mut longer = silent;
    longer.until = "21d".into();
    let (t, before) = (run(&p, &s).trace, run(&p, &longer).trace);
    assert_eq!(t.status, before.status);
    assert_eq!(t.cycles, before.cycles);
    assert_eq!(t.intents, before.intents);
    assert_eq!(t.events[..before.events.len()], before.events[..]);
    let late: Vec<_> = t.events[before.events.len()..]
        .iter()
        .map(|e| (e.kind.as_str(), e.rule.as_str()))
        .collect();
    assert_eq!(late, [("late", "evidence.late_outage.after_effect"); 2]);
}

#[test]
fn a_monitor_that_takes_its_warning_back_gives_the_silence_nothing() {
    let p = plan("journalist");
    let mut s = scenario("silent-release");
    for c in ["ch.sms", "ch.email"] {
        s = with_late_outage(&s, c, "8d");
    }
    for c in ["ch.sms", "ch.email"] {
        let well = format!(
            r#"{{"cycle": 0, "after": "0h", "do": "health", "channel": "{c}", "span": "7d",
                "status": "healthy", "received": "8d1h"}}"#
        );
        s.events.push(serde_json::from_str(&well).unwrap());
    }
    let t = run(&p, &s).trace;
    assert_eq!((t.status.state.as_str(), released(&t)), ("paused", 0));
}

#[test]
fn only_an_outage_of_a_counted_channel_during_the_window_counts() {
    let p = plan("journalist");
    let silent = scenario("silent-release");
    // The extra entry moves the position of every later one, so positions are left out.
    let course = |t: &Trace| {
        let step = |e: &Event| (e.at.clone(), e.node.clone(), e.rule.clone());
        t.events.iter().map(step).collect::<Vec<_>>()
    };
    let before = run(&p, &silent).trace;
    assert_eq!(
        (before.status.state.as_str(), released(&before)),
        ("effected", 1)
    );
    // A channel the plan does not have, and days outside the window: before it and after it.
    for (channel, after, span) in [
        ("ch.unknown", "2d", "1d"),
        ("ch.sms", "7d", "1d"),
        ("ch.email", "7d", "1d"),
    ] {
        let mut s = silent.clone();
        let event = format!(
            r#"{{"cycle": 0, "after": "{after}", "do": "health", "channel": "{channel}",
                "span": "{span}", "status": "down", "complete": false, "received": "8d"}}"#
        );
        s.events.push(serde_json::from_str(&event).unwrap());
        s.expect = None;
        let t = run(&p, &s).trace;
        assert_eq!(course(&t), course(&before), "{channel} {after}");
        assert_eq!((t.status.state.as_str(), released(&t)), ("effected", 1));
    }
}

/// The last second of the hold still takes a stand-down and a report of an outage. So an evaluation at
/// that second gives no effect yet, and one that gives it is not contradicted by anything received later.
#[test]
fn an_effect_once_given_is_not_taken_back_by_a_later_entry() {
    let p = plan("journalist");
    let silent = scenario("silent-release");
    let full = run(&p, &silent);
    let is_release = |i: &&Intent| i.kind == "simulated_release";
    let effect = full.trace.intents.iter().find(is_release).unwrap();
    let end = parse_instant(&effect.at).unwrap();
    let mut stopped = silent.clone();
    let cancel = r#"{"cycle": 0, "after": "9d", "do": "cancel"}"#;
    stopped.events.push(serde_json::from_str(cancel).unwrap());
    stopped.expect = None;
    let signed = run(&p, &stopped).log;
    let is_cancel = |e: &&LogEntry| matches!(e.evidence, Evidence::Cancel { .. });
    let cancel = signed.iter().find(is_cancel).unwrap().evidence.clone();
    let outage = |channel: &str| Evidence::ChannelHealth {
        channel: channel.into(),
        from: format_instant(first(&p) + 2 * DAY),
        to: format_instant(first(&p) + 3 * DAY),
        status: HealthStatus::Down,
        complete: true,
    };
    let stops = [vec![cancel], vec![outage("ch.sms"), outage("ch.email")]];
    for now in [end - 1, end, end + 1, end + 2] {
        let mut log = full.log.clone();
        log.retain(|e| parse_instant(&e.at).unwrap() <= now);
        let given = evaluate(&p, &log, now);
        assert_eq!(released(&given), usize::from(now > end), "{}", now - end);
        if now <= end {
            // A host that wakes at the deadline it is told gets its answer there.
            let wake = format_instant(end + 1);
            assert_eq!(given.status.next_deadline, Some(wake));
            assert_eq!(given.status.state, "awaiting");
        }
        for stop in &stops {
            let mut longer = log.clone();
            for evidence in stop {
                longer.push(LogEntry {
                    seq: longer.len() as u64,
                    at: format_instant(now),
                    source: "late".into(),
                    evidence: evidence.clone(),
                });
            }
            let t = evaluate(&p, &longer, now);
            assert_eq!(released(&t), released(&given), "{}", now - end);
            let later = evaluate(&p, &longer, end + 2);
            assert_eq!(released(&later), usize::from(now > end), "{}", now - end);
        }
    }
}

/// A host acts on what a trace gives, so nothing given is taken back, also by an entry received in the
/// very second the trace was read (I0213). Every run is read at each moment something happened in it,
/// then once more with one entry more: a stand-down, an answer, outages of all channels, and one of
/// each kind of entry that the run itself receives later.
#[test]
fn nothing_given_is_taken_back_by_an_entry_of_the_same_second() {
    let (mut wrong, mut read) = (Vec::new(), 0);
    for (name, s) in runs_with_disputes() {
        let p = plan(&s.plan);
        let report = validate(&p);
        let full = run(&p, &s);
        // Words of the principal, signed for the first cycle, whatever the run itself holds.
        let mut spoken = s.clone();
        let channel = &p.channels.last().expect("a channel to answer on").id;
        for act in [
            serde_json::json!({"cycle": 0, "after": "1m", "do": "cancel"}),
            serde_json::json!({"cycle": 0, "after": "1m", "do": "confirm", "channel": channel}),
        ] {
            spoken.events.push(serde_json::from_value(act).unwrap());
        }
        let spoken = run(&p, &spoken).log;
        let moments: std::collections::BTreeSet<i64> = (full.trace.events.iter().map(|e| &e.at))
            .chain(full.trace.intents.iter().map(|i| &i.at))
            .map(|at| parse_instant(at).unwrap())
            .flat_map(|t| [t, t + 1])
            .collect();
        for now in moments {
            let cut = |e: &&LogEntry| parse_instant(&e.at).unwrap() <= now;
            let log: Vec<LogEntry> = full.log.iter().filter(cut).cloned().collect();
            let given = evaluate_with(&p, &report, &log, now);
            let outage = |from: i64, to: i64| -> Vec<Evidence> {
                let down = |c: &Channel| Evidence::ChannelHealth {
                    channel: c.id.clone(),
                    from: format_instant(from),
                    to: format_instant(to),
                    status: HealthStatus::Down,
                    complete: true,
                };
                p.channels.iter().map(down).collect()
            };
            let mut late = vec![
                ("an outage now", outage(now - HOUR, now + HOUR)),
                (
                    "an outage since the start",
                    outage(first(&p), now.max(first(&p) + 1)),
                ),
            ];
            let mut kinds = Vec::new();
            for e in spoken.iter().chain(full.log.iter().skip(log.len())) {
                let kind = std::mem::discriminant(&e.evidence);
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                    late.push((e.source.as_str(), vec![e.evidence.clone()]));
                }
            }
            for (what, entries) in late {
                let mut longer = log.clone();
                for evidence in entries {
                    longer.push(LogEntry {
                        seq: longer.len() as u64,
                        at: format_instant(now),
                        source: "late".into(),
                        evidence,
                    });
                }
                let t = evaluate_with(&p, &report, &longer, now);
                read += 1;
                if !t.intents.starts_with(&given.intents) {
                    wrong.push(format!("{name}, read at {}: {what}", given.now));
                }
            }
        }
    }
    assert!(read > 1000, "only {read} readings");
    assert!(
        wrong.is_empty(),
        "{} of {read} readings take something back:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Also where the hold lasts no time at all, as the safety notices of a ride do: the deadline the status
/// names is enough to reach the effect, and the effect keeps the end of the hold as its time.
#[test]
fn a_host_that_wakes_at_the_named_deadline_reaches_the_effect() {
    let mut holds = std::collections::BTreeSet::new();
    for s in all_scenarios() {
        if s.expect.as_ref().is_none_or(|x| x.state != "effected") {
            continue;
        }
        let p = plan(&s.plan);
        let r = run(&p, &s);
        let effect = r.trace.intents.last().unwrap();
        let end = parse_instant(&effect.at).unwrap();
        let hold = p.nodes.iter().find_map(|n| match &n.spec {
            NodeSpec::Action { hold, .. } if n.id == effect.node => Some(hold.clone()),
            _ => None,
        });
        holds.insert(hold.unwrap());
        let seen = |now: i64| {
            let mut log = r.log.clone();
            log.retain(|e| parse_instant(&e.at).unwrap() <= now);
            evaluate(&p, &log, now)
        };
        let waiting = seen(end);
        assert_eq!(waiting.status.state, "awaiting", "{}", s.id);
        assert!(waiting.intents.iter().all(|i| i != effect), "{}", s.id);
        let wake = waiting.status.next_deadline.unwrap();
        let done = seen(parse_instant(&wake).unwrap());
        assert_eq!(done.status.state, "effected", "{}", s.id);
        assert_eq!(done.intents.last(), Some(effect), "{}", s.id);
    }
    assert!(holds.contains("0m") && holds.len() > 1, "{holds:?}");
}

/// The plan that acts on the second miss in a row, with the friends' quorum met in the second cycle.
fn two_misses() -> (Plan, Scenario) {
    let mut s = scenario("cautious-policy");
    let cyril = r#"{"cycle": 1, "after": "8d7h", "do": "attest", "friend": "friend.cyril",
        "observation": "no_contact"}"#;
    s.events.push(serde_json::from_str(cyril).unwrap());
    s.until = "40d".into();
    s.expect = None;
    (plan("journalist-cautious"), s)
}

#[test]
fn a_miss_that_was_an_outage_never_counts_towards_a_release() {
    let (p, misses) = two_misses();
    let before = run(&p, &misses).trace;
    let effect = before
        .intents
        .iter()
        .find(|i| i.kind == "simulated_release")
        .unwrap();
    let effect = (parse_instant(&effect.at).unwrap() - first(&p)) / HOUR;
    let closed = before.cycles[0].closed_at.as_deref().unwrap();
    let closed = (parse_instant(closed).unwrap() - first(&p)) / HOUR;
    let next = parse_instant(&before.cycles[1].opened_at).unwrap();
    let asked = (next + WEEK - first(&p)) / HOUR;
    assert_eq!(before.cycles[0].result, "missed");
    // Said while the first window was open, after that cycle closed, between the cycles, in the next
    // window, among the friends and in the hold: the outage is the same, and so is what follows.
    for h in (60..=effect).step_by(6).chain([effect]) {
        let one = with_late_outage(&misses, "ch.sms", &format!("{h}h"));
        let two = with_late_outage(&one, "ch.email", &format!("{h}h"));
        let t = run(&p, &two).trace;
        assert_eq!(
            (t.status.state.as_str(), released(&t)),
            ("paused", 0),
            "+{h} h"
        );
        if h <= closed {
            continue;
        }
        let said = t.events.iter().filter(|e| e.rule == LATE_OUTAGE);
        let said: Vec<&str> = said.map(|e| e.at.as_str()).collect();
        let received = format_instant(first(&p) + h * HOUR);
        assert_eq!(said, [received.as_str(); 2], "+{h} h");
        // The principal is asked once more: the plan stops when that window ends, or at the report.
        let stop = t.events.iter().find(|e| e.rule == WITHDRAWN).unwrap();
        assert_eq!(stop.at, format_instant(first(&p) + h.max(asked) * HOUR));
        assert!(stop.detail.contains("window of cycle 0"), "{}", stop.detail);
        // One outage leaves two verified channels, which is what the plan asks for.
        let t = run(&p, &one).trace;
        assert_eq!(released(&t), 1, "one outage at +{h} h");
    }
}

#[test]
fn an_answer_forgives_a_miss_that_was_an_outage() {
    let (p, misses) = two_misses();
    let mut s = with_late_outage(&misses, "ch.sms", "9d");
    s = with_late_outage(&s, "ch.email", "9d");
    let answer = r#"{"cycle": 1, "after": "1d", "do": "confirm", "channel": "ch.sms"}"#;
    s.events.push(serde_json::from_str(answer).unwrap());
    s.until = "22d".into();
    let t = run(&p, &s).trace;
    assert!(rules(&t).contains(&LATE_OUTAGE));
    assert!(!rules(&t).contains(&WITHDRAWN));
    assert_eq!(t.cycles[1].result, "confirmed");
    assert_eq!((t.status.state.as_str(), released(&t)), ("awaiting", 0));
}

#[test]
fn a_report_cannot_be_received_before_it_is_true() {
    let p = plan("journalist");
    let mut s = scenario("silent-release");
    s.events.retain(|e| !matches!(e.act, Act::Health { .. }));
    let health = s.events.len();
    for c in ["ch.sms", "ch.email"] {
        let early = format!(
            r#"{{"cycle": 0, "after": "0h", "do": "health", "channel": "{c}", "span": "7d",
                "status": "healthy", "received": "1d"}}"#
        );
        s.events.push(serde_json::from_str(&early).unwrap());
    }
    s.expect = None;
    let r = run(&p, &s);
    let why: Vec<&String> = r
        .unmaterialized
        .iter()
        .filter(|u| u.contains("true only from"))
        .collect();
    assert_eq!(why.len(), 2, "{:?}", r.unmaterialized);
    assert!(why[0].starts_with(&format!("event {health}: a report on ch.sms")));
    assert!(!r
        .log
        .iter()
        .any(|e| matches!(e.evidence, Evidence::ChannelHealth { .. })));
    assert_eq!(
        (r.trace.status.state.as_str(), released(&r.trace)),
        ("paused", 0)
    );
}

/// The journalist plan with a second question: the first silence leads to another challenge and a
/// window of two days, and only its silence asks the friends.
fn two_windows() -> Plan {
    let mut v = serde_json::to_value(plan("journalist")).unwrap();
    let node = |id: &str| -> serde_json::Value {
        let nodes = v["nodes"].as_array().unwrap();
        nodes.iter().find(|n| n["id"] == id).unwrap().clone()
    };
    let (mut challenge, mut window) = (node("challenge"), node("window"));
    challenge["id"] = "challenge-2".into();
    window["id"] = "window-2".into();
    window["spec"]["challenge"] = "challenge-2".into();
    window["spec"]["duration"] = "2d".into();
    let nodes = v["nodes"].as_array_mut().unwrap();
    nodes.extend([challenge, window]);
    let edges = v["edges"].as_array_mut().unwrap();
    for e in edges.iter_mut() {
        if e["from"] == "window" && e["on"] == "elapsed" {
            e["to"] = "challenge-2".into();
        }
    }
    for (from, on, to) in [
        ("challenge-2", "issued", "window-2"),
        ("challenge-2", "unknown", "review"),
        ("window-2", "confirmed", "confirmed"),
        ("window-2", "elapsed", "policy"),
        ("window-2", "unknown", "review"),
    ] {
        edges.push(serde_json::json!({"from": from, "on": on, "to": to}));
    }
    let p: Plan = serde_json::from_value(v).unwrap();
    let key = test_signing_key(&p.principal.verifier);
    let p = authorize(p, &key);
    let r = validate(&p);
    assert!(r.ok, "{:?}", r.errors);
    p
}

/// A reply answers the question that is open when it is sent: the second one once the first
/// window is over, and the first one when it comes too late for any other.
#[test]
fn a_reply_in_the_second_window_answers_the_second_question() {
    let confirmed = |after: &str, watched: bool| {
        let mut s = scenario("silent-release");
        s.events
            .retain(|e| watched && matches!(e.act, Act::Health { .. }));
        s.events.push(
            serde_json::from_value(serde_json::json!({
                "cycle": 0, "after": after, "do": "confirm", "channel": "ch.git"
            }))
            .unwrap(),
        );
        let p = two_windows();
        run_until(&p, &s, first(&p) + 10 * DAY)
    };
    let r = confirmed("8d", true);
    assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
    let t = &r.trace;
    let given = t.events.iter().find(|e| e.rule == "window.confirmed");
    let node = given.and_then(|e| e.node.as_deref());
    assert_eq!(node, Some("window-2"), "{:?}", rules(t));
    // Nobody vouched for the channels, so no second question was asked: the reply is still played.
    let r = confirmed("8d", false);
    assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
    assert!(!rules(&r.trace).contains(&"window.confirmed"));
}

#[test]
fn a_later_window_reads_an_outage_in_an_earlier_one_and_still_listens() {
    let p = two_windows();
    let health = |c: &str, after: &str, span: &str, status: &str, received: &str| -> SimEvent {
        let (complete, channel) = (status == "healthy", c);
        serde_json::from_value(serde_json::json!({
            "cycle": 0, "after": after, "do": "health", "channel": channel, "span": span,
            "status": status, "complete": complete, "received": received
        }))
        .unwrap()
    };
    let mut s = scenario("silent-release");
    s.expect = None;
    s.until = "9d".into();
    s.events.clear();
    for c in CHANNELS {
        s.events.push(health(c, "0h", "7d", "healthy", "7d"));
        s.events.push(health(c, "7d", "2d", "healthy", "9d"));
    }
    let t = run(&p, &s).trace;
    assert_eq!(rules(&t).iter().filter(|r| **r == ELAPSED).count(), 2);
    // Both outages were in the first window; they are reported during the second.
    for c in ["ch.sms", "ch.email"] {
        s.events.push(health(c, "2d", "1d", "down", "8d"));
    }
    let t = run(&p, &s).trace;
    let stop = t.events.last().unwrap();
    assert_eq!(stop.rule, WITHDRAWN);
    assert_eq!(stop.at, format_instant(first(&p) + 9 * DAY));
    assert_eq!(t.status.node.as_deref(), Some("window-2"));
    // Until that window ends the principal can still answer.
    let answer = r#"{"cycle": 0, "after": "8d6h", "do": "cancel"}"#;
    s.events.push(serde_json::from_str(answer).unwrap());
    let t = run(&p, &s).trace;
    assert_eq!(t.cycles[0].result, "cancelled");
    assert!(!rules(&t).contains(&WITHDRAWN));
}

#[test]
fn an_answer_while_the_reports_are_awaited_stands_the_cycle_down() {
    let p = plan("journalist");
    let silent = scenario("silent-release");
    let is = |e: &SimEvent, c: &str| matches!(&e.act, Act::Health { channel, .. } if channel == c);
    for (minutes, decision) in [(1, false), (59, false), (60, true), (61, true)] {
        for (act, rule) in [
            (r#""do": "cancel""#, "cancel.stand_down"),
            (
                r#""do": "confirm", "channel": "ch.git""#,
                "evidence.accepted.late_confirmation",
            ),
        ] {
            let mut s = silent.clone();
            // One channel never reports, so the window waits the full hour.
            s.events.retain(|e| !is(e, "ch.git"));
            let after = 7 * 24 * 60 + minutes;
            let event = format!(r#"{{"cycle": 0, "after": "{after}m", {act}}}"#);
            s.events.push(serde_json::from_str(&event).unwrap());
            s.expect = None;
            let r = run(&p, &s);
            let rs = rules(&r.trace);
            assert_eq!(
                r.trace.cycles[0].result, "cancelled",
                "{act} at +{minutes} min"
            );
            assert!(rs.contains(&rule), "{act} at +{minutes} min: {rs:?}");
            assert_eq!(rs.contains(&ELAPSED), decision, "{act} at +{minutes} min");
            // Friends nobody asked attest nothing.
            let attested = |e: &LogEntry| matches!(e.evidence, Evidence::Attestation { .. });
            assert!(
                decision || !r.log.iter().any(attested),
                "{act} at +{minutes} min"
            );
        }
    }
    // Asked for at the very instant a report arrives after it, the stand-down was first.
    let mut s = silent;
    s.events.retain(|e| !is(e, "ch.git"));
    let late = r#"{"cycle": 0, "after": "7d30m", "do": "cancel"}"#;
    s.events.push(serde_json::from_str(late).unwrap());
    s.expect = None;
    let r = run(&p, &s);
    let mut log = r.log.clone();
    let at = log
        .iter()
        .position(|e| e.evidence.kind() == "cancel")
        .unwrap();
    let report = log
        .iter()
        .find(|e| e.evidence.kind() == "channel_health")
        .unwrap();
    let mut report = report.clone();
    if let Evidence::ChannelHealth { channel, .. } = &mut report.evidence {
        *channel = "ch.git".into();
    }
    report.at = log[at].at.clone();
    log.insert(at + 1, report);
    for (i, e) in log.iter_mut().enumerate() {
        e.seq = i as u64;
    }
    let now = parse_instant(&r.trace.now).unwrap();
    let t = evaluate(&p, &log, now);
    assert_eq!(t.cycles[0].result, "cancelled");
    assert!(!rules(&t).contains(&ELAPSED));
}

#[test]
fn evaluation_is_deterministic_and_replays_from_the_log() {
    for s in all_scenarios() {
        let p = plan(&s.plan);
        let a = run(&p, &s);
        let b = run(&p, &s);
        assert_eq!(a.trace.trace_digest, b.trace.trace_digest, "{}", s.id);
        // Replay: evaluating the recorded log alone gives the same trace.
        let replay = evaluate(&p, &a.log, parse_instant(&a.trace.now).unwrap());
        assert_eq!(replay, a.trace, "{}", s.id);
    }
}

#[test]
fn event_order_in_the_input_does_not_change_decisions() {
    for id in [
        "silent-release",
        "forged-and-replayed",
        "partition-recovery",
    ] {
        let s = scenario(id);
        let p = plan(&s.plan);
        let mut rev = s.clone();
        rev.events.reverse();
        assert_eq!(run(&p, &s).trace.events, run(&p, &rev).trace.events, "{id}");
    }
}

#[test]
fn restart_replays_the_log_and_runs_each_effect_once() {
    let s = scenario("silent-release");
    let p = plan(&s.plan);
    let t0 = first(&p);
    let straight = run_until(&p, &s, t0 + 12 * DAY);

    let mut store = MemoryStore::default();
    let mut sink = OutboxSink::default();
    // Before the decision boundary: nothing released yet.
    let early = run_until(&p, &s, t0 + 10 * DAY + 12 * HOUR);
    sync_log(&mut store, &early.log).unwrap();
    apply_intents(&early.trace.intents, &mut sink, &mut store).unwrap();
    assert!(sink.outbox.iter().all(|i| i.kind != "simulated_release"));

    // "Restart": a new process reads the stored log and continues.
    let stored = store.log();
    let resumed = evaluate(&p, &stored, t0 + 10 * DAY + 12 * HOUR);
    assert_eq!(
        resumed.trace_digest, early.trace.trace_digest,
        "replay after restart"
    );
    let late = run_until(&p, &s, t0 + 12 * DAY);
    assert_eq!(late.trace.trace_digest, straight.trace.trace_digest);
    sync_log(&mut store, &late.log).expect("the stored log is a prefix");
    let n = apply_intents(&late.trace.intents, &mut sink, &mut store).unwrap();
    assert_eq!(n, 1, "only the release is new");
    assert_eq!(
        apply_intents(&late.trace.intents, &mut sink, &mut store).unwrap(),
        0,
        "a second apply executes nothing"
    );
    let releases: Vec<_> = sink
        .outbox
        .iter()
        .filter(|i| i.kind == "simulated_release")
        .collect();
    assert_eq!(releases.len(), 1);
    // The effect id is stable across runs.
    assert_eq!(
        releases[0].effect_id,
        straight
            .trace
            .intents
            .iter()
            .find(|i| i.kind == "simulated_release")
            .unwrap()
            .effect_id
    );
}

#[test]
fn unauthorized_or_stale_revisions_pause() {
    let s = scenario("silent-release");
    let mut p = plan("journalist");
    p.authorization = None;
    let r = run(&p, &s);
    assert_eq!(r.trace.status.state, "paused");
    assert!(rules(&r.trace).contains(&"plan.unauthorized"));
    assert!(r.trace.intents.is_empty());

    // An edit after signing (a shorter window) makes the signature stale.
    let mut p = plan("journalist");
    for n in &mut p.nodes {
        if let NodeSpec::Window { duration, .. } = &mut n.spec {
            *duration = "1d".into();
        }
    }
    assert!(matches!(
        validate(&p).authorization,
        AuthState::Invalid { .. }
    ));
    assert_eq!(run(&p, &s).trace.status.state, "paused");

    // Moving a node in the editor does not.
    let mut p = plan("journalist");
    p.nodes[0].ui = Some(Ui { x: 999, y: 1 });
    assert_eq!(validate(&p).authorization, AuthState::Valid);
}

type Mutation = Box<dyn Fn(&mut Plan)>;

#[test]
fn static_invariant_s1_refuses_unsafe_graphs() {
    let base = plan("journalist");
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "unmet quorum to release",
            Box::new(|p: &mut Plan| {
                p.edges
                    .iter_mut()
                    .filter(|e| e.from == "quorum" && e.on == "unmet")
                    .for_each(|e| e.to = "release".into())
            }),
        ),
        (
            "unknown window to release",
            Box::new(|p: &mut Plan| {
                p.edges
                    .iter_mut()
                    .filter(|e| e.from == "window" && e.on == "unknown")
                    .for_each(|e| e.to = "release".into())
            }),
        ),
        (
            "policy route straight to release",
            Box::new(|p: &mut Plan| {
                p.edges
                    .iter_mut()
                    .filter(|e| e.from == "policy" && e.on == "escalate")
                    .for_each(|e| e.to = "release".into())
            }),
        ),
    ];
    for (name, f) in cases {
        let mut p = base.clone();
        f(&mut p);
        let r = validate(&p);
        assert!(
            r.errors.iter().any(|e| e.code == "unsafe_path"),
            "{name}: {:?}",
            r.errors
        );
    }
    // A cycle in one cycle's graph is refused (through AlgoGlyph's topological order).
    let mut p = base.clone();
    p.edges
        .iter_mut()
        .filter(|e| e.from == "quorum" && e.on == "unmet")
        .for_each(|e| e.to = "window".into());
    assert!(validate(&p).errors.iter().any(|e| e.code == "cycle"));
}

/// Confirmations are counted once per channel, so a plan that asks for more of them than its
/// challenge has channels could never be confirmed; the validator refuses it.
#[test]
fn confirmations_never_exceed_the_channels_that_can_carry_them() {
    for (channels, needed, ok) in [(3, 3, true), (2, 2, true), (2, 3, false), (1, 2, false)] {
        let mut p = plan("journalist");
        for n in &mut p.nodes {
            match &mut n.spec {
                NodeSpec::Challenge { channels: c, .. } => c.truncate(channels),
                NodeSpec::Window {
                    required_confirmations,
                    min_healthy_channels,
                    ..
                } => {
                    *required_confirmations = needed;
                    *min_healthy_channels = 1;
                }
                _ => {}
            }
        }
        let r = validate(&p);
        let found = r.errors.iter().find(|e| e.code == "bad_confirmations");
        assert_eq!(
            found.is_none(),
            ok,
            "{needed} of {channels}: {:?}",
            r.errors
        );
        if let Some(e) = found {
            assert_eq!(e.message, format!("1..={channels}"));
        }
    }
}

/// A quorum counts the attestation it names and a window waits for the challenge it names. A plan
/// in which a route passes another step instead is valid and can never hand anything over, so the
/// validator warns; a step that is gone is told apart from a step of the wrong kind.
#[test]
fn a_reference_to_a_step_that_a_route_does_not_pass_is_reported() {
    for s in all_scenarios() {
        let r = validate(&plan(&s.plan));
        let skipped = |w: &&Issue| w.code == "reference_not_passed";
        assert_eq!(r.warnings.iter().find(skipped), None, "{}", s.plan);
    }
    for (from, to, named, at) in [
        ("schedule", "window", "challenge", "spec.challenge"),
        ("policy", "quorum", "friends", "spec.attestation"),
    ] {
        // The same step under another name, with every connection to it moved there.
        let mut p = plan("journalist");
        let mut copy = p.node(named).unwrap().clone();
        copy.id = format!("{named}-2");
        p.nodes.push(copy);
        for e in p.edges.clone().iter().filter(|e| e.from == named) {
            p.edges.push(Edge {
                from: format!("{named}-2"),
                ..e.clone()
            });
        }
        for e in p
            .edges
            .iter_mut()
            .filter(|e| e.from == from && e.to == named)
        {
            e.to = format!("{named}-2");
        }
        let r = validate(&p);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let w = r.warnings.iter().find(|w| w.code == "reference_not_passed");
        let w = w.unwrap_or_else(|| panic!("{named}: {:?}", r.warnings));
        assert!(w.path.ends_with(at), "{}", w.path);
        assert!(w.message.contains(&format!("'{named}'")), "{}", w.message);

        let rename = |to: &str| {
            let mut p = plan("journalist");
            for n in &mut p.nodes {
                match &mut n.spec {
                    NodeSpec::Window { challenge: r, .. } if at == "spec.challenge" => {
                        *r = to.into()
                    }
                    NodeSpec::Quorum { attestation: r, .. } if at == "spec.attestation" => {
                        *r = to.into()
                    }
                    _ => {}
                }
            }
            let errors = validate(&p).errors;
            errors
                .into_iter()
                .find(|e| e.path.ends_with(at))
                .map(|e| e.code)
        };
        assert_eq!(rename("nobody").as_deref(), Some("missing_reference"));
        assert_eq!(rename("release").as_deref(), Some("bad_reference"));
        assert_eq!(rename(named), None);
        assert!(p.node(to).is_some());
    }
}

/// Does this answer's proof verify over the duress statement with the key it names?
fn is_duress_reply(p: &Plan, digest: &str, evidence: &Evidence) -> bool {
    let Evidence::Response {
        channel,
        cycle,
        nonce,
        purpose,
        verifier,
        expires_at,
        proof,
    } = evidence
    else {
        return false;
    };
    let st = duress_statement(
        &p.id, digest, *cycle, purpose, nonce, channel, verifier, expires_at,
    );
    p.verifier(verifier)
        .is_some_and(|v| verify_statement(&v.public_key, &st, proof).is_ok())
}

/// What [`Evidence::statement`] gives a signer is what the evaluator verifies: every signature in
/// every fixture run verifies over it with the signer's registered key, or the run says it was
/// rejected. A duress reply is the one exception by design: it is the same answer to everybody who
/// reads the run, and its proof verifies over the duress statement alone. A revocation of somebody
/// else's key may carry the principal's signature in place of its holder's.
#[test]
fn a_statement_to_sign_is_the_statement_that_is_verified() {
    let mut kinds = std::collections::BTreeMap::new();
    let mut duress = 0;
    for s in all_scenarios() {
        let p = plan(&s.plan);
        let digest = validate(&p).digest.unwrap();
        let r = run(&p, &s);
        for e in &r.log {
            let Some((signer, st)) = e.evidence.statement(&p, &digest) else {
                continue;
            };
            let v = serde_json::to_value(&e.evidence).unwrap();
            let sig = v.get("signature").or(v.get("proof")).unwrap();
            // A signer the plan does not register has no key here, so it must have been refused.
            let by = |who: &str| {
                p.verifier(who).is_some_and(|v| {
                    verify_statement(&v.public_key, &st, sig.as_str().unwrap()).is_ok()
                })
            };
            let revokes = matches!(e.evidence, Evidence::Revocation { .. });
            let good = by(&signer) || (revokes && by(&p.principal.verifier));
            let refused = r
                .trace
                .events
                .iter()
                .any(|x| x.evidence == Some(e.seq) && x.rule.starts_with("evidence.rejected"));
            let help = is_duress_reply(&p, &digest, &e.evidence);
            assert!(good || refused || help, "{} entry {}", s.id, e.seq);
            duress += usize::from(help);
            *kinds.entry(e.evidence.kind()).or_insert(0) += usize::from(good);
        }
    }
    assert!(duress > 0, "no fixture sends a duress reply");
    // No fixture sends an SOS; its statement is held by class_a.rs.
    for kind in ["response", "attestation", "ack", "cancel"] {
        assert!(kinds.get(kind).is_some_and(|n| *n > 0), "{kind}: {kinds:?}");
    }
}

#[test]
fn runtime_invariant_r1_holds_even_if_validation_is_bypassed() {
    let mut p = plan("journalist");
    p.edges
        .iter_mut()
        .filter(|e| e.from == "quorum" && e.on == "unmet")
        .for_each(|e| e.to = "release".into());
    let mut report = validate(&p);
    report.ok = true;
    report.errors.clear();
    report.authorization = AuthState::Valid;
    let s = scenario("forged-attestations"); // quorum unmet
    let r = run(&plan("journalist"), &s);
    let trace = evaluate_with(&p, &report, &r.log, parse_instant(&r.trace.now).unwrap());
    assert!(
        rules(&trace).contains(&"invariant.r1"),
        "{:?}",
        rules(&trace)
    );
    assert!(trace.intents.iter().all(|i| i.kind != "simulated_release"));
}

#[test]
fn one_channel_named_twice_is_one_way_even_if_validation_is_bypassed() {
    let mut p = plan("journalist");
    let window_needs = |p: &mut Plan, n: u32, channels: &[&str]| {
        for node in &mut p.nodes {
            match &mut node.spec {
                NodeSpec::Window {
                    min_healthy_channels,
                    ..
                } => *min_healthy_channels = n,
                NodeSpec::Challenge { channels: c, .. } => {
                    *c = channels.iter().map(|c| c.to_string()).collect()
                }
                _ => {}
            }
        }
    };
    let s = scenario("silent-release");
    let run_with = |p: &Plan| {
        let mut report = validate(p);
        report.ok = true;
        report.errors.clear();
        report.authorization = AuthState::Valid;
        let log = run(&plan("journalist"), &s).log;
        evaluate_with(p, &report, &log, first(p) + 8 * DAY)
    };
    window_needs(&mut p, 2, &["ch.email", "ch.sms"]);
    assert!(rules(&run_with(&p)).contains(&"window.elapsed_healthy"));
    window_needs(&mut p, 2, &["ch.email", "ch.email"]);
    let t = run_with(&p);
    assert!(rules(&t).contains(&"window.unknown_observation"));
    assert!(t
        .requests
        .iter()
        .all(|r| !matches!(r, gf_engine::eval::Request::Escalation { .. })));
}

/// A late reply answers the question its channel carried, and one that ends the cycle keeps a later
/// reply from answering a question that is then never asked.
#[test]
fn a_reply_answers_only_what_was_asked_on_its_channel() {
    let event = |v: serde_json::Value| serde_json::from_value::<SimEvent>(v).unwrap();
    let confirm = |after: &str| {
        event(serde_json::json!({"cycle": 0, "after": after, "do": "confirm", "channel": "ch.git"}))
    };
    let health = |after: &str, span: &str, channel: &str| {
        event(serde_json::json!({
            "cycle": 0, "after": after, "do": "health", "channel": channel, "span": span,
            "status": "healthy", "complete": true
        }))
    };
    let play = |p: &Plan, events: Vec<SimEvent>| {
        let mut s = scenario("silent-release");
        s.events = events;
        let r = run_until(p, &s, first(p) + 12 * DAY);
        assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
        r
    };
    let nonce = |r: &gf_engine::sim::SimResult, of: &str| {
        r.trace.requests.iter().find_map(|q| match q {
            gf_engine::eval::Request::Challenge { node, nonce, .. } if node == of => {
                Some(nonce.clone())
            }
            _ => None,
        })
    };
    let given = |r: &gf_engine::sim::SimResult| -> Vec<String> {
        let nonces = r.log.iter().filter_map(|e| match &e.evidence {
            Evidence::Response { nonce, .. } => Some(nonce.clone()),
            _ => None,
        });
        nonces.collect()
    };

    let mut apart = two_windows();
    for n in &mut apart.nodes {
        if let NodeSpec::Challenge { channels, .. } = &mut n.spec {
            if n.id == "challenge-2" {
                channels.retain(|c| c != "ch.git");
            }
        }
    }
    let apart = authorize(apart, &test_signing_key("key.principal"));
    assert!(validate(&apart).ok);
    let mut events: Vec<SimEvent> = CHANNELS.map(|c| health("0h", "7d", c)).into();
    events.extend(CHANNELS.map(|c| health("7d", "2d", c)));
    // The second question waits, or its window is over: friends who would attest are not asked.
    for after in ["7d1m", "8d", "9d1m"] {
        let mut events = events.clone();
        events.push(confirm(after));
        let r = play(&apart, events);
        assert!(nonce(&r, "challenge-2").is_some());
        assert_eq!(given(&r), [nonce(&r, "challenge").unwrap()]);
        assert!(rules(&r.trace).contains(&"evidence.accepted.late_confirmation"));
        assert_eq!(r.trace.cycles[0].result, "cancelled", "{after}");
    }
    // At one moment the replies are given in the order of the scenario, before the reports.
    let mut email = confirm("7d");
    email.act = Act::Confirm {
        channel: "ch.email".into(),
        tamper: None,
    };
    let mut at_once = vec![confirm("7d"), email];
    at_once.extend(events);
    let r = play(&apart, at_once);
    let first = nonce(&r, "challenge").unwrap();
    assert!(given(&r).iter().all(|n| *n == first), "{:?}", given(&r));

    // Git never reports, so the first window waits an hour and the late reply comes in it.
    let mut events: Vec<SimEvent> = CHANNELS[..2]
        .iter()
        .map(|c| health("0h", "7d", c))
        .collect();
    events.extend([confirm("8d"), confirm("7d1m")]);
    let r = play(&two_windows(), events);
    assert!(nonce(&r, "challenge-2").is_none());
    let asked = nonce(&r, "challenge").unwrap();
    assert_eq!(given(&r), [asked.clone(), asked]);
}

/// The reply that ends one window in time is read again when the next one opens in that second. It
/// is no late reply: the cycle goes on to its second question, and what follows still counts.
#[test]
fn a_reply_in_time_stands_nothing_down_in_the_next_window() {
    let mut p = two_windows();
    for e in &mut p.edges {
        if e.from == "window" && e.on == "confirmed" {
            e.to = "challenge-2".into();
        }
    }
    let p = authorize(p, &test_signing_key("key.principal"));
    assert!(validate(&p).ok, "{:?}", validate(&p).errors);
    let confirm = |after: &str| {
        serde_json::from_value::<SimEvent>(
            serde_json::json!({"cycle": 0, "after": after, "do": "confirm", "channel": "ch.git"}),
        )
        .unwrap()
    };
    let mut s = scenario("silent-release");
    s.events = vec![confirm("1d"), confirm("2d")];
    let r = run_until(&p, &s, first(&p) + 3 * DAY);
    assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
    let rs = rules(&r.trace);
    assert!(
        !rs.contains(&"evidence.accepted.late_confirmation"),
        "{rs:?}"
    );
    assert_eq!(rs.iter().filter(|r| **r == "window.confirmed").count(), 2);
    assert_eq!(r.trace.cycles[0].result, "confirmed");
}

/// A late reply of one cycle moves the opening of the next, so it is played before the events that
/// count from that opening: a call for help is never placed after the window that would hear it.
#[test]
fn a_late_reply_of_one_cycle_never_misplaces_the_sos_of_the_next() {
    let mut v = serde_json::to_value(plan("walk-home")).unwrap();
    for n in v["nodes"].as_array_mut().unwrap() {
        match n["id"].as_str().unwrap() {
            "schedule" => n["spec"]["every"] = "1d".into(),
            "window" => n["spec"]["duration"] = "1410m".into(),
            _ => {}
        }
    }
    let missed = serde_json::json!({"id": "missed", "label": "Missed", "spec": {"type": "complete", "result": "missed"}});
    v["nodes"].as_array_mut().unwrap().push(missed);
    for e in v["edges"].as_array_mut().unwrap() {
        if e["from"] == "window" && e["on"] == "elapsed" {
            e["to"] = "missed".into();
        }
    }
    let p: Plan = serde_json::from_value(v).unwrap();
    let key = test_signing_key(&p.principal.verifier);
    let p = authorize(p, &key);
    assert!(validate(&p).ok, "{:?}", validate(&p).errors);
    let mut s = scenario("silent-release");
    s.events = [
        serde_json::json!({"cycle": 0, "after": "0h", "do": "health", "channel": "ch.sms",
            "span": "1410m", "received": "1450m", "status": "healthy", "complete": true}),
        serde_json::json!({"cycle": 0, "after": "1411m", "do": "confirm", "channel": "ch.sms"}),
        serde_json::json!({"cycle": 1, "after": "1h", "do": "sos"}),
    ]
    .map(|e| serde_json::from_value(e).unwrap())
    .into();
    let r = run_until(&p, &s, first(&p) + 3 * DAY);
    assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
    let rs = rules(&r.trace);
    assert!(
        rs.contains(&"evidence.accepted.late_confirmation"),
        "{rs:?}"
    );
    assert!(rs.contains(&"sos.verified"), "{rs:?}");
}

/// A step between a challenge and its window would move the end of the window and not the time the
/// person was told. Such a plan is refused in any order of its file, and nothing it does is silence.
#[test]
fn a_window_that_opens_later_than_its_challenge_is_refused_and_never_elapses() {
    let mut p = two_windows();
    for e in &mut p.edges {
        match (e.from.as_str(), e.on.as_str()) {
            ("challenge", "issued") => e.to = "challenge-2".into(),
            ("window-2", "elapsed") => e.to = "window".into(),
            ("window", "elapsed") => e.to = "policy".into(),
            _ => {}
        }
    }
    let mut s = scenario("silent-release");
    for e in &mut s.events {
        // The first window to open lasts two days, and a report comes at its end.
        if let Act::Health { span, .. } = &mut e.act {
            *span = "2d".into();
        }
    }
    let log = run(&plan("journalist"), &s).log;
    for turned in [false, true] {
        let mut p = p.clone();
        if turned {
            p.nodes.reverse();
        }
        let mut report = validate(&p);
        let codes: Vec<&str> = report.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, ["window_delayed"]);
        report.ok = true;
        report.errors.clear();
        report.authorization = AuthState::Valid;
        let t = evaluate_with(&p, &report, &log, first(&p) + 12 * DAY);
        let refused = t.events.iter().find(|e| e.rule == "window.no_challenge");
        assert_eq!(refused.and_then(|e| e.node.as_deref()), Some("window"));
        assert!(t
            .requests
            .iter()
            .all(|r| !matches!(r, gf_engine::eval::Request::Escalation { .. })));
    }
}

fn with_policy(src: &str) -> Plan {
    let mut p = plan("journalist");
    for pol in &mut p.policies {
        if pol.id == "policy.escalate" {
            pol.source = src.into();
        }
    }
    let key = gf_model::crypto::test_signing_key("key.principal");
    gf_model::validate::authorize(p, &key)
}

#[test]
fn policies_only_propose_and_the_host_enforces_bounds() {
    let s = scenario("silent-release");
    let cases = [
        (
            r#"fn route(ctx) { "release_now" } fn grace_hours(ctx) { 72 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.route",
        ),
        (
            r#"fn route(ctx) { "escalate" } fn grace_hours(ctx) { 9999 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.grace_hours",
        ),
        // Hours whose seconds do not fit 64 bits wrap around to 72 hours unless they are checked.
        (
            r#"fn route(ctx) { "escalate" } fn grace_hours(ctx) { 1152921504606847048 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.grace_hours",
        ),
        (
            r#"fn route(ctx) { "escalate" } fn grace_hours(ctx) { 72 } fn threshold(ctx) { 1 }"#,
            "rhai.policy.escalate.threshold",
        ),
        (
            r#"fn route(ctx) { loop {} } fn grace_hours(ctx) { 72 } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.route.operation_limit",
        ),
        (
            r#"fn route(ctx) { "escalate" } fn threshold(ctx) { 2 }"#,
            "rhai.policy.escalate.grace_hours.missing_function",
        ),
    ];
    for (src, rule) in cases {
        let r = run(&with_policy(src), &s);
        let v: Vec<_> = r
            .trace
            .events
            .iter()
            .filter(|e| e.kind == "violation")
            .map(|e| e.rule.as_str())
            .collect();
        assert!(v.contains(&rule), "{rule}: {v:?}");
        assert_eq!(r.trace.status.state, "paused", "{rule}");
        assert!(
            r.trace
                .intents
                .iter()
                .all(|i| i.kind != "simulated_release"),
            "{rule}"
        );
    }
}

#[test]
fn two_policies_change_behavior_without_recompiling() {
    let mut s = scenario("silent-release");
    let a = run(&plan("journalist"), &s);
    s.plan = "journalist-cautious".into();
    let b = run(&plan("journalist-cautious"), &s);
    assert_eq!(a.trace.status.state, "effected");
    assert_ne!(b.trace.status.state, "effected");
    assert_eq!(b.trace.cycles[0].result, "missed");
}

#[test]
fn cancellation_versus_decision_ordering() {
    let p = plan("journalist");
    let base = scenario("silent-release");
    let release = run(&p, &base);
    let effect_at = parse_instant(
        &release
            .trace
            .intents
            .iter()
            .find(|i| i.kind == "simulated_release")
            .unwrap()
            .at,
    )
    .unwrap();
    let open = first(&p);
    // (offset from the effect instant in seconds, expected state)
    for (offset, expected) in [(-HOUR, "awaiting"), (0, "awaiting"), (60, "effected")] {
        let mut s = base.clone();
        let after = effect_at + offset - open;
        s.events.push(SimEvent {
            cycle: 0,
            after: gf_model::time::format_span(after),
            act: Act::Cancel {
                of_cycle: None,
                tamper: None,
            },
            repeat: 1,
        });
        s.until = "20d".into();
        let r = run(&p, &s);
        let st = if r.trace.cycles[0].result == "cancelled" {
            "awaiting"
        } else {
            r.trace.status.state.as_str()
        };
        assert_eq!(st, expected, "cancel at effect{offset:+}s");
        if expected == "effected" {
            assert!(rules(&r.trace).contains(&"cancel.after_effect"));
        }
    }
}

/// I0196: a stand-down sent before its cycle opens stops nothing yet, and must not make the engine
/// drop the same one when it arrives again in time. Votes sent twice still count once.
#[test]
fn an_early_stand_down_does_not_swallow_the_same_one_in_time() {
    let p = plan("journalist");
    let s = scenario("early-stand-down");
    let held = run(&p, &s);
    assert_eq!(held.trace.cycles[1].result, "cancelled");
    // Without the second copy the early one alone stops nothing: the same plan releases.
    let mut alone = s.clone();
    alone
        .events
        .retain(|e| !(e.cycle == 1 && matches!(e.act, Act::Cancel { .. })));
    assert_eq!(run(&p, &alone).trace.cycles[1].result, "effected");
    // A friend's attestation delivered twice is still one voice.
    let mut one_friend = alone.clone();
    one_friend
        .events
        .retain(|e| !matches!(&e.act, Act::Attest { friend, .. } if friend == "friend.ben"));
    for e in &mut one_friend.events {
        if matches!(e.act, Act::Attest { .. }) {
            e.repeat = 2;
        }
    }
    let t = run(&p, &one_friend).trace;
    assert!(rules(&t).contains(&"evidence.duplicate"));
    assert_eq!(t.cycles[1].result, "paused");
    assert!(t.intents.iter().all(|i| i.kind != "simulated_release"));
}

/// I0202: a valid stand-down for a cycle that is not open stops nothing, and the trace says so when
/// it arrives, before the cycle opens and after it closed. Nothing else about the run changes.
#[test]
fn a_stand_down_for_a_cycle_that_is_not_open_is_named_in_the_trace() {
    const RULE: &str = "cancel.cycle_not_open";
    let named = |t: &Trace| -> Vec<(String, Option<u64>, String)> {
        t.events
            .iter()
            .filter(|e| e.rule == RULE)
            .map(|e| (e.at.clone(), e.evidence, e.detail.clone()))
            .collect()
    };
    let cancels = |log: &[LogEntry]| -> Vec<LogEntry> {
        log.iter()
            .filter(|e| matches!(e.evidence, Evidence::Cancel { .. }))
            .cloned()
            .collect()
    };
    // Only the scenarios that send one name one: the first copy, at its own time. The stand-down of
    // defense-forced-disable comes after its cycle closed as confirmed, which is all it is told.
    for s in all_scenarios() {
        let r = run(&plan(&s.plan), &s);
        let found = named(&r.trace);
        if s.id == "defense-forced-disable" {
            assert!(found[0].2.contains("closed already"), "{found:?}");
            continue;
        }
        if s.id != "early-stand-down" {
            assert!(found.is_empty(), "{}: {found:?}", s.id);
            continue;
        }
        let sent = cancels(&r.log);
        assert_eq!((found.len(), sent.len()), (1, 2));
        assert_eq!(found[0].1, Some(sent[0].seq));
        assert_eq!(found[0].0, sent[0].at);
        assert!(found[0].2.contains("cycle 1, which is not open yet"));
        assert!(rules(&r.trace).contains(&"cancel.stand_down"), "in time");
    }
    // The same words again, a day after the cycle they closed: recorded, and nothing moves.
    let p = plan("journalist");
    let r = run(&p, &scenario("early-stand-down"));
    let now = parse_instant(&r.trace.now).unwrap() + 2 * 86_400;
    let mut log = r.log.clone();
    let mut again = cancels(&r.log).remove(1);
    again.seq = log.len() as u64;
    again.at = r.trace.now.clone();
    log.push(again.clone());
    let (before, after) = (evaluate(&p, &r.log, now), evaluate(&p, &log, now));
    let found = named(&after);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[1].1, Some(again.seq));
    assert!(found[1].2.contains("cycle 1, which is closed already"));
    assert_eq!(
        (&before.status, &before.cycles, &before.intents),
        (&after.status, &after.cycles, &after.intents)
    );
    // Received in the very second the hold of another cycle ends, it is read there and refused as
    // one of the wrong cycle. It is told once, not twice, and it stands before the effect that
    // comes a second later, so the longer trace begins with the shorter one.
    let s = scenario("silent-release");
    let p = plan(&s.plan);
    let r = run(&p, &s);
    let effect = |t: &Trace| {
        t.intents
            .iter()
            .find(|i| i.kind == "simulated_release")
            .map(|i| parse_instant(&i.at).unwrap())
    };
    let end = effect(&r.trace).expect("it releases");
    let mut tie: Vec<LogEntry> = r
        .log
        .iter()
        .filter(|e| parse_instant(&e.at).unwrap() <= end)
        .cloned()
        .collect();
    let digest = gf_model::validate::plan_digest(&p);
    let seq = tie.len() as u64;
    let told = |t: &Trace| -> Vec<String> {
        let of_it = t.events.iter().filter(|e| e.evidence == Some(seq));
        of_it.map(|e| e.rule.clone()).collect()
    };
    tie.push(LogEntry {
        seq,
        at: format_instant(end),
        source: "simulator".into(),
        evidence: Evidence::Cancel {
            cycle: 9,
            nonce: None,
            expires_at: None,
            signature: sign_statement(
                &test_signing_key(&p.principal.verifier),
                &cancel_statement(&digest, 9),
            ),
        },
    });
    let (short, long) = (evaluate(&p, &tie, end), evaluate(&p, &tie, end + 1));
    assert_eq!(told(&short), ["evidence.rejected.wrong_cycle"]);
    assert_eq!((told(&long), effect(&short)), (told(&short), None));
    assert_eq!(effect(&long), Some(end));
    assert_eq!(long.events[..short.events.len()], short.events[..]);
    // One that does not verify is not the principal's word, so it is not named as theirs.
    let mut forged = again;
    if let Evidence::Cancel { signature, .. } = &mut forged.evidence {
        *signature = "00".repeat(64);
    }
    log.pop();
    log.push(forged);
    assert_eq!(named(&evaluate(&p, &log, now)).len(), 1);
}

/// Asking again for fewer friends after a quorum failed is the author's choice, and the validator
/// says what it costs; asking again for as many is not reported.
#[test]
fn a_weaker_quorum_behind_a_failed_one_is_reported() {
    let base = plan("journalist");
    let quorum = base
        .nodes
        .iter()
        .find(|n| matches!(n.spec, NodeSpec::Quorum { .. }))
        .unwrap()
        .clone();
    let found = |threshold: u32| {
        let mut p = base.clone();
        let mut again = quorum.clone();
        again.id = "quorum_again".into();
        if let NodeSpec::Quorum { threshold: t, .. } = &mut again.spec {
            *t = threshold;
        }
        let out: Vec<Edge> = p
            .edges
            .iter()
            .filter(|e| e.from == quorum.id)
            .cloned()
            .collect();
        for mut e in out {
            e.from = again.id.clone();
            p.edges.push(e);
        }
        for e in &mut p.edges {
            if e.from == quorum.id && e.on == "unmet" {
                e.to = again.id.clone();
            }
        }
        p.nodes.push(again);
        let r = validate(&p);
        assert!(r.ok, "{:?}", r.errors);
        r.warnings
            .iter()
            .filter(|w| w.code == "weaker_quorum")
            .map(|w| w.message.clone())
            .collect::<Vec<_>>()
    };
    let NodeSpec::Quorum { threshold, .. } = quorum.spec else {
        unreachable!()
    };
    assert_eq!(threshold, 2);
    let weaker = found(1);
    assert_eq!(weaker.len(), 1);
    assert!(
        weaker[0].contains(&format!("'{}'", quorum.id)),
        "{weaker:?}"
    );
    assert!(found(2).is_empty());
    assert!(validate(&base)
        .warnings
        .iter()
        .all(|w| w.code != "weaker_quorum"));
}

/// The promise of every page and of the README: the principal stops the plan at any moment before
/// the hold ends, by a signed stand-down or by a valid reply, whatever the servers are doing. It is
/// swept over every fixture that ends in an effect, a release or a safety notice alike, and over
/// rounds in which a server saw a different position or voted hold, because the rest of such a round
/// once went unread. The step is an hour, and shorter in a plan that takes only hours.
#[test]
fn a_stand_down_at_any_hour_before_the_hold_ends_prevents_the_release() {
    const EFFECTS: [&str; 3] = [
        "simulated_release",
        "simulated_safety_notice",
        "simulated_notify",
    ];
    let releases = |t: &Trace| {
        let is_effect = |i: &&Intent| EFFECTS.contains(&i.kind.as_str());
        t.intents.iter().filter(is_effect).count()
    };
    let mut runs: Vec<(String, Scenario)> = all_scenarios()
        .into_iter()
        .filter(|s| s.expect.as_ref().is_some_and(|x| x.state == "effected"))
        // There the principal gave their own key up, so nothing signed with it may stop anything.
        .filter(|s| s.id != "defense-seized-phone")
        .map(|s| (s.id.clone(), s))
        .collect();
    let mut hold_vote = scenario("partition-recovery");
    hold_vote.coordinators = serde_json::from_value(serde_json::json!({
        "coord.b": {"hold_rounds": [0]}, "coord.c": {"offline_rounds": [0]}
    }))
    .unwrap();
    runs.push(("a server votes hold in the first round".into(), hold_vote));
    assert!(runs.len() >= 4, "the fixtures that end in an effect shrank");
    let mut lost = Vec::new();
    for (name, base) in runs {
        let p = plan(&base.plan);
        let t = run(&p, &base).trace;
        let effect = t
            .intents
            .iter()
            .find(|i| EFFECTS.contains(&i.kind.as_str()));
        let at = parse_instant(&effect.expect("ends in an effect").at).unwrap();
        let channel = &p.channels.last().expect("a channel to answer on").id;
        let lasts = at - first(&p);
        let step = HOUR.min(lasts / 24 / 60 * 60) as usize;
        for minute in (0..=lasts).step_by(step).map(|t| t / 60) {
            for act in [
                serde_json::json!({"do": "cancel"}),
                serde_json::json!({"do": "confirm", "channel": channel}),
            ] {
                let mut event = act.clone();
                event["cycle"] = 0.into();
                event["after"] = format!("{minute}m").into();
                let mut s = base.clone();
                // A stand-down the fixture itself holds is not what is tested here.
                s.events.retain(|e| !matches!(e.act, Act::Cancel { .. }));
                s.events.push(serde_json::from_value(event).unwrap());
                if releases(&run(&p, &s).trace) > 0 {
                    lost.push(format!("{name}: {} at +{minute}m", act["do"]));
                }
            }
        }
    }
    assert!(
        lost.is_empty(),
        "an effect ran in spite of the principal:\n{}",
        lost.join("\n")
    );
}

/// I0188: a stand-down signed with another key stops nothing, and the trace names it once, whatever
/// the plan is doing when it arrives: the answer window, the friends' time, a round, the hold, after
/// the effect, or for a cycle that has not opened. Only the hold used to name it. The run does not
/// change, and whoever reads the trace in the very second it came sees what stays there.
#[test]
fn a_refused_stand_down_is_named_once_at_any_hour_and_moves_nothing() {
    let mut wrong = Vec::new();
    for id in ["silent-release", "partition-recovery"] {
        let base = scenario(id);
        let p = plan(&base.plan);
        let plain = run(&p, &base).trace;
        assert_eq!(plain.cycles[0].result, "effected");
        let mut nodes = std::collections::BTreeSet::new();
        for minute in (0..parse_span(&base.until).unwrap())
            .step_by(HOUR as usize)
            .map(|t| t / 60)
        {
            for of_cycle in [0, 1] {
                let mut s = base.clone();
                s.events.push(
                    serde_json::from_value(serde_json::json!({
                        "do": "cancel", "tamper": "wrong_key", "of_cycle": of_cycle,
                        "cycle": 0, "after": format!("{minute}m")
                    }))
                    .unwrap(),
                );
                let r = run(&p, &s);
                let forged = (r.log.iter())
                    .find(|e| matches!(e.evidence, Evidence::Cancel { .. }))
                    .expect("the forged stand-down is in the log");
                let named: Vec<&Event> = (r.trace.events.iter())
                    .filter(|e| e.evidence == Some(forged.seq))
                    .collect();
                let rules: Vec<&str> = named.iter().map(|e| e.rule.as_str()).collect();
                let told = match rules[..] {
                    ["evidence.rejected.signature_mismatch"] => true,
                    // The hold compares the cycle before the signature.
                    ["evidence.rejected.wrong_cycle"] => of_cycle == 1,
                    _ => false,
                };
                let case = format!("{id}, for cycle {of_cycle}, at +{minute}m");
                if !told {
                    wrong.push(format!("{case}: {rules:?}"));
                }
                nodes.extend(named.iter().filter_map(|e| e.node.clone()));
                if r.trace.cycles[0].path != plain.cycles[0].path {
                    wrong.push(format!("{case}: the cycle took another path"));
                }
                let now = parse_instant(&forged.at).unwrap();
                let mut log = r.log.clone();
                log.retain(|e| parse_instant(&e.at).unwrap() <= now);
                if !r.trace.events.starts_with(&evaluate(&p, &log, now).events) {
                    wrong.push(format!("{case}: an event read at once moved later"));
                }
            }
        }
        assert!(nodes.len() >= 3, "{id}: only {nodes:?} named one");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every fixture scenario, and two whose rounds end in a dispute, which no fixture holds: the first
/// round only, and every round.
fn runs_with_disputes() -> Vec<(String, Scenario)> {
    let servers = |base: &str, b: serde_json::Value, c: serde_json::Value| {
        let mut s = scenario(base);
        s.coordinators =
            serde_json::from_value(serde_json::json!({"coord.b": b, "coord.c": c})).unwrap();
        s
    };
    let (both, first) = (serde_json::json!([0, 1]), serde_json::json!([0]));
    let mut runs: Vec<(String, Scenario)> = all_scenarios()
        .into_iter()
        .map(|s| (s.id.clone(), s))
        .collect();
    runs.push((
        "a server votes hold in the first round".into(),
        servers(
            "partition-recovery",
            serde_json::json!({"hold_rounds": first}),
            serde_json::json!({"offline_rounds": first}),
        ),
    ));
    runs.push((
        "every round is disputed".into(),
        servers(
            "no-agreement",
            serde_json::json!({"stale_rounds": both}),
            serde_json::json!({"hold_rounds": both}),
        ),
    ));
    runs
}

/// A trace is read while the plan runs. It holds nothing that has not happened yet, and a longer
/// log only adds to it, so what a reader saw once stays true. A disputed round once failed at the
/// moment somebody looked, and opened the next one with a time still to come (I0210).
#[test]
fn a_trace_holds_no_moment_ahead_of_its_clock_and_only_grows() {
    let mut wrong = Vec::new();
    for (name, s) in runs_with_disputes() {
        let p = plan(&s.plan);
        let report = validate(&p);
        let full = run(&p, &s);
        let end = parse_instant(&full.trace.now).unwrap();
        let told = full.log.iter().map(|e| &e.at);
        let decided = full.trace.events.iter().map(|e| &e.at);
        let due = full.trace.cycles.iter().flat_map(|c| c.deadlines.values());
        // The second before and after each moment too: a boundary is where a time goes wrong.
        let cuts: std::collections::BTreeSet<i64> = told
            .chain(decided)
            .chain(due)
            .map(|at| parse_instant(at).unwrap())
            .flat_map(|t| [t - 1, t, t + 1])
            .chain([end])
            .filter(|t| *t <= end)
            .collect();
        let mut seen: Vec<Event> = Vec::new();
        for now in cuts {
            let mut log = full.log.clone();
            log.retain(|e| parse_instant(&e.at).unwrap() <= now);
            let t = evaluate_with(&p, &report, &log, now);
            let steps = t.cycles.iter().flat_map(|c| &c.path);
            let dated = (t.events.iter().map(|e| (&e.rule, &e.at)))
                .chain(steps.map(|x| (&x.node, &x.at)))
                .chain(t.intents.iter().map(|i| (&i.kind, &i.at)))
                .chain(t.cycles.iter().map(|c| (&c.result, &c.opened_at)));
            for (what, at) in dated {
                if parse_instant(at).unwrap() > now {
                    wrong.push(format!("{name}, read at {}: {what} at {at}", t.now));
                }
            }
            if !t.events.starts_with(&seen) {
                wrong.push(format!("{name}, read at {}: an earlier event moved", t.now));
            }
            seen = t.events;
        }
        assert_eq!(
            seen, full.trace.events,
            "{name}: the last cut is the whole run"
        );
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A disputed round stays open until its deadline, and the pause carries the time of the last
/// failure, in the trace and on the path of the cycle.
#[test]
fn a_disputed_round_ends_at_its_deadline_and_the_pause_with_the_last_one() {
    let (_, s) = runs_with_disputes().pop().unwrap();
    let p = plan(&s.plan);
    let full = run(&p, &s);
    let cycle = &full.trace.cycles[0];
    let deadline = |r: u32| {
        let of = cycle.deadlines.iter();
        let mut of = of.filter(|(k, _)| k.ends_with(&format!(".round{r}_deadline")));
        of.next().unwrap().1.clone()
    };
    let at = |t: &Trace, rule: &str| -> Vec<String> {
        let of = t.events.iter().filter(|e| e.rule == rule);
        of.map(|e| e.at.clone()).collect()
    };
    assert_eq!(
        at(&full.trace, "coordination.round_failed"),
        [deadline(0), deadline(1)]
    );
    assert_eq!(at(&full.trace, "coordination.pause"), [deadline(1)]);
    let last = cycle.path.last().unwrap();
    assert_eq!((last.outcome.as_str(), &last.at), ("paused", &deadline(1)));
    // Right after the dispute the round still runs, and the status says until when.
    let dispute = at(&full.trace, "coordination.disagreement").remove(0);
    let now = parse_instant(&dispute).unwrap();
    let mut log = full.log.clone();
    log.retain(|e| parse_instant(&e.at).unwrap() <= now);
    let t = evaluate(&p, &log, now);
    assert_eq!(t.status.state, "awaiting");
    assert_eq!(t.status.next_deadline, Some(deadline(0)));
    assert!(
        t.status.reason.contains("different evidence position"),
        "{}",
        t.status.reason
    );
    assert_eq!(at(&t, "coordination.round_opened").len(), 1);
    assert!(at(&t, "coordination.round_failed").is_empty());
}

#[test]
fn export_and_reimport_keep_semantics() {
    let p = plan("journalist");
    let exported = serde_json::to_string_pretty(&p).unwrap();
    let (back, report) = parse_and_validate(&exported);
    let back = back.unwrap();
    assert_eq!(report.authorization, AuthState::Valid);
    assert_eq!(back, p);
    let s = scenario("partition-recovery");
    assert_eq!(
        run(&p, &s).trace.trace_digest,
        run(&back, &s).trace.trace_digest
    );
}

#[test]
fn unknown_fields_and_bad_inputs_are_refused() {
    let p = plan("journalist");
    let mut v = serde_json::to_value(&p).unwrap();
    v["surprise"] = serde_json::json!(1);
    assert!(!parse_and_validate(&v.to_string()).1.ok);
    assert!(!parse_and_validate("{not json").1.ok);
    let mut v = serde_json::to_value(&p).unwrap();
    v["schema"] = serde_json::json!("grand-finale.plan/v0");
    assert!(parse_and_validate(&v.to_string())
        .1
        .errors
        .iter()
        .any(|e| e.code == "schema_version"));
}

#[test]
fn non_monotonic_and_misnumbered_entries_are_refused() {
    let s = scenario("timely-confirmation");
    let p = plan("journalist");
    let r = run(&p, &s);
    let mut log = r.log.clone();
    let mut early = log[0].clone();
    early.seq = log.len() as u64;
    early.at = "2027-01-04T09:00:00Z".into();
    early.evidence = Evidence::Activity {
        source: "clock_skew".into(),
    };
    log.push(early);
    let t = evaluate(&p, &log, parse_instant(&r.trace.now).unwrap());
    assert!(rules(&t).contains(&"evidence.rejected.non_monotonic"));
    let mut log = r.log.clone();
    log[0].seq = 7;
    assert!(
        rules(&evaluate(&p, &log, parse_instant(&r.trace.now).unwrap()))
            .contains(&"evidence.rejected.bad_position")
    );
}

fn noise() -> impl Strategy<Value = SimEvent> {
    let after = (0i64..(13 * 24)).prop_map(|h| gf_model::time::format_span(h * HOUR));
    let channel =
        prop_oneof![Just("ch.email"), Just("ch.sms"), Just("ch.git")].prop_map(String::from);
    let friend = prop_oneof![
        Just("friend.ana"),
        Just("friend.ben"),
        Just("friend.cyril"),
        Just("friend.mallory")
    ]
    .prop_map(String::from);
    let tamper = prop_oneof![
        Just("wrong_nonce"),
        Just("wrong_key"),
        Just("bad_proof"),
        Just("wrong_digest"),
        Just("wrong_cycle"),
        Just("wrong_expiry")
    ]
    .prop_map(String::from);
    let act = prop_oneof![
        Just(Act::Activity {
            source: "git_commit".into()
        }),
        Just(Act::Activity {
            source: "scheduled_social_post".into()
        }),
        channel.clone().prop_map(|c| Act::LinkFetch { channel: c }),
        Just(Act::Malformed {
            reason: "noise".into()
        }),
        (channel.clone(), tamper.clone()).prop_map(|(c, t)| Act::Confirm {
            channel: c,
            tamper: Some(t)
        }),
        (
            channel.clone(),
            prop_oneof![Just(HealthStatus::Healthy), Just(HealthStatus::Down)],
            any::<bool>()
        )
            .prop_map(|(c, s, complete)| Act::Health {
                channel: c,
                span: "3d".into(),
                status: s,
                complete,
                received: None
            }),
        (
            friend,
            any::<bool>(),
            proptest::option::of(
                prop_oneof![Just("wrong_digest"), Just("wrong_key"), Just("wrong_nonce")]
                    .prop_map(String::from)
            )
        )
            .prop_map(|(f, nc, t)| Act::Attest {
                friend: f,
                observation: if nc {
                    Observation::NoContact
                } else {
                    Observation::Contact
                },
                tamper: t
            }),
    ];
    (after, act).prop_map(|(after, act)| SimEvent {
        cycle: 0,
        after,
        act,
        repeat: 1,
    })
}

/// How long after the validator's least time each effect of the trace came, in seconds.
fn none_comes_sooner(p: &Plan, t: &Trace) -> Result<Vec<i64>, String> {
    let bounds = validate(p).inferred.soonest;
    let mut later = Vec::new();
    for i in &t.intents {
        let Some(NodeSpec::Action { .. }) = p.node(&i.node).map(|n| &n.spec) else {
            continue;
        };
        let bound = bounds
            .iter()
            .find(|b| b.action == i.node)
            .ok_or(format!("{} has an effect and no bound", i.node))?;
        let due = t
            .cycles
            .iter()
            .find(|c| c.cycle == i.cycle)
            .map(|c| parse_instant(&c.opened_at).unwrap())
            .unwrap();
        let took = parse_instant(&i.at).unwrap() - due;
        let after = took - parse_span(&bound.at_least).unwrap();
        if after < 0 {
            return Err(format!(
                "{} after {took} s, promised {}",
                i.node, bound.at_least
            ));
        }
        later.push(after);
    }
    Ok(later)
}

#[test]
fn no_effect_comes_sooner_than_the_validator_says() {
    let later: Vec<i64> = all_scenarios()
        .iter()
        .flat_map(|s| {
            let p = plan(&s.plan);
            none_comes_sooner(&p, &run(&p, s).trace).unwrap_or_else(|e| panic!("{}: {e}", s.id))
        })
        .collect();
    assert!(later.len() >= 5, "only {} effects", later.len());
    // The bound says something: an effect has come within two hours of it.
    assert!(later.iter().min() <= Some(&(2 * HOUR)), "{later:?}");
    let p = two_windows();
    none_comes_sooner(&p, &run(&p, &scenario("silent-release")).trace).unwrap();
}

/// The least time by walking every route of the plan, without a kernel and without a queue.
fn by_hand(p: &Plan, at: &str, action: &str) -> Option<i64> {
    let node = p.node(at)?;
    if let NodeSpec::Action { hold, .. } = &node.spec {
        return (at == action).then(|| parse_span(hold).unwrap());
    }
    p.edges
        .iter()
        .filter(|e| e.from == at)
        .filter_map(|e| {
            let waits = match &node.spec {
                NodeSpec::Window { duration, .. } if e.on == "elapsed" => duration,
                NodeSpec::Attestation {
                    grace,
                    duration,
                    min_grace,
                    ..
                } if e.on == "collected" => match grace {
                    Some(_) => min_grace,
                    None => duration,
                },
                _ => "0m",
            };
            Some(parse_span(waits).unwrap() + by_hand(p, &e.to, action)?)
        })
        .min()
}

#[test]
fn the_kernel_finds_what_walking_every_route_finds() {
    let mut ids: Vec<String> = all_scenarios().into_iter().map(|s| s.plan).collect();
    ids.sort();
    ids.dedup();
    let mut plans: Vec<Plan> = ids.iter().map(|id| plan(id)).collect();
    plans.push(two_windows());
    let mut seen = 0;
    for p in &plans {
        let start = &p.schedule().unwrap().id;
        let bounds = validate(p).inferred.soonest;
        let actions = p
            .nodes
            .iter()
            .filter(|n| matches!(n.spec, NodeSpec::Action { .. }))
            .count();
        assert_eq!(bounds.len(), actions, "{}", p.id);
        for b in &bounds {
            let total = parse_span(&b.at_least).unwrap();
            assert_eq!(Some(total), by_hand(p, start, &b.action), "{}", p.id);
            // The route is one the plan has, from the schedule to the action, and adds up.
            let legs: i64 = b
                .route
                .iter()
                .map(|l| parse_span(&l.at_least).unwrap())
                .sum();
            assert_eq!(legs, total, "{}", p.id);
            assert_eq!(&b.route[0].node, start);
            assert_eq!(b.route.last().unwrap().node, b.action);
            for pair in b.route.windows(2) {
                let on = pair[0].on.as_deref().unwrap();
                assert_eq!(p.edge(&pair[0].node, on).unwrap().to, pair[1].node);
            }
            seen += 1;
        }
    }
    assert!(seen >= 8, "only {seen} actions were compared");
}

#[test]
fn the_soonest_effect_follows_the_plans_own_waits() {
    let at_least = |p: &Plan| validate(p).inferred.soonest[0].at_least.clone();
    let journalist = plan("journalist");
    let base = parse_span(&at_least(&journalist)).unwrap();
    assert_eq!(
        parse_span(&at_least(&two_windows())).unwrap(),
        base + 2 * DAY,
        "a second window adds its whole length"
    );
    // With no rule that may shorten it, the friends' whole time counts.
    let mut fixed = journalist.clone();
    for n in &mut fixed.nodes {
        if let NodeSpec::Attestation { grace, .. } = &mut n.spec {
            *grace = None;
        }
    }
    let fixed = authorize(fixed, &test_signing_key(&journalist.principal.verifier));
    assert_eq!(parse_span(&at_least(&fixed)).unwrap(), base + 2 * DAY);
    // A plan the validator refuses promises nothing.
    let mut broken = journalist.clone();
    broken.edges.retain(|e| e.on != "confirmed");
    let report = validate(&broken);
    assert!(!report.ok && report.inferred.soonest.is_empty());
    // The answer to a call for help needs no wait at all.
    let walk = validate(&plan("walk-home")).inferred.soonest;
    assert_eq!(
        (walk[0].action.as_str(), walk[0].at_least.as_str()),
        ("notice-sos", "0m")
    );
    assert_eq!(walk[1].at_least, "1h30m");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    /// I1/I2/I3: whatever noise arrives, a release happens only on the full path, and invalid
    /// evidence or activity never confirms.
    #[test]
    fn no_release_without_the_full_path(extra in proptest::collection::vec(noise(), 0..14), keep_base in any::<bool>()) {
        let p = plan("journalist");
        let mut s = scenario("silent-release");
        if !keep_base {
            s.events.clear();
        }
        s.events.extend(extra);
        s.expect = None;
        let r = run(&p, &s);
        let rs = rules(&r.trace);
        if r.trace.intents.iter().any(|i| i.kind == "simulated_release") {
            prop_assert!(rs.contains(&"window.elapsed_healthy"));
            prop_assert!(rs.contains(&"quorum.met"));
            prop_assert!(rs.contains(&"coordination.agreed"));
            prop_assert!(!rs.contains(&"window.unknown_observation"));
        }
        prop_assert!(vouched(&p, &r.trace, &r.log));
        prop_assert!(none_comes_sooner(&p, &r.trace).is_ok());
        // Only untampered responses exist nowhere in the noise, so nothing may confirm.
        prop_assert!(!rs.contains(&"window.confirmed"));
        prop_assert!(!rs.contains(&"evidence.accepted.deliberate_confirmation"));
        // Replay gives the same decision.
        let again = evaluate(&p, &r.log, parse_instant(&r.trace.now).unwrap());
        prop_assert_eq!(again.trace_digest, r.trace.trace_digest);
    }

    /// A time shift of the whole scenario's `until` never moves a past decision.
    #[test]
    fn past_decisions_are_stable_as_time_advances(h in 0i64..(6 * 24)) {
        let p = plan("journalist");
        let s = scenario("partition-recovery");
        let t0 = first(&p);
        let a = run_until(&p, &s, t0 + 13 * DAY);
        let b = run_until(&p, &s, t0 + 13 * DAY + h * HOUR);
        let cut = |t: &Trace| t.events.iter().filter(|e| parse_instant(&e.at).unwrap() <= t0 + 13 * DAY).cloned().collect::<Vec<_>>();
        prop_assert_eq!(cut(&a.trace), cut(&b.trace));
    }
}

/// One simulated event, as a scenario file writes it.
fn said(json: serde_json::Value) -> SimEvent {
    serde_json::from_value(json).unwrap()
}

/// The published defensive plans, each with its main scenario.
fn defended() -> Vec<(Plan, Scenario)> {
    let all: Vec<_> = all_scenarios()
        .into_iter()
        .filter(|s| s.id == s.plan && s.id.starts_with("defense-"))
        .map(|s| (plan(&s.plan), s))
        .collect();
    assert!(all.len() > 15);
    all
}

/// A scenario of a plan with these events and nothing else.
fn told(base: &Scenario, until: &str, events: Vec<SimEvent>) -> Scenario {
    let mut s = base.clone();
    (s.until, s.events, s.expect) = (until.into(), events, None);
    s
}

/// The effects a run gave; what it sends to ask somebody is none.
fn gave(t: &Trace) -> usize {
    let asks = ["simulated_challenge", "simulated_escalation_notice"];
    (t.intents.iter())
        .filter(|i| !asks.contains(&i.kind.as_str()))
        .count()
}

// What the pages of the defensive plans say, held against the plans they publish (I0402).

/// "If it is not shown to work for the whole window, even for a minute, the plan pauses, tells
/// nobody": every plan whose page carries that sentence.
#[test]
fn one_minute_unproven_on_the_only_signature_channel_pauses_a_published_plan() {
    let mut judged = 0;
    for (p, s) in defended() {
        let warned = validate(&p)
            .warnings
            .iter()
            .any(|w| w.code == "single_stop_channel");
        let base = run(&p, &s).trace;
        if !warned || !rules(&base).contains(&"window.elapsed_healthy") {
            continue;
        }
        assert_eq!(gave(&base), 1, "{}", s.id);
        let mut gap = s.clone();
        gap.expect = None;
        let health = |after: &str, minutes: i64| {
            said(
                serde_json::json!({"cycle": 0, "after": after, "do": "health", "channel": "ch.git",
                "span": format!("{minutes}m"), "status": "healthy", "complete": true}),
            )
        };
        let whole = gap.events.len();
        gap.events
            .retain(|e| !matches!(&e.act, Act::Health { channel, .. } if channel == "ch.git"));
        assert_eq!(whole, gap.events.len() + 1, "{}", s.id);
        let week = 7 * 24 * 60;
        gap.events
            .extend([health("0h", 60), health("1h1m", week - 61)]);
        let t = run(&p, &gap).trace;
        assert_eq!(t.status.state, "paused", "{}", s.id);
        assert_eq!(gave(&t), 0, "{}", s.id);
        // The same two reports without the minute between them are the whole window.
        gap.events.truncate(whole - 1);
        gap.events
            .extend([health("0h", 60), health("1h", week - 60)]);
        assert_eq!(gave(&run(&p, &gap).trace), 1, "{}", s.id);
        judged += 1;
    }
    assert!(judged >= 5, "{judged}");
}

/// "The plan takes a signed request for help only while the window is open and the person has not
/// answered yet. After that, not until the next challenge."
#[test]
fn a_call_for_help_counts_only_in_an_open_window_without_an_answer() {
    let mut judged = 0;
    for (p, s) in defended() {
        if !p.edges.iter().any(|e| e.on == "sos") {
            continue;
        }
        let spans =
            |f: fn(&NodeSpec) -> Option<&String>| p.nodes.iter().find_map(|n| f(&n.spec).cloned());
        let window = spans(|n| match n {
            NodeSpec::Window { duration, .. } => Some(duration),
            _ => None,
        });
        let every = spans(|n| match n {
            NodeSpec::Schedule { every, .. } => Some(every),
            _ => None,
        });
        let sos = |cycle: u32, after: &str| {
            said(serde_json::json!({"cycle": cycle, "after": after, "do": "sos"}))
        };
        let answer = || {
            said(
                serde_json::json!({"cycle": 0, "after": "10m", "do": "confirm", "channel": "ch.git"}),
            )
        };
        let after = format!("{}m", parse_span(&window.unwrap()).unwrap() / 60 + 120);
        let long = format!("{}m", parse_span(&every.unwrap()).unwrap() / 60 + 1440);
        let notices = |events: Vec<SimEvent>| {
            let t = run(&p, &told(&s, &long, events)).trace;
            t.intents
                .iter()
                .filter(|i| i.kind == "simulated_safety_notice")
                .count()
        };
        assert_eq!(notices(vec![sos(0, "20m")]), 1, "{}: in the window", s.id);
        assert_eq!(
            notices(vec![answer(), sos(0, "20m")]),
            0,
            "{}: after the answer",
            s.id
        );
        assert_eq!(
            notices(vec![sos(0, &after)]),
            0,
            "{}: after the window",
            s.id
        );
        assert_eq!(
            notices(vec![answer(), sos(1, "20m")]),
            1,
            "{}: the next challenge",
            s.id
        );
        judged += 1;
    }
    assert!(judged >= 4, "{judged}");
}

/// "They did get a request to sign, the very second the duress reply came in."
#[test]
fn the_friends_are_asked_in_the_second_a_duress_reply_arrives() {
    let (p, s) = (
        plan("defense-duress-reply"),
        scenario("defense-duress-reply"),
    );
    let t = run(&p, &s).trace;
    let asked: Vec<_> = (t.requests.iter())
        .filter_map(|r| match r {
            Request::Corroboration {
                friends, opened_at, ..
            } => Some((friends.join(" "), opened_at.clone())),
            _ => None,
        })
        .collect();
    let came = format_instant(first(&p) + 2 * 3600);
    assert_eq!(asked, [("friend.ana friend.ben".to_string(), came)]);
}

/// "Help comes only if the friends cannot reach the person": so many signed words that they spoke
/// end the track, and one fewer does not. And "once": a later duress reply after the handover
/// tells nobody.
#[test]
fn friends_who_speak_to_the_person_end_the_help_and_it_goes_out_once() {
    let mut judged = 0;
    for (p, s) in defended() {
        let to = |id: &str| p.edges.iter().any(|e| e.on == "duress" && e.to == id);
        let Some(need) = p.nodes.iter().find_map(|n| match &n.spec {
            NodeSpec::Attestation {
                contact_threshold, ..
            } if to(&n.id) => Some(*contact_threshold as usize),
            _ => None,
        }) else {
            continue;
        };
        let duress = |cycle: u32| {
            said(
                serde_json::json!({"cycle": cycle, "after": "1h", "do": "duress", "channel": "ch.git"}),
            )
        };
        let word = |cycle: u32, n: usize, what: &str, friend: &str| {
            said(
                serde_json::json!({"cycle": cycle, "after": format!("{}h", 2 + n), "do": "attest",
                "friend": format!("friend.{friend}"), "observation": what}),
            )
        };
        let friends = ["cyril", "ben", "ana"];
        let of = |spoke: usize| {
            let mut all = vec![duress(0)];
            for (n, f) in friends.iter().enumerate() {
                let what = if n < spoke { "contact" } else { "no_contact" };
                all.push(word(0, n, what, f));
            }
            all
        };
        let given = |events: Vec<SimEvent>| run(&p, &told(&s, "27d", events)).trace;
        assert_eq!(gave(&given(of(need))), 0, "{}: {need} spoke", s.id);
        assert_eq!(gave(&given(of(need - 1))), 1, "{}", s.id);
        let mut twice = of(0);
        twice.push(duress(1));
        twice.extend(
            friends
                .iter()
                .enumerate()
                .map(|(n, f)| word(1, n, "no_contact", f)),
        );
        let t = given(twice);
        assert_eq!(gave(&t), 1, "{}", s.id);
        assert!(rules(&t).contains(&"duress.help_was_given"), "{}", s.id);
        let want = if s.id == "defense-threatened-witness" {
            1
        } else {
            2
        };
        assert_eq!(need, want, "{}", s.id);
        judged += 1;
    }
    assert_eq!(judged, 5);
}

#[test]
fn spans_in_fixtures_parse() {
    for s in all_scenarios() {
        assert!(parse_span(&s.until).is_ok());
    }
}
