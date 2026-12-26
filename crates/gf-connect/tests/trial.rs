//! A trial in the reader's browser (ADR 0027): a fresh challenge, a verdict that can be no, the
//! skipped checks always named, and nothing a log could take in.

mod support;

use gf_connect::registry::{Connector, ALL};
use gf_connect::trial::{self, judge, open, MAX_ANSWER, RANDOM};
use gf_model::plan::Plan;
use gf_model::time::{parse_instant, Instant};
use serde_json::Value;

const EMAIL: &str = "email-check-in";
const CHANNEL: &str = "ch.email";
const IGNORED: &str = "evidence.ignored.activity_is_not_confirmation";

fn at(t: &str) -> Instant {
    parse_instant(t).unwrap()
}
fn now() -> Instant {
    at("2026-12-26T18:30:00Z")
}
fn opened(digit: &str) -> (Plan, Value) {
    let t = open(
        EMAIL,
        support::journalist(),
        CHANNEL,
        &digit.repeat(RANDOM),
        now(),
    )
    .unwrap();
    (serde_json::from_value(t["plan"].clone()).unwrap(), t)
}
fn verdict(plan: &Plan, answer: &str, when: &str) -> Value {
    judge(EMAIL, plan, CHANNEL, answer, at(when)).unwrap()
}

#[test]
fn an_answer_with_the_code_is_accepted_and_says_what_was_not_checked() {
    let (plan, t) = opened("a");
    let code = t["code"].as_str().unwrap();
    assert_eq!(t["means"], "message");
    assert_eq!(t["expires_at"], "2027-01-02T18:30:00Z");
    let reply = format!(
        "Yes, I am well. {}\n> On Saturday you wrote:",
        code.to_uppercase()
    );
    let v = verdict(&plan, &reply, "2026-12-26T18:35:00Z");
    assert_eq!(
        (&v["outcome"], &v["read"]),
        (&"confirmed".into(), &"response".into()),
        "{v}"
    );
    let last = verdict(&plan, code, "2027-01-02T18:29:59Z");
    assert_eq!(
        last["outcome"], "confirmed",
        "the last second counts: {last}"
    );
    assert_eq!(v["skipped"], t["skipped"]);
    assert!(!v["skipped"].as_array().unwrap().is_empty());
    assert!(v.get("evidence").is_none(), "a verdict is not evidence");
}

#[test]
fn an_answer_that_does_not_answer_this_challenge_is_refused_with_its_reason() {
    let ((plan, t), (_, other)) = (opened("a"), opened("b"));
    let code = t["code"].as_str().unwrap();
    assert_ne!(t["code"], other["code"], "each trial has its own challenge");
    for (answer, when, read, outcome, rule) in [
        (
            "I am well",
            "2026-12-26T18:35:00Z",
            "activity",
            "refused",
            IGNORED,
        ),
        ("", "2026-12-26T18:35:00Z", "activity", "refused", IGNORED),
        (
            other["code"].as_str().unwrap(),
            "2026-12-26T18:35:00Z",
            "response",
            "refused",
            "evidence.rejected.bad_code",
        ),
        (
            code,
            "2027-01-02T18:30:00Z",
            "response",
            "late",
            "evidence.accepted.late_confirmation",
        ),
        (
            code,
            "2027-01-03T18:30:00Z",
            "response",
            "late",
            trial::WINDOW_OVER,
        ),
    ] {
        let v = verdict(&plan, answer, when);
        assert_eq!(
            (&v["outcome"], &v["read"]),
            (&outcome.into(), &read.into()),
            "{answer} {v}"
        );
        assert_eq!(v["rule"], rule, "{v}");
    }
}

#[test]
fn what_cannot_be_tried_is_refused_before_anything_happens() {
    let plan = support::journalist;
    let zeros = "0".repeat(RANDOM);
    let start = |id: &str, p: Plan, ch: &str, random: &str| {
        open(id, p, ch, random, now()).unwrap_err().to_string()
    };
    assert!(start("event-webhook", plan(), CHANNEL, &zeros).contains("no trial"));
    assert!(start("email-message", plan(), CHANNEL, &zeros).contains("no trial"));
    assert!(start("nothing", plan(), CHANNEL, &zeros).contains("no trial"));
    assert!(start(EMAIL, plan(), "ch.none", &zeros).contains("no challenge on ch.none"));
    for random in ["", "0", &"g".repeat(RANDOM)] {
        assert!(start(EMAIL, plan(), CHANNEL, random).contains("random"));
    }
    let mut broken = plan();
    broken.edges.clear();
    assert!(start(EMAIL, broken.clone(), CHANNEL, &zeros).contains("not valid"));
    let judged = |id: &str, p: &Plan, answer: &str| {
        judge(id, p, CHANNEL, answer, now())
            .unwrap_err()
            .to_string()
    };
    assert!(judged("event-webhook", &plan(), "").contains("no trial"));
    assert!(judged(EMAIL, &broken, "").contains("not valid"));
    assert!(judged(EMAIL, &plan(), &"x".repeat(MAX_ANSWER + 1)).contains("larger"));
}

/// The connector's own provider checks still stand: a trial opens no way around them.
#[test]
fn every_trial_names_its_means_and_what_it_skips() {
    let tried: Vec<_> = ALL
        .iter()
        .filter_map(|c| Some((c, trial::of(c.descriptor().id)?)))
        .collect();
    assert!(!tried.is_empty());
    for (c, t) in tried {
        assert!(matches!(c, Connector::Built { .. }));
        assert!(["message", "signature", "file"].contains(&t.means));
        assert!(!t.skipped.is_empty(), "{}", c.descriptor().id);
        if t.means == "message" {
            let (id, zeros) = (c.descriptor().id, "0".repeat(RANDOM));
            let begun = open(id, support::journalist(), CHANNEL, &zeros, now()).unwrap();
            let plan: Plan = serde_json::from_value(begun["plan"].clone()).unwrap();
            let code = begun["code"].as_str().unwrap();
            for (answer, outcome) in [(code, "confirmed"), ("I am well", "refused")] {
                let v = judge(id, &plan, CHANNEL, answer, now()).unwrap();
                assert_eq!(v["outcome"], outcome, "{id}: {v}");
            }
        }
    }
}
