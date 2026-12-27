//! A trial of a connector that sends, in the reader's browser (ADR 0027): the message is the
//! connector's own, and only the whole message of this trial is taken as arrived.

mod support;

use gf_connect::notice::{file, judge, of, open, CHANGED, OTHER, SKIPPED, WHOLE};
use gf_connect::trial::{MAX_ANSWER, RANDOM};
use gf_model::plan::Plan;
use gf_model::time::{parse_instant, Instant};
use serde_json::Value;

const TRIED: [&str; 5] = [
    "email-message",
    "sms-retrieval-notice",
    "secure-messenger-notice",
    "team-notification",
    "team-escalation",
];
const SAID: &str = "Zkušební oznámení, nic se nespustí.";

fn now() -> Instant {
    parse_instant("2026-12-27T09:00:00Z").unwrap()
}
fn sent(id: &str, plan: Plan, digit: &str) -> Value {
    open(id, plan, SAID, &digit.repeat(RANDOM), now()).unwrap()
}
fn plan(name: &str) -> Plan {
    let text = support::fixture(&format!("fixtures/plans/{name}.plan.json"));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn the_message_is_the_one_the_connector_would_send() {
    for id in TRIED {
        let t = sent(id, support::journalist(), "a");
        let text = t["text"].as_str().unwrap();
        let own = format!("(plan trial-{}, cycle 0)", "a".repeat(RANDOM));
        assert_eq!(text, format!("{SAID} {own}"), "{id}");
        assert_eq!(t["subject"] != "", id == "email-message", "{id}");
        assert_eq!(t["skipped"].as_array().unwrap().len(), SKIPPED.len());
    }
    // Any plan that acts after a silence will do, however it words its waiting.
    for name in ["family-legacy", "journalist-cautious", "maintainer-founder"] {
        let t = sent(TRIED[0], plan(name), "a");
        assert!(t["text"].as_str().unwrap().starts_with(SAID), "{name}");
    }
}

#[test]
fn a_connector_with_no_message_for_a_person_and_a_plan_that_notifies_nobody_are_refused() {
    for id in [
        "external-workflow-webhook",
        "emergency-escalation",
        "github-release",
        "email-check-in",
        "nothing",
    ] {
        assert!(of(id).is_none(), "{id}");
        let e = open(id, support::journalist(), SAID, &"a".repeat(RANDOM), now()).unwrap_err();
        assert!(e.to_string().contains("is not tried by a message"), "{e}");
    }
    let refused = |plan: Plan, random: &str| open(TRIED[0], plan, SAID, random, now()).unwrap_err();
    for name in ["away-for-a-while", "walk-home"] {
        let e = refused(plan(name), &"a".repeat(RANDOM));
        assert!(e.to_string().contains("hands over nothing"), "{name}: {e}");
    }
    assert!(refused(support::journalist(), "a")
        .to_string()
        .contains("random"));
}

#[test]
fn a_message_no_plan_may_carry_is_refused() {
    let long = "a".repeat(gf_model::validate::MAX_LABEL + 1);
    let e = open(
        TRIED[1],
        support::journalist(),
        &long,
        &"a".repeat(RANDOM),
        now(),
    )
    .unwrap_err();
    assert!(e.to_string().contains("the plan is not valid"), "{e}");
}

#[test]
fn the_file_is_the_one_the_connector_would_publish() {
    let made = |id: &str, name: &str| file(id, plan(name), &"a".repeat(RANDOM), now()).unwrap();
    for (id, ending, holds) in [
        ("static-website", "html", "<!DOCTYPE html><title>"),
        ("content-addressed-storage", "txt", "(synthetic document"),
        ("blog-post", "json", "h-entry"),
        ("public-document", "json", "\"document\""),
        ("public-evidence-archive", "json", "upload_type"),
    ] {
        assert_eq!(of(id).unwrap().means, "file", "{id}");
        for name in [
            "journalist",
            "family-legacy",
            "journalist-cautious",
            "maintainer-founder",
        ] {
            let f = made(id, name);
            let body = f["body"].as_str().unwrap();
            assert_eq!(f["name"], format!("{id}.{ending}"));
            assert!(
                body.contains(holds) && body.contains("plan trial-aaa"),
                "{body}"
            );
            assert_eq!(f["digest"], gf_connect::sha256_hex(body.as_bytes()));
            assert_eq!(f["skipped"].as_array().unwrap().len(), 3);
        }
    }
    let refused = |id: &str, random: &str| {
        let e = file(id, support::journalist(), random, now()).unwrap_err();
        e.to_string()
    };
    for id in [
        "github-release",
        "email-message",
        "email-check-in",
        "nothing",
    ] {
        assert!(
            refused(id, &"a".repeat(RANDOM)).contains("not tried by a file"),
            "{id}"
        );
    }
    assert!(refused("blog-post", "a").contains("random"));
}

#[test]
fn only_the_whole_message_of_this_trial_has_arrived() {
    let text = |digit| {
        sent(TRIED[1], support::journalist(), digit)["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let own = text("a");
    let said = |answer: &str| {
        let v = judge(&own, answer).unwrap();
        (
            v["outcome"].as_str().unwrap().to_string(),
            v["rule"].as_str().unwrap().to_string(),
        )
    };
    let whole = ("confirmed".to_string(), WHOLE.to_string());
    let changed = ("refused".to_string(), CHANGED.to_string());
    let other = ("refused".to_string(), OTHER.to_string());
    assert_eq!(said(&own), whole);
    assert_eq!(
        said(&format!(
            "Dne 27. 12.:\r\n> {}\r\n-- \r\nJá",
            own.replace(" (", "\r\n> (")
        )),
        whole
    );
    assert_eq!(said(&own[..own.len() - 20]), changed, "cut");
    assert_eq!(said(&own.replace('0', "1")), changed, "changed");
    assert_eq!(
        said(&own.replace('š', "s")),
        other,
        "its beginning is not there"
    );
    assert_eq!(said(&text("b")), other, "another trial's");
    assert_eq!(said("OK"), other);
    assert_eq!(said("trial-žádná"), other);
    assert_eq!(said(""), other);
    let refused = |sent: &str, answer: &str| judge(sent, answer).unwrap_err().to_string();
    assert!(refused("", "").contains("names no trial"));
    assert!(refused(&own, &"a".repeat(MAX_ANSWER + 1)).contains("larger"));
}
