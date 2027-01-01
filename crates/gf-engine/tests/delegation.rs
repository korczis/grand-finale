//! Effects for delegation, controlled access and state change (I0302): granting access, handing
//! over ownership and making a resource public. Each is class C or D by its type, never by a
//! label; each is guarded like a release (S1 statically, R1 at runtime) and unreachable from a
//! safety trigger; each says whom it reaches, for what purpose and whether it can be taken back.
//! The plans that existed before keep their digests and traces (`fixtures.rs` pins them).

use gf_engine::eval::{evaluate_with, Trace};
use gf_engine::sim::{parse_scenario, run};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::describe::describe;
use gf_model::graph::sub;
use gf_model::time::{format_instant, parse_instant, DAY};
use gf_model::validate::{
    authorize, parse_and_validate, path_refusal, plan_digest, validate, AuthState, Report,
};
use gf_model::*;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn journalist() -> Plan {
    let text = std::fs::read_to_string(root().join("fixtures/plans/journalist.plan.json")).unwrap();
    let (p, r) = parse_and_validate(&text);
    assert!(r.ok, "{:?}", r.errors);
    p.unwrap()
}

fn grant() -> Effect {
    Effect::GrantAccess {
        resource: "repo.archive".into(),
        recipients: vec!["rcpt.editor".into()],
        access: Access::Write,
        purpose: "keep the archive maintained".into(),
    }
}

fn transfer() -> Effect {
    Effect::TransferOwnership {
        resource: "domain.site".into(),
        recipients: vec!["rcpt.lawyer".into()],
        purpose: "the domain passes to the estate".into(),
    }
}

fn make_public() -> Effect {
    Effect::ChangeState {
        resource: "repo.archive".into(),
        change: StateChange::MakePublic,
        purpose: "the work stays open to everyone".into(),
    }
}

