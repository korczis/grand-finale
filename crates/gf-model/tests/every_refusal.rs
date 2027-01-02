//! Every code of the validator, each earned by one change of the reference plan: the change is
//! refused (or warned about) with that code at that place, and the unchanged plan has none of them.
//! A code of the validator that no case here earns, and the proofs' own test does not name, fails
//! the last test, so a new refusal arrives with the plan it refuses.

use gf_model::crypto::test_signing_key;
use gf_model::validate::{
    authorize, parse_and_validate, plan_digest, validate_revision, AuthState, Report,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

const CHALLENGE: usize = 1;
const WINDOW: usize = 2;
const POLICY: usize = 3;
const FRIENDS: usize = 4;
const QUORUM: usize = 5;
const RELEASE: usize = 6;
const REVIEW: usize = 7;

fn reference() -> Value {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans/journalist.plan.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn report(p: &Value) -> Report {
    parse_and_validate(&p.to_string()).1
}

fn spec(p: &mut Value, node: usize) -> &mut Value {
    &mut p["nodes"][node]["spec"]
}

fn push(list: &mut Value, item: Value) {
    list.as_array_mut().unwrap().push(item);
}

/// The first item of a list again and again until it has `n`, each with an id of its own.
fn many(list: &mut Value, n: usize) {
    let first = list[0].clone();
    for i in list.as_array().unwrap().len()..n {
        let mut item = first.clone();
        item["id"] = format!("more.{i}").into();
        push(list, item);
    }
}

/// The reference plan under semantics 2, its document pinned.
fn v2(p: &mut Value) {
    p["semantics"] = 2.into();
    p["documents"][0]["manifest_digest"] = format!("sha256:{}", "0a".repeat(32)).into();
}

const FRIENDS_D: usize = 10;
const HELP: usize = 12;

/// The reference plan under semantics 2 whose window takes a duress reply, which leads through the
/// friends' quorum to a release of its own.
fn duress(p: &mut Value) {
    v2(p);
    spec(p, WINDOW)["duress"] = true.into();
    for (node, id) in [
        (FRIENDS, "friends-d"),
        (QUORUM, "quorum-d"),
        (RELEASE, "help"),
    ] {
        let mut copy = p["nodes"][node].clone();
        copy["id"] = id.into();
        push(&mut p["nodes"], copy);
    }
    spec(p, FRIENDS_D)["contact_threshold"] = 2.into();
    spec(p, FRIENDS_D + 1)["attestation"] = "friends-d".into();
    spec(p, HELP)["stand_down"] =
        json!({"type": "corroborated", "friends": ["friend.ana", "friend.ben"], "threshold": 2});
    for (from, on, to) in [
        ("window", "duress", "friends-d"),
        ("friends-d", "contact", "confirmed"),
        ("friends-d", "collected", "quorum-d"),
        ("friends-d", "unknown", "review"),
        ("quorum-d", "met", "help"),
        ("quorum-d", "unmet", "review"),
        ("quorum-d", "unknown", "review"),
    ] {
        push(&mut p["edges"], json!({"from": from, "on": on, "to": to}));
    }
}

/// Ask the friends of the duress reply's quorum before the window that takes the reply, and go from
/// the reply straight to the quorum.
fn asked_before(p: &mut Value) {
    let edges = p["edges"].as_array_mut().unwrap();
    edges.retain(|e| e["from"] != "friends-d");
    for e in edges.iter_mut() {
        if e["on"] == "duress" {
            e["to"] = "quorum-d".into();
        } else if e["from"] == "schedule" {
            e["to"] = "friends-d".into();
        }
    }
    for (on, to) in [
        ("contact", "challenge"),
        ("collected", "challenge"),
        ("unknown", "challenge"),
    ] {
        push(
            &mut p["edges"],
            json!({"from": "friends-d", "on": on, "to": to}),
        );
    }
}

/// Lead the duress reply somewhere else.
fn duress_to(p: &mut Value, to: &str) {
    duress(p);
    let edges = p["edges"].as_array_mut().unwrap().iter_mut();
    edges
        .filter(|e| e["on"] == "duress")
        .for_each(|e| e["to"] = to.into());
}

type Case = (&'static str, &'static str, fn(&mut Value));

/// `(code, the place it names, the change)`: errors.
const REFUSED: &[Case] = &[
    ("schema_version", "schema", |p| {
        p["schema"] = "grand-finale.plan/v9".into()
    }),
    ("bad_id", "id", |p| p["id"] = "Not An Id".into()),
    ("bad_revision", "revision", |p| p["revision"] = 0.into()),
    ("bad_label", "title", |p| p["title"] = "".into()),
    ("bad_id", "documents[0].id", |p| {
        p["documents"][0]["id"] = "9".into()
    }),
    ("reserved_id", "channels[0].id", |p| {
        p["channels"][0]["id"] = "input".into()
    }),
    ("duplicate_id", "recipients[1].id", |p| {
        p["recipients"][1]["id"] = "rcpt.editor".into()
    }),
    ("too_many_nodes", "nodes", |p| many(&mut p["nodes"], 65)),
    ("too_many_edges", "edges", |p| {
        let edge = p["edges"][0].clone();
        p["edges"] = vec![edge; 129].into();
    }),
    ("too_many_verifiers", "verifiers", |p| {
        many(&mut p["verifiers"], 65)
    }),
    ("bad_principal", "principal.verifier", |p| {
        p["principal"]["verifier"] = "friend.ana".into()
    }),
    ("shared_key", "verifiers.friend.ben", |p| {
        p["verifiers"][2]["public_key"] = p["verifiers"][1]["public_key"].clone()
    }),
    ("live_carrier", "channels[0].carrier", |p| {
        p["channels"][0]["carrier"] = "smtp".into()
    }),
    ("real_document", "documents[0].synthetic", |p| {
        p["documents"][0]["synthetic"] = false.into()
    }),
    ("bad_language", "policies[0].language", |p| {
        p["policies"][0]["language"] = "lua".into()
    }),
    ("policy_too_large", "policies[0].source", |p| {
        p["policies"][0]["source"] = " ".repeat(16 * 1024 + 1).into()
    }),
    ("schedule_count", "nodes", |p| {
        let mut second = p["nodes"][0].clone();
        second["id"] = "again".into();
        push(&mut p["nodes"], second);
    }),
    ("span_bounds", "nodes[2].spec.duration", |p| {
        spec(p, WINDOW)["duration"] = "1m".into()
    }),
    ("bad_span", "nodes[2].spec.duration", |p| {
        spec(p, WINDOW)["duration"] = "a week".into()
    }),
    ("bad_instant", "nodes[0].spec.first", |p| {
        spec(p, 0)["first"] = "tomorrow".into()
    }),
    ("unknown_policy", "nodes[3].spec.call", |p| {
        spec(p, POLICY)["call"]["policy"] = "policy.none".into()
    }),
    ("bad_label", "nodes[1].label", |p| {
        p["nodes"][1]["label"] = "".into()
    }),
    ("no_channels", "nodes[1].spec.channels", |p| {
        spec(p, CHALLENGE)["channels"] = json!([])
    }),
    ("unknown_channel", "nodes[1].spec.channels", |p| {
        spec(p, CHALLENGE)["channels"][0] = "ch.none".into()
    }),
    ("bad_purpose", "nodes[1].spec.purpose", |p| {
        spec(p, CHALLENGE)["purpose"] = "Are you well?".into()
    }),
    (
        "bad_health_threshold",
        "nodes[2].spec.min_healthy_channels",
        |p| spec(p, WINDOW)["min_healthy_channels"] = 4.into(),
    ),
    // One channel named twice would count as two healthy ones.
    ("duplicate_channel", "nodes[1].spec.channels", |p| {
        spec(p, CHALLENGE)["channels"] = json!(["ch.email", "ch.email"])
    }),
    // The question names one expiry, so a second window could never be confirmed.
    ("shared_challenge", "nodes[10].spec.challenge", |p| {
        let mut second = p["nodes"][WINDOW].clone();
        second["id"] = "window-2".into();
        push(&mut p["nodes"], second);
        push(
            &mut p["edges"],
            json!({"from": "window-2", "on": "confirmed", "to": "confirmed"}),
        );
        for e in p["edges"].as_array_mut().unwrap() {
            if e["from"] == "policy" && e["on"] == "recheck" {
                e["to"] = "window-2".into();
            }
        }
    }),
    // The challenge leads to a pause of its own policy first, and only then to its window.
    ("window_delayed", "nodes[2].spec.challenge", |p| {
        let mut second = p["nodes"][POLICY].clone();
        second["id"] = "policy-2".into();
        push(&mut p["nodes"], second);
        for e in p["edges"].as_array_mut().unwrap() {
            if e["from"] == "challenge" && e["on"] == "issued" {
                e["to"] = "policy-2".into();
            }
        }
        for on in ["escalate", "recheck", "review", "unknown"] {
            push(
                &mut p["edges"],
                json!({"from": "policy-2", "on": on, "to": "window"}),
            );
        }
    }),
    ("bad_reference", "nodes[2].spec.challenge", |p| {
        spec(p, WINDOW)["challenge"] = "review".into()
    }),
    ("missing_reference", "nodes[2].spec.challenge", |p| {
        spec(p, WINDOW)["challenge"] = "nowhere".into()
    }),
    ("bad_reference", "nodes[5].spec.attestation", |p| {
        spec(p, QUORUM)["attestation"] = "review".into()
    }),
    ("missing_reference", "nodes[5].spec.attestation", |p| {
        spec(p, QUORUM)["attestation"] = "nowhere".into()
    }),
    (
        "bad_confirmations",
        "nodes[2].spec.required_confirmations",
        |p| spec(p, WINDOW)["required_confirmations"] = 4.into(),
    ),
    ("bad_routes", "nodes[3].spec.routes", |p| {
        spec(p, POLICY)["routes"] = json!([])
    }),
    ("bad_route", "nodes[3].spec.routes", |p| {
        spec(p, POLICY)["routes"][0] = "unknown".into()
    }),
    ("grace_bounds", "nodes[4].spec.duration", |p| {
        spec(p, FRIENDS)["duration"] = "8d".into()
    }),
    ("no_friends", "nodes[4].spec.friends", |p| {
        spec(p, FRIENDS)["friends"] = json!([])
    }),
    ("not_a_friend", "nodes[4].spec.friends", |p| {
        spec(p, FRIENDS)["friends"][0] = "coord.a".into()
    }),
    (
        "bad_contact_threshold",
        "nodes[4].spec.contact_threshold",
        |p| spec(p, FRIENDS)["contact_threshold"] = 0.into(),
    ),
    ("bad_threshold", "nodes[5].spec.threshold", |p| {
        spec(p, QUORUM)["threshold"] = 4.into()
    }),
    ("unknown_document", "nodes[6].spec.effect.document", |p| {
        spec(p, RELEASE)["effect"]["document"] = "doc.none".into()
    }),
    ("bad_message", "nodes[6].spec.effect.message", |p| {
        spec(p, RELEASE)["effect"] =
            json!({"type": "simulated_notify", "recipients": ["rcpt.editor"], "message": ""})
    }),
    ("bad_resource", "nodes[6].spec.effect.resource", |p| {
        spec(p, RELEASE)["effect"] = json!({"type": "grant_access", "resource": "",
            "recipients": ["rcpt.editor"], "access": "read", "purpose": "keep it running"})
    }),
    ("bad_effect_purpose", "nodes[6].spec.effect.purpose", |p| {
        spec(p, RELEASE)["effect"] = json!({"type": "grant_access", "resource": "repo.archive",
            "recipients": ["rcpt.editor"], "access": "read", "purpose": ""})
    }),
    ("many_successors", "nodes[6].spec.effect.recipients", |p| {
        spec(p, RELEASE)["effect"] = json!({"type": "transfer_ownership",
                "resource": "repo.archive", "recipients": ["rcpt.editor", "rcpt.lawyer"],
                "purpose": "the archive passes on"})
    }),
    ("no_recipients", "nodes[6].spec.effect.recipients", |p| {
        spec(p, RELEASE)["effect"]["recipients"] = json!([])
    }),
    (
        "unknown_recipient",
        "nodes[6].spec.effect.recipients",
        |p| spec(p, RELEASE)["effect"]["recipients"][0] = "rcpt.none".into(),
    ),
    (
        "bad_coordinator",
        "nodes[6].spec.coordination.coordinators",
        |p| spec(p, RELEASE)["coordination"]["coordinators"][0] = "coord.b".into(),
    ),
    (
        "bad_threshold",
        "nodes[6].spec.coordination.threshold",
        |p| spec(p, RELEASE)["coordination"]["threshold"] = 4.into(),
    ),
    ("bad_rounds", "nodes[6].spec.coordination.rounds", |p| {
        spec(p, RELEASE)["coordination"]["rounds"] = 6.into()
    }),
    ("bad_reason", "nodes[7].spec.reason", |p| {
        spec(p, REVIEW)["reason"] = "".into()
    }),
    ("dangling_edge", "edges[0]", |p| {
        p["edges"][0]["to"] = "nowhere".into()
    }),
    ("bad_outcome", "edges[0]", |p| {
        p["edges"][0]["on"] = "met".into()
    }),
    ("duplicate_outcome", "edges[16]", |p| {
        let edge = p["edges"][0].clone();
        push(&mut p["edges"], edge);
    }),
    ("edge_into_schedule", "edges[4]", |p| {
        p["edges"][4]["to"] = "schedule".into()
    }),
    ("unhandled_outcome", "nodes.schedule", |p| {
        p["edges"].as_array_mut().unwrap().remove(0);
    }),
    ("cycle", "edges", |p| {
        p["edges"][15]["to"] = "friends".into()
    }),
    // The window's silence leads past the friends, straight to the release.
    ("unsafe_path", "nodes.release", |p| {
        p["edges"][4]["to"] = "release".into()
    }),
    ("class_boundary", "nodes.release", |p| {
        push(
            &mut p["edges"],
            json!({"from": "window", "to": "release", "on": "sos"}),
        )
    }),
    ("unsafe_notice_path", "nodes.release", |p| {
        spec(p, RELEASE)["effect"] =
            json!({"type": "safety_notice", "recipients": ["rcpt.editor"], "reason": "sos"});
        spec(p, RELEASE)["hold"] = "0m".into();
    }),
    // Semantics 2 (ADR 0019): each field is refused without it.
    ("needs_semantics_2", "revocation", |p| {
        p["revocation"] = "required".into()
    }),
    ("needs_semantics_2", "documents[0].manifest_digest", |p| {
        v2(p);
        p["semantics"] = 1.into();
    }),
    ("needs_semantics_2", "nodes[2].spec.duress", |p| {
        duress(p);
        p["semantics"] = 1.into();
    }),
    ("needs_semantics_2", "nodes[12].spec.stand_down", |p| {
        duress(p);
        p["semantics"] = 1.into();
    }),
    ("needs_semantics_2", "nodes[6].spec.effect.reason", |p| {
        spec(p, RELEASE)["effect"] =
            json!({"type": "safety_notice", "recipients": ["rcpt.editor"], "reason": "duress"})
    }),
    ("bad_semantics", "semantics", |p| p["semantics"] = 3.into()),
    ("needs_parent_digest", "parent_digest", |p| {
        v2(p);
        p["revision"] = 2.into();
    }),
    ("bad_manifest_digest", "documents[0].manifest_digest", |p| {
        v2(p);
        p["documents"][0]["manifest_digest"] = format!("sha256:{}", "0A".repeat(32)).into();
    }),
    ("needs_manifest_digest", "nodes.release", |p| {
        p["semantics"] = 2.into()
    }),
    // No policy for a publication is built, so semantics 2 has none (ADR 0019 decision 5).
    ("needs_publication", "nodes.release", |p| {
        v2(p);
        spec(p, RELEASE)["effect"] =
            json!({"type": "simulated_publish", "document": "doc.dossier"});
    }),
    // A code is computed from the plan, so it says nothing about duress.
    (
        "duress_needs_signature_channel",
        "nodes[2].spec.duress",
        |p| {
            duress(p);
            spec(p, CHALLENGE)["channels"] = json!(["ch.email", "ch.sms"]);
        },
    ),
    ("unhandled_outcome", "nodes.window", |p| {
        v2(p);
        spec(p, WINDOW)["duress"] = true.into();
    }),
    ("bad_stand_down", "nodes[12].spec.stand_down.friends", |p| {
        duress(p);
        spec(p, HELP)["stand_down"]["friends"][1] = "friend.ana".into();
    }),
    ("bad_stand_down", "nodes[12].spec.stand_down.friends", |p| {
        duress(p);
        spec(p, HELP)["stand_down"]["friends"][1] = "coord.a".into();
    }),
    (
        "bad_stand_down",
        "nodes[12].spec.stand_down.threshold",
        |p| {
            duress(p);
            spec(p, HELP)["stand_down"]["threshold"] = 3.into();
        },
    ),
    (
        "bad_stand_down",
        "nodes[12].spec.stand_down.threshold",
        |p| {
            duress(p);
            spec(p, HELP)["stand_down"]["threshold"] = 0.into();
        },
    ),
    ("needs_corroborated_stand_down", "nodes.help", |p| {
        duress(p);
        spec(p, HELP)["stand_down"] = json!({"type": "plain"});
    }),
    ("needs_corroborated_stand_down", "nodes.help", |p| {
        duress(p);
        (spec(p, HELP).as_object_mut().unwrap()).remove("stand_down");
    }),
    // On silence the person alone stands it down.
    ("corroborated_off_duress", "nodes.release", |p| {
        duress(p);
        spec(p, RELEASE)["stand_down"] = spec(p, HELP)["stand_down"].clone();
    }),
    // Both ways to one action: its stand-down rule would be wrong on one of them.
    ("mixed_duress_path", "nodes.release", |p| {
        duress_to(p, "friends")
    }),
    // One friend's contact would end what two have to vouch for.
    (
        "contact_below_corroboration",
        "nodes[10].spec.contact_threshold",
        |p| {
            duress(p);
            spec(p, FRIENDS_D)["contact_threshold"] = 1.into();
        },
    ),
    // The friends asked before the reply: the quorum after it would wait for nobody, and no help
    // would ever come.
    (
        "duress_needs_fresh_attestation",
        "nodes[11].spec.attestation",
        |p| {
            duress(p);
            asked_before(p);
        },
    ),
    // A second question on the track would show that the reply was no confirmation.
    ("challenge_after_duress", "nodes.again", |p| {
        duress_to(p, "again");
        let mut again = p["nodes"][CHALLENGE].clone();
        again["id"] = "again".into();
        push(&mut p["nodes"], again);
        for on in ["issued", "unknown"] {
            push(
                &mut p["edges"],
                json!({"from": "again", "on": on, "to": "friends-d"}),
            );
        }
    }),
    // S1b: what follows a duress reply is a list, and needs the friends' quorum.
    ("class_boundary", "nodes.help", |p| duress_to(p, "help")),
    // The friends who met before the reply said nothing of the danger it tells of.
    ("class_boundary", "nodes.help", |p| {
        duress(p);
        let edges = p["edges"].as_array_mut().unwrap();
        edges.retain(|e| e["on"] != "duress");
        (edges
            .iter_mut()
            .filter(|e| e["from"] == "quorum" && e["on"] == "met"))
        .for_each(|e| e["to"] = "again".into());
        spec(p, WINDOW).as_object_mut().unwrap().remove("duress");
        for (node, id) in [(CHALLENGE, "again"), (WINDOW, "window-b")] {
            let mut copy = p["nodes"][node].clone();
            copy["id"] = id.into();
            push(&mut p["nodes"], copy);
        }
        spec(p, HELP + 2)["challenge"] = "again".into();
        spec(p, HELP + 2)["duress"] = true.into();
        for (from, on, to) in [
            ("again", "issued", "window-b"),
            ("again", "unknown", "review"),
            ("window-b", "confirmed", "confirmed"),
            ("window-b", "elapsed", "review"),
            ("window-b", "unknown", "review"),
            ("window-b", "duress", "help"),
        ] {
            push(&mut p["edges"], json!({"from": from, "on": on, "to": to}));
        }
    }),
    // Both replies would ask the same friends at the same step, and the step would say which it was.
    ("duress_shares_friends", "nodes.window", |p| {
        duress(p);
        let edges = p["edges"].as_array_mut().unwrap();
        edges
            .iter_mut()
            .filter(|e| e["from"] == "window" && e["on"] == "confirmed")
            .for_each(|e| e["to"] = "friends-d".into());
    }),
    ("class_boundary", "nodes.help", |p| {
        duress(p);
        spec(p, HELP)["effect"] = json!({"type": "grant_access", "resource": "repo.archive",
            "recipients": ["rcpt.editor"], "access": "read", "purpose": "keep it running"});
    }),
    ("unsafe_notice_path", "nodes.help", |p| {
        duress_to(p, "help");
        spec(p, HELP)["effect"] = json!({"type": "safety_notice",
            "recipients": ["rcpt.editor"], "reason": "contact_lost"});
        spec(p, HELP)["hold"] = "0m".into();
    }),
    // Under semantics 2 a late code stands nothing down, so codes alone leave no way to stop it.
    ("no_signed_stand_down", "nodes.release", |p| {
        v2(p);
        spec(p, CHALLENGE)["channels"] = json!(["ch.email", "ch.sms"]);
    }),
];

/// `(code, the place it names, the change)`: warnings of a plan that stays valid otherwise.
const WARNED: &[Case] = &[
    ("unauthorized", "authorization", |p| {
        p.as_object_mut().unwrap().remove("authorization");
    }),
    ("no_parent", "parent_digest", |p| p["revision"] = 2.into()),
    ("window_fills_the_period", "nodes[2].spec.duration", |p| {
        spec(p, WINDOW)["duration"] = "14d".into()
    }),
    (
        "minority_threshold",
        "nodes[6].spec.coordination.threshold",
        |p| spec(p, RELEASE)["coordination"]["threshold"] = 1.into(),
    ),
    ("unreachable", "nodes.alone", |p| {
        let mut alone = p["nodes"][REVIEW].clone();
        alone["id"] = "alone".into();
        push(&mut p["nodes"], alone);
    }),
    // Silence is no silence while the one channel the person can stop the plan on may be down.
    ("single_stop_channel", "nodes[1].spec.channels", v2),
    // A second, weaker quorum asked when the first one is not met.
    ("weaker_quorum", "nodes[10].spec.threshold", |p| {
        let mut second = p["nodes"][QUORUM].clone();
        second["id"] = "fewer".into();
        second["spec"]["threshold"] = 1.into();
        push(&mut p["nodes"], second);
        for (on, to) in [
            ("met", "release"),
            ("unmet", "review"),
            ("unknown", "review"),
        ] {
            push(
                &mut p["edges"],
                json!({"from": "fewer", "to": to, "on": on}),
            );
        }
        let unmet = p["edges"].as_array_mut().unwrap().iter_mut();
        unmet
            .filter(|e| e["from"] == "quorum" && e["on"] == "unmet")
            .for_each(|e| e["to"] = "fewer".into());
    }),
    // The policy goes to the quorum without asking the friends it counts.
    ("reference_not_passed", "nodes[5].spec.attestation", |p| {
        p["edges"][6]["to"] = "quorum".into()
    }),
];

fn earns(cases: &[Case], found: impl Fn(&Report) -> Vec<(String, String)>) {
    let before = found(&report(&reference()));
    for (code, path, change) in cases {
        let here = |f: &[(String, String)]| f.iter().any(|(c, p)| c == code && p == path);
        assert!(!here(&before), "{code} at {path} on the unchanged plan");
        let mut p = reference();
        change(&mut p);
        let after = found(&report(&p));
        assert!(here(&after), "{code} at {path}: {after:?}");
    }
}

#[test]
fn each_change_is_refused_with_its_code_at_its_place() {
    assert!(report(&reference()).ok);
    earns(REFUSED, |r| {
        let pair = |i: &gf_model::validate::Issue| (i.code.clone(), i.path.clone());
        r.errors.iter().map(pair).collect()
    });
}

/// The semantics 2 plans the cases above break are valid before the break, and a duress notice
/// needs no quorum.
#[test]
fn the_semantics_2_plans_are_valid_before_each_change() {
    let notice = |p: &mut Value| {
        duress_to(p, "help");
        spec(p, HELP)["effect"] =
            json!({"type": "safety_notice", "recipients": ["rcpt.editor"], "reason": "duress"});
        spec(p, HELP)["hold"] = "0m".into();
    };
    for change in [v2, duress, notice] {
        let mut p = reference();
        change(&mut p);
        let (plan, r) = parse_and_validate(&p.to_string());
        assert!(r.ok, "{:?}", r.errors);
        // Written back, the plan keeps every field, and its digest covers them.
        let plan = plan.unwrap();
        let mut back = serde_json::to_value(&plan).unwrap();
        assert_eq!(back["semantics"], 2);
        assert_eq!(report(&back).digest, r.digest);
        back.as_object_mut().unwrap().remove("semantics");
        assert_ne!(report(&back).digest, r.digest);
    }
}

/// What the first pull request on these semantics also had and this one leaves out is an unknown
/// field, not a field without effect: a plan that uses one is refused whole.
#[test]
fn what_is_not_built_is_an_unknown_field() {
    for (node, key, value) in [
        (HELP, "fallback", json!({"recipients": ["rcpt.editor"]})),
        (HELP, "publication", json!({})),
    ] {
        let mut p = reference();
        duress(&mut p);
        spec(&mut p, node)[key] = value;
        assert_eq!(report(&p).errors[0].code, "schema", "{key}");
    }
    let mut p = reference();
    duress(&mut p);
    spec(&mut p, HELP)["effect"] =
        json!({"type": "safety_notice", "recipients": ["rcpt.editor"], "reason": "unverified"});
    assert_eq!(report(&p).errors[0].code, "schema");
    // A window without a duress reply leaves the field out, under either semantics: no digest would
    // tell that `false` was written.
    for change in [|_: &mut Value| (), v2] {
        let mut p = reference();
        change(&mut p);
        spec(&mut p, WINDOW)["duress"] = false.into();
        assert_eq!(report(&p).errors[0].code, "schema");
    }
}

/// A copy of a window that nothing leads to waits for nobody: the plan stays valid, and the
/// challenge keeps the expiry of the window in use.
#[test]
fn a_loose_copy_of_a_window_shares_no_challenge() {
    let mut p = reference();
    let mut copy = p["nodes"][WINDOW].clone();
    copy["id"] = "window-2".into();
    copy["spec"]["duration"] = "1d".into();
    p["nodes"].as_array_mut().unwrap().insert(0, copy);
    // As the editor copies a step: with the connections that follow it.
    for mut e in p["edges"].as_array().unwrap().clone() {
        if e["from"] == "window" {
            e["from"] = "window-2".into();
            push(&mut p["edges"], e);
        }
    }
    let (plan, r) = parse_and_validate(&p.to_string());
    assert!(r.ok, "{:?}", r.errors);
    let plan = plan.unwrap();
    assert_eq!(plan.window_of("challenge").unwrap().0.id, "window");
    assert!(plan.window_of("review").is_none());
}

#[test]
fn each_risk_is_warned_about_with_its_code_at_its_place() {
    earns(WARNED, |r| {
        let pair = |i: &gf_model::validate::Issue| (i.code.clone(), i.path.clone());
        r.warnings.iter().map(pair).collect()
    });
}

/// The warning of a single stop channel is gone with a second one the person signs on, and never
/// comes where silence hands nothing over or under semantics 1.
#[test]
fn one_channel_to_stop_on_is_warned_of_only_where_it_matters() {
    let warned = |change: fn(&mut Value)| {
        let mut p = reference();
        change(&mut p);
        let of = report(&p).warnings;
        of.iter().any(|w| w.code == "single_stop_channel")
    };
    assert!(warned(v2) && !warned(|_| {}));
    assert!(!warned(|p| {
        v2(p);
        let mut second = (p["channels"].as_array().unwrap().iter())
            .find(|c| c["id"] == "ch.git")
            .unwrap()
            .clone();
        second["id"] = "ch.git2".into();
        push(&mut p["channels"], second);
        push(&mut spec(p, CHALLENGE)["channels"], "ch.git2".into());
    }));
    assert!(!warned(|p| {
        v2(p);
        (p["edges"].as_array_mut().unwrap().iter_mut())
            .filter(|e| e["from"] == "window" && e["on"] == "elapsed")
            .for_each(|e| e["to"] = "missed".into());
    }));
}

/// One broken link of a revision: its code, its place, the change, and whether it is signed again.
type Broken = (&'static str, &'static str, fn(&mut Value), bool);

/// What makes a revision no successor of the plan it says it replaces: `(code, the place, the
/// change to an honest successor, whether the key it replaces signs it again)`.
const REVISED: &[Broken] = &[
    (
        "revision_other_plan",
        "id",
        |p| p["id"] = "another".into(),
        true,
    ),
    (
        "revision_parent_mismatch",
        "parent_digest",
        |p| {
            p.as_object_mut().unwrap().remove("parent_digest");
        },
        true,
    ),
    (
        "revision_not_next",
        "revision",
        |p| p["revision"] = 3.into(),
        true,
    ),
    (
        "semantics_downgrade",
        "semantics",
        |p| p["semantics"] = 1.into(),
        true,
    ),
    (
        "revision_not_signed_by_parent",
        "authorization",
        |p| p["title"] = "Another title".into(),
        false,
    ),
];

#[test]
fn a_revision_is_refused_for_each_broken_link() {
    let plan = |p: Value| serde_json::from_value::<gf_model::Plan>(p).unwrap();
    let sign = |p: Value| authorize(plan(p), &test_signing_key("key.principal"));
    let mut first = reference();
    v2(&mut first);
    let first = sign(first);
    let mut next = serde_json::to_value(&first).unwrap();
    next["revision"] = 2.into();
    next["parent_digest"] = plan_digest(&first).into();
    let next = serde_json::to_value(sign(next)).unwrap();
    assert!(validate_revision(&first, &plan(next.clone())).is_empty());
    for (code, path, change, again) in REVISED {
        let mut p = next.clone();
        change(&mut p);
        let p = if *again { sign(p) } else { plan(p) };
        let found = validate_revision(&first, &p);
        let found: Vec<(&str, &str)> = (found.iter())
            .map(|i| (i.code.as_str(), i.path.as_str()))
            .collect();
        assert_eq!(found, [(*code, *path)]);
    }
}

/// What is refused before there is a plan to validate.
const UNREAD: [&str; 3] = ["too_large", "malformed_json", "schema"];

#[test]
fn a_text_that_is_no_plan_is_refused_whole() {
    let mut unknown = reference();
    unknown["note"] = "a field the format does not know".into();
    for (code, text) in
        UNREAD
            .into_iter()
            .zip([" ".repeat(256 * 1024 + 1), "{".into(), unknown.to_string()])
    {
        let (plan, r) = parse_and_validate(&text);
        assert!(plan.is_none() && !r.ok && r.digest.is_none());
        assert_eq!(r.errors[0].code, code);
    }
}

#[test]
fn an_authorization_is_missing_valid_or_invalid_for_a_reason() {
    let because = |change: fn(&mut Value)| {
        let mut p = reference();
        change(&mut p);
        // Signed for this very plan, so only the reason asked about is left.
        let plan = parse_and_validate(&p.to_string()).0.unwrap();
        if p["authorization"]["digest"] != "stale" {
            p["authorization"]["digest"] = plan_digest(&plan).into();
        }
        match report(&p).authorization {
            AuthState::Invalid { reason } => reason,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(report(&reference()).authorization, AuthState::Valid);
    let mut unsigned = reference();
    unsigned.as_object_mut().unwrap().remove("authorization");
    assert_eq!(report(&unsigned).authorization, AuthState::Missing);
    assert!(because(|p| p["authorization"]["digest"] = "stale".into()).starts_with("stale"));
    assert!(
        because(|p| p["authorization"]["verifier"] = "friend.ana".into())
            .starts_with("signed by a verifier other")
    );
    let nobody = because(|p| {
        p["principal"]["verifier"] = "nobody".into();
        p["authorization"]["verifier"] = "nobody".into();
    });
    assert_eq!(nobody, "unknown verifier");
    assert_eq!(
        because(|p| p["title"] = "Another".into()),
        "signature_mismatch"
    );
}

#[test]
fn no_code_of_the_validator_is_without_its_case() {
    let source = include_str!("../src/validate.rs");
    let mut codes = BTreeSet::new();
    for made in ["issue(", "some(("] {
        for (at, _) in source.match_indices(made) {
            let rest = source[at + made.len()..].trim_start();
            codes.extend(rest.strip_prefix('"').and_then(|r| r.split('"').next()));
        }
    }
    assert!(codes.len() > 60, "{codes:?}");
    let cases: BTreeSet<&str> = REFUSED.iter().chain(WARNED).map(|c| c.0).collect();
    let revised: BTreeSet<&str> = REVISED.iter().map(|c| c.0).collect();
    let proofs = include_str!("proofs_validate.rs");
    let missing: Vec<&&str> = codes
        .iter()
        .filter(|c| !cases.contains(**c) && !UNREAD.contains(c) && !revised.contains(**c))
        .filter(|c| !proofs.contains(&format!("\"{c}\"")))
        .collect();
    assert!(missing.is_empty(), "no plan earns {missing:?}");
}

#[test]
fn a_plan_whose_time_cannot_be_read_promises_no_soonest_effect() {
    let soonest = |change: fn(&mut Value)| {
        let mut p = reference();
        change(&mut p);
        let plan: gf_model::Plan = serde_json::from_value(p).unwrap();
        gf_model::soonest::soonest(&plan).len()
    };
    assert_eq!(soonest(|_| ()), 1);
    assert_eq!(
        soonest(|p| drop(p["nodes"].as_array_mut().unwrap().remove(0))),
        0
    );
    assert_eq!(
        soonest(|p| spec(p, WINDOW)["duration"] = "a week".into()),
        0
    );
}
