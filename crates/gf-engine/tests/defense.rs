//! Plan semantics 2 (ADR 0019): the duress reply, pinned content and recipients, the publication
//! policy of class D, the guarded stand-down, revocation and delivery states. Each test names the
//! rule it holds; the plans are the journalist fixture under semantics 2 with one change each.

use gf_engine::adapters::{apply_intents, MemoryStore, OutboxSink, Store};
use gf_engine::eval::{derive_nonce, evaluate, evaluate_with, Trace};
use gf_engine::sim::{run, Act, Delivery, Scenario, SimEvent, SCENARIO_SCHEMA};
use gf_model::canonical::sha256_tagged;
use gf_model::crypto::{response_code, test_signing_key};
use gf_model::time::{format_instant, format_span, parse_instant, DAY, MINUTE};
use gf_model::validate::{authorize, parse_and_validate, validate, AuthState, Report};
use gf_model::*;
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(id: &str) -> Plan {
    let text =
        std::fs::read_to_string(root().join(format!("fixtures/plans/{id}.plan.json"))).unwrap();
    let (p, r) = parse_and_validate(&text);
    assert!(r.ok, "{id}: {:?}", r.errors);
    p.unwrap()
}

fn manifest(doc: &str) -> String {
    sha256_tagged(format!("synthetic manifest of {doc}").as_bytes())
}

fn sign(p: Plan) -> Plan {
    let p = authorize(p, &test_signing_key("key.principal"));
    let r = validate(&p);
    assert!(r.ok, "{}: {:?}", p.id, r.errors);
    assert_eq!(r.authorization, AuthState::Valid);
    p
}

/// The journalist plan under semantics 2, every document pinned, still unsigned.
fn v2() -> Plan {
    let mut p = fixture("journalist");
    p.semantics = Some(2);
    for d in &mut p.documents {
        d.manifest_digest = Some(manifest(&d.id));
    }
    p
}

fn node_mut<'a>(p: &'a mut Plan, id: &str) -> &'a mut NodeSpec {
    &mut p.nodes.iter_mut().find(|n| n.id == id).unwrap().spec
}

fn coordination(p: &Plan) -> Coordination {
    match &p.node("release").unwrap().spec {
        NodeSpec::Action { coordination, .. } => coordination.clone(),
        _ => unreachable!(),
    }
}

fn action(p: &Plan, id: &str, effect: Effect, stand_down: Option<StandDown>) -> Node {
    // a class A notice is time-bounded: no hold
    let hold = if effect.class().guarded() {
        "24h"
    } else {
        "0m"
    };
    Node {
        id: id.into(),
        label: "Defensive action".into(),
        spec: NodeSpec::Action {
            effect,
            coordination: coordination(p),
            hold: hold.into(),
            stand_down,
            publication: None,
            fallback: None,
        },
        ui: None,
    }
}

fn edge(from: &str, on: &str, to: &str) -> Edge {
    Edge {
        from: from.into(),
        to: to.into(),
        on: on.into(),
    }
}

fn set_duress(p: &mut Plan) {
    if let NodeSpec::Window { duress, .. } = node_mut(p, "window") {
        *duress = true;
    }
}

fn to_lawyer() -> Effect {
    Effect::SimulatedRelease {
        document: "doc.dossier".into(),
        recipients: vec!["rcpt.lawyer".into()],
    }
}

/// The journalist plan with a duress reply on its window that leads to `help`.
fn duress_plan(effect: Effect, stand_down: Option<StandDown>) -> Plan {
    let mut p = v2();
    set_duress(&mut p);
    let help = action(&p, "help", effect, stand_down);
    p.nodes.push(help);
    p.edges.push(edge("window", "duress", "help"));
    p
}

fn corroborated() -> StandDown {
    StandDown::Corroborated {
        friends: vec!["friend.ana".into(), "friend.ben".into()],
        threshold: 2,
    }
}

fn at(after: &str, act: Act) -> SimEvent {
    SimEvent {
        cycle: 0,
        after: after.into(),
        act,
        repeat: 1,
    }
}

fn duress(after: &str, channel: &str, tamper: Option<&str>) -> SimEvent {
    at(
        after,
        Act::Duress {
            channel: channel.into(),
            tamper: tamper.map(String::from),
        },
    )
}

fn cancel(after: &str) -> SimEvent {
    at(
        after,
        Act::Cancel {
            of_cycle: None,
            tamper: None,
        },
    )
}

fn corroborate(after: &str, friend: &str, tamper: Option<&str>) -> SimEvent {
    at(
        after,
        Act::Corroborate {
            friend: friend.into(),
            tamper: tamper.map(String::from),
        },
    )
}

fn scenario(plan: &Plan, until: &str, events: Vec<SimEvent>) -> Scenario {
    Scenario {
        schema: SCENARIO_SCHEMA.into(),
        id: "test".into(),
        title: "test".into(),
        summary: "test".into(),
        plan: plan.id.clone(),
        until: until.into(),
        events,
        coordinators: Default::default(),
        delivery: None,
        expect: None,
    }
}

/// Every healthy channel for the whole window, the two no-contact attestations of the
/// silent-release fixture: the full S1 path to `release`.
fn silent(more: Vec<SimEvent>) -> Vec<SimEvent> {
    let mut v: Vec<SimEvent> = ["ch.email", "ch.sms", "ch.git"]
        .into_iter()
        .map(|c| {
            at(
                "0h",
                Act::Health {
                    channel: c.into(),
                    span: "7d".into(),
                    status: HealthStatus::Healthy,
                    complete: true,
                    received: None,
                },
            )
        })
        .collect();
    for (after, friend) in [("8d", "friend.ana"), ("8d6h", "friend.ben")] {
        v.push(at(
            after,
            Act::Attest {
                friend: friend.into(),
                observation: Observation::NoContact,
                tamper: None,
            },
        ));
    }
    v.extend(more);
    v
}

fn rules(t: &Trace) -> Vec<&str> {
    t.events.iter().map(|e| e.rule.as_str()).collect()
}

fn has(t: &Trace, rule: &str) -> bool {
    t.events.iter().any(|e| e.rule == rule)
}

fn effects(t: &Trace) -> Vec<&str> {
    const REQUESTS: [&str; 2] = ["simulated_challenge", "simulated_escalation_notice"];
    let given = t.intents.iter().map(|i| i.kind.as_str());
    given.filter(|k| !REQUESTS.contains(k)).collect()
}

fn errors(p: &Plan) -> Vec<String> {
    validate(p).errors.into_iter().map(|e| e.code).collect()
}

// ---------------------------------------------------------------------------------------------
// 1. Versioned semantics

