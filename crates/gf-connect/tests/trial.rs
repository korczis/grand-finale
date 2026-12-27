//! A trial in the reader's browser (ADR 0027): a fresh challenge, a verdict that can be no, the
//! skipped checks always named, and nothing a log could take in.

mod support;

use gf_connect::adapters::crypto::TRAILER;
use gf_connect::registry::{Connector, ALL};
use gf_connect::trial::{self, judge, open, open_signed, MAX_ANSWER, RANDOM};
use gf_model::crypto::{sign_statement, test_public_key, test_signing_key};
use gf_model::plan::{NodeSpec, Plan};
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

const BY_KEY: [&str; 2] = ["signed-webhook", "git-signed-commit"];
const GIT: &str = "ch.git";

/// A trial by a key of the reader's own, as their browser runs it: the plan they authorized and
/// the answer they signed.
fn signed(id: &str, digit: &str) -> (Plan, String) {
    let me = "a key made in a browser";
    let random = digit.repeat(RANDOM);
    let (plan, key) = (support::journalist(), test_public_key(me));
    let t = open_signed(id, plan, GIT, &random, &key, now()).unwrap();
    assert_eq!(t["means"], "signature");
    let unsigned: Plan = serde_json::from_value(t["plan"].clone()).unwrap();
    assert!(unsigned.authorization.is_none(), "only the reader signs it");
    let plan = gf_model::validate::authorize(unsigned, &test_signing_key(me));
    let sent = gf_engine::eval::evaluate(&plan, &[], now()).requests;
    let mut reply = serde_json::to_value(&sent).unwrap()[0].clone();
    let evidence = |proof: &str, r: &Value| {
        serde_json::from_value::<gf_model::Evidence>(serde_json::json!({
            "type": "response", "channel": GIT, "cycle": r["cycle"], "nonce": r["nonce"],
            "purpose": r["purpose"], "verifier": plan.principal.verifier,
            "expires_at": r["expires_at"], "proof": proof,
        }))
        .unwrap()
    };
    let digest = gf_model::validate::plan_digest(&plan);
    let (_, statement) = evidence("", &reply).statement(&plan, &digest).unwrap();
    let signature = sign_statement(&test_signing_key(me), &statement);
    reply = serde_json::json!({
        "cycle": reply["cycle"], "nonce": reply["nonce"], "purpose": reply["purpose"],
        "verifier": plan.principal.verifier, "expires_at": reply["expires_at"],
        "signature": signature,
    });
    let answer = t["carries"].as_str().unwrap();
    (plan, answer.replace("{answer}", &reply.to_string()))
}

#[test]
fn a_challenge_signed_by_the_readers_own_key_is_confirmed_and_a_changed_one_is_not() {
    for id in BY_KEY {
        let ((plan, answer), (_, other)) = (signed(id, "a"), signed(id, "b"));
        let said = |text: &str, when: &str| {
            let v = judge(id, &plan, GIT, text, at(when)).unwrap();
            let of = |k: &str| v[k].as_str().unwrap().to_string();
            (of("outcome"), of("rule"))
        };
        let soon = "2026-12-26T18:35:00Z";
        let (outcome, rule) = said(&answer, soon);
        assert_eq!(outcome, "confirmed", "{id}: {rule}");
        // One digit of the signature.
        let digit = answer.find("signature").unwrap() + "signature\":\"".len();
        let other_digit = if &answer[digit..=digit] == "0" {
            "1"
        } else {
            "0"
        };
        let mut changed = answer.clone();
        changed.replace_range(digit..=digit, other_digit);
        let mismatch = "evidence.rejected.signature_mismatch";
        assert_eq!(said(&changed, soon), ("refused".into(), mismatch.into()));
        assert_eq!(said(&other, soon).0, "refused", "another trial's answer");
        let cut = answer.replace("\"nonce\"", "\"once\"");
        let malformed = "evidence.rejected.malformed";
        assert_eq!(said(&cut, soon), ("refused".into(), malformed.into()));
        assert_eq!(said(&answer, "2027-01-02T18:30:00Z").0, "late");
    }
    let (plan, answer) = signed("git-signed-commit", "a");
    assert!(answer.contains(TRAILER), "the trailer the connector reads");
    let routine = judge("git-signed-commit", &plan, GIT, "Fix a typo", now()).unwrap();
    assert_eq!(routine["rule"], IGNORED);
}

const ATTESTS: [&str; 3] = [
    "trusted-friend-attestation",
    "emergency-contact",
    "independent-witness",
];

