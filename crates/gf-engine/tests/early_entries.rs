//! An entry that came too early does not silence the same words sent again in time (I0221), and the
//! same words still count once where a step reads them twice. A copy of words that counted stands
//! no later step down, and a refusal is counted by each window that reads it.

use gf_engine::eval::{evaluate, Request, Trace};
use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::evidence::{ack_statement, Evidence};
use gf_model::time::{format_instant, parse_instant, HOUR};
use gf_model::validate::{authorize, parse_and_validate};
use gf_model::{LogEntry, NodeSpec, Plan};
use serde_json::{json, Value};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn ran(id: &str, change: impl FnOnce(&mut Plan)) -> (Plan, SimResult) {
    ran_with(id, change, &[])
}

/// The scenario with `more` events after its own.
fn ran_with(id: &str, change: impl FnOnce(&mut Plan), more: &[Value]) -> (Plan, SimResult) {
    let read = |path: String| std::fs::read_to_string(format!("{FIXTURES}/{path}")).unwrap();
    let doc = read(format!("scenarios/{id}.scenario.json"));
    let mut doc: Value = serde_json::from_str(&doc).unwrap();
    doc["events"]
        .as_array_mut()
        .unwrap()
        .extend_from_slice(more);
    let s = parse_scenario(&doc.to_string()).unwrap();
    let text = read(format!("plans/{}.plan.json", s.plan));
    let mut p = parse_and_validate(&text).0.unwrap();
    change(&mut p);
    let key = test_signing_key(&p.principal.verifier);
    let p = authorize(p, &key);
    let r = run(&p, &s);
    (p, r)
}

/// The trace of `log` with one more copy of each `(entry, time)`, at the end of the run.
fn with(p: &Plan, r: &SimResult, copies: &[(&LogEntry, i64)]) -> Trace {
    let mut log = r.log.clone();
    for (entry, at) in copies {
        let mut copy = (*entry).clone();
        copy.at = format_instant(*at);
        log.push(copy);
    }
    traced(p, r, log).0
}

/// The trace of `log` at the end of the run, its entries numbered in the order they came, and the
/// log so numbered.
fn traced(p: &Plan, r: &SimResult, mut log: Vec<LogEntry>) -> (Trace, Vec<LogEntry>) {
    log.sort_by_key(|e| parse_instant(&e.at).unwrap());
    for (i, e) in log.iter_mut().enumerate() {
        e.seq = i as u64;
    }
    let whole = evaluate(p, &log, parse_instant(&r.trace.now).unwrap());
    // Read at any earlier moment, the trace is the beginning of this one.
    for e in &whole.events {
        let t = evaluate(p, &log, parse_instant(&e.at).unwrap());
        assert_eq!(t.events[..], whole.events[..t.events.len()], "at {}", e.at);
    }
    (whole, log)
}

/// When the first event of this rule happened.
fn when(t: &Trace, rule: &str) -> i64 {
    let e = t.events.iter().find(|e| e.rule == rule);
    parse_instant(&e.unwrap_or_else(|| panic!("no {rule}")).at).unwrap()
}

/// When this round of coordination opened.
fn round_opened(t: &Trace, round: u32) -> i64 {
    let at = t.requests.iter().find_map(|q| match q {
        Request::Round {
            round: r,
            opened_at,
            ..
        } if *r == round => Some(opened_at.clone()),
        _ => None,
    });
    parse_instant(&at.unwrap()).unwrap()
}

/// A scenario's `after` for this instant: minutes since the cycle opened.
fn after(t: &Trace, cycle: usize, at: i64) -> String {
    let opened = parse_instant(&t.cycles[cycle].opened_at).unwrap();
    format!("{}m", (at - opened) / 60)
}

/// How many releases the run intends.
fn released(t: &Trace) -> usize {
    t.intents
        .iter()
        .filter(|i| i.kind == "simulated_release")
        .count()
}

