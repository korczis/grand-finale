//! Plan semantics 2 (ADR 0019): the duress reply, pinned content and recipients, the publication
//! policy of class D, the guarded stand-down, revocation and delivery states. Each test names the
//! rule it holds; the plans are the journalist fixture under semantics 2 with one change each.

use gf_engine::adapters::{apply_intents, MemoryStore, OutboxSink, Store};
use gf_engine::eval::{derive_nonce, evaluate, evaluate_with, principal_view, Request, Trace};
use gf_engine::sim::{run, Act, Delivery, Scenario, SimEvent, SCENARIO_SCHEMA};
use gf_model::canonical::sha256_tagged;
use gf_model::crypto::{sign_statement, test_public_key, test_signing_key};
use gf_model::time::{format_instant, format_span, parse_instant, DAY, MINUTE};
use gf_model::validate::{
    authorize, parse_and_validate, validate, validate_revision, AuthState, Report,
};
use gf_model::*;
use proptest::prelude::*;
use serde_json::json;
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
                        within: None,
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
                        approval: None,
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

/// A signed duress reply takes the window's `duress` edge on its own track, and the class C
/// effect to the named lawyer follows after the friends' quorum, coordination and the hold. The
/// cycle the principal sees closes confirmed. (A code channel takes none: review B1.)
#[test]
fn a_signed_duress_reply_takes_the_duress_edge_on_its_track() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let r = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    let rs = rules(&r.trace);
    assert!(rs.contains(&"evidence.accepted.duress_reply"));
    assert!(rs.contains(&"window.duress"));
    assert!(rs.contains(&"quorum.met"));
    assert!(rs.contains(&"coordination.agreed"));
    assert!(rs.contains(&"window.confirmed"), "the principal's view");
    assert_eq!(r.trace.cycles[0].result, "confirmed");
    let track = r.trace.duress.as_ref().unwrap();
    assert_eq!(track.status.state, "effected");
    let given: Vec<_> = r
        .trace
        .intents
        .iter()
        .filter(|i| i.node == "help")
        .collect();
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].recipients, ["rcpt.lawyer"]);
    assert!(given[0].sealed);
    let outcomes = |c: &gf_engine::eval::CycleSummary| -> Vec<String> {
        c.path.iter().map(|s| s.outcome.clone()).collect()
    };
    assert_eq!(
        outcomes(&r.trace.cycles[0]),
        ["due", "issued", "confirmed", "closed"]
    );
    assert_eq!(
        outcomes(&track.cycle),
        ["duress", "collected", "met", "effected"]
    );
}

/// The same binding checks as a confirmation refuse a duress reply: another cycle, nonce,
/// purpose, expiry, plan revision, key or proof, an unchallenged channel, and a replay.
#[test]
fn a_duress_reply_is_refused_like_a_confirmation() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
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
    // a valid duress reply of cycle 0 replayed in cycle 1, on a plan whose duress track only
    // closes as missed; the principal's cycle 0 closes confirmed, so a cycle 1 exists
    let mut p = v2();
    set_duress(&mut p);
    p.edges.push(edge("window", "duress", "missed"));
    let p = sign(p);
    let mut s = scenario(&p, "16d", vec![duress("1h", "ch.git", None)]);
    s.events.push(SimEvent {
        cycle: 1,
        after: "1h".into(),
        act: Act::Replay {
            channel: "ch.email".into(),
            of_cycle: 0,
            duress: true,
        },
        repeat: 1,
    });
    let r = run(&p, &s);
    assert_eq!(r.trace.cycles[0].result, "confirmed");
    assert_eq!(r.trace.duress.as_ref().unwrap().status.state, "missed");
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
    // (a later duress reply in the same window outranks the confirmation: review minor)
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    for channel in ["ch.git", "ch.email"] {
        let confirm = at(
            "1d",
            Act::Confirm {
                channel: channel.into(),
                tamper: None,
            },
        );
        let r = run(&p, &scenario(&p, "8d", vec![confirm]));
        assert!(has(&r.trace, "window.confirmed"));
        assert!(!has(&r.trace, "window.duress"));
        assert!(r.trace.duress.is_none());
    }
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
            approval: None,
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
    let p = duress_plan(notice(NoticeReason::Duress), Some(corroborated()));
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
    // the class C effect needs no window elapsed on a duress path, but the friends' quorum
    // (review B2), and a corroborated stand-down (review M2)
    assert!(
        errors(&duress_plan(to_lawyer(), Some(corroborated()))).contains(&"class_boundary".into())
    );
    assert!(
        errors(&guarded_duress_plan(to_lawyer(), Some(StandDown::Plain)))
            .contains(&"needs_corroborated_stand_down".into())
    );
    let ok = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    assert!(validate(&ok).ok, "{:?}", errors(&ok));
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
            approval: None,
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
            "ch.git",
            "key.principal",
            &expires,
        );
        let log = vec![LogEntry {
            seq: 0,
            at: format_instant(open + DAY),
            source: "simulator".into(),
            evidence: Evidence::Response {
                channel: "ch.git".into(),
                cycle: 0,
                nonce,
                purpose: "liveness".into(),
                verifier: "key.principal".into(),
                expires_at: expires,
                proof: sign_statement(&test_signing_key("key.principal"), &st),
            },
        }];
        let t = evaluate_with(&p, &bypass(&p), &log, open + 2 * DAY);
        assert!(has(&t, "window.duress"), "{:?}", rules(&t));
        assert!(has(&t, "invariant.r1b"), "{:?}", rules(&t));
        assert!(effects(&t).is_empty());
        // the refusal is the duress track's; the principal's cycle closed confirmed
        assert_eq!(t.duress.as_ref().unwrap().status.state, "paused");
        assert_eq!(t.cycles[0].result, "confirmed");
    }
}

// ---------------------------------------------------------------------------------------------
// 3. Pinned content and recipients

/// The authorization pins the content and the recipients: a change to either after signing is
/// `bad_authorization`, and the runtime pauses. A released document carries its manifest digest.
#[test]
fn content_and_recipients_are_pinned_by_the_authorization() {
    let signed = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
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
        let run = run(&changed, &scenario(&changed, "8d", duress_track(vec![])));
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
    let mut bare = guarded_duress_plan(to_lawyer(), Some(corroborated()));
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
            approval: Some(approve(&p_id(), "release", "doc.dossier", "doc.preview")),
            preview: "doc.preview".into(),
            decisive_after: "2d".into(),
            withdraw: Withdraw::StandDown,
        });
    }
    p
}

fn p_id() -> String {
    "journalist-publishes".into()
}