/// Every field ADR 0019 adds is refused under semantics 1, and an unknown semantics is refused.
#[test]
fn semantics_1_refuses_every_semantics_2_field() {
    let base = fixture("journalist");
    type Change = Box<dyn Fn(&mut Plan)>;
    let changes: Vec<(&str, Change)> = vec![
        (
            "revocation",
            Box::new(|p| p.revocation = Some(RevocationPolicy::Required)),
        ),
        (
            "documents[0].manifest_digest",
            Box::new(|p| p.documents[0].manifest_digest = Some(manifest("doc.dossier"))),
        ),
        ("spec.duress", Box::new(set_duress)),
        (
            "spec.stand_down",
            Box::new(|p| {
                if let NodeSpec::Action { stand_down, .. } = node_mut(p, "release") {
                    *stand_down = Some(StandDown::Plain);
                }
            }),
        ),
        (
            "spec.fallback",
            Box::new(|p| {
                if let NodeSpec::Action { fallback, .. } = node_mut(p, "release") {
                    *fallback = Some(Fallback {
                        document: Some("doc.dossier".into()),
                        recipients: vec!["rcpt.lawyer".into()],
                    });
                }
            }),
        ),
        (
            "spec.publication",
            Box::new(|p| {
                if let NodeSpec::Action { publication, .. } = node_mut(p, "release") {
                    *publication = Some(Publication {
                        content_digest: manifest("doc.dossier"),
                        preview: "doc.dossier".into(),
                        decisive_after: "2d".into(),
                        withdraw: Withdraw::StandDown,
                    });
                }
            }),
        ),
        (
            "spec.effect.reason",
            Box::new(|p| {
                if let NodeSpec::Action { effect, .. } = node_mut(p, "release") {
                    *effect = Effect::SafetyNotice {
                        recipients: vec!["rcpt.lawyer".into()],
                        reason: NoticeReason::Duress,
                    };
                }
            }),
        ),
    ];
    for (path, change) in &changes {
        let mut p = base.clone();
        change(&mut p);
        let r = validate(&p);
        assert!(
            r.errors
                .iter()
                .any(|e| e.code == "needs_semantics_2" && e.path.ends_with(path)),
            "{path}: {:?}",
            r.errors
        );
        // the same change is not refused for its semantics under semantics 2
        p.semantics = Some(2);
        assert!(
            validate(&p)
                .errors
                .iter()
                .all(|e| e.code != "needs_semantics_2"),
            "{path}"
        );
    }
    let mut p = base.clone();
    p.semantics = Some(3);
    assert!(errors(&p).contains(&"bad_semantics".to_string()));
    p.semantics = Some(1);
    assert!(validate(&p).ok, "semantics 1 written out is semantics 1");
    // absent semantics is not serialized: the digest of a plan that does not declare it is the
    // digest it always had (the pinned digests in fixtures.rs hold the rest)
    assert!(!serde_json::to_string(&base).unwrap().contains("semantics"));
}

/// Evidence only semantics 2 reads is recorded and changes nothing under semantics 1.
#[test]
fn semantics_1_ignores_revocations_and_delivery_reports() {
    let p = fixture("journalist");
    let revoke = at(
        "1h",
        Act::Revoke {
            verifier: "friend.ana".into(),
            by: None,
            tamper: None,
        },
    );
    let r = run(&p, &scenario(&p, "12d", silent(vec![revoke])));
    assert!(has(&r.trace, "evidence.ignored.needs_semantics_2"));
    assert!(!has(&r.trace, "revocation.accepted"));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    let mut s = scenario(&p, "12d", silent(vec![]));
    s.delivery = Some(Delivery::Failed);
    let r = run(&p, &s);
    assert!(has(&r.trace, "evidence.ignored.needs_semantics_2"));
    assert!(!has(&r.trace, "effect.delivery_failed"));
}

// ---------------------------------------------------------------------------------------------
// 2. Duress reply

/// A duress reply on a code channel and on a signature channel takes the window's `duress` edge,
/// and the class C effect to the named lawyer follows after coordination and the hold.
#[test]
fn a_duress_reply_takes_the_duress_edge_on_code_and_signature_channels() {
    let p = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
    for channel in ["ch.email", "ch.sms", "ch.git"] {
        let r = run(&p, &scenario(&p, "4d", vec![duress("1d", channel, None)]));
        let rs = rules(&r.trace);
        assert!(rs.contains(&"evidence.accepted.duress_reply"), "{channel}");
        assert!(rs.contains(&"window.duress"), "{channel}");
        assert!(rs.contains(&"coordination.agreed"), "{channel}");
        assert!(!rs.contains(&"window.confirmed"), "{channel}");
        assert_eq!(r.trace.status.state, "effected", "{channel}");
        let given: Vec<_> = r
            .trace
            .intents
            .iter()
            .filter(|i| i.node == "help")
            .collect();
        assert_eq!(given.len(), 1);
        assert_eq!(given[0].recipients, ["rcpt.lawyer"]);
        let path: Vec<&str> = r.trace.cycles[0]
            .path
            .iter()
            .map(|s| s.outcome.as_str())
            .collect();
        assert_eq!(path, ["due", "issued", "duress", "effected"]);
    }
}

/// The same binding checks as a confirmation refuse a duress reply: another cycle, nonce,
/// purpose, expiry, plan revision, key or proof, an unchallenged channel, and a replay.
#[test]
fn a_duress_reply_is_refused_like_a_confirmation() {
    let p = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
    let cases = [
        ("ch.email", "wrong_nonce", "wrong_nonce"),
        ("ch.email", "wrong_purpose", "wrong_purpose"),
        ("ch.email", "wrong_expiry", "wrong_expiry"),
        ("ch.email", "wrong_digest", "bad_code"),
        ("ch.email", "bad_proof", "bad_code"),
        ("ch.email", "wrong_cycle", "wrong_cycle"),
        ("ch.git", "wrong_key", "signature_mismatch"),
        ("ch.git", "wrong_digest", "signature_mismatch"),
        ("ch.git", "bad_proof", "signature_mismatch"),
    ];
    for (channel, tamper, code) in cases {
        let r = run(
            &p,
            &scenario(&p, "8d", vec![duress("1d", channel, Some(tamper))]),
        );
        let rule = format!("evidence.rejected.{code}");
        assert!(
            has(&r.trace, &rule),
            "{channel} {tamper}: {:?}",
            rules(&r.trace)
        );
        assert!(!has(&r.trace, "window.duress"), "{channel} {tamper}");
        assert!(r.trace.intents.iter().all(|i| i.node != "help"));
    }
    // a channel the challenge did not use
    let r = run(&p, &scenario(&p, "8d", vec![duress("1d", "ch.fax", None)]));
    assert!(has(&r.trace, "evidence.rejected.channel_not_challenged"));
    // a valid duress reply of cycle 0 replayed in cycle 1, on a plan whose duress reply only
    // closes the cycle as missed so that a cycle 1 exists
    let mut p = v2();
    set_duress(&mut p);
    p.edges.push(edge("window", "duress", "missed"));
    let p = sign(p);
    let mut s = scenario(&p, "16d", vec![duress("1h", "ch.email", None)]);
    s.events.push(SimEvent {
        cycle: 1,
        after: "1h".into(),
        act: Act::Replay {
            channel: "ch.sms".into(),
            of_cycle: 0,
            duress: true,
        },
        repeat: 1,
    });
    let r = run(&p, &s);
    assert_eq!(r.trace.cycles[0].result, "missed");
    assert!(
        has(&r.trace, "evidence.rejected.wrong_cycle"),
        "{:?}",
        rules(&r.trace)
    );
    let duress_outcomes = r.trace.events.iter().filter(|e| e.rule == "window.duress");
    assert_eq!(
        duress_outcomes.count(),
        1,
        "the replay takes no duress edge"
    );
}

