//! A signed statement that came while its cycle was open, but when the step that reads it was not, is
//! named at the time it came and counts for nothing (I0232), and so is one for a cycle that is closed
//! already. A step reads what comes in the second it opens.

use gf_engine::eval::{evaluate, Event, Trace};
use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::evidence::{ack_statement, Evidence};
use gf_model::time::{format_instant, parse_instant};
use gf_model::validate::parse_and_validate;
use gf_model::{LogEntry, Plan};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");
const BEFORE: &str = "evidence.ignored.step_not_open";

fn ran(id: &str) -> (Plan, SimResult) {
    let read = |path: String| std::fs::read_to_string(format!("{FIXTURES}/{path}")).unwrap();
    let s = parse_scenario(&read(format!("scenarios/{id}.scenario.json"))).unwrap();
    let p = parse_and_validate(&read(format!("plans/{}.plan.json", s.plan)))
        .0
        .unwrap();
    let r = run(&p, &s);
    (p, r)
}

/// The trace of `log` at the end of the run, its entries numbered in the order they came. Read at
/// any earlier moment, and in the second each entry came, it is the beginning of this one.
fn traced(p: &Plan, r: &SimResult, mut log: Vec<LogEntry>) -> (Trace, Vec<LogEntry>) {
    log.sort_by_key(|e| parse_instant(&e.at).unwrap());
    for (i, e) in log.iter_mut().enumerate() {
        e.seq = i as u64;
    }
    let whole = evaluate(p, &log, parse_instant(&r.trace.now).unwrap());
    let moments = whole
        .events
        .iter()
        .map(|e| &e.at)
        .chain(log.iter().map(|e| &e.at));
    for at in moments {
        let t = evaluate(p, &log, parse_instant(at).unwrap());
        assert_eq!(t.events[..], whole.events[..t.events.len()], "at {at}");
    }
    (whole, log)
}

fn before(t: &Trace) -> Vec<&Event> {
    t.events.iter().filter(|e| e.rule == BEFORE).collect()
}

/// What the plan decided, without the log positions that an entry moved in front of others shifts.
fn decisions(t: &Trace) -> Vec<(&str, &str, &str, &str)> {
    let decided = t.events.iter().filter(|e| e.rule != BEFORE);
    decided
        .map(|e| {
            (
                e.at.as_str(),
                e.kind.as_str(),
                e.rule.as_str(),
                e.detail.as_str(),
            )
        })
        .collect()
}

/// The trusted person's attestation, the second the friends were asked, and the log without it.
fn attestation(r: &SimResult) -> (LogEntry, i64, Vec<LogEntry>) {
    let said = r
        .log
        .iter()
        .find(|e| matches!(e.evidence, Evidence::Attestation { .. }));
    let said = said.expect("the trusted person attests").clone();
    let asked = r
        .trace
        .events
        .iter()
        .find(|e| e.rule == "attestation.escalated")
        .unwrap();
    let rest = r
        .log
        .iter()
        .filter(|e| e.seq != said.seq)
        .cloned()
        .collect();
    (said, parse_instant(&asked.at).unwrap(), rest)
}

#[test]
fn an_attestation_before_the_friends_are_asked_is_named_and_counts_for_nothing() {
    let (p, r) = ran("trusted-person-reaches");
    let (said, asked, rest) = attestation(&r);
    let Evidence::Attestation { cycle, .. } = said.evidence else {
        unreachable!()
    };
    assert_eq!(
        r.trace.cycles[cycle as usize].result, "confirmed",
        "the run turns on it"
    );
    let early = asked - 1;
    let opened = parse_instant(&r.trace.cycles[cycle as usize].opened_at).unwrap();
    assert!(opened <= early, "its cycle is open when it comes");

    let mut moved = said.clone();
    moved.at = format_instant(early);
    let (t, log) = traced(&p, &r, rest.iter().cloned().chain([moved]).collect());
    let (without, _) = traced(&p, &r, rest);

    let named = before(&t);
    assert_eq!(named.len(), 1, "named once");
    let entry = log
        .iter()
        .find(|e| matches!(e.evidence, Evidence::Attestation { .. }))
        .unwrap();
    assert_eq!(
        (named[0].at.as_str(), named[0].kind.as_str()),
        (entry.at.as_str(), "ignored")
    );
    assert_eq!(named[0].evidence, Some(entry.seq));
    assert!(
        named[0]
            .detail
            .contains("when no friend had been asked for it"),
        "{}",
        named[0].detail
    );
    // It counts for nothing: the plan does what it does without it, and the cycle is not confirmed.
    assert_eq!(decisions(&t), decisions(&without));
    assert_eq!((&t.status, &t.cycles), (&without.status, &without.cycles));
    assert_ne!(t.cycles[cycle as usize].result, "confirmed");
}