/// The principal's own approval of one publication: gf.publish/v1 over its text and preview.
fn approve(plan: &str, action: &str, content: &str, preview: &str) -> String {
    sign_statement(
        &test_signing_key("key.principal"),
        &gf_model::evidence::publish_statement(
            plan,
            action,
            &manifest(content),
            &manifest(preview),
        ),
    )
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
            approval: None,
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

/// The end of an action's hold, from its cycle's opening: in the duress reply's track when the
/// action is on it.
fn hold_end(t: &Trace, node: &str) -> i64 {
    let c = &t.cycles[0];
    let key = format!("{node}.hold_end");
    let end = (c.deadlines.get(&key))
        .or_else(|| t.duress.as_ref().and_then(|d| d.cycle.deadlines.get(&key)))
        .unwrap();
    parse_instant(end).unwrap() - parse_instant(&c.opened_at).unwrap()
}

/// The journalist plan under semantics 2 whose release on verified silence takes a plain
/// stand-down (a duress path takes only a corroborated one: review M2).
fn plain_plan() -> Plan {
    let mut p = v2();
    if let NodeSpec::Action { stand_down, .. } = node_mut(&mut p, "release") {
        *stand_down = Some(StandDown::Plain);
    }
    sign(p)
}

/// Plain is today's rule: a signed cancel or a signed late reply at or before the end of the hold
/// wins, a tie included, and one after it is recorded and changes nothing. (A late reply by code
/// stands nothing down under semantics 2: review M2.)
#[test]
fn a_plain_stand_down_wins_at_or_before_the_hold_end() {
    let p = plain_plan();
    let base = run(&p, &scenario(&p, "13d", silent(vec![])));
    assert_eq!(effects(&base.trace), ["simulated_release"]);
    let he = hold_end(&base.trace, "release");
    for (offset, stops) in [(-60 * MINUTE, true), (0, true), (MINUTE, false)] {
        let when = format_span(he + offset);
        for stop in [cancel(&when), signed_reply(&when)] {
            let r = run(&p, &scenario(&p, "13d", silent(vec![stop])));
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
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let base = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    assert!(has(&base.trace, "corroboration.requested"));
    let he = hold_end(&base.trace, "help");
    let span = |offset: i64| format_span(he + offset);
    let plays = |events: Vec<SimEvent>| run(&p, &scenario(&p, "8d", duress_track(events)));
    let track = |t: &Trace| t.duress.as_ref().unwrap().status.state.clone();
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
    assert_eq!(track(&r.trace), "cancelled");
    assert_eq!(
        r.trace.cycles[0].result, "confirmed",
        "the principal's view"
    );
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
    // a signed late reply does not erase the incident on its own either
    let r = plays(vec![signed_reply(&span(-600 * MINUTE))]);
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
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    // ben revokes his own key once the quorum met (one the principal's key signs on the duress
    // reply's track is a stand-down instead: review B3)
    let r = run(
        &p,
        &scenario(
            &p,
            "8d",
            duress_track(vec![
                revoke("4d2h", "friend.ben", None, None),
                cancel("4d3h"),
            ]),
        ),
    );
    assert!(
        has(&r.trace, "cancel.corroboration_impossible"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.duress.as_ref().unwrap().status.state, "paused");
}

/// A corroborated rule names distinct friends and a threshold they can meet.
#[test]
fn a_corroborated_rule_names_friends_who_can_meet_it() {
    let bad = |sd: StandDown| errors(&guarded_duress_plan(to_lawyer(), Some(sd)));
    let sd = |friends: &[&str], threshold| StandDown::Corroborated {
        friends: friends.iter().map(|f| f.to_string()).collect(),
        threshold,
    };
    assert!(bad(sd(&["friend.ana"], 2)).contains(&"bad_stand_down".into()));
    assert!(bad(sd(&["friend.ana"], 0)).contains(&"bad_stand_down".into()));
    assert!(bad(sd(&["friend.ana", "friend.ana"], 1)).contains(&"bad_stand_down".into()));
    assert!(bad(sd(&["coord.a"], 1)).contains(&"bad_stand_down".into()));
    assert!(
        validate(&guarded_duress_plan(
            to_lawyer(),
            Some(sd(&["friend.ana"], 1))
        ))
        .ok
    );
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
            issuer: None,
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
    let mut p = guarded_duress_plan(effect, Some(corroborated()));
    if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "help") {
        *fallback = Some(Fallback {
            document: Some("doc.dossier".into()),
            recipients: vec!["rcpt.lawyer".into()],
            within: None,
        });
    }
    sign(p)
}

fn delivered(p: &Plan, d: Delivery) -> gf_engine::sim::SimResult {
    let mut s = scenario(p, "8d", duress_track(vec![]));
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
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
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
        let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
        if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "help") {
            *fallback = Some(fb);
        }
        errors(&p)
    };
    let fb = |doc: Option<&str>, to: &[&str]| Fallback {
        document: doc.map(String::from),
        recipients: to.iter().map(|r| r.to_string()).collect(),
        within: None,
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

/// The path flags of a cycle, or of the duress reply's track when `sealed`.
fn path_flags_of(t: &Trace, cycle: u32, sealed: bool) -> u8 {
    let c = match &t.duress {
        Some(d) if sealed => &d.cycle,
        _ => t.cycles.iter().find(|c| c.cycle == cycle).unwrap(),
    };
    let on = |kind: &str, o: &str| c.path.iter().any(|s| s.kind == kind && s.outcome == o);
    on("window", "elapsed") as u8
        | (on("quorum", "met") as u8) << 1
        | (c.path.iter().any(|s| s.outcome == "unknown") as u8) << 2
        | (on("window", "sos") as u8) << 3
        | (on("window", "duress") as u8) << 4
}

fn path_flags(t: &Trace, cycle: u32) -> u8 {
    path_flags_of(t, cycle, false)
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
        let p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
        let p = if signed { sign(p) } else { p };
        let mut events = extra;
        if with_duress {
            events = duress_track(events);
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
            prop_assert!(gf_model::validate::path_refusal(effect, path_flags_of(&r.trace, i.cycle, i.sealed)).is_none());
            prop_assert!(r.trace.events.iter().any(|e| e.rule == "coordination.agreed" && e.cycle == Some(i.cycle) && e.sealed == i.sealed));
            let state = match &r.trace.duress {
                Some(d) if i.sealed => d.status.state.as_str(),
                _ => r.trace.status.state.as_str(),
            };
            prop_assert_eq!(state, "effected");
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
        let p = plain_plan();
        let base = run(&p, &scenario(&p, "13d", silent(vec![])));
        let he = hold_end(&base.trace, "release");
        // noise that cannot itself stand the cycle down or decide the window first
        let extra: Vec<SimEvent> = extra
            .into_iter()
            .filter(|e| !matches!(e.act, Act::Duress { tamper: None, .. } | Act::Confirm { tamper: None, .. }))
            .collect();
        let mut stop = cancel(&format_span(he - before * 15 * MINUTE));
        stop.repeat = repeat;
        let mut events = silent(vec![stop]);
        events.extend(extra.clone());
        let r = run(&p, &scenario(&p, "13d", events));
        if has(&r.trace, "window.elapsed_healthy") && has(&r.trace, "coordination.agreed") {
            prop_assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
        }
        let mut events = silent(vec![cancel(&format_span(he + late * 15 * MINUTE))]);
        events.extend(extra);
        let r = run(&p, &scenario(&p, "13d", events));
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

// ---------------------------------------------------------------------------------------------
// 9. The security review of semantics 2 (I0400). Each finding is first a test that failed on the
// branch as reviewed (efed1994); the fix made it pass and no other test was weakened for it.

/// The journalist plan with a duress reply that reaches `help` only through its own friends'
/// quorum: window -duress-> friends-d -collected-> quorum-d -met-> help.
fn guarded_duress_plan(effect: Effect, stand_down: Option<StandDown>) -> Plan {
    let mut p = v2();
    set_duress(&mut p);
    let mut fd = p.node("friends").unwrap().clone();
    fd.id = "friends-d".into();
    let mut qd = p.node("quorum").unwrap().clone();
    qd.id = "quorum-d".into();
    if let NodeSpec::Quorum { attestation, .. } = &mut qd.spec {
        *attestation = "friends-d".into();
    }
    let help = action(&p, "help", effect, stand_down);
    p.nodes.extend([fd, qd, help]);
    p.edges.extend([
        edge("window", "duress", "friends-d"),
        edge("friends-d", "contact", "confirmed"),
        edge("friends-d", "collected", "quorum-d"),
        edge("friends-d", "unknown", "review"),
        edge("quorum-d", "met", "help"),
        edge("quorum-d", "unmet", "review"),
        edge("quorum-d", "unknown", "review"),
    ]);
    p
}

/// A duress reply on the signature channel a day in, and the two friends' attestations of no
/// contact that let its quorum meet.
fn duress_track(more: Vec<SimEvent>) -> Vec<SimEvent> {
    let mut v = vec![
        duress("1d", "ch.git", None),
        attest("1d1h", "friend.ana"),
        attest("1d2h", "friend.ben"),
    ];
    v.extend(more);
    v
}

fn signed_reply(after: &str) -> SimEvent {
    at(
        after,
        Act::Confirm {
            channel: "ch.git".into(),
            tamper: None,
        },
    )
}

/// The log with one more entry received at `at`, every position renumbered.
fn with_entry(log: &[LogEntry], at: i64, evidence: Evidence) -> Vec<LogEntry> {
    let mut v: Vec<LogEntry> = log.to_vec();
    let i = v.partition_point(|e| parse_instant(&e.at).unwrap() <= at);
    v.insert(
        i,
        LogEntry {
            seq: 0,
            at: format_instant(at),
            source: "simulator".into(),
            evidence,
        },
    );
    for (j, e) in v.iter_mut().enumerate() {
        e.seq = j as u64;
    }
    v
}

fn now(t: &Trace) -> i64 {
    parse_instant(&t.now).unwrap()
}

fn opened(t: &Trace) -> i64 {
    parse_instant(&t.cycles[0].opened_at).unwrap()
}

/// B1: a code is derived from the statement, so whoever holds the plan computes the duress code
/// too. A duress reply counts only as a signature, and a duress window needs a signature channel.
#[test]
fn review_b1_a_duress_reply_is_refused_on_a_code_channel() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    for channel in ["ch.email", "ch.sms"] {
        let r = run(&p, &scenario(&p, "2d", vec![duress("1d", channel, None)]));
        assert!(
            !has(&r.trace, "evidence.accepted.duress_reply"),
            "{channel}"
        );
        assert!(has(&r.trace, "evidence.rejected.bad_code"), "{channel}");
    }
    let mut q = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    if let NodeSpec::Challenge { channels, .. } = node_mut(&mut q, "challenge") {
        channels.retain(|c| c != "ch.git");
    }
    assert!(
        errors(&q).contains(&"duress_needs_signature_channel".to_string()),
        "{:?}",
        errors(&q)
    );
}

/// B1: everything the principal's own device shows after a duress reply is what it shows after
/// a confirmation: the cycle closes confirmed, the next challenge arrives, and a stand-down is
/// answered the same. The evaluator alone knows.
#[test]
fn review_b1_the_principal_sees_a_duress_reply_as_a_confirmation() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let reply = |duress_reply: bool, after: &str| {
        if duress_reply {
            duress(after, "ch.git", None)
        } else {
            signed_reply(after)
        }
    };
    for extra in [vec![], vec![cancel("1d2h")], vec![cancel("2d")]] {
        let play = |d: bool| {
            let mut v = vec![reply(d, "1d")];
            v.extend(extra.clone());
            let s = scenario(&p, "15d", v);
            run(&p, &s)
        };
        let (a, b) = (play(true), play(false));
        let cancels = |r: &gf_engine::sim::SimResult| {
            (r.log.iter())
                .filter(|e| matches!(e.evidence, Evidence::Cancel { .. }))
                .count()
        };
        assert_eq!(cancels(&a), extra.len(), "{:?}", a.unmaterialized);
        assert_eq!(cancels(&b), extra.len(), "{:?}", b.unmaterialized);
        assert!(has(&a.trace, "evidence.accepted.duress_reply"));
        assert!(!has(&b.trace, "evidence.accepted.duress_reply"));
        assert_eq!(
            principal_view(&p, &a.log, &a.trace),
            principal_view(&p, &b.log, &b.trace),
            "{:?}",
            rules(&a.trace)
        );
        let next = |t: &Trace| {
            t.requests
                .iter()
                .any(|r| matches!(r, Request::Challenge { cycle: 1, .. }))
        };
        assert!(next(&a.trace) && next(&b.trace));
    }
}

/// B2: a duress reply reaches a class C effect only through a friends' quorum, so nobody who
/// can only send the reply hands anything over. A class A notice may still follow it directly.
#[test]
fn review_b2_a_duress_reply_reaches_class_c_only_through_the_friends_quorum() {
    let direct = duress_plan(to_lawyer(), Some(corroborated()));
    assert!(
        errors(&direct).contains(&"class_boundary".to_string()),
        "{:?}",
        errors(&direct)
    );
    let p = fixture("defense-blackmail");
    let r = run(&p, &scenario(&p, "8d", vec![duress("1d", "ch.git", None)]));
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
    let notice = Effect::SafetyNotice {
        recipients: vec!["rcpt.lawyer".into()],
        reason: NoticeReason::Duress,
    };
    let n = duress_plan(notice, Some(corroborated()));
    assert!(validate(&n).ok, "{:?}", errors(&n));
    let ok = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    assert!(validate(&ok).ok, "{:?}", errors(&ok));
}

/// B2: someone who signs a duress reply and then revokes the principal's key does not lock the
/// principal's stand-down out of the duress action: with the friends' corroboration it stops it.
#[test]
fn review_b2_a_self_revocation_after_a_duress_reply_locks_out_no_stand_down() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let base = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    assert_eq!(
        effects(&base.trace),
        ["simulated_release"],
        "{:?}",
        rules(&base.trace)
    );
    let he = hold_end(&base.trace, "help");
    let span = |o: i64| format_span(he + o);
    let r = run(
        &p,
        &scenario(
            &p,
            "8d",
            duress_track(vec![
                revoke("1d3h", "key.principal", None, None),
                cancel(&span(-600 * MINUTE)),
                corroborate(&span(-300 * MINUTE), "friend.ana", None),
                corroborate(&span(-200 * MINUTE), "friend.ben", None),
            ]),
        ),
    );
    assert!(
        has(&r.trace, "cancel.corroborated"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
}

/// B3: a coerced principal cannot stop a duress action alone by revoking the coordinators or the
/// friends a stand-down needs: while it is open, a revocation the principal's key signs is a
/// stand-down that waits for corroboration, and the action keeps its keys.
#[test]
fn review_b3_coerced_revocations_never_stop_a_duress_action() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let r = run(
        &p,
        &scenario(
            &p,
            "8d",
            duress_track(vec![
                revoke("1d3h", "coord.a", Some("principal"), None),
                revoke("1d4h", "coord.b", Some("principal"), None),
            ]),
        ),
    );
    assert_eq!(
        effects(&r.trace),
        ["simulated_release"],
        "{:?}",
        rules(&r.trace)
    );
    assert!(has(&r.trace, "cancel.awaiting_corroboration"));
    let base = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    let he = hold_end(&base.trace, "help");
    let span = |o: i64| format_span(he + o);
    let r = run(
        &p,
        &scenario(
            &p,
            "8d",
            duress_track(vec![
                cancel(&span(-600 * MINUTE)),
                revoke(&span(-500 * MINUTE), "friend.ana", Some("principal"), None),
                revoke(&span(-400 * MINUTE), "friend.ben", Some("principal"), None),
            ]),
        ),
    );
    assert!(
        !has(&r.trace, "cancel.corroboration_impossible"),
        "{:?}",
        rules(&r.trace)
    );
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

/// B3: a revision is signed by the key of the revision it replaces, names it, and never lowers
/// the semantics; a revocation outlives the revision it was made under.
#[test]
fn review_b3_a_revision_is_signed_by_the_key_it_replaces() {
    let prev = sign(v2());
    let digest = validate(&prev).digest.unwrap();
    let child = |p: &Plan| {
        let mut n = p.clone();
        n.revision = prev.revision + 1;
        n.parent_digest = Some(digest.clone());
        n.authorization = None;
        n
    };
    // another key names itself the principal and signs: alone it looks authorized
    let mut forged = child(&prev);
    for v in &mut forged.verifiers {
        if v.id == "key.principal" {
            v.public_key = test_public_key("key.attacker");
        }
    }
    let forged = authorize(forged, &test_signing_key("key.attacker"));
    assert!(validate(&forged).ok);
    let codes = |n: &Plan| -> Vec<String> {
        validate_revision(&prev, n)
            .into_iter()
            .map(|i| i.code)
            .collect()
    };
    assert!(
        codes(&forged).contains(&"revision_not_signed_by_parent".to_string()),
        "{:?}",
        codes(&forged)
    );
    // a downgrade to semantics 1
    let down = sign(child(&fixture("journalist")));
    assert!(codes(&down).contains(&"semantics_downgrade".to_string()));
    // the honest successor passes
    let next = sign(child(&prev));
    assert!(codes(&next).is_empty(), "{:?}", codes(&next));
    // a semantics 2 revision after 1 names its parent
    let mut orphan = prev.clone();
    orphan.revision = 2;
    orphan.authorization = None;
    let orphan = authorize(orphan, &test_signing_key("key.principal"));
    assert!(errors(&orphan).contains(&"needs_parent_digest".to_string()));
    // a friend's revocation made under revision 1 still holds under revision 2
    let r = run(
        &prev,
        &scenario(
            &prev,
            "13d",
            silent(vec![revoke("1h", "friend.cyril", None, None)]),
        ),
    );
    assert!(has(&r.trace, "revocation.accepted"));
    let t = evaluate(&next, &r.log, now(&r.trace));
    assert!(has(&t, "revocation.accepted"), "{:?}", rules(&t));
}

/// M1: once the principal's key is revoked, silence proves nothing: the principal could not
/// answer. A guarded effect pauses as unknown; a class A notice of lost contact may still go.
#[test]
fn review_m1_silence_after_a_self_revocation_releases_nothing() {
    let p = sign(v2());
    let r = run(
        &p,
        &scenario(
            &p,
            "13d",
            silent(vec![revoke("1h", "key.principal", None, None)]),
        ),
    );
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
    assert!(has(&r.trace, "principal.revoked"), "{:?}", rules(&r.trace));
    assert_eq!(r.trace.status.state, "paused");
}

/// M2: an action on a path through duress takes only a corroborated stand-down.
#[test]
fn review_m2_a_duress_path_takes_only_a_corroborated_stand_down() {
    let p = guarded_duress_plan(to_lawyer(), Some(StandDown::Plain));
    assert!(
        errors(&p).contains(&"needs_corroborated_stand_down".to_string()),
        "{:?}",
        errors(&p)
    );
}

/// M2: a cancel binds this cycle's challenge nonce and an expiry, so one signed before the
/// challenge existed stops nothing; and a late reply by code, which whoever holds the plan can
/// compute, is no stand-down under semantics 2.
#[test]
fn review_m2_a_cancel_signed_ahead_or_a_late_code_stops_nothing() {
    let p = sign(v2());
    let digest = validate(&p).digest.unwrap();
    let base = run(&p, &scenario(&p, "13d", silent(vec![])));
    assert_eq!(effects(&base.trace), ["simulated_release"]);
    let he = hold_end(&base.trace, "release");
    let early: Evidence = serde_json::from_value(json!({
        "type": "cancel",
        "cycle": 0,
        "signature": sign_statement(
            &test_signing_key("key.principal"),
            &gf_model::evidence::cancel_statement(&digest, 0)
        ),
    }))
    .unwrap();
    let log = with_entry(&base.log, opened(&base.trace) + he - 600 * MINUTE, early);
    let t = evaluate(&p, &log, now(&base.trace));
    assert_eq!(effects(&t), ["simulated_release"], "{:?}", rules(&t));
    let late_code = at(
        &format_span(he - 600 * MINUTE),
        Act::Confirm {
            channel: "ch.sms".into(),
            tamper: None,
        },
    );
    let r = run(&p, &scenario(&p, "13d", silent(vec![late_code])));
    assert_eq!(
        effects(&r.trace),
        ["simulated_release"],
        "{:?}",
        rules(&r.trace)
    );
    // a signed cancel or a signed late reply still stands it down
    let when = format_span(he - 600 * MINUTE);
    for sd in [cancel(&when), signed_reply(&when)] {
        let r = run(&p, &scenario(&p, "13d", silent(vec![sd])));
        assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
    }
}

/// M3: a corroboration is its own statement: a signature over a friend's attestation, nonce and
/// all, corroborates nothing.
#[test]
fn review_m3_a_corroboration_is_its_own_statement() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let digest = validate(&p).digest.unwrap();
    let base = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    let he = hold_end(&base.trace, "help");
    let with_cancel = run(
        &p,
        &scenario(
            &p,
            "8d",
            duress_track(vec![cancel(&format_span(he - 600 * MINUTE))]),
        ),
    );
    let (nonce, expires_at) = with_cancel
        .trace
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Corroboration {
                nonce, expires_at, ..
            } => Some((nonce.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap();
    let mut log = with_cancel.log.clone();
    for (o, friend) in [(300, "friend.ana"), (200, "friend.ben")] {
        let basis = sha256_tagged(b"synthetic basis");
        let st = gf_model::evidence::attestation_statement(
            &digest,
            0,
            &nonce,
            friend,
            Observation::Contact,
            &basis,
            &expires_at,
        );
        // a corroboration whose signature is the friend's over the attestation statement
        let ev: Evidence = serde_json::from_value(json!({
            "type": "corroboration", "friend": friend, "cycle": 0, "action": "help",
            "nonce": nonce, "expires_at": expires_at,
            "signature": sign_statement(&test_signing_key(friend), &st),
        }))
        .unwrap();
        log = with_entry(&log, opened(&base.trace) + he - o * MINUTE, ev);
    }
    let t = evaluate(&p, &log, now(&with_cancel.trace));
    assert!(!has(&t, "cancel.corroborated"), "{:?}", rules(&t));
    assert_eq!(effects(&t), ["simulated_release"]);
}

/// M3: under `revocation: required` a friend's contact counts only when complete revocation
/// data covers it, like an attestation of no contact or an acknowledgment.
#[test]
fn review_m3_a_contact_counts_only_under_revocation_data() {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    p.revocation = Some(RevocationPolicy::Required);
    let p = sign(p);
    // revocation data covers the attestations and the acknowledgments, not the corroborations
    let covered = |more: Vec<SimEvent>| {
        let mut v = duress_track(vec![status("1d", "2d", true), status("4d", "2h", true)]);
        v.extend(more);
        run(&p, &scenario(&p, "8d", v))
    };
    let base = covered(vec![]);
    assert_eq!(
        effects(&base.trace),
        ["simulated_release"],
        "{:?}",
        rules(&base.trace)
    );
    let he = hold_end(&base.trace, "help");
    let span = |o: i64| format_span(he + o);
    let r = covered(vec![
        cancel(&span(-600 * MINUTE)),
        corroborate(&span(-300 * MINUTE), "friend.ana", None),
        corroborate(&span(-200 * MINUTE), "friend.ben", None),
    ]);
    assert!(
        !has(&r.trace, "cancel.corroborated"),
        "{:?}",
        rules(&r.trace)
    );
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

/// M3: a revocation carries the time it was signed and counts only soon after it, so one signed
/// long ago and held back fires nothing.
#[test]
fn review_m3_a_revocation_signed_long_ago_fires_nothing() {
    let p = sign(v2());
    let digest = validate(&p).digest.unwrap();
    let base = run(&p, &scenario(&p, "13d", silent(vec![])));
    let _ = digest;
    let issued_at = base.trace.cycles[0].opened_at.clone();
    let st = gf_model::evidence::revoke_statement(&p.id, "friend.ana", &issued_at);
    let held: Evidence = serde_json::from_value(json!({
        "type": "revocation", "verifier": "friend.ana", "issued_at": issued_at,
        "signature": sign_statement(&test_signing_key("friend.ana"), &st),
    }))
    .unwrap();
    let log = with_entry(&base.log, opened(&base.trace) + 8 * DAY, held);
    let t = evaluate(&p, &log, now(&base.trace));
    assert!(!has(&t, "revocation.accepted"), "{:?}", rules(&t));
}

/// M4: a publication is approved by its own signature over the content and the preview, and a
/// corroborated stand-down belongs to duress paths only.
#[test]
fn review_m4_a_publication_is_approved_on_its_own() {
    let with = |approval: Option<String>| {
        let mut p = publishing();
        if let NodeSpec::Action { publication, .. } = node_mut(&mut p, "release") {
            publication.as_mut().unwrap().approval = approval;
        }
        p
    };
    assert!(
        validate(&with(Some(approve(
            &p_id(),
            "release",
            "doc.dossier",
            "doc.preview"
        ))))
        .ok
    );
    let p = with(None);
    assert!(
        errors(&p).contains(&"needs_publication_approval".to_string()),
        "{:?}",
        errors(&p)
    );
    // an approval of another preview, or the plan signature alone, approves nothing
    for a in [
        approve(&p_id(), "release", "doc.dossier", "doc.dossier"),
        sign(publishing()).authorization.unwrap().signature,
    ] {
        let p = with(Some(a));
        assert!(
            errors(&p).contains(&"bad_publication_approval".to_string()),
            "{:?}",
            errors(&p)
        );
    }
    let mut q = v2();
    if let NodeSpec::Action { stand_down, .. } = node_mut(&mut q, "release") {
        *stand_down = Some(corroborated());
    }
    assert!(
        errors(&q).contains(&"corroborated_off_duress".to_string()),
        "{:?}",
        errors(&q)
    );
}

/// M5: a fallback is a new effect with a deadline: a failure reported after it, a stand-down
/// before the failure, give none; a failure that reconciles an unclear delivery may.
#[test]
fn review_m5_a_fallback_has_a_deadline_and_reads_stand_downs() {
    let mut p = v2();
    if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "release") {
        *fallback = Some(Fallback {
            document: Some("doc.dossier".into()),
            recipients: vec!["rcpt.lawyer".into()],
            within: None,
        });
    }
    let p = sign(p);
    let play = |d: Option<Delivery>, more: Vec<SimEvent>| {
        let mut s = scenario(&p, "13d", silent(more));
        s.delivery = d;
        run(&p, &s)
    };
    let base = play(None, vec![]);
    let id = base
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_release")
        .unwrap()
        .effect_id
        .clone();
    let he = opened(&base.trace) + hold_end(&base.trace, "release");
    let failed = |state| Evidence::Delivery {
        effect: id.clone(),
        state,
    };
    // reported thirty days on
    let log = with_entry(&base.log, he + 30 * DAY, failed(DeliveryState::Failed));
    let t = evaluate(&p, &log, he + 31 * DAY);
    assert!(!has(&t, "effect.fallback"), "{:?}", rules(&t));
    // a stand-down after the effect, before the failure
    let r = play(
        Some(Delivery::Failed),
        vec![cancel(&format_span(
            hold_end(&base.trace, "release") + 5 * MINUTE,
        ))],
    );
    assert!(has(&r.trace, "effect.delivery_failed"));
    assert!(!has(&r.trace, "effect.fallback"), "{:?}", rules(&r.trace));
    // unclear, then failed: the failure reconciles it, and the fallback follows
    let r = play(Some(Delivery::Unclear), vec![]);
    let log = with_entry(&r.log, he + 3600, failed(DeliveryState::Failed));
    let t = evaluate(&p, &log, he + 2 * 3600);
    assert!(has(&t, "effect.fallback"), "{:?}", rules(&t));
}

/// M6: a notice's words are derived from a declared purpose, never free text a template could
/// use to threaten or expose someone.
#[test]
fn review_m6_a_notify_message_is_never_free_text() {
    let mut p = v2();
    if let NodeSpec::Action { effect, .. } = node_mut(&mut p, "release") {
        *effect = Effect::SimulatedNotify {
            recipients: vec!["rcpt.editor".into()],
            message: "We know where you live; everything goes public tomorrow.".into(),
        };
    }
    assert!(
        errors(&p).contains(&"undeclared_message".to_string()),
        "{:?}",
        errors(&p)
    );
}

/// Minor: a valid duress reply opens its action even when another reply (here a code, which
/// whoever holds the plan can compute) closed the window first.
#[test]
fn review_minor_a_duress_reply_outranks_an_earlier_confirmation() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let first = at(
        "1h",
        Act::Confirm {
            channel: "ch.email".into(),
            tamper: None,
        },
    );
    let mut events = vec![first];
    events.extend(duress_track(vec![]));
    let r = run(&p, &scenario(&p, "8d", events));
    assert!(
        has(&r.trace, "evidence.accepted.duress_reply"),
        "{:?}",
        rules(&r.trace)
    );
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

/// Minor: text from the log (an effect id, a verifier id) reaches no trace text unchecked.
#[test]
fn review_minor_input_text_never_reaches_the_trace() {
    let p = sign(v2());
    let base = run(&p, &scenario(&p, "13d", silent(vec![])));
    let at0 = opened(&base.trace) + 12 * DAY;
    let log = with_entry(
        &base.log,
        at0,
        Evidence::Delivery {
            effect: "<script>alert(1)</script>".into(),
            state: DeliveryState::Failed,
        },
    );
    let revocation: Evidence = serde_json::from_value(json!({
        "type": "revocation", "verifier": "<b>x</b>", "issued_at": format_instant(at0),
        "signature": "00",
    }))
    .unwrap();
    let log = with_entry(&log, at0 + 60, revocation);
    let t = evaluate(&p, &log, now(&base.trace));
    for e in &t.events {
        assert!(!e.detail.contains('<'), "{}: {}", e.rule, e.detail);
    }
}

/// WIP: an escalation notice the carrier failed to deliver bars a publication, like a forgery or
/// an outage.
#[test]
fn review_wip_an_undelivered_escalation_notice_bars_a_publication() {
    let p = sign(publishing());
    let clean = run(&p, &scenario(&p, "13d", silent(vec![])));
    assert_eq!(effects(&clean.trace), ["simulated_publish"]);
    // the carrier fails every delivery, the friends' notices included
    let mut s = scenario(&p, "13d", silent(vec![]));
    s.delivery = Some(Delivery::Failed);
    let r = run(&p, &s);
    let notice = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_escalation_notice")
        .unwrap();
    let reported = r.log.iter().any(
        |e| matches!(&e.evidence, Evidence::Delivery { effect, .. } if *effect == notice.effect_id),
    );
    assert!(reported, "the escalation notice gets no delivery report");
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
}

/// WIP: a key that is revoked revokes nobody, the principal's included.
#[test]
fn review_wip_a_revoked_principal_revokes_nobody() {
    let p = sign(v2());
    let r = run(
        &p,
        &scenario(
            &p,
            "2d",
            vec![
                revoke("1h", "key.principal", None, None),
                revoke("2h", "friend.ana", Some("principal"), None),
            ],
        ),
    );
    let accepted = r
        .trace
        .events
        .iter()
        .filter(|e| e.rule == "revocation.accepted")
        .count();
    assert_eq!(accepted, 1, "{:?}", rules(&r.trace));
}

/// WIP: revocation data counts only when a coordinator signed it.
#[test]
fn review_wip_revocation_data_is_signed() {
    let text = std::fs::read_to_string(
        root().join("fixtures/scenarios/defense-whistleblower.scenario.json"),
    )
    .unwrap();
    let s = gf_engine::sim::parse_scenario(&text).unwrap();
    let p = fixture("defense-whistleblower");
    let r = run(&p, &s);
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    let signed = r.log.iter().any(|e| {
        matches!(e.evidence, Evidence::RevocationStatus { .. })
            && serde_json::to_value(&e.evidence)
                .unwrap()
                .get("signature")
                .is_some()
    });
    assert!(signed, "revocation data carries no signature");
    // the same data, signed by a key the plan does not know
    let forged: Vec<LogEntry> = r
        .log
        .iter()
        .cloned()
        .map(|mut e| {
            if let Evidence::RevocationStatus { .. } = e.evidence {
                let mut v = serde_json::to_value(&e.evidence).unwrap();
                v["signature"] = json!(sign_statement(
                    &test_signing_key("key.attacker"),
                    &json!({"forged": true})
                ));
                e.evidence = serde_json::from_value(v).unwrap();
            }
            e
        })
        .collect();
    let t = evaluate(&p, &forged, now(&r.trace));
    assert!(effects(&t).is_empty(), "{:?}", rules(&t));
}

/// WIP: an effect is prepared when the coordinators agree and started when its hold ends.
#[test]
fn review_wip_prepared_comes_before_started() {
    let p = sign(v2());
    let r = run(&p, &scenario(&p, "13d", silent(vec![])));
    let when = |rule: &str| {
        let e = r.trace.events.iter().find(|e| e.rule == rule).unwrap();
        parse_instant(&e.at).unwrap()
    };
    assert!(when("effect.prepared") < when("effect.started"));
}

/// Ours: the reason an effect names is the path it took, never another's.
#[test]
fn review_the_reason_of_an_effect_is_the_path_it_took() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let r = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    let i = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_release")
        .unwrap();
    assert!(!i.reason.contains("window elapsed healthy"), "{}", i.reason);
    assert!(i.reason.contains("duress"), "{}", i.reason);
}

/// D01 (I0403) names the duress reply as its only trigger: no other route hands the bundle to
/// the lawyer.
#[test]
fn review_d01_hands_the_bundle_over_only_after_a_duress_reply() {
    let p = fixture("defense-blackmail");
    let r = run(&p, &scenario(&p, "13d", silent(vec![])));
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
}

/// D03: the text of a stand-down waiting for corroboration says when it came, not that it came
/// after the window.
#[test]
fn review_d03_a_stand_down_is_told_with_its_own_timing() {
    let text = std::fs::read_to_string(
        root().join("fixtures/scenarios/defense-duress-reply.scenario.json"),
    )
    .unwrap();
    let s = gf_engine::sim::parse_scenario(&text).unwrap();
    let r = run(&fixture("defense-duress-reply"), &s);
    let e = r
        .trace
        .events
        .iter()
        .find(|e| e.rule == "cancel.awaiting_corroboration")
        .unwrap();
    let end = parse_instant(&r.trace.cycles[0].deadlines["window.window_end"]).unwrap();
    assert!(parse_instant(&e.at).unwrap() < end);
    assert!(!e.detail.contains("after the window"), "{}", e.detail);
}

/// D03: one corroboration is read once, never again as a repeat where the hold starts.
#[test]
fn review_a_corroboration_is_read_once() {
    let p = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let base = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    let agreed = base
        .trace
        .events
        .iter()
        .find(|e| e.rule == "coordination.agreed")
        .unwrap();
    let a = parse_instant(&agreed.at).unwrap() - opened(&base.trace);
    let r = run(
        &p,
        &scenario(
            &p,
            "8d",
            duress_track(vec![
                cancel(&format_span(a - 3600)),
                corroborate(&format_span(a), "friend.ana", None),
            ]),
        ),
    );
    let read: Vec<(u64, &str)> = r
        .trace
        .events
        .iter()
        .filter_map(|e| Some((e.evidence?, e.rule.as_str())))
        .collect();
    assert!(read.iter().any(|(_, r)| *r == "attestation.corroborates"));
    for (seq, rule) in &read {
        if *rule == "attestation.corroborates" {
            assert!(
                !read.contains(&(*seq, "evidence.counted_once")),
                "{:?}",
                rules(&r.trace)
            );
        }
    }
}

/// D13: a reply refused because its key is revoked counts among the window's refusals.
#[test]
fn review_d13_a_reply_refused_as_revoked_counts_among_the_refusals() {
    let text = std::fs::read_to_string(
        root().join("fixtures/scenarios/defense-seized-phone.scenario.json"),
    )
    .unwrap();
    let s = gf_engine::sim::parse_scenario(&text).unwrap();
    let r = run(&fixture("defense-seized-phone"), &s);
    let e = r
        .trace
        .events
        .iter()
        .find(|e| e.rule == "window.elapsed_healthy")
        .unwrap();
    assert!(e.detail.contains("rejected 1"), "{}", e.detail);
    assert!(has(&r.trace, "evidence.rejected.revoked"));
}

/// D15: a friend whose key is revoked is asked nothing more, and the threshold stays.
#[test]
fn review_d15_a_revoked_friend_is_asked_nothing_more() {
    let text = std::fs::read_to_string(
        root().join("fixtures/scenarios/defense-compromised-contact.scenario.json"),
    )
    .unwrap();
    let s = gf_engine::sim::parse_scenario(&text).unwrap();
    let p = fixture("defense-compromised-contact");
    let r = run(&p, &s);
    let asked: Vec<&String> = r
        .trace
        .requests
        .iter()
        .flat_map(|q| match q {
            Request::Escalation { friends, .. } => friends.iter().collect(),
            _ => vec![],
        })
        .collect();
    assert_eq!(asked, ["friend.ben", "friend.cyril"]);
    let told = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_escalation_notice")
        .unwrap();
    assert!(!told.recipients.contains(&"friend.ana".to_string()));
    let NodeSpec::Quorum { threshold, .. } = &p.node("quorum").unwrap().spec else {
        unreachable!()
    };
    assert_eq!(*threshold, 2);
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

/// D17: a notice of an unverified state follows only an unknown edge, never silence or a reply.
#[test]
fn review_d17_a_notice_of_an_unverified_state_follows_only_unknown() {
    let p = fixture("defense-cut-off");
    let mut q = p.clone();
    q.edges
        .retain(|e| !(e.from == "window" && e.on == "elapsed"));
    q.edges.push(edge("window", "elapsed", "notice-unverified"));
    assert!(
        errors(&q).contains(&"unsafe_notice_path".to_string()),
        "{:?}",
        errors(&q)
    );
    let text =
        std::fs::read_to_string(root().join("fixtures/scenarios/defense-cut-off.scenario.json"))
            .unwrap();
    let r = run(&p, &gf_engine::sim::parse_scenario(&text).unwrap());
    let i = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_safety_notice")
        .unwrap();
    assert_eq!(i.node, "notice-unverified");
    assert!(i.reason.contains("cannot be verified"), "{}", i.reason);
    assert!(!has(&r.trace, "window.elapsed_healthy"));
}

/// D11: a changed archive is a changed plan: its authorization fails and nothing is handed over.
#[test]
fn review_d11_a_changed_archive_is_refused() {
    let p = fixture("defense-evidence-destruction");
    let mut changed = p.clone();
    changed.documents[0].manifest_digest = Some(manifest("another archive"));
    let r = validate(&changed);
    assert!(matches!(r.authorization, AuthState::Invalid { .. }));
    assert!(r.warnings.iter().any(|w| w.code == "bad_authorization"));
    let text = std::fs::read_to_string(
        root().join("fixtures/scenarios/defense-evidence-destruction.scenario.json"),
    )
    .unwrap();
    let s = gf_engine::sim::parse_scenario(&text).unwrap();
    let run = run(&changed, &s);
    assert!(has(&run.trace, "plan.unauthorized"));
    assert!(effects(&run.trace).is_empty());
    assert_eq!(run.trace.status.state, "paused");
}

/// M2, M3, WIP: every binding of the semantics 2 statements is checked, and a refusal is told.
#[test]
fn review_v2_statements_refuse_every_bad_binding() {
    let p = sign(v2());
    let digest = validate(&p).digest.unwrap();
    let base = run(&p, &scenario(&p, "13d", silent(vec![])));
    let t0 = opened(&base.trace) + 12 * DAY;
    let key = test_signing_key("key.principal");
    let nonce = derive_nonce(&digest, 0, "challenge", "liveness");
    let cancel = |nonce: Option<&str>, expires: Option<&str>| {
        let st = gf_model::evidence::cancel_statement_v2(
            &p.id,
            &digest,
            0,
            nonce.unwrap_or(""),
            expires.unwrap_or(""),
        );
        Evidence::Cancel {
            cycle: 0,
            signature: sign_statement(&key, &st),
            nonce: nonce.map(String::from),
            expires_at: expires.map(String::from),
        }
    };
    let later = format_instant(t0 + DAY);
    let earlier = format_instant(t0 - DAY);
    let revoke = |verifier: &str, issued: &str| {
        let st = gf_model::evidence::revoke_statement(&p.id, verifier, issued);
        Evidence::Revocation {
            verifier: verifier.into(),
            issued_at: issued.into(),
            signature: sign_statement(&test_signing_key(verifier), &st),
        }
    };
    let status = {
        let (from, to) = (format_instant(t0 - DAY), format_instant(t0));
        let st =
            gf_model::evidence::revocation_status_statement(&p.id, "friend.ana", &from, &to, true);
        Evidence::RevocationStatus {
            issuer: "friend.ana".into(),
            from,
            to,
            complete: true,
            signature: sign_statement(&test_signing_key("friend.ana"), &st),
        }
    };
    let cases: Vec<(Evidence, &str)> = vec![
        (
            cancel(None, None),
            "evidence.rejected.needs_nonce_and_expiry",
        ),
        (
            cancel(Some("00"), Some(&later)),
            "evidence.rejected.wrong_nonce",
        ),
        (
            cancel(Some(&nonce), Some(&earlier)),
            "evidence.rejected.expired",
        ),
        (
            cancel(Some(&nonce), Some("yesterday")),
            "evidence.rejected.bad_time",
        ),
        (
            revoke("friend.ben", &later),
            "evidence.rejected.not_yet_valid",
        ),
        (revoke("friend.ben", "soon"), "evidence.rejected.bad_time"),
        (status, "evidence.rejected.not_registered_coordinator"),
    ];
    for (i, (ev, rule)) in cases.into_iter().enumerate() {
        let log = with_entry(&base.log, t0 + i as i64 * 60, ev);
        let t = evaluate(&p, &log, now(&base.trace));
        assert!(has(&t, rule), "{rule}: {:?}", rules(&t));
        assert_eq!(effects(&t), ["simulated_release"], "{rule}");
    }
    // a corroboration bound to another action corroborates nothing
    let g = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let gd = validate(&g).digest.unwrap();
    let base = run(&g, &scenario(&g, "8d", duress_track(vec![])));
    let he = opened(&base.trace) + hold_end(&base.trace, "help");
    let (nonce, expires_at) = base
        .trace
        .requests
        .iter()
        .find_map(|r| match r {
            Request::Corroboration {
                nonce, expires_at, ..
            } => Some((nonce.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap();
    let st = gf_model::evidence::corroborate_statement(
        &g.id,
        &gd,
        0,
        "release",
        &nonce,
        "friend.ana",
        &expires_at,
    );
    let ev = Evidence::Corroboration {
        friend: "friend.ana".into(),
        cycle: 0,
        action: "release".into(),
        nonce,
        expires_at,
        signature: sign_statement(&test_signing_key("friend.ana"), &st),
    };
    let t = evaluate(&g, &with_entry(&base.log, he - 60, ev), now(&base.trace));
    assert!(has(&t, "evidence.rejected.wrong_action"), "{:?}", rules(&t));
}

/// B3: a revision keeps its plan id, names its parent's digest and comes right after it.
#[test]
fn review_b3_a_revision_keeps_its_plan_its_parent_and_its_number() {
    let prev = sign(v2());
    let mut other = prev.clone();
    other.id = "another-plan".into();
    other.revision = prev.revision + 3;
    other.parent_digest = Some(sha256_tagged(b"another parent"));
    let codes: Vec<String> = validate_revision(&prev, &other)
        .into_iter()
        .map(|i| i.code)
        .collect();
    for code in [
        "revision_other_plan",
        "revision_parent_mismatch",
        "revision_not_next",
        "revision_not_signed_by_parent",
    ] {
        assert!(codes.contains(&code.to_string()), "{code}: {codes:?}");
    }
    // an unsigned revision is not signed by its parent's key
    let mut bare = prev.clone();
    bare.revision += 1;
    bare.parent_digest = validate(&prev).digest;
    bare.authorization = None;
    assert!(validate_revision(&prev, &bare)
        .iter()
        .any(|i| i.code == "revision_not_signed_by_parent"));
    // under semantics 1 a later revision without its parent is only warned about
    let mut old = fixture("journalist");
    old.revision = 2;
    old.parent_digest = None;
    let r = validate(&old);
    assert!(
        r.warnings.iter().any(|w| w.code == "no_parent"),
        "{:?}",
        r.warnings
    );
}

/// M4, M5: a preview is a pinned document of the plan, and a fallback's deadline is bounded.
#[test]
fn review_m4_m5_a_preview_is_pinned_and_a_fallback_deadline_is_bounded() {
    let preview = |doc: &str, pinned: bool| {
        let mut p = publishing();
        let mut d = p.documents[0].clone();
        d.id = "doc.draft".into();
        d.manifest_digest = pinned.then(|| manifest("doc.draft"));
        p.documents.push(d);
        if let NodeSpec::Action { publication, .. } = node_mut(&mut p, "release") {
            publication.as_mut().unwrap().preview = doc.into();
        }
        errors(&p)
    };
    assert!(preview("doc.nothing", true).contains(&"unknown_document".to_string()));
    assert!(preview("doc.draft", false).contains(&"preview_not_pinned".to_string()));
    let within = |w: &str| {
        let mut p = with_fallback();
        if let NodeSpec::Action { fallback, .. } = node_mut(&mut p, "help") {
            fallback.as_mut().unwrap().within = Some(w.into());
        }
        errors(&p)
    };
    assert!(within("1m").contains(&"span_bounds".to_string()));
    assert!(within("8d").contains(&"span_bounds".to_string()));
    assert!(within("soon").contains(&"bad_span".to_string()));
    assert!(within("2h").is_empty(), "{:?}", within("2h"));
    // a duress window whose challenge is missing is refused for that, not for its channels
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    if let NodeSpec::Window { challenge, .. } = node_mut(&mut p, "window") {
        *challenge = "nothing".into();
    }
    assert!(!errors(&p).contains(&"duress_needs_signature_channel".to_string()));
    // the unverified notice has its words
    let cut = fixture("defense-cut-off");
    let said = gf_model::describe::describe(&cut, &validate(&cut), &|k: &str| k.to_string());
    assert!(said.to_string().contains("notice_unverified"), "{said}");
}

/// M3: corroboration waits for revocation data that comes later, a repeat is one piece of
/// evidence, and a revoked friend corroborates nothing.
#[test]
fn review_m3_a_corroboration_waits_for_revocation_data_and_never_counts_a_revoked_key() {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    p.revocation = Some(RevocationPolicy::Required);
    let p = sign(p);
    let covered = |more: Vec<SimEvent>| {
        let mut v = duress_track(vec![status("1d", "2d", true), status("4d", "2h", true)]);
        v.extend(more);
        run(&p, &scenario(&p, "8d", v))
    };
    let he = hold_end(&covered(vec![]).trace, "help");
    let span = |o: i64| format_span(he + o);
    let r = covered(vec![
        cancel(&span(-600 * MINUTE)),
        corroborate(&span(-300 * MINUTE), "friend.ana", None),
        corroborate(&span(-290 * MINUTE), "friend.ana", None),
        corroborate(&span(-200 * MINUTE), "friend.ben", None),
        status(&span(-400 * MINUTE), "4h", true),
    ]);
    assert!(
        has(&r.trace, "cancel.corroborated"),
        "{:?}",
        rules(&r.trace)
    );
    // the same corroboration sent twice is one piece of evidence
    assert!(has(&r.trace, "evidence.duplicate"));
    // a device that holds the friend's key signs the statement the engine verifies
    let (ev, friend, signature) = (r.log.iter())
        .find_map(|e| match &e.evidence {
            Evidence::Corroboration {
                friend, signature, ..
            } => Some((e.evidence.clone(), friend.clone(), signature.clone())),
            _ => None,
        })
        .unwrap();
    let (signer, st) = ev.statement(&p, &validate(&p).digest.unwrap()).unwrap();
    assert_eq!(signer, friend);
    assert!(gf_model::crypto::verify_statement(&test_public_key(&signer), &st, &signature).is_ok());
    assert!(r
        .trace
        .events
        .iter()
        .any(|e| e.rule == "attestation.corroborates" && e.detail.contains("now covered")));
    assert!(effects(&r.trace).is_empty());
    // a friend who revoked their own key corroborates nothing
    let q = sign(guarded_duress_plan(to_lawyer(), Some(corroborated())));
    let base = run(&q, &scenario(&q, "8d", duress_track(vec![])));
    let he = hold_end(&base.trace, "help");
    let span = |o: i64| format_span(he + o);
    let r = run(
        &q,
        &scenario(
            &q,
            "8d",
            duress_track(vec![
                revoke(&span(-700 * MINUTE), "friend.ana", None, None),
                cancel(&span(-600 * MINUTE)),
                corroborate(&span(-300 * MINUTE), "friend.ana", None),
                corroborate(&span(-200 * MINUTE), "friend.ben", None),
            ]),
        ),
    );
    assert!(
        r.trace
            .events
            .iter()
            .any(|e| e.rule == "evidence.rejected.revoked" && e.detail.contains("corroboration")),
        "{:?}",
        rules(&r.trace)
    );
    assert!(!has(&r.trace, "cancel.corroborated"));
}

/// M5: a delivery report on another effect of the run (a friend's escalation notice) is that
/// effect's, and starts no fallback of the action.
#[test]
fn review_m5_a_report_on_another_effect_is_not_the_actions() {
    let p = with_fallback();
    let r = delivered(&p, Delivery::Acknowledged);
    let other = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind != "simulated_release")
        .map(|i| i.effect_id.clone())
        .expect("an escalation notice");
    let he = opened(&r.trace) + hold_end(&r.trace, "help");
    let log = with_entry(
        &r.log,
        he + 60,
        Evidence::Delivery {
            effect: other,
            state: DeliveryState::Failed,
        },
    );
    let t = evaluate(&p, &log, now(&r.trace));
    assert!(!has(&t, "effect.fallback"), "{:?}", rules(&t));
    assert!(has(&t, "effect.acknowledged"));
}

/// B1, at runtime: a plan that bypassed validation and takes a duress reply without a way on
/// ends the track where it is; the principal's cycle still closes confirmed.
#[test]
fn review_b1_a_duress_reply_with_no_way_on_ends_its_track() {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    p.edges.retain(|e| e.on != "duress");
    let p = authorize(p, &test_signing_key("key.principal"));
    let r = run(&p, &scenario(&p, "8d", duress_track(vec![])));
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
}

/// M3, in the simulator: a revocation signed two days before it is sent is refused as expired,
/// whoever signed it.
#[test]
fn review_m3_a_stale_revocation_is_refused_whoever_signed_it() {
    let p = sign(v2());
    for by in [None, Some("principal"), Some("friend.cyril")] {
        let r = run(
            &p,
            &scenario(
                &p,
                "13d",
                silent(vec![revoke("3d", "friend.cyril", by, Some("stale"))]),
            ),
        );
        assert!(!has(&r.trace, "revocation.accepted"), "{by:?}");
        assert!(
            has(&r.trace, "evidence.rejected.expired"),
            "{by:?}: {:?}",
            rules(&r.trace)
        );
    }
}
