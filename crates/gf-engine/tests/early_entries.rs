//! An entry that came too early does not silence the same words sent again in time (I0221), and the
//! same words still count once where a step reads them twice.

use gf_engine::eval::{evaluate, Trace};
use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::crypto::test_signing_key;
use gf_model::evidence::Evidence;
use gf_model::time::{format_instant, parse_instant, HOUR};
use gf_model::validate::{authorize, parse_and_validate};
use gf_model::{LogEntry, NodeSpec, Plan};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn ran(id: &str, change: impl FnOnce(&mut Plan)) -> (Plan, SimResult) {
    let read = |path: String| std::fs::read_to_string(format!("{FIXTURES}/{path}")).unwrap();
    let s = parse_scenario(&read(format!("scenarios/{id}.scenario.json"))).unwrap();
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
    whole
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
    let two = |p: &mut Plan| {
        for n in &mut p.nodes {
            if let NodeSpec::Window {
                required_confirmations,
                ..
            } = &mut n.spec
            {
                *required_confirmations = 2;
            }
        }
    };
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