#[test]
fn an_attestation_in_the_second_the_friends_are_asked_is_read() {
    let (p, r) = ran("trusted-person-reaches");
    let (said, asked, rest) = attestation(&r);
    let mut moved = said.clone();
    moved.at = format_instant(asked);
    let (t, log) = traced(&p, &r, rest.into_iter().chain([moved]).collect());
    assert!(before(&t).is_empty(), "{:?}", before(&t));
    let entry = log
        .iter()
        .find(|e| matches!(e.evidence, Evidence::Attestation { .. }))
        .unwrap();
    let read = t
        .events
        .iter()
        .find(|e| e.evidence == Some(entry.seq))
        .unwrap();
    assert_eq!(
        (read.kind.as_str(), read.rule.as_str()),
        ("accepted", "attestation.contact")
    );
    assert_eq!(t.cycles[0].result, "confirmed");
}

#[test]
fn an_acknowledgment_before_its_round_opens_is_named_and_counts_for_nothing() {
    let (p, r) = ran("silent-release");
    // As the run stands, coord.c acknowledges in the second the other two agree. Its round was
    // open, so this rule does not name it.
    assert!(before(&r.trace).is_empty(), "{:?}", before(&r.trace));
    let c = r.log.iter().find(|e| match &e.evidence {
        Evidence::Ack { coordinator, .. } => coordinator == "coord.c",
        _ => false,
    });
    let c = c.unwrap();
    let Evidence::Ack {
        cycle,
        action,
        evidence_position,
        deadline,
        vote,
        ..
    } = c.evidence.clone()
    else {
        unreachable!()
    };
    // The same coordinator, signing for round 1 while round 0 runs: round 0 agrees without it, so
    // round 1 never opens.
    let round = 1;
    let digest = &r.trace.plan_digest;
    let st = ack_statement(
        digest,
        cycle,
        &action,
        round,
        evidence_position,
        &deadline,
        "coord.c",
        vote,
    );
    let signature = sign_statement(&test_signing_key("coord.c"), &st);
    let mut next = c.clone();
    next.evidence = Evidence::Ack {
        coordinator: "coord.c".into(),
        cycle,
        action: action.clone(),
        round,
        evidence_position,
        deadline,
        vote,
        signature,
    };
    let (t, log) = traced(&p, &r, r.log.iter().cloned().chain([next]).collect());

    let named = before(&t);
    assert_eq!(named.len(), 1, "named once");
    let entry = log.last().unwrap();
    assert_eq!(
        (named[0].at.as_str(), named[0].evidence),
        (entry.at.as_str(), Some(entry.seq))
    );
    let detail = &named[0].detail;
    assert!(detail.contains(&format!("round 1 of {action}")), "{detail}");
    assert!(detail.contains("when that round was not open"), "{detail}");
    assert_eq!(decisions(&t), decisions(&r.trace));
    assert_eq!((&t.status, &t.cycles), (&r.trace.status, &r.trace.cycles));
}