/// A duress reply proves only the statement agreed for it: a window that took no duress reply
/// refuses one, and an ordinary reply on a duress window confirms.
#[test]
fn a_duress_reply_counts_only_where_it_was_agreed() {
    let mut p = v2();
    p.id = "journalist-v2".into();
    let p = sign(p);
    let r = run(
        &p,
        &scenario(&p, "8d", vec![duress("1d", "ch.email", None)]),
    );
    assert!(has(&r.trace, "evidence.rejected.bad_code"));
    assert!(!has(&r.trace, "window.duress"));
    let p = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
    let confirm = at(
        "1d",
        Act::Confirm {
            channel: "ch.git".into(),
            tamper: None,
        },
    );
    let r = run(
        &p,
        &scenario(&p, "8d", vec![confirm, duress("1d1h", "ch.git", None)]),
    );
    assert!(has(&r.trace, "window.confirmed"));
    assert!(!has(&r.trace, "window.duress"));
}

/// S1b: a duress path never reaches class D, a notice for duress needs the duress edge, the
/// effect stays class A or C, an unknown edge on the way is refused, and the action declares its
/// stand-down rule.
#[test]
fn static_s1b_refuses_publication_and_unguarded_paths_from_duress() {
    let publish = Effect::SimulatedPublish {
        document: "doc.dossier".into(),
    };
    let mut p = duress_plan(publish, Some(StandDown::Plain));
    if let NodeSpec::Action { publication, .. } = node_mut(&mut p, "help") {
        *publication = Some(Publication {
            content_digest: manifest("doc.dossier"),
            preview: "doc.dossier".into(),
            decisive_after: "2d".into(),
            withdraw: Withdraw::StandDown,
        });
    }
    assert!(
        errors(&p).contains(&"class_boundary".into()),
        "{:?}",
        errors(&p)
    );
    let notice = |reason| Effect::SafetyNotice {
        recipients: vec!["rcpt.lawyer".into()],
        reason,
    };
    let p = duress_plan(notice(NoticeReason::ContactLost), Some(StandDown::Plain));
    assert!(errors(&p).contains(&"unsafe_notice_path".into()));
    let p = duress_plan(notice(NoticeReason::Sos), Some(StandDown::Plain));
    assert!(errors(&p).contains(&"unsafe_notice_path".into()));
    let p = duress_plan(notice(NoticeReason::Duress), Some(StandDown::Plain));
    assert!(validate(&p).ok, "{:?}", errors(&p));
    // a duress notice reached without the duress edge
    let mut p = duress_plan(notice(NoticeReason::Duress), Some(StandDown::Plain));
    p.edges.retain(|e| e.on != "duress");
    p.edges.retain(|e| !(e.from == "quorum" && e.on == "met"));
    p.edges.push(edge("quorum", "met", "help"));
    p.edges.push(edge("window", "duress", "review"));
    assert!(errors(&p).contains(&"unsafe_notice_path".into()));
    // no stand-down rule on a duress path
    let p = duress_plan(to_lawyer(), None);
    assert!(errors(&p).contains(&"needs_stand_down".into()));
    // the duress outcome must be routed
    let mut p = duress_plan(to_lawyer(), Some(StandDown::Plain));
    p.edges.retain(|e| e.on != "duress");
    assert!(errors(&p).contains(&"unhandled_outcome".into()));
    // the class C effect needs no window elapsed and no quorum on a duress path
    assert!(validate(&duress_plan(to_lawyer(), Some(StandDown::Plain))).ok);
}

/// R1b: the runtime refuses a class D effect and a missing stand-down rule on a duress path even
/// when validation is bypassed.
#[test]
fn runtime_r1b_holds_even_if_validation_is_bypassed() {
    let bypass = |p: &Plan| {
        let mut r: Report = validate(p);
        r.ok = true;
        r.errors.clear();
        r
    };
    let publish = Effect::SimulatedPublish {
        document: "doc.dossier".into(),
    };
    let mut p = duress_plan(publish, Some(StandDown::Plain));
    if let NodeSpec::Action { publication, .. } = node_mut(&mut p, "help") {
        *publication = Some(Publication {
            content_digest: manifest("doc.dossier"),
            preview: "doc.dossier".into(),
            decisive_after: "2d".into(),
            withdraw: Withdraw::StandDown,
        });
    }
    let unguarded = duress_plan(to_lawyer(), None);
    for p in [p, unguarded] {
        let p = authorize(p, &test_signing_key("key.principal"));
        // the simulator refuses an invalid plan, so the duress reply is written here
        let digest = validate(&p).digest.unwrap();
        let open = parse_instant("2027-01-04T09:00:00Z").unwrap();
        let nonce = derive_nonce(&digest, 0, "challenge", "liveness");
        let expires = format_instant(open + 7 * DAY);
        let st = duress_statement(
            &p.id,
            &digest,
            0,
            "liveness",
            &nonce,
            "ch.email",
            "key.principal",
            &expires,
        );
        let log = vec![LogEntry {
            seq: 0,
            at: format_instant(open + DAY),
            source: "simulator".into(),
            evidence: Evidence::Response {
                channel: "ch.email".into(),
                cycle: 0,
                nonce,
                purpose: "liveness".into(),
                verifier: "key.principal".into(),
                expires_at: expires,
                proof: response_code(&st),
            },
        }];
        let t = evaluate_with(&p, &bypass(&p), &log, open + 2 * DAY);
        assert!(has(&t, "window.duress"), "{:?}", rules(&t));
        assert!(has(&t, "invariant.r1b"), "{:?}", rules(&t));
        assert!(effects(&t).is_empty());
        assert_eq!(t.status.state, "paused");
    }
}

// ---------------------------------------------------------------------------------------------
// 3. Pinned content and recipients