/// The three new effects, with the intent kind each yields.
fn effects() -> [(Effect, &'static str); 3] {
    [
        (grant(), "simulated_grant_access"),
        (transfer(), "simulated_transfer_ownership"),
        (make_public(), "simulated_state_change"),
    ]
}

/// The journalist plan with its release replaced by `effect`.
fn with(effect: &Effect) -> Plan {
    let mut p = journalist();
    for n in &mut p.nodes {
        if let NodeSpec::Action { effect: e, .. } = &mut n.spec {
            *e = effect.clone();
        }
    }
    p
}

fn edge(p: &mut Plan, from: &str, on: &str, to: &str) {
    p.edges.retain(|e| !(e.from == from && e.on == on));
    p.edges.push(Edge {
        from: from.into(),
        to: to.into(),
        on: on.into(),
    });
}

fn codes(p: &Plan) -> Vec<String> {
    validate(p).errors.into_iter().map(|e| e.code).collect()
}

fn bypassed(p: &Plan) -> Report {
    let mut r = validate(p);
    r.ok = true;
    r.errors.clear();
    r.authorization = AuthState::Valid;
    r
}

fn open() -> i64 {
    parse_instant("2027-01-04T09:00:00Z").unwrap()
}

fn entry(seq: u64, at: i64, evidence: Evidence) -> LogEntry {
    LogEntry {
        seq,
        at: format_instant(at),
        source: "simulator".into(),
        evidence,
    }
}

fn rules(t: &Trace) -> Vec<&str> {
    t.events.iter().map(|e| e.rule.as_str()).collect()
}

fn none_of_them(t: &Trace) {
    for i in &t.intents {
        assert!(
            effects().iter().all(|(_, kind)| i.kind != *kind),
            "{:?}",
            t.intents
        );
    }
}

#[test]
fn each_new_effect_is_class_c_or_d_by_its_type() {
    let classes: Vec<_> = effects().iter().map(|(e, _)| e.class()).collect();
    assert_eq!(
        classes,
        [
            EffectClass::SensitiveRelease,
            EffectClass::SensitiveRelease,
            EffectClass::PublicDisclosure
        ]
    );
    for (e, kind) in effects() {
        assert!(e.class().guarded(), "{e:?}");
        assert_eq!(e.intent_kind(), kind);
        assert!(e.purpose().is_some_and(|p| !p.is_empty()), "{e:?}");
        assert!(e.resource().is_some(), "{e:?}");
    }
    // Who it reaches: named people for C, everyone (no names) for D.
    assert_eq!(grant().recipients(), ["rcpt.editor".to_string()]);
    assert_eq!(transfer().recipients(), ["rcpt.lawyer".to_string()]);
    assert!(make_public().recipients().is_empty());
    // Whether it can be taken back: only an access can.
    assert_eq!(grant().reversibility(), Reversibility::Revocable);
    assert_eq!(transfer().reversibility(), Reversibility::Irreversible);
    assert_eq!(make_public().reversibility(), Reversibility::Irreversible);
    // The effects that existed before are unchanged and irreversible.
    let older = [
        Effect::SimulatedRelease {
            document: "doc.dossier".into(),
            recipients: vec!["rcpt.editor".into()],
        },
        Effect::SimulatedNotify {
            recipients: vec!["rcpt.editor".into()],
            message: "m".into(),
        },
        Effect::SimulatedPublish {
            document: "doc.dossier".into(),
        },
        Effect::SafetyNotice {
            recipients: vec!["rcpt.editor".into()],
            reason: NoticeReason::Sos,
        },
    ];
    let kinds: Vec<_> = older.iter().map(Effect::intent_kind).collect();
    assert_eq!(
        kinds,
        [
            "simulated_release",
            "simulated_notify",
            "simulated_publish",
            "simulated_safety_notice"
        ]
    );
    for e in &older {
        assert_eq!(e.reversibility(), Reversibility::Irreversible);
        assert_eq!((e.resource(), e.purpose()), (None, None));
    }
    let named: Vec<usize> = older.iter().map(|e| e.recipients().len()).collect();
    assert_eq!(named, [1, 1, 0, 1]);
}

#[test]
fn the_class_cannot_be_declared_by_the_plan() {
    // The plan's JSON has no field for a class or a reversibility: either is refused.
    for extra in [
        r#""class":"safety_notice""#,
        r#""reversibility":"revocable""#,
    ] {
        let json = format!(
            r#"{{"type":"transfer_ownership","resource":"domain.site","recipients":["rcpt.lawyer"],"purpose":"p",{extra}}}"#
        );
        assert!(serde_json::from_str::<Effect>(&json).is_err(), "{extra}");
    }
    let json = r#"{"type":"grant_access","resource":"repo.archive","recipients":["rcpt.editor"],"access":"admin","purpose":"p"}"#;
    let e: Effect = serde_json::from_str(json).unwrap();
    assert_eq!(e.class(), EffectClass::SensitiveRelease);
    assert_eq!(serde_json::to_string(&e).unwrap(), json);
    let json =
        r#"{"type":"change_state","resource":"repo.archive","change":"make_public","purpose":"p"}"#;
    let e: Effect = serde_json::from_str(json).unwrap();
    assert_eq!(e.class(), EffectClass::PublicDisclosure);
    for (a, word) in [
        (Access::Read, "\"read\""),
        (Access::Write, "\"write\""),
        (Access::Admin, "\"admin\""),
    ] {
        assert_eq!(serde_json::to_string(&a).unwrap(), word);
    }
}

#[test]
fn a_valid_plan_with_each_effect_validates_and_infers_its_capability() {
    for (e, kind) in effects() {
        let p = authorize(with(&e), &test_signing_key("key.principal"));
        let r = validate(&p);
        assert!(r.ok, "{kind}: {:?}", r.errors);
        assert!(
            r.inferred.capabilities.contains(&format!("effect.{kind}")),
            "{kind}"
        );
    }
}

#[test]
fn the_validator_refuses_a_bad_resource_purpose_or_recipient() {
    let bad = |e: Effect| codes(&with(&e));
    for resource in ["", "Repo", "repo/archive"] {
        let e = Effect::GrantAccess {
            resource: resource.into(),
            recipients: vec!["rcpt.editor".into()],
            access: Access::Read,
            purpose: "p".into(),
        };
        assert!(bad(e).contains(&"bad_resource".to_string()), "{resource:?}");
    }
    for purpose in [String::new(), "x".repeat(10_000)] {
        let e = Effect::ChangeState {
            resource: "repo.archive".into(),
            change: StateChange::MakePublic,
            purpose,
        };
        assert!(bad(e).contains(&"bad_effect_purpose".to_string()));
    }
    let e = Effect::TransferOwnership {
        resource: "domain.site".into(),
        recipients: vec![],
        purpose: "p".into(),
    };
    assert!(bad(e).contains(&"no_recipients".to_string()));
    let e = Effect::TransferOwnership {
        resource: "domain.site".into(),
        recipients: vec!["rcpt.nobody".into()],
        purpose: "p".into(),
    };
    assert!(bad(e).contains(&"unknown_recipient".to_string()));
    // Ownership has exactly one next owner: two, or one named twice, are refused as such.
    let hand_over = |to: &[&str]| {
        bad(Effect::TransferOwnership {
            resource: "domain.site".into(),
            recipients: to.iter().map(|r| r.to_string()).collect(),
            purpose: "p".into(),
        })
    };
    assert_eq!(hand_over(&["rcpt.lawyer"]), Vec::<String>::new());
    for two in [
        ["rcpt.lawyer", "rcpt.editor"],
        ["rcpt.lawyer", "rcpt.lawyer"],
    ] {
        assert_eq!(hand_over(&two), ["many_successors"], "{two:?}");
    }
    // An access may go to several people.
    let mut e = grant();
    if let Effect::GrantAccess { recipients, .. } = &mut e {
        recipients.push("rcpt.lawyer".into());
    }
    assert_eq!(bad(e), Vec::<String>::new());
    // Guarded: a hold shorter than an hour is refused, as for a release.
    let mut p = with(&grant());
    for n in &mut p.nodes {
        if let NodeSpec::Action { hold, .. } = &mut n.spec {
            *hold = "30m".into();
        }
    }
    assert!(!validate(&p).ok, "{:?}", codes(&p));
}

fn sos(p: &Plan, seq: u64, at: i64) -> LogEntry {
    let st = sos_statement(&plan_digest(p), 0);
    entry(
        seq,
        at,
        Evidence::Sos {
            cycle: 0,
            signature: sign_statement(&test_signing_key("key.principal"), &st),
        },
    )
}

#[test]
fn an_sos_never_grants_transfers_or_publishes() {
    for (e, _) in effects() {
        let mut p = with(&e);
        edge(&mut p, "window", "sos", "release");
        assert!(
            codes(&p).contains(&"class_boundary".to_string()),
            "{:?}",
            codes(&p)
        );
        let t = evaluate_with(
            &p,
            &bypassed(&p),
            &[sos(&p, 0, open() + 7200)],
            open() + 2 * DAY,
        );
        assert!(
            rules(&t).contains(&"invariant.class_boundary"),
            "{:?}",
            rules(&t)
        );
        none_of_them(&t);
        assert_eq!(t.status.state, "paused");
    }
}

#[test]
fn a_missed_check_in_without_the_quorum_never_grants_transfers_or_publishes() {
    for (e, _) in effects() {
        let mut p = with(&e);
        edge(&mut p, "window", "elapsed", "release");
        assert!(
            codes(&p).contains(&"unsafe_path".to_string()),
            "{:?}",
            codes(&p)
        );
        let healthy: Vec<_> = ["ch.email", "ch.sms", "ch.git"]
            .iter()
            .enumerate()
            .map(|(i, c)| {
                entry(
                    i as u64,
                    open() + 7 * DAY,
                    Evidence::ChannelHealth {
                        channel: c.to_string(),
                        from: "2027-01-04T09:00:00Z".into(),
                        to: "2027-01-11T09:00:00Z".into(),
                        status: HealthStatus::Healthy,
                        complete: true,
                    },
                )
            })
            .collect();
        let t = evaluate_with(&p, &bypassed(&p), &healthy, open() + 8 * DAY);
        assert!(rules(&t).contains(&"invariant.r1"), "{:?}", rules(&t));
        none_of_them(&t);
    }
}

#[test]
fn the_full_path_yields_one_intent_naming_its_recipients() {
    let text =
        std::fs::read_to_string(root().join("fixtures/scenarios/silent-release.scenario.json"))
            .unwrap();
    let scenario = parse_scenario(&text).unwrap();
    for (e, kind) in effects() {
        let p = authorize(with(&e), &test_signing_key("key.principal"));
        let r = run(&p, &scenario);
        let found: Vec<_> = r.trace.intents.iter().filter(|i| i.kind == kind).collect();
        assert_eq!(found.len(), 1, "{kind}: {:?}", r.trace.intents);
        assert_eq!(found[0].recipients, e.recipients(), "{kind}");
        assert_eq!(found[0].document, None, "{kind}");
        assert!(
            rules(&r.trace).contains(&format!("effect.{kind}").as_str()),
            "{kind}"
        );
        assert_eq!(r.trace.status.state, "effected", "{kind}");
    }
}

#[test]
fn each_effect_is_said_and_drawn() {
    // The words are the ones the site, the browser and the command line read, in both languages.
    for lang in ["cs", "en"] {
        let file = root().join(format!("site/static/gen/words.{lang}.json"));
        let dictionary: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let words = |key: &str| {
            dictionary
                .get(key)
                .unwrap_or_else(|| panic!("{lang}: no words for {key}"))
                .clone()
        };
        let level = |to: Access| {
            let mut e = grant();
            if let Effect::GrantAccess { access, .. } = &mut e {
                *access = to;
            }
            e
        };
        let mut sentences = std::collections::BTreeSet::new();
        for (e, word, own) in [
            (level(Access::Read), "grant_access", "grant_access_read"),
            (level(Access::Write), "grant_access", "grant_access_write"),
            (level(Access::Admin), "grant_access", "grant_access_admin"),
            (transfer(), "transfer_ownership", "transfer_ownership"),
            (make_public(), "make_public", "make_public"),
        ] {
            let p = with(&e);
            let described = describe(&p, &validate(&p), &words);
            let lines: Vec<&str> = described["sections"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["lines"].as_array().unwrap())
                .map(|l| l["text"].as_str().unwrap())
                .collect();
            let said = lines.join("\n");
            // The effect in its own sentence, and what follows the friends' quorum.
            let own = words(&format!("say_{own}"));
            let end = own.rsplit('}').next().unwrap().to_string();
            let (resource, purpose) = (e.resource().unwrap(), e.purpose().unwrap());
            let line = lines
                .iter()
                .find(|l| l.contains(resource) && l.contains(purpose) && l.ends_with(&end));
            let line = line.unwrap_or_else(|| panic!("{lang} {word}: {said}"));
            assert!(sentences.insert(line.to_string()), "said twice: {line}");
            let then = words(&format!("say_then_{word}"));
            assert!(said.contains(&then), "{lang} {then}: {said}");
            let action = p.node("release").unwrap();
            let drawn = sub(&action.spec, &p, &words);
            let to = if e.recipients().is_empty() {
                words("graph_sub_public")
            } else {
                words("unit_recipient").split('|').next().unwrap().into()
            };
            assert!(drawn.contains(&to), "{lang} {to}: {drawn}");
        }
        // A resource under a document's id is still named by its id, never by the document's label.
        let document = journalist().documents[0].clone();
        let mut e = transfer();
        if let Effect::TransferOwnership { resource, .. } = &mut e {
            *resource = document.id.clone();
        }
        let p = with(&e);
        let said = describe(&p, &validate(&p), &words)["sections"].to_string();
        assert!(said.contains(&document.id), "{lang}: {said}");
        assert!(!said.contains(&document.label), "{lang}: {said}");
    }
}

/// `path_refusal` is the function `formal/GrandFinale/GrandFinale/Effects.lean` models as
/// `pathRefusal`: over all sixteen paths, each new effect is refused through an SOS, refused
/// without the full path, and allowed only on it, as `delegation_unreachable_from_sos` and
/// `delegation_needs_the_full_path` prove.
#[test]
fn path_refusal_is_what_the_lean_model_proves() {
    for (e, _) in effects() {
        for flags in 0u8..16 {
            let (elapsed, met, unknown, sos) = (
                flags & 1 != 0,
                flags & 2 != 0,
                flags & 4 != 0,
                flags & 8 != 0,
            );
            let want = if sos {
                Some("class_boundary")
            } else if !elapsed || !met || unknown {
                Some("unsafe_path")
            } else {
                None
            };
            assert_eq!(path_refusal(&e, flags).map(|r| r.0), want, "{e:?} {flags}");
        }
    }
}