#[test]
fn a_friend_is_asked_after_a_silence_and_their_signed_word_is_counted_once_it_fits() {
    let (me, zeros) = ("a friend's key", "0".repeat(RANDOM));
    let key = test_public_key(me);
    for id in ATTESTS {
        let t = open_signed(id, support::journalist(), "", &zeros, &key, now()).unwrap();
        let plan: Plan = serde_json::from_value(t["plan"].clone()).unwrap();
        let mut reply = t["reply"].clone();
        let mut evidence = reply.clone();
        evidence["type"] = "attestation".into();
        evidence["signature"] = "".into();
        let evidence: gf_model::Evidence = serde_json::from_value(evidence).unwrap();
        let digest = gf_model::validate::plan_digest(&plan);
        let (signer, statement) = evidence.statement(&plan, &digest).unwrap();
        assert_eq!(signer, reply["friend"], "the friend signs, not the person");
        reply["signature"] = sign_statement(&test_signing_key(me), &statement).into();
        let said = |answer: &Value, when: Instant| {
            let v = judge(id, &plan, "", &answer.to_string(), when).unwrap();
            let of = |k: &str| v[k].as_str().unwrap().to_string();
            (of("outcome"), of("rule"))
        };
        let refused = |rule: &str| ("refused".to_string(), format!("evidence.rejected.{rule}"));
        let counted = ("confirmed".into(), "attestation.no_contact".into());
        assert_eq!(said(&reply, now()), counted, "{id}");
        assert_eq!(said(&reply, now() + 3600), counted, "{id}");
        let but = |field: &str, value: &str| {
            let mut changed = reply.clone();
            changed[field] = value.into();
            said(&changed, now() + 60)
        };
        assert_eq!(but("observation", "contact"), refused("signature_mismatch"));
        assert_eq!(but("friend", "friend.ben"), refused("signature_mismatch"));
        assert_eq!(but("friend", "somebody"), refused("not_registered_friend"));
        assert_eq!(but("observation", "perhaps"), refused("malformed"));
        let expires = parse_instant(reply["expires_at"].as_str().unwrap()).unwrap();
        assert_eq!(said(&reply, expires - 1).0, "confirmed", "the last second");
        assert_eq!(said(&reply, expires).0, "late", "{id}");
        assert!(t["skipped"].as_array().unwrap().contains(&"silence".into()));
    }
    // The order a plan lists its nodes in changes nothing.
    let mut reversed = support::journalist();
    reversed.nodes.reverse();
    let t = open_signed(ATTESTS[0], reversed, "", &zeros, &key, now()).unwrap();
    assert_eq!(t["reply"]["observation"], "no_contact");

    let mut nobody = support::journalist();
    let asks = |s: &NodeSpec| matches!(s, NodeSpec::Attestation { .. });
    nobody.nodes.retain(|n| !asks(&n.spec));
    let mut alone = support::journalist();
    for n in &mut alone.nodes {
        if let NodeSpec::Quorum { threshold, .. } = &mut n.spec {
            *threshold = 1;
        }
    }
    let id = ATTESTS[0];
    let mut endless = support::journalist();
    endless
        .nodes
        .retain(|n| !matches!(n.spec, NodeSpec::Window { .. }));
    // One that asks people only after a second silence asks nobody after the first.
    let cautious = support::fixture("fixtures/plans/journalist-cautious.plan.json");
    let cautious: Plan = serde_json::from_str(&cautious).unwrap();
    for plan in [nobody, alone, endless, cautious] {
        let refused = open_signed(id, plan, "", &zeros, &key, now()).unwrap_err();
        assert!(refused.to_string().contains("no agreement of people"));
    }
    let refused = open_signed(id, support::journalist(), "", "0", &key, now()).unwrap_err();
    assert!(refused.to_string().contains("random hex digits"));
    let refused = open_signed(id, support::journalist(), "", &zeros, "no", now()).unwrap_err();
    assert!(refused.to_string().contains("not valid"));
}

#[test]
fn a_trial_is_started_only_by_its_own_means_and_with_a_real_key() {
    let (plan, zeros) = (support::journalist, "0".repeat(RANDOM));
    let key = test_public_key("anyone");
    let by_key = |id: &str, random: &str, key: &str| {
        let refused = open_signed(id, plan(), GIT, random, key, now());
        refused.unwrap_err().to_string()
    };
    assert!(by_key(EMAIL, &zeros, &key).contains("tried by a message"));
    assert!(by_key("signed-webhook", "0", &key).contains("random"));
    assert!(by_key("signed-webhook", &zeros, "not a key").contains("not valid"));
    let without = open("signed-webhook", plan(), GIT, &zeros, now()).unwrap_err();
    assert!(without.to_string().contains("tried by a signature"));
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