/// The authorization pins the content and the recipients: a change to either after signing is
/// `bad_authorization`, and the runtime pauses. A released document carries its manifest digest.
#[test]
fn content_and_recipients_are_pinned_by_the_authorization() {
    let signed = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
    let mut content = signed.clone();
    content.documents[0].manifest_digest = Some(manifest("another text"));
    let mut recipient = signed.clone();
    if let NodeSpec::Action { effect, .. } = node_mut(&mut recipient, "help") {
        *effect = Effect::SimulatedRelease {
            document: "doc.dossier".into(),
            recipients: vec!["rcpt.editor".into()],
        };
    }
    for changed in [content, recipient] {
        let r = validate(&changed);
        assert!(r.ok, "{:?}", r.errors);
        assert!(matches!(r.authorization, AuthState::Invalid { .. }));
        assert!(r.warnings.iter().any(|w| w.code == "bad_authorization"));
        let run = run(
            &changed,
            &scenario(&changed, "4d", vec![duress("1d", "ch.email", None)]),
        );
        assert_eq!(run.trace.status.state, "paused");
        assert!(has(&run.trace, "plan.unauthorized"));
        assert!(effects(&run.trace).is_empty());
    }
    // a missing signature stays `unauthorized`, and so does any stale one under semantics 1
    let mut unsigned = signed.clone();
    unsigned.authorization = None;
    assert!(validate(&unsigned)
        .warnings
        .iter()
        .any(|w| w.code == "unauthorized"));
    let mut v1 = fixture("journalist");
    v1.title.push('!');
    assert!(validate(&v1)
        .warnings
        .iter()
        .any(|w| w.code == "unauthorized"));
    // the content is pinned at all
    let mut bare = duress_plan(to_lawyer(), Some(StandDown::Plain));
    bare.documents[0].manifest_digest = None;
    assert!(errors(&bare).contains(&"needs_manifest_digest".into()));
    bare.documents[0].manifest_digest = Some("sha256:XYZ".into());
    assert!(errors(&bare).contains(&"bad_manifest_digest".into()));
}

// ---------------------------------------------------------------------------------------------
// 4. Publication

/// The journalist plan under semantics 2 whose friends' release is a publication.
fn publishing() -> Plan {
    let mut p = v2();
    p.id = "journalist-publishes".into();
    p.documents.push(Document {
        id: "doc.preview".into(),
        label: "Synthetic preview (no real content)".into(),
        synthetic: true,
        manifest_digest: Some(manifest("doc.preview")),
    });
    if let NodeSpec::Action {
        effect,
        publication,
        ..
    } = node_mut(&mut p, "release")
    {
        *effect = Effect::SimulatedPublish {
            document: "doc.dossier".into(),
        };
        *publication = Some(Publication {
            content_digest: manifest("doc.dossier"),
            preview: "doc.preview".into(),
            decisive_after: "2d".into(),
            withdraw: Withdraw::StandDown,
        });
    }
    p
}

/// A class D effect needs its own policy, the approved text is the published document's, the
/// decisive moment is not before the hold ends, and only class D takes one.
#[test]
fn a_publication_needs_its_own_policy() {
    assert!(validate(&publishing()).ok, "{:?}", errors(&publishing()));
    let with = |f: &dyn Fn(&mut Publication)| {
        let mut p = publishing();
        if let NodeSpec::Action {
            publication: Some(pb),
            ..
        } = node_mut(&mut p, "release")
        {
            f(pb);
        }
        errors(&p)
    };
    assert!(with(&|pb| pb.content_digest = manifest("other"))
        .contains(&"publication_content_mismatch".into()));
    assert!(with(&|pb| pb.preview = "doc.none".into()).contains(&"unknown_document".into()));
    assert!(with(&|pb| pb.decisive_after = "1h".into()).contains(&"span_bounds".into()));
    assert!(with(&|pb| pb.decisive_after = "soon".into()).contains(&"bad_span".into()));
    let mut p = publishing();
    if let NodeSpec::Action { publication, .. } = node_mut(&mut p, "release") {
        *publication = None;
    }
    assert!(errors(&p).contains(&"needs_publication".into()));
    let mut p = v2();
    if let NodeSpec::Action { publication, .. } = node_mut(&mut p, "release") {
        *publication = Some(Publication {
            content_digest: manifest("doc.dossier"),
            preview: "doc.dossier".into(),
            decisive_after: "2d".into(),
            withdraw: Withdraw::StandDown,
        });
    }
    assert!(errors(&p).contains(&"publication_not_class_d".into()));
}

/// No fixture plan, defensive or not, carries a class D effect.
#[test]
fn no_fixture_plan_carries_a_class_d_effect() {
    let dir = root().join("fixtures/plans");
    let mut seen = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if !path.to_string_lossy().ends_with(".plan.json") {
            continue;
        }
        let p: Plan = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        seen += 1;
        for n in &p.nodes {
            if let NodeSpec::Action { effect, .. } = &n.spec {
                assert_ne!(
                    effect.class(),
                    EffectClass::PublicDisclosure,
                    "{}: {}",
                    p.id,
                    n.id
                );
            }
        }
    }
    assert!(seen >= 8);
}