/// The plan with two answers required, so that one answer does not close the window: the model's
/// `needsTwo`.
fn two(p: &mut Plan) {
    for n in &mut p.nodes {
        if let NodeSpec::Window {
            required_confirmations,
            ..
        } = &mut n.spec
        {
            *required_confirmations = 2;
        }
    }
}

/// The rules that name an entry of this kind, in the order of the trace.
fn named(t: &Trace, rules: &[&str]) -> Vec<String> {
    let of = t.events.iter().filter(|e| rules.contains(&e.rule.as_str()));
    of.map(|e| e.rule.clone()).collect()
}

/// What the trace says of the first copy.
fn repeat(t: &Trace) -> &str {
    let is = |e: &&gf_engine::eval::Event| e.rule == TWICE;
    &t.events.iter().find(is).unwrap().detail
}

const EARLY: &str = "evidence.ignored.cycle_not_open";
const WRONG: &str = "evidence.rejected.wrong_cycle";
const ANSWER: &str = "evidence.accepted.deliberate_confirmation";
const TWICE: &str = "evidence.duplicate";
const LATE: &str = "evidence.accepted.late_confirmation";

fn answer(r: &SimResult) -> (&LogEntry, i64) {
    let is = |e: &&LogEntry| matches!(e.evidence, Evidence::Response { .. });
    let e = r.log.iter().find(is).unwrap();
    (e, parse_instant(&e.at).unwrap())
}

#[test]
fn an_answer_sent_too_early_and_again_in_time_confirms_the_cycle() {
    let (p, r) = ran("timely-confirmation", |_| {});
    let (e, at) = answer(&r);
    let opened = parse_instant(&r.trace.cycles[0].opened_at).unwrap();
    // The run as it is: one answer in each of its two cycles.
    assert_eq!(named(&r.trace, &[EARLY, ANSWER, TWICE]), [ANSWER, ANSWER]);
    assert_eq!(r.trace.cycles[0].result, "confirmed");
    let t = with(&p, &r, &[(e, opened - HOUR)]);
    assert_eq!(t.cycles[0].result, "confirmed");
    assert_eq!((&t.status, &t.intents), (&r.trace.status, &r.trace.intents));
    assert_eq!(named(&t, &[EARLY, ANSWER, TWICE]), [EARLY, ANSWER, ANSWER]);
    // Two early copies: neither is counted, so neither is told to be, and the one in time counts.
    let t = with(&p, &r, &[(e, opened - HOUR), (e, opened - HOUR / 2)]);
    assert_eq!(t.cycles[0].result, "confirmed");
    let said = named(&t, &[EARLY, ANSWER, TWICE]);
    assert_eq!(said, [EARLY, EARLY, ANSWER, ANSWER]);
    // After the answer was accepted, the same words say nothing new.
    let t = with(&p, &r, &[(e, at + HOUR)]);
    assert_eq!(named(&t, &[EARLY, ANSWER, TWICE]), [ANSWER, TWICE, ANSWER]);
    assert!(repeat(&t).ends_with("counted once"), "{}", repeat(&t));
}