#[test]
fn an_acknowledgment_in_the_second_its_round_opens_is_read() {
    let (p, r) = ran("silent-release");
    let (opened, cycle, action, held) = r
        .trace
        .requests
        .iter()
        .find_map(|q| match q {
            gf_engine::eval::Request::Round {
                cycle,
                action,
                round: 0,
                opened_at,
                evidence_position,
                ..
            } => Some((
                parse_instant(opened_at).unwrap(),
                *cycle,
                action.clone(),
                *evidence_position,
            )),
            _ => None,
        })
        .expect("round 0 opens");
    let of_c = |e: &&LogEntry| match &e.evidence {
        Evidence::Ack {
            coordinator,
            cycle: c,
            action: a,
            round: 0,
            ..
        } => coordinator == "coord.c" && *c == cycle && *a == action,
        _ => false,
    };
    let c = r
        .log
        .iter()
        .find(of_c)
        .expect("coord.c acknowledges round 0");
    assert!(parse_instant(&c.at).unwrap() > opened);
    let Evidence::Ack {
        evidence_position,
        deadline,
        vote,
        ..
    } = c.evidence.clone()
    else {
        unreachable!()
    };
    assert_eq!(evidence_position, held);
    // coord.c acknowledges in the second its round opens. The position a round names counts every
    // entry up to the end of that second (`position_at`), this acknowledgment included, so it is
    // signed for one more than the run named.
    let st = ack_statement(
        &r.trace.plan_digest,
        cycle,
        &action,
        0,
        held + 1,
        &deadline,
        "coord.c",
        vote,
    );
    let mut moved = c.clone();
    moved.at = format_instant(opened);
    moved.evidence = Evidence::Ack {
        coordinator: "coord.c".into(),
        cycle,
        action: action.clone(),
        round: 0,
        evidence_position: held + 1,
        deadline,
        vote,
        signature: sign_statement(&test_signing_key("coord.c"), &st),
    };
    let rest = r.log.iter().filter(|e| e.seq != c.seq).cloned();
    let (t, log) = traced(&p, &r, rest.chain([moved]).collect());
    assert!(before(&t).is_empty(), "{:?}", before(&t));
    let entry = log.iter().find(of_c).unwrap();
    assert_eq!(parse_instant(&entry.at).unwrap(), opened);
    let read = t
        .events
        .iter()
        .find(|e| e.evidence == Some(entry.seq))
        .unwrap();
    assert_eq!(
        (read.kind.as_str(), read.rule.as_str()),
        ("accepted", "coordination.ack")
    );
}

#[test]
fn an_acknowledgment_its_round_skips_in_the_second_it_opens_is_not_named_early() {
    let (p, r) = ran("silent-release");
    let (opened, cycle, action) = r
        .trace
        .requests
        .iter()
        .find_map(|q| match q {
            gf_engine::eval::Request::Round {
                cycle,
                action,
                round: 0,
                opened_at,
                ..
            } => Some((parse_instant(opened_at).unwrap(), *cycle, action.clone())),
            _ => None,
        })
        .expect("round 0 opens");
    let action = action.as_str();
    // An acknowledgment of round 0: coord.c's, or another coordinator's.
    let by = |of_c: bool| {
        move |e: &&LogEntry| match &e.evidence {
            Evidence::Ack {
                coordinator,
                cycle: c,
                action: a,
                round: 0,
                ..
            } => (coordinator == "coord.c") == of_c && *c == cycle && *a == action,
            _ => false,
        }
    };
    let other = r
        .log
        .iter()
        .find(by(false))
        .expect("another coordinator acknowledges");
    let c = r.log.iter().find(by(true)).expect("coord.c acknowledges");
    assert!(parse_instant(&other.at).unwrap() > opened && parse_instant(&c.at).unwrap() > opened);
    // Both come in the second round 0 opens. The first is signed for a position no count of the log
    // gives, so the round is disputed and reads no other acknowledgment. coord.c's is unread, but
    // its round was open when it came, so it is not named as one before its round.
    let at_open = |e: &LogEntry| LogEntry {
        at: format_instant(opened),
        ..e.clone()
    };
    let Evidence::Ack {
        coordinator,
        evidence_position,
        deadline,
        vote,
        ..
    } = other.evidence.clone()
    else {
        unreachable!()
    };
    let wrong = evidence_position + 1000;
    let st = ack_statement(
        &r.trace.plan_digest,
        cycle,
        action,
        0,
        wrong,
        &deadline,
        &coordinator,
        vote,
    );
    let mut first = at_open(other);
    first.evidence = Evidence::Ack {
        coordinator: coordinator.clone(),
        cycle,
        action: action.into(),
        round: 0,
        evidence_position: wrong,
        deadline,
        vote,
        signature: sign_statement(&test_signing_key(&coordinator), &st),
    };
    let rest = r
        .log
        .iter()
        .filter(|e| e.seq != other.seq && e.seq != c.seq)
        .cloned();
    let (t, log) = traced(&p, &r, rest.chain([first, at_open(c)]).collect());
    assert!(before(&t).is_empty(), "{:?}", before(&t));
    let named = |entry: &LogEntry| {
        let of_it = t.events.iter().filter(|e| e.evidence == Some(entry.seq));
        of_it
            .map(|e| (e.kind.as_str(), e.rule.as_str()))
            .collect::<Vec<_>>()
    };
    let other = log.iter().find(by(false)).unwrap();
    assert_eq!(named(other), [("rejected", "coordination.disagreement")]);
    let c = log.iter().find(by(true)).unwrap();
    assert_eq!(parse_instant(&c.at).unwrap(), opened);
    assert_eq!(named(c), []);
}