/// A publication follows only a cycle without refused evidence and without a late outage, and a
/// stand-down is read until its decisive moment.
#[test]
fn a_publication_never_follows_a_forgery_or_an_outage() {
    let p = sign(publishing());
    let clean = run(&p, &scenario(&p, "13d", silent(vec![])));
    assert_eq!(
        effects(&clean.trace),
        ["simulated_publish"],
        "{:?}",
        rules(&clean.trace)
    );
    let forged = at(
        "1d",
        Act::Confirm {
            channel: "ch.email".into(),
            tamper: Some("bad_proof".into()),
        },
    );
    let r = run(&p, &scenario(&p, "13d", silent(vec![forged])));
    assert!(
        has(&r.trace, "invariant.r1.class_d"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.status.state, "paused");
    let forged_friend = at(
        "8d1h",
        Act::Attest {
            friend: "friend.cyril".into(),
            observation: Observation::NoContact,
            tamper: Some("wrong_key".into()),
        },
    );
    let r = run(&p, &scenario(&p, "13d", silent(vec![forged_friend])));
    assert!(has(&r.trace, "invariant.r1.class_d"));
    assert!(effects(&r.trace).is_empty());
    let outage = at(
        "2d",
        Act::Health {
            channel: "ch.sms".into(),
            span: "1h".into(),
            status: HealthStatus::Down,
            complete: true,
            received: Some("10d3h".into()),
        },
    );
    let r = run(&p, &scenario(&p, "13d", silent(vec![outage])));
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
    // The hold is 24h but the decisive moment two days: a stand-down a day and a half after the
    // agreement still withdraws it.
    let agreed = clean
        .trace
        .events
        .iter()
        .find(|e| e.rule == "coordination.agreed")
        .unwrap();
    let open = parse_instant(&clean.trace.cycles[0].opened_at).unwrap();
    let after = parse_instant(&agreed.at).unwrap() - open + 36 * 3600;
    let r = run(
        &p,
        &scenario(&p, "13d", silent(vec![cancel(&format_span(after))])),
    );
    assert!(has(&r.trace, "cancel.stand_down"));
    assert!(effects(&r.trace).is_empty());
}

// ---------------------------------------------------------------------------------------------
// 5. Guarded stand-down

fn hold_end(t: &Trace, node: &str) -> i64 {
    let c = &t.cycles[0];
    parse_instant(&c.deadlines[&format!("{node}.hold_end")]).unwrap()
        - parse_instant(&c.opened_at).unwrap()
}

/// Plain is today's rule: a signed cancel or a valid late reply at or before the end of the hold
/// wins, a tie included, and one after it is recorded and changes nothing.
#[test]
fn a_plain_stand_down_wins_at_or_before_the_hold_end() {
    let p = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
    let base = run(
        &p,
        &scenario(&p, "4d", vec![duress("1d", "ch.email", None)]),
    );
    let he = hold_end(&base.trace, "help");
    for (offset, stops) in [(-60 * MINUTE, true), (0, true), (MINUTE, false)] {
        let when = format_span(he + offset);
        let late_reply = at(
            &when,
            Act::Confirm {
                channel: "ch.sms".into(),
                tamper: None,
            },
        );
        for stop in [cancel(&when), late_reply] {
            let r = run(
                &p,
                &scenario(&p, "4d", vec![duress("1d", "ch.email", None), stop]),
            );
            assert_eq!(
                effects(&r.trace).is_empty(),
                stops,
                "{when}: {:?}",
                rules(&r.trace)
            );
            if !stops {
                assert!(has(&r.trace, "cancel.after_effect"), "{when}");
            }
        }
    }
}

/// Corroborated: a stand-down inside the hold stops the action only with the listed friends'
/// contact attestations for the cycle, in either order and on a tie at the end of the hold;
/// alone it is recorded as awaiting corroboration and the effect follows.
#[test]
fn a_corroborated_stand_down_waits_for_the_listed_friends() {
    let p = sign(duress_plan(to_lawyer(), Some(corroborated())));
    let base = run(
        &p,
        &scenario(&p, "4d", vec![duress("1d", "ch.email", None)]),
    );
    assert!(has(&base.trace, "corroboration.requested"));
    let he = hold_end(&base.trace, "help");
    let span = |offset: i64| format_span(he + offset);
    let plays = |events: Vec<SimEvent>| {
        let mut v = vec![duress("1d", "ch.email", None)];
        v.extend(events);
        run(&p, &scenario(&p, "4d", v))
    };
    // alone: awaiting, then the effect
    let r = plays(vec![cancel(&span(-600 * MINUTE))]);
    assert!(has(&r.trace, "cancel.awaiting_corroboration"));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    // cancel first, then both friends
    let r = plays(vec![
        cancel(&span(-600 * MINUTE)),
        corroborate(&span(-300 * MINUTE), "friend.ana", None),
        corroborate(&span(-120 * MINUTE), "friend.ben", None),
    ]);
    assert!(
        has(&r.trace, "cancel.corroborated"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.cycles[0].result, "cancelled");
    // friends first, then the cancel
    let r = plays(vec![
        corroborate(&span(-600 * MINUTE), "friend.ana", None),
        corroborate(&span(-500 * MINUTE), "friend.ben", None),
        cancel(&span(-120 * MINUTE)),
    ]);
    assert!(has(&r.trace, "cancel.corroborated"));
    assert!(effects(&r.trace).is_empty());
    // the last attestation at the very end of the hold: the tie goes to the stand-down
    let r = plays(vec![
        cancel(&span(-600 * MINUTE)),
        corroborate(&span(-300 * MINUTE), "friend.ana", None),
        corroborate(&span(0), "friend.ben", None),
    ]);
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
    // one minute late: the effect stands, the stand-down was recorded
    let r = plays(vec![
        cancel(&span(-600 * MINUTE)),
        corroborate(&span(-300 * MINUTE), "friend.ana", None),
        corroborate(&span(MINUTE), "friend.ben", None),
    ]);
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    assert!(has(&r.trace, "cancel.awaiting_corroboration"));
    // an ordinary late reply does not erase the incident on its own either
    let r = plays(vec![at(
        &span(-600 * MINUTE),
        Act::Confirm {
            channel: "ch.sms".into(),
            tamper: None,
        },
    )]);
    assert!(has(&r.trace, "cancel.awaiting_corroboration"));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    // a forged or unlisted corroboration does not count, a repeated one counts once
    let r = plays(vec![
        cancel(&span(-600 * MINUTE)),
        corroborate(&span(-300 * MINUTE), "friend.ana", Some("wrong_key")),
        corroborate(&span(-250 * MINUTE), "friend.cyril", None),
        corroborate(&span(-200 * MINUTE), "friend.ben", None),
        corroborate(&span(-100 * MINUTE), "friend.ben", Some("wrong_nonce")),
    ]);
    assert!(has(&r.trace, "evidence.rejected.signature_mismatch"));
    assert!(has(&r.trace, "evidence.rejected.not_registered_friend"));
    assert!(has(&r.trace, "evidence.rejected.wrong_nonce"));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

/// A stand-down that waits for friends who can no longer vouch gives no effect: safe pause.
#[test]
fn a_stand_down_that_can_no_longer_be_corroborated_pauses() {
    let p = sign(duress_plan(to_lawyer(), Some(corroborated())));
    let revoke = at(
        "1d2h",
        Act::Revoke {
            verifier: "friend.ben".into(),
            by: Some("principal".into()),
            tamper: None,
        },
    );
    let r = run(
        &p,
        &scenario(
            &p,
            "4d",
            vec![duress("1d", "ch.email", None), revoke, cancel("1d3h")],
        ),
    );
    assert!(
        has(&r.trace, "cancel.corroboration_impossible"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.status.state, "paused");
}

/// A corroborated rule names distinct friends and a threshold they can meet.
#[test]
fn a_corroborated_rule_names_friends_who_can_meet_it() {
    let bad = |sd: StandDown| errors(&duress_plan(to_lawyer(), Some(sd)));
    let sd = |friends: &[&str], threshold| StandDown::Corroborated {
        friends: friends.iter().map(|f| f.to_string()).collect(),
        threshold,
    };
    assert!(bad(sd(&["friend.ana"], 2)).contains(&"bad_stand_down".into()));
    assert!(bad(sd(&["friend.ana"], 0)).contains(&"bad_stand_down".into()));
    assert!(bad(sd(&["friend.ana", "friend.ana"], 1)).contains(&"bad_stand_down".into()));
    assert!(bad(sd(&["coord.a"], 1)).contains(&"bad_stand_down".into()));
    assert!(validate(&duress_plan(to_lawyer(), Some(sd(&["friend.ana"], 1)))).ok);
}

// ---------------------------------------------------------------------------------------------
// 6. Revocation

fn revoke(after: &str, verifier: &str, by: Option<&str>, tamper: Option<&str>) -> SimEvent {
    at(
        after,
        Act::Revoke {
            verifier: verifier.into(),
            by: by.map(String::from),
            tamper: tamper.map(String::from),
        },
    )
}

fn attest(after: &str, friend: &str) -> SimEvent {
    at(
        after,
        Act::Attest {
            friend: friend.into(),
            observation: Observation::NoContact,
            tamper: None,
        },
    )
}

/// A revocation signed by the key itself, or by the principal for a friend, refuses every later
/// entry of that key; one signed by anyone else is refused itself.
#[test]
fn a_revoked_key_is_refused_for_the_rest_of_the_plan() {
    let p = sign(v2());
    for by in [None, Some("principal")] {
        let r = run(
            &p,
            &scenario(
                &p,
                "12d",
                silent(vec![revoke("1h", "friend.ana", by, None)]),
            ),
        );
        assert!(has(&r.trace, "revocation.accepted"), "{by:?}");
        assert!(has(&r.trace, "evidence.rejected.revoked"), "{by:?}");
        assert!(
            effects(&r.trace).is_empty(),
            "{by:?}: {:?}",
            rules(&r.trace)
        );
    }
    for (by, tamper) in [(None, Some("wrong_key")), (Some("friend.ben"), None)] {
        let r = run(
            &p,
            &scenario(
                &p,
                "12d",
                silent(vec![revoke("1h", "friend.ana", by, tamper)]),
            ),
        );
        assert!(
            has(&r.trace, "evidence.rejected.signature_mismatch"),
            "{by:?}"
        );
        assert!(!has(&r.trace, "revocation.accepted"));
        assert_eq!(effects(&r.trace), ["simulated_release"]);
    }
    // the principal's own key, revoked by itself: its replies are refused from then on
    let confirm = at(
        "1d",
        Act::Confirm {
            channel: "ch.email".into(),
            tamper: None,
        },
    );
    let r = run(
        &p,
        &scenario(
            &p,
            "6d",
            vec![revoke("1h", "key.principal", None, None), confirm],
        ),
    );
    assert!(has(&r.trace, "evidence.rejected.revoked"));
    assert!(!has(&r.trace, "window.confirmed"));
    // a revoked coordinator's acknowledgments are refused, and the threshold stays
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![revoke("1h", "coord.a", Some("principal"), None)]),
        ),
    );
    assert!(has(&r.trace, "evidence.rejected.revoked"));
    assert_eq!(
        effects(&r.trace),
        ["simulated_release"],
        "two coordinators remain"
    );
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![
                revoke("1h", "coord.a", Some("principal"), None),
                revoke("1h", "coord.b", Some("principal"), None),
            ]),
        ),
    );
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.status.state, "paused");
}