#[test]
fn an_answer_refused_in_the_cycle_before_is_still_heard_in_its_own() {
    // The first answer of this run is given in cycle 0; take the one of a later cycle.
    let (p, r) = ran("forged-and-replayed", |_| {});
    let digest = r.trace.plan_digest.clone();
    let opened = |k: usize| parse_instant(&r.trace.cycles[k].opened_at).unwrap();
    assert_eq!(r.trace.cycles[0].result, "confirmed");
    // Sign a valid answer to cycle 1 the way the host asks for it.
    let ask = r.trace.requests.iter().find_map(|q| match q {
        gf_engine::eval::Request::Challenge {
            cycle: 1,
            nonce,
            purpose,
            expires_at,
            ..
        } => Some((nonce.clone(), purpose.clone(), expires_at.clone())),
        _ => None,
    });
    let (nonce, purpose, expires_at) = ask.unwrap();
    let mut answer = Evidence::Response {
        channel: "ch.git".into(),
        cycle: 1,
        nonce,
        purpose,
        verifier: p.principal.verifier.clone(),
        expires_at,
        proof: String::new(),
    };
    let (signer, words) = answer.statement(&p, &digest).unwrap();
    if let Evidence::Response { proof, .. } = &mut answer {
        *proof = gf_model::crypto::sign_statement(&test_signing_key(&signer), &words);
    }
    let e = LogEntry {
        seq: 0,
        at: String::new(),
        source: "simulator".into(),
        evidence: answer,
    };
    // An hour after cycle 0 opened its window reads the answer and refuses it: another cycle's.
    let t = with(&p, &r, &[(&e, opened(0) + HOUR), (&e, opened(1) + HOUR)]);
    let of_git = named(&t, &[WRONG, ANSWER]);
    assert_eq!(of_git[0], WRONG, "{of_git:?}");
    assert_eq!(t.cycles[1].result, "confirmed");
}

#[test]
fn the_same_answer_twice_in_one_window_counts_once() {
    let (p, r) = ran("timely-confirmation", two);
    let (e, at) = answer(&r);
    let t = with(&p, &r, &[(e, at + HOUR)]);
    assert_eq!(named(&t, &[ANSWER, TWICE]), [ANSWER, TWICE]);
    assert_ne!(t.cycles[0].result, "confirmed");
}