#[test]
fn an_attestation_for_a_cycle_closed_already_is_named_so() {
    // Cycle 0 of `timely-confirmation` is confirmed in its window, so its friends are never asked.
    // An attestation for cycle 0 that comes while cycle 1 runs came after cycle 0 closed, not before
    // its friends were asked.
    let (p, r) = ran("timely-confirmation");
    let (template, _, _) = attestation(&ran("trusted-person-reaches").1);
    assert_eq!(r.trace.cycles[0].result, "confirmed");
    let closed = parse_instant(r.trace.cycles[0].closed_at.as_deref().unwrap()).unwrap();
    let late = parse_instant(&r.trace.cycles[1].opened_at).unwrap() + 3600;
    assert!(closed < late);
    let mut said = template.clone();
    said.at = format_instant(late);
    if let Evidence::Attestation { cycle, .. } = &mut said.evidence {
        *cycle = 0;
    }
    let (t, log) = traced(&p, &r, r.log.iter().cloned().chain([said]).collect());
    let entry = log
        .iter()
        .find(|e| matches!(e.evidence, Evidence::Attestation { .. }));
    let named = t
        .events
        .iter()
        .find(|e| e.evidence == Some(entry.unwrap().seq));
    let named = named.expect("named");
    assert_eq!(
        (named.at.as_str(), named.rule.as_str()),
        (
            format_instant(late).as_str(),
            "evidence.ignored.cycle_not_open"
        )
    );
    assert!(
        named
            .detail
            .contains("for cycle 0, which is closed already"),
        "{}",
        named.detail
    );
    // It counts for nothing: without its name, the trace is the run's.
    let decided = decisions(&t).into_iter().filter(|d| d.2 != named.rule);
    assert_eq!(decided.collect::<Vec<_>>(), decisions(&r.trace));
}

#[test]
fn an_attestation_that_answers_no_request_is_named_after_the_friends_were_asked() {
    // The friends of `silent-release` are asked once, with one nonce. An attestation for the same
    // cycle with another nonce, while the round runs, answers no request: matching the escalation by
    // its cycle alone would take it for one the friends' step had read.
    let (p, r) = ran("silent-release");
    let (said, asked, _) = attestation(&r);
    let round = r.trace.requests.iter().find_map(|q| match q {
        gf_engine::eval::Request::Round { opened_at, .. } => {
            Some(parse_instant(opened_at).unwrap())
        }
        _ => None,
    });
    let during = round.unwrap() + 1800;
    assert!(asked < during);
    let mut other = said.clone();
    other.at = format_instant(during);
    if let Evidence::Attestation { nonce, .. } = &mut other.evidence {
        *nonce = "0".repeat(nonce.len());
    }
    let (t, log) = traced(&p, &r, r.log.iter().cloned().chain([other]).collect());
    let entry = log
        .iter()
        .find(|e| parse_instant(&e.at).unwrap() == during)
        .unwrap();
    let named = before(&t);
    assert_eq!(named.len(), 1, "named once");
    assert_eq!(named[0].evidence, Some(entry.seq));
    let detail = &named[0].detail;
    assert!(
        detail.contains("when no friend had been asked for it"),
        "{detail}"
    );
    assert_eq!(decisions(&t), decisions(&r.trace));
    assert_eq!((&t.status, &t.cycles), (&r.trace.status, &r.trace.cycles));
}