/// A quorum never lowers its threshold to fit the friends that remain after revocation.
#[test]
fn a_quorum_is_never_lowered_after_revocation() {
    let p = sign(v2());
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![
                revoke("1h", "friend.ana", Some("principal"), None),
                attest("8d2h", "friend.cyril"),
            ]),
        ),
    );
    assert!(
        has(&r.trace, "quorum.met"),
        "ben and cyril remain: {:?}",
        rules(&r.trace)
    );
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![
                revoke("1h", "friend.ana", Some("principal"), None),
                revoke("1h", "friend.ben", Some("principal"), None),
                attest("8d2h", "friend.cyril"),
            ]),
        ),
    );
    assert!(
        has(&r.trace, "quorum.too_few_eligible"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(!has(&r.trace, "quorum.met"));
    assert!(effects(&r.trace).is_empty());
    // revoked after attesting: the attestation no longer counts
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![revoke("9d", "friend.ana", Some("principal"), None)]),
        ),
    );
    assert!(has(&r.trace, "quorum.unmet"), "{:?}", rules(&r.trace));
    assert!(effects(&r.trace).is_empty());
}

fn status(after: &str, span: &str, complete: bool) -> SimEvent {
    at(
        after,
        Act::RevocationStatus {
            span: span.into(),
            complete,
            received: None,
        },
    )
}

/// Under `revocation: required` an attestation of no contact and an acknowledgment count only
/// when complete revocation data received after them covers them; otherwise unknown.
#[test]
fn required_revocation_data_covers_attestations_and_acknowledgments() {
    let mut p = v2();
    p.revocation = Some(RevocationPolicy::Required);
    let p = sign(p);
    let r = run(&p, &scenario(&p, "13d", silent(vec![])));
    assert!(
        has(&r.trace, "evidence.revocation_unverified"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    // the attestations are covered, the acknowledgments are not
    let r = run(
        &p,
        &scenario(&p, "13d", silent(vec![status("7d", "3d", true)])),
    );
    assert!(has(&r.trace, "quorum.met"), "{:?}", rules(&r.trace));
    assert!(!has(&r.trace, "coordination.agreed"));
    assert!(effects(&r.trace).is_empty());
    // incomplete data covers nothing
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![status("7d", "3d", false), status("10d", "2h", false)]),
        ),
    );
    assert!(!has(&r.trace, "quorum.met"));
    // both covered: the release follows once the second report arrives
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![status("7d", "3d", true), status("10d", "2h", true)]),
        ),
    );
    assert!(
        has(&r.trace, "coordination.agreed"),
        "{:?}",
        rules(&r.trace)
    );
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

// ---------------------------------------------------------------------------------------------
// 7. Delivery states

fn with_fallback() -> Plan {
    let effect = Effect::SimulatedRelease {
        document: "doc.dossier".into(),
        recipients: vec!["rcpt.lawyer".into(), "rcpt.editor".into()],
    };
    let mut p = duress_plan(effect, Some(StandDown::Plain));
    if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "help") {
        *fallback = Some(Fallback {
            document: Some("doc.dossier".into()),
            recipients: vec!["rcpt.lawyer".into()],
        });
    }
    sign(p)
}

fn delivered(p: &Plan, d: Delivery) -> gf_engine::sim::SimResult {
    let mut s = scenario(p, "4d", vec![duress("1d", "ch.email", None)]);
    s.delivery = Some(d);
    run(p, &s)
}

/// An effect is prepared and started, then acknowledged, failed or unclear; after unclear
/// nothing is retried, after a failure the declared fallback runs once, and a late
/// acknowledgment of the first delivery is recorded as delivered twice.
#[test]
fn delivery_states_are_recorded_and_unclear_is_never_retried() {
    let p = with_fallback();
    let r = delivered(&p, Delivery::Acknowledged);
    let rs = rules(&r.trace);
    let pos = |rule: &str| rs.iter().position(|r| *r == rule).unwrap();
    assert!(pos("effect.prepared") < pos("effect.simulated_release"));
    assert!(pos("effect.simulated_release") < pos("effect.started"));
    assert!(pos("effect.started") < pos("effect.acknowledged"));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    let r = delivered(&p, Delivery::Unclear);
    assert!(has(&r.trace, "effect.delivery_unclear"));
    assert!(!has(&r.trace, "effect.fallback"));
    assert_eq!(effects(&r.trace), ["simulated_release"], "no blind retry");
    let r = delivered(&p, Delivery::Failed);
    assert!(has(&r.trace, "effect.delivery_failed"));
    assert!(has(&r.trace, "effect.fallback"));
    assert!(has(&r.trace, "effect.fallback_acknowledged"));
    assert!(!has(&r.trace, "effect.delivered_twice"));
    assert_eq!(
        effects(&r.trace),
        ["simulated_release", "simulated_fallback"]
    );
    let fb = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_fallback")
        .unwrap();
    assert_eq!(fb.recipients, ["rcpt.lawyer"]);
    assert_eq!(fb.document.as_deref(), Some("doc.dossier"));
    let r = delivered(&p, Delivery::LateAck);
    assert!(
        has(&r.trace, "effect.delivered_twice"),
        "{:?}",
        rules(&r.trace)
    );
    // without a declared fallback, a failure is only recorded
    let p = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
    let r = delivered(&p, Delivery::Failed);
    assert!(has(&r.trace, "effect.delivery_failed"));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    let r = delivered(&p, Delivery::LateAck);
    assert!(has(&r.trace, "effect.reconciled"));
    assert!(!has(&r.trace, "effect.delivered_twice"));
}