#[test]
fn a_friend_heard_too_early_is_heard_again_in_time() {
    let (p, r) = ran("trusted-person-reaches", |_| {});
    let is = |e: &&LogEntry| matches!(e.evidence, Evidence::Attestation { .. });
    let e = r.log.iter().find(is).unwrap();
    let opened = parse_instant(&r.trace.cycles[0].opened_at).unwrap();
    for early in [opened - HOUR, opened + HOUR] {
        let t = with(&p, &r, &[(e, early)]);
        assert_eq!(t.status, r.trace.status);
        let results = |t: &Trace| {
            t.cycles
                .iter()
                .map(|c| c.result.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(results(&t), results(&r.trace));
        assert!(named(&t, &[TWICE]).is_empty(), "{:?}", named(&t, &[TWICE]));
    }
    // Twice before the friends are asked, and the copy in time: the second adds nothing, and the
    // trace does not say that anything was counted.
    let t = with(&p, &r, &[(e, opened + HOUR), (e, opened + 2 * HOUR)]);
    assert_eq!(named(&t, &[TWICE]).len(), 1);
    assert!(repeat(&t).ends_with("it adds nothing"), "{}", repeat(&t));
}

#[test]
fn a_copy_of_an_accepted_answer_stands_no_later_step_down() {
    // The model's witness `needsTwo (answeredAt 50)`: the window needs two answers and hears one, so
    // it elapses; the friends attest, the coordinators agree and the hold passes. The same answer
    // comes again while the friends are asked, in the round and in the hold. Anyone who holds the
    // words could send them: they counted once, and a copy is not a late answer.
    let confirm = json!({"cycle": 0, "after": "2d", "do": "confirm", "channel": "ch.git"});
    let (_, once) = ran_with("silent-release", two, std::slice::from_ref(&confirm));
    let o = &once.trace;
    assert_eq!((o.status.state.as_str(), released(o)), ("effected", 1));
    let quiet = (when(o, "window.elapsed_healthy") + when(o, "quorum.met")) / 2;
    let round = round_opened(o, 0) + HOUR / 2;
    let hold = (when(o, "coordination.agreed") + when(o, "effect.simulated_release")) / 2;
    assert!(
        round < when(o, "coordination.agreed"),
        "the copy comes while the round runs"
    );
    let copy = |at| {
        let after = after(o, 0, at);
        json!({"cycle": 0, "after": after, "do": "replay", "channel": "ch.git", "of_cycle": 0})
    };
    let (p, r) = ran_with(
        "silent-release",
        two,
        &[confirm, copy(quiet), copy(round), copy(hold)],
    );
    let answers: Vec<&LogEntry> = r
        .log
        .iter()
        .filter(|e| matches!(e.evidence, Evidence::Response { .. }))
        .collect();
    let times: Vec<i64> = answers
        .iter()
        .map(|e| parse_instant(&e.at).unwrap())
        .collect();
    assert_eq!(times[1..], [quiet, round, hold]);
    assert!(answers.iter().all(|e| e.evidence == answers[0].evidence));
    let (t, _) = traced(&p, &r, r.log.clone());
    assert_eq!(t, r.trace);
    // The run releases as it does without the copies, and each copy is told to have counted once.
    assert_eq!((t.status.state.as_str(), released(&t)), ("effected", 1));
    let results = |t: &Trace| {
        t.cycles
            .iter()
            .map(|c| c.result.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(results(&t), results(o));
    assert_eq!(
        named(&t, &[ANSWER, LATE, TWICE]),
        [ANSWER, TWICE, TWICE, TWICE]
    );
    for e in t.events.iter().filter(|e| e.rule == TWICE) {
        assert!(e.detail.ends_with("counted once"), "{}", e.detail);
    }
}

#[test]
fn an_answer_first_heard_after_its_window_stands_the_cycle_down() {
    // The model's witness `needsTwo (answeredAt (-50))`: the first copy came before the cycle opened,
    // where no step reads it. The copy while the friends are asked is the principal's first word in
    // the cycle, and after the window it stands the cycle down.
    let confirm = json!({"cycle": 0, "after": "2d", "do": "confirm", "channel": "ch.git"});
    let (_, answered) = ran_with("silent-release", two, &[confirm]);
    let (e, _) = answer(&answered);
    let (p, r) = ran("silent-release", two);
    assert_eq!(
        (r.trace.status.state.as_str(), released(&r.trace)),
        ("effected", 1)
    );
    let opened = parse_instant(&r.trace.cycles[0].opened_at).unwrap();
    let quiet = (when(&r.trace, "window.elapsed_healthy") + when(&r.trace, "quorum.met")) / 2;
    let mut log = r.log.clone();
    for at in [opened - HOUR, quiet] {
        let mut copy = e.clone();
        copy.at = format_instant(at);
        log.push(copy);
    }
    let (t, log) = traced(&p, &r, log);
    let is = |x: &&LogEntry| matches!(x.evidence, Evidence::Response { .. });
    let copies: Vec<u64> = log.iter().filter(is).map(|x| x.seq).collect();
    let said = |seq: u64| {
        let of = t.events.iter().filter(|x| x.evidence == Some(seq));
        of.map(|x| x.rule.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(
        (said(copies[0]), said(copies[1])),
        (vec![EARLY], vec![LATE])
    );
    assert_eq!(when(&t, LATE), quiet);
    assert_eq!(
        (t.cycles[0].result.as_str(), released(&t)),
        ("cancelled", 0)
    );
}

#[test]
fn an_acknowledgment_for_the_next_round_counts_when_it_comes_again_in_time() {
    // Round 0 of `partition-recovery` fails and round 1 agrees. The acknowledgment that round 1
    // counts first comes once already while round 0 runs, where no round reads it, and again in time.
    let (p, r) = ran("partition-recovery", |_| {});
    let early = round_opened(&r.trace, 0) + HOUR / 2;
    let opened = round_opened(&r.trace, 1);
    assert!(early < opened);
    let counted = |e: &&gf_engine::eval::Event| e.rule == "coordination.ack";
    let in_round_1 = |e: &&gf_engine::eval::Event| parse_instant(&e.at).unwrap() >= opened;
    let first = r
        .trace
        .events
        .iter()
        .filter(counted)
        .find(in_round_1)
        .unwrap();
    let entry = r
        .log
        .iter()
        .find(|e| Some(e.seq) == first.evidence)
        .unwrap();
    let Evidence::Ack { coordinator, .. } = &entry.evidence else {
        unreachable!()
    };
    let who = coordinator.clone();
    // One more entry before round 1 opens moves the evidence position its acknowledgments bind,
    // so they are signed for that position.
    let digest = r.trace.plan_digest.clone();
    let mut log = r.log.clone();
    for e in &mut log {
        if let Evidence::Ack {
            coordinator,
            cycle,
            action,
            round: 1,
            evidence_position,
            deadline,
            vote,
            signature,
        } = &mut e.evidence
        {
            *evidence_position += 1;
            let (c, k, a, d) = (
                coordinator.as_str(),
                *cycle,
                action.as_str(),
                deadline.as_str(),
            );
            let st = ack_statement(&digest, k, a, 1, *evidence_position, d, c, *vote);
            *signature = sign_statement(&test_signing_key(c), &st);
        }
    }
    let theirs = |e: &&LogEntry| match &e.evidence {
        Evidence::Ack {
            coordinator, round, ..
        } => *coordinator == who && *round == 1,
        _ => false,
    };
    let mut copy = log.iter().find(theirs).unwrap().clone();
    copy.at = format_instant(early);
    log.push(copy);
    let (t, log) = traced(&p, &r, log);
    let copies: Vec<&LogEntry> = log.iter().filter(theirs).collect();
    assert_eq!(parse_instant(&copies[0].at).unwrap(), early);
    // The copy in time counts in round 1, and the run ends as it does without the early one.
    let acks: Vec<Option<u64>> = t
        .events
        .iter()
        .filter(counted)
        .map(|e| e.evidence)
        .collect();
    assert!(acks.contains(&Some(copies[1].seq)), "{acks:?}");
    assert!(!acks.contains(&Some(copies[0].seq)), "{acks:?}");
    assert_eq!((t.status.state.as_str(), released(&t)), ("effected", 1));
    assert_eq!(
        when(&t, "coordination.agreed"),
        when(&r.trace, "coordination.agreed")
    );
}

#[test]
fn a_refusal_counts_once_in_a_window_and_again_in_each_window_that_reads_it() {
    // `cautious-policy` lets two windows elapse unanswered. A forged answer to cycle 0 comes twice in
    // its window and once more in the window of cycle 1.
    let forged = |after: &str| json!({"cycle": 0, "after": after, "do": "confirm", "channel": "ch.git", "tamper": "wrong_key"});
    let (p, r) = ran_with("cautious-policy", |_| {}, &[forged("1d"), forged("2d")]);
    let is = |e: &&LogEntry| matches!(e.evidence, Evidence::Response { .. });
    let e = r.log.iter().find(is).unwrap();
    let opened = parse_instant(&r.trace.cycles[1].opened_at).unwrap();
    let t = with(&p, &r, &[(e, opened + HOUR)]);
    let refused =
        |e: &&gf_engine::eval::Event| e.rule.starts_with("evidence.rejected.") || e.rule == TWICE;
    let said: Vec<(Option<u32>, &str)> = t
        .events
        .iter()
        .filter(refused)
        .map(|e| (e.cycle, e.rule.as_str()))
        .collect();
    let mismatch = "evidence.rejected.signature_mismatch";
    assert_eq!(said, [(Some(0), mismatch), (None, TWICE), (Some(1), WRONG)]);
    // What each window tells its branch policy.
    let windows: Vec<&str> = t
        .events
        .iter()
        .filter(|e| e.rule == "window.elapsed_healthy")
        .map(|e| e.detail.as_str())
        .collect();
    assert_eq!(windows.len(), 2);
    assert!(
        windows.iter().all(|d| d.ends_with("rejected 1")),
        "{windows:?}"
    );
    let results = |t: &Trace| {
        t.cycles
            .iter()
            .map(|c| c.result.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(results(&t), ["missed", "paused"]);
}