/// A fallback hands over the same document to a subset of the recipients, and a publication has
/// none.
#[test]
fn a_fallback_keeps_the_document_and_a_subset_of_the_recipients() {
    let bad = |fb: Fallback| {
        let mut p = duress_plan(to_lawyer(), Some(StandDown::Plain));
        if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "help") {
            *fallback = Some(fb);
        }
        errors(&p)
    };
    let fb = |doc: Option<&str>, to: &[&str]| Fallback {
        document: doc.map(String::from),
        recipients: to.iter().map(|r| r.to_string()).collect(),
    };
    assert!(bad(fb(Some("doc.dossier"), &["rcpt.editor"])).contains(&"bad_fallback".into()));
    assert!(bad(fb(Some("doc.other"), &["rcpt.lawyer"])).contains(&"bad_fallback".into()));
    assert!(bad(fb(None, &["rcpt.lawyer"])).contains(&"bad_fallback".into()));
    assert!(bad(fb(Some("doc.dossier"), &[])).contains(&"bad_fallback".into()));
    assert!(
        bad(fb(Some("doc.dossier"), &["rcpt.lawyer", "rcpt.lawyer"]))
            .contains(&"bad_fallback".into())
    );
    assert!(bad(fb(Some("doc.dossier"), &["rcpt.lawyer"])).is_empty());
    let mut p = publishing();
    if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "release") {
        *fallback = Some(fb(Some("doc.dossier"), &["rcpt.lawyer"]));
    }
    assert!(errors(&p).contains(&"bad_fallback".into()));
}

/// Replaying the log after a restart never runs an effect twice: the primary and its fallback
/// each run once, whatever prefix the host had seen.
#[test]
fn replaying_the_log_never_runs_an_effect_twice() {
    let p = with_fallback();
    let r = delivered(&p, Delivery::LateAck);
    let now = parse_instant(&r.trace.now).unwrap();
    let mut store = MemoryStore::default();
    let mut sink = OutboxSink::default();
    let mut ran = 0;
    for cut in [
        r.log.len() / 3,
        r.log.len() * 2 / 3,
        r.log.len(),
        r.log.len(),
    ] {
        store.entries = r.log[..cut].to_vec();
        let t = evaluate(&p, &store.log(), now);
        ran += apply_intents(&t.intents, &mut sink, &mut store).unwrap();
    }
    let ids: BTreeSet<&str> = sink.outbox.iter().map(|i| i.effect_id.as_str()).collect();
    assert_eq!(ids.len(), sink.outbox.len(), "each effect id once");
    let given: Vec<&str> = sink
        .outbox
        .iter()
        .map(|i| i.kind.as_str())
        .filter(|k| matches!(*k, "simulated_release" | "simulated_fallback"))
        .collect();
    assert_eq!(given, ["simulated_release", "simulated_fallback"]);
    assert_eq!(ran, sink.outbox.len());
    assert_eq!(
        apply_intents(&r.trace.intents, &mut sink, &mut store).unwrap(),
        0
    );
}

// ---------------------------------------------------------------------------------------------
// 8. Properties over permutations, duplicates and interruptions

fn noise() -> impl Strategy<Value = SimEvent> {
    let after = (0i64..(4 * 24 * 4)).prop_map(|q| format_span(q * 15 * MINUTE));
    let channel =
        prop_oneof![Just("ch.email"), Just("ch.sms"), Just("ch.git")].prop_map(String::from);
    let tamper = prop_oneof![
        Just("wrong_nonce"),
        Just("wrong_key"),
        Just("bad_proof"),
        Just("wrong_digest"),
        Just("wrong_cycle"),
        Just("wrong_expiry")
    ]
    .prop_map(|t: &str| Some(t.to_string()));
    let friend = prop_oneof![Just("friend.ana"), Just("friend.ben"), Just("friend.cyril")]
        .prop_map(String::from);
    let act = prop_oneof![
        (channel.clone(), tamper.clone()).prop_map(|(c, t)| Act::Duress {
            channel: c,
            tamper: t
        }),
        (channel.clone(), tamper.clone()).prop_map(|(c, t)| Act::Confirm {
            channel: c,
            tamper: t
        }),
        channel.clone().prop_map(|c| Act::LinkFetch { channel: c }),
        Just(Act::Activity {
            source: "git_commit".into()
        }),
        (channel.clone(), any::<bool>()).prop_map(|(c, down)| Act::Health {
            channel: c,
            span: "1d".into(),
            status: if down {
                HealthStatus::Down
            } else {
                HealthStatus::Healthy
            },
            complete: true,
            received: None
        }),
        (
            friend.clone(),
            proptest::option::of(Just("wrong_key".to_string()))
        )
            .prop_map(|(f, t)| Act::Corroborate {
                friend: f,
                tamper: t
            }),
        (friend, proptest::option::of(Just("wrong_key".to_string()))).prop_map(|(f, t)| {
            Act::Revoke {
                verifier: f,
                by: Some("principal".into()),
                tamper: t,
            }
        }),
        Just(Act::Cancel {
            of_cycle: None,
            tamper: Some("wrong_key".into())
        }),
        Just(Act::Malformed {
            reason: "noise".into()
        }),
    ];
    (after, act, 1u32..=3).prop_map(|(after, act, repeat)| SimEvent {
        cycle: 0,
        after,
        act,
        repeat,
    })
}

fn path_flags(t: &Trace, cycle: u32) -> u8 {
    let c = t.cycles.iter().find(|c| c.cycle == cycle).unwrap();
    let on = |kind: &str, o: &str| c.path.iter().any(|s| s.kind == kind && s.outcome == o);
    on("window", "elapsed") as u8
        | (on("quorum", "met") as u8) << 1
        | (c.path.iter().any(|s| s.outcome == "unknown") as u8) << 2
        | (on("window", "sos") as u8) << 3
        | (on("window", "duress") as u8) << 4
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, failure_persistence: None, ..ProptestConfig::default() })]

    /// No effect without its authorization and its full path: whatever arrives, in any order,
    /// repeated, cut off at any hour, every effect is on a path S1/S1b allow, after the
    /// coordinators agreed, and an unsigned or re-edited plan gives none.
    #[test]
    fn no_effect_without_its_authorization_and_full_path(
        extra in proptest::collection::vec(noise(), 0..12),
        with_duress in any::<bool>(),
        signed in any::<bool>(),
        cut in 1i64..(4 * 24),
    ) {
        let p = duress_plan(to_lawyer(), Some(corroborated()));
        let p = if signed { sign(p) } else { p };
        let mut events = extra;
        if with_duress {
            events.push(duress("1d", "ch.git", None));
        }
        let s = scenario(&p, &format_span(cut * 3600), events);
        let r = run(&p, &s);
        let given: Vec<_> = r.trace.intents.iter().filter(|i| i.kind == "simulated_release" || i.kind == "simulated_fallback").collect();
        if !signed {
            prop_assert!(given.is_empty());
        }
        for i in given {
            let node = p.node(&i.node).unwrap();
            let NodeSpec::Action { effect, .. } = &node.spec else { unreachable!() };
            prop_assert!(gf_model::validate::path_refusal(effect, path_flags(&r.trace, i.cycle)).is_none());
            prop_assert!(r.trace.events.iter().any(|e| e.rule == "coordination.agreed" && e.cycle == Some(i.cycle)));
            prop_assert_eq!(r.trace.status.state.as_str(), "effected");
        }
        // a forged duress reply never takes the duress edge
        if !with_duress {
            prop_assert!(!has(&r.trace, "window.duress"));
        }
        let again = evaluate(&p, &r.log, parse_instant(&r.trace.now).unwrap());
        prop_assert_eq!(again.trace_digest, r.trace.trace_digest);
    }

    /// A forgery, an outage or an undelivered notice never yields class D.
    #[test]
    fn a_forgery_an_outage_or_an_undelivered_notice_never_yields_class_d(
        extra in proptest::collection::vec(noise(), 0..10),
        late_outage in any::<bool>(),
        failed_first in any::<bool>(),
    ) {
        let p = sign(publishing());
        let mut events = silent(extra);
        if late_outage {
            events.push(at("1d", Act::Health {
                channel: "ch.sms".into(),
                span: "1h".into(),
                status: HealthStatus::Down,
                complete: true,
                received: Some("10d3h".into()),
            }));
        }
        let mut s = scenario(&p, "13d", events);
        if failed_first {
            s.delivery = Some(Delivery::Failed);
        }
        let r = run(&p, &s);
        let published = r.trace.intents.iter().any(|i| i.kind == "simulated_publish");
        if published {
            let tainted = r.trace.events.iter().any(|e| e.cycle == Some(0)
                && (e.kind == "rejected" || e.rule == "evidence.accepted.late_outage"));
            prop_assert!(!tainted);
            prop_assert!(path_flags(&r.trace, 0) & (4 | 8 | 16) == 0);
            // a failed publication has no fallback
            prop_assert!(!has(&r.trace, "effect.fallback"));
        }
    }

    /// A valid stand-down at or before the end of the hold wins under plain, whatever noise,
    /// duplicates and order surround it; one after it never takes the effect back.
    #[test]
    fn a_valid_stand_down_at_or_before_the_hold_end_wins_under_plain(
        before in 0i64..(25 * 4),
        late in 1i64..(4 * 4),
        repeat in 1u32..=3,
        extra in proptest::collection::vec(noise(), 0..6),
    ) {
        let p = sign(duress_plan(to_lawyer(), Some(StandDown::Plain)));
        let base = run(&p, &scenario(&p, "4d", vec![duress("1d", "ch.email", None)]));
        let he = hold_end(&base.trace, "help");
        // noise that cannot itself stand the cycle down or decide the window first
        let extra: Vec<SimEvent> = extra
            .into_iter()
            .filter(|e| !matches!(e.act, Act::Duress { tamper: None, .. } | Act::Confirm { tamper: None, .. }))
            .collect();
        let mut stop = cancel(&format_span(he - before * 15 * MINUTE));
        stop.repeat = repeat;
        let mut events = vec![duress("1d", "ch.email", None), stop];
        events.extend(extra.clone());
        let r = run(&p, &scenario(&p, "4d", events));
        if has(&r.trace, "window.duress") && has(&r.trace, "coordination.agreed") {
            prop_assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
        }
        let mut events = vec![duress("1d", "ch.email", None), cancel(&format_span(he + late * 15 * MINUTE))];
        events.extend(extra);
        let r = run(&p, &scenario(&p, "4d", events));
        if effects(&r.trace).contains(&"simulated_release") {
            prop_assert!(has(&r.trace, "cancel.after_effect"));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// 9. The defensive family (D01 to D20)

/// Every defensive plan runs under semantics 2, pins its documents, carries no class D effect,
/// and has a positive run and a refused or unknown one that meet their expectations and do not
/// go the same way.
#[test]
fn every_defensive_plan_has_a_positive_and_a_refused_run() {
    let mut plans = 0;
    for e in std::fs::read_dir(root().join("fixtures/plans")).unwrap() {
        let name = e.unwrap().file_name().to_string_lossy().to_string();
        let Some(id) = name.strip_suffix(".plan.json") else {
            continue;
        };
        if !id.starts_with("defense-") {
            continue;
        }
        plans += 1;
        let p = fixture(id);
        assert_eq!(p.semantics(), 2, "{id}");
        assert!(p
            .documents
            .iter()
            .all(|d| d.synthetic && d.manifest_digest.is_some()));
        let mut ways = Vec::new();
        for sid in [id.to_string(), format!("{id}-refused")] {
            let file = root().join(format!("fixtures/scenarios/{sid}.scenario.json"));
            let s =
                gf_engine::sim::parse_scenario(&std::fs::read_to_string(file).unwrap()).unwrap();
            assert_eq!(s.plan, id);
            assert!(s.expect.is_some(), "{sid}");
            let r = run(&p, &s);
            assert!(r.failures.is_empty(), "{sid}: {:?}", r.failures);
            let given = effects(&r.trace);
            if sid.ends_with("-refused") {
                // refused or unknown: a pause, a cycle closed by the principal's own reply, or a
                // delivery nobody can confirm
                let unclear = has(&r.trace, "effect.delivery_unclear");
                assert!(given.is_empty() || unclear, "{sid}: {given:?}");
                let rejected = r.trace.events.iter().any(|e| e.kind == "rejected");
                let paused = r.trace.status.state == "paused";
                assert!(paused || rejected || unclear, "{sid}");
            }
            ways.push(rules(&r.trace).join(" "));
        }
        assert_ne!(ways[0], ways[1], "{id}: its two runs go the same way");
    }
    assert_eq!(plans, 20);
}
