//! Plan semantics 2 (ADR 0019): the duress reply and its sealed track, the corroborated stand-down,
//! revocation and the data that covers it, pinned documents and revisions. Every plan is the
//! journalist fixture under semantics 2 with one change, built here; each test names its rule.

use gf_engine::eval::{
    derive_nonce, evaluate, evaluate_with, principal_view, CycleSummary, DuressTrack, Request,
    Trace, CODE_LATE,
};
use gf_engine::sim::{ending, run, Act, Expect, Scenario, SimEvent, SimResult, SCENARIO_SCHEMA};
use gf_model::canonical::sha256_tagged;
use gf_model::crypto::{sign_statement, test_public_key, test_signing_key, verify_statement};
use gf_model::evidence::{
    ack_statement, attestation_statement, cancel_statement, cancel_statement_v2,
    corroborate_statement, duress_statement, response_statement, revocation_status_statement,
    revoke_statement, CANCEL_FRESH, REVOCATION_FRESH,
};
use gf_model::time::{format_instant, format_span, parse_instant, parse_span, DAY, HOUR, MINUTE};
use gf_model::validate::{
    authorize, parse_and_validate, path_refusal, validate, validate_revision, AuthState, Report,
};
use gf_model::*;
use proptest::prelude::*;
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

fn guarded_duress_plan(effect: Effect, stand_down: Option<StandDown>) -> Plan {
    let mut p = v2();
    set_duress(&mut p);
    let mut fd = p.node("friends").unwrap().clone();
    fd.id = "friends-d".into();
    if let NodeSpec::Attestation {
        contact_threshold, ..
    } = &mut fd.spec
    {
        *contact_threshold = 2;
    }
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

/// The plan of this family, signed: a duress reply leads through two friends to a release of its
/// own, which two of them can stop together with the principal.
fn guarded() -> Plan {
    sign(guarded_duress_plan(to_lawyer(), Some(corroborated())))
}

/// The same under `revocation: required`.
fn guarded_covered() -> Plan {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    p.revocation = Some(RevocationPolicy::Required);
    sign(p)
}

fn contact(after: &str, friend: &str) -> SimEvent {
    at(
        after,
        Act::Attest {
            friend: friend.into(),
            observation: Observation::Contact,
            tamper: None,
        },
    )
}

/// The same act in another cycle.
fn in_cycle(cycle: u32, mut e: SimEvent) -> SimEvent {
    e.cycle = cycle;
    e
}

fn play(p: &Plan, until: &str, events: Vec<SimEvent>) -> SimResult {
    let r = run(p, &scenario(p, until, events));
    assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
    r
}

fn states(t: &Trace) -> Vec<&str> {
    t.duress.iter().map(|d| d.status.state.as_str()).collect()
}

fn outcomes(c: &CycleSummary) -> Vec<&str> {
    c.path.iter().map(|s| s.outcome.as_str()).collect()
}

/// How long after the cycle opened an action's hold ends, on the duress reply's track or not.
fn hold_end(t: &Trace, node: &str) -> i64 {
    let key = format!("{node}.hold_end");
    let tracks = t.duress.iter().map(|d: &DuressTrack| &d.cycle);
    let end = (t.cycles.iter().chain(tracks))
        .find_map(|c| c.deadlines.get(&key))
        .unwrap();
    parse_instant(end).unwrap() - opened(t)
}

/// A time so many minutes from `base`, a span after the cycle opened.
fn by(base: i64, minutes: i64) -> String {
    format_span(base + minutes * MINUTE)
}

fn corroboration_request(t: &Trace) -> (String, String) {
    (t.requests.iter())
        .find_map(|r| match r {
            Request::Corroboration {
                nonce, expires_at, ..
            } => Some((nonce.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap()
}

fn replay_is_exact(p: &Plan, r: &SimResult) {
    let again = evaluate(p, &r.log, now(&r.trace));
    assert_eq!(again.trace_digest, r.trace.trace_digest);
}

// --- Semantics 1 stays as it was ------------------------------------------------------------

/// Evidence only semantics 2 reads is recorded and changes nothing under semantics 1, and no
/// field of semantics 2 is written into its trace.
#[test]
fn semantics_1_ignores_the_evidence_of_semantics_2() {
    let p = fixture("journalist");
    let without = play(&p, "13d", silent(vec![]));
    let log = with_entry(
        &without.log,
        opened(&without.trace) + hold_end(&without.trace, "release") - HOUR,
        Evidence::Corroboration {
            friend: "friend.ana".into(),
            cycle: 0,
            action: "release".into(),
            nonce: "00".into(),
            expires_at: "x".into(),
            signature: "00".into(),
        },
    );
    let t = evaluate(&p, &log, now(&without.trace));
    assert!(has(&t, "evidence.ignored.needs_semantics_2"));
    let r = play(
        &p,
        "13d",
        silent(vec![
            revoke("1h", "friend.ana", None, None),
            status("7d", "3d", false),
        ]),
    );
    assert!(has(&r.trace, "evidence.ignored.needs_semantics_2"));
    assert!(!has(&r.trace, "revocation.accepted"));
    for t in [&without.trace, &t, &r.trace] {
        assert_eq!(effects(t), ["simulated_release"]);
        let text = serde_json::to_string(t).unwrap();
        assert!(!text.contains("sealed") && !text.contains("\"duress\""));
    }
}

// --- The duress reply -----------------------------------------------------------------------

/// A signed duress reply takes the window's `duress` edge on a track of its own, and the release
/// to the named lawyer follows the friends' quorum, the coordinators and the hold. The cycle the
/// principal sees closes confirmed.
#[test]
fn a_signed_duress_reply_opens_a_sealed_track() {
    let p = guarded();
    let r = play(&p, "8d", duress_track(vec![]));
    for rule in [
        "evidence.accepted.duress_reply",
        "window.duress",
        "quorum.met",
        "corroboration.requested",
        "coordination.agreed",
        "duress.track_effected",
        "window.confirmed",
    ] {
        assert!(has(&r.trace, rule), "{rule}: {:?}", rules(&r.trace));
    }
    assert_eq!(r.trace.cycles[0].result, "confirmed");
    assert_eq!(
        outcomes(&r.trace.cycles[0]),
        ["due", "issued", "confirmed", "closed"]
    );
    let [track] = &r.trace.duress[..] else {
        panic!("{:?}", r.trace.duress)
    };
    assert_eq!(
        (track.window.as_str(), track.status.state.as_str()),
        ("window", "effected")
    );
    assert_eq!(
        outcomes(&track.cycle),
        ["duress", "collected", "met", "effected"]
    );
    let given: Vec<_> = r
        .trace
        .intents
        .iter()
        .filter(|i| i.node == "help")
        .collect();
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].recipients, ["rcpt.lawyer"]);
    assert!(given[0].sealed && given[0].reason.contains("signed duress reply"));
    assert_eq!(ending(&p, &r.trace), "effected");
    replay_is_exact(&p, &r);
}

/// The same binding checks as a confirmation refuse a duress reply, on every channel, and a reply
/// by code proves no duress: whoever holds the plan computes the code of any statement.
#[test]
fn a_duress_reply_is_refused_like_a_confirmation() {
    let p = guarded();
    for (channel, tamper, code) in [
        ("ch.git", Some("wrong_nonce"), "wrong_nonce"),
        ("ch.git", Some("wrong_purpose"), "wrong_purpose"),
        ("ch.git", Some("wrong_expiry"), "wrong_expiry"),
        ("ch.git", Some("wrong_cycle"), "wrong_cycle"),
        ("ch.git", Some("wrong_key"), "signature_mismatch"),
        ("ch.git", Some("wrong_digest"), "signature_mismatch"),
        ("ch.git", Some("bad_proof"), "signature_mismatch"),
        ("ch.email", None, "bad_code"),
        ("ch.sms", None, "bad_code"),
        ("ch.fax", None, "channel_not_challenged"),
    ] {
        let r = play(&p, "8d", vec![duress("1d", channel, tamper)]);
        let rule = format!("evidence.rejected.{code}");
        assert!(
            has(&r.trace, &rule),
            "{channel} {tamper:?}: {:?}",
            rules(&r.trace)
        );
        assert!(r.trace.duress.is_empty() && effects(&r.trace).is_empty());
    }
    // A window that agreed no duress reply takes none, and a confirmation is no duress reply.
    let plain = sign(v2());
    let r = play(&plain, "8d", vec![duress("1d", "ch.git", None)]);
    assert!(has(&r.trace, "evidence.rejected.signature_mismatch"));
    assert!(r.trace.duress.is_empty());
    let r = play(&p, "8d", vec![signed_reply("1d")]);
    assert!(has(&r.trace, "window.confirmed") && r.trace.duress.is_empty());
}

/// Another reply may have closed the window first, a code anyone with the plan can compute among
/// them: the duress reply after it still opens its track.
#[test]
fn a_duress_reply_outranks_an_earlier_confirmation() {
    let p = guarded();
    let first = at(
        "1h",
        Act::Confirm {
            channel: "ch.email".into(),
            tamper: None,
        },
    );
    let r = play(&p, "8d", duress_track(vec![first]));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    assert_eq!(states(&r.trace), ["effected"]);
}

/// One reply, one track: a second reply while help is under way opens none, and help that ended
/// without an effect in an earlier cycle does not use up the next one.
#[test]
fn each_window_opens_one_track() {
    let p = guarded();
    let mut events = vec![duress("1d", "ch.git", None), duress("2d", "ch.git", None)];
    events.extend(duress_track(vec![]).into_iter().map(|e| in_cycle(1, e)));
    let r = play(&p, "24d", events);
    assert_eq!(states(&r.trace), ["paused", "effected"]);
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    let cycles: Vec<u32> = r.trace.duress.iter().map(|d| d.cycle.cycle).collect();
    assert_eq!(cycles, [0, 1]);
    // A reply recorded in one cycle opens nothing in another.
    let replay = Act::Replay {
        channel: "ch.git".into(),
        of_cycle: 0,
        duress: true,
    };
    let r = play(
        &p,
        "16d",
        vec![duress("1h", "ch.git", None), in_cycle(1, at("1h", replay))],
    );
    assert!(has(&r.trace, "evidence.duplicate"), "{:?}", rules(&r.trace));
    assert_eq!(r.trace.duress.len(), 1);
}

/// What the principal's own device shows after a duress reply is what it shows after an ordinary
/// reply at the same time: in time, late into the friends' step, into the hold, after the effect,
/// and with a cancel beside it. Only the evaluator's record says what the reply was.
#[test]
fn the_principal_sees_a_duress_reply_as_an_ordinary_one() {
    let p = guarded();
    let reply = |d: bool, after: &str| match d {
        true => duress(after, "ch.git", None),
        false => signed_reply(after),
    };
    let quiet: fn(Vec<SimEvent>) -> Vec<SimEvent> = |more| more;
    type Around = fn(Vec<SimEvent>) -> Vec<SimEvent>;
    let cases: [(&str, Around, Vec<SimEvent>); 9] = [
        ("1d", quiet, vec![]),
        ("1d", quiet, vec![cancel("1d2h")]),
        ("1d", quiet, vec![cancel("8d")]),
        ("1d", quiet, vec![signed_reply("3d")]),
        ("1d", quiet, vec![signed_reply("9d")]),
        ("7d", silent, vec![]),
        ("8d1h", silent, vec![]),
        ("10d12h", silent, vec![]),
        ("12d", silent, vec![]),
    ];
    for (after, base, more) in cases {
        let of = |d: bool| {
            let mut events = base(vec![reply(d, after)]);
            events.extend(more.clone());
            play(&p, "15d", events)
        };
        let (forced, ordinary) = (of(true), of(false));
        assert_eq!(
            principal_view(&p, &forced.log, &forced.trace),
            principal_view(&p, &ordinary.log, &ordinary.trace),
            "{after} {more:?}: {:?}",
            rules(&forced.trace)
        );
        let knows = |r: &SimResult| {
            has(&r.trace, "evidence.accepted.duress_reply")
                || has(&r.trace, "evidence.accepted.late_duress_reply")
        };
        assert!(knows(&forced) && !knows(&ordinary), "{after}");
    }
}

/// A track still waiting is told by the track alone, so a later evaluation only adds events.
#[test]
fn an_open_track_says_what_it_waits_for() {
    let p = guarded();
    let r = play(&p, "1d3h", vec![duress("1d", "ch.git", None)]);
    let [track] = &r.trace.duress[..] else {
        panic!("{:?}", r.trace.duress)
    };
    assert_eq!(track.status.state, "awaiting");
    assert!(track.status.next_deadline.is_some());
    assert_eq!(ending(&p, &r.trace), "awaiting");
    let later = evaluate(&p, &r.log, now(&r.trace) + 2 * DAY);
    let sealed = |t: &Trace| -> Vec<String> {
        let of = t.events.iter().filter(|e| e.sealed);
        of.map(|e| format!("{} {}", e.at, e.rule)).collect()
    };
    let (short, long) = (sealed(&r.trace), sealed(&later));
    assert_eq!(long[..short.len()], short[..]);
}

/// The track may end as the plan's graph says without any effect.
#[test]
fn a_track_can_close_without_an_effect() {
    for (to, state) in [
        ("missed", "missed"),
        ("confirmed", "confirmed"),
        ("review", "paused"),
    ] {
        let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
        p.edges
            .iter_mut()
            .filter(|e| e.on == "duress")
            .for_each(|e| e.to = to.into());
        let p = sign(p);
        let r = play(&p, "8d", vec![duress("1d", "ch.git", None)]);
        assert_eq!(states(&r.trace), [state]);
        assert_eq!(r.trace.cycles[0].result, "confirmed");
    }
}

/// A duress notice needs no quorum: it tells a person, and hands nothing over.
#[test]
fn a_duress_notice_goes_without_the_friends() {
    let notice = Effect::SafetyNotice {
        recipients: vec!["rcpt.lawyer".into()],
        reason: NoticeReason::Duress,
    };
    let p = sign(duress_plan(notice, Some(corroborated())));
    let r = play(&p, "2d", vec![duress("1d", "ch.git", None)]);
    assert_eq!(effects(&r.trace), ["simulated_safety_notice"]);
    assert_eq!(ending(&p, &r.trace), "notified");
    assert!(r
        .trace
        .intents
        .iter()
        .any(|i| i.reason.contains("agreed beforehand for duress")));
}

// --- The runtime is as strict as the validator ----------------------------------------------

/// Evaluate a plan the validator refused as if it had been accepted, with a signed duress reply a
/// day in and the friends' words for its quorum.
fn bypass(p: Plan) -> Trace {
    let p = authorize(p, &test_signing_key("key.principal"));
    let report = validate(&p);
    assert!(!report.errors.is_empty(), "the validator refuses it too");
    let digest = report.digest.clone().unwrap();
    let report = Report {
        ok: true,
        errors: vec![],
        ..report
    };
    let open = parse_instant("2027-01-04T09:00:00Z").unwrap();
    let nonce = derive_nonce(&digest, 0, "challenge", "liveness");
    let expires = format_instant(open + 7 * DAY);
    let key = "key.principal";
    let st = duress_statement(
        &p.id, &digest, 0, "liveness", &nonce, "ch.git", key, &expires,
    );
    let mut log = vec![LogEntry {
        seq: 0,
        at: format_instant(open + DAY),
        source: "simulator".into(),
        evidence: Evidence::Response {
            channel: "ch.git".into(),
            cycle: 0,
            nonce,
            purpose: "liveness".into(),
            verifier: key.into(),
            expires_at: expires,
            proof: sign_statement(&test_signing_key(key), &st),
        },
    }];
    let asked = evaluate_with(&p, &report, &log, open + DAY + HOUR);
    let asked = asked.requests.iter().find_map(|r| match r {
        Request::Escalation {
            nonce, expires_at, ..
        } => Some((nonce.clone(), expires_at.clone())),
        _ => None,
    });
    if let Some((nonce, expires_at)) = asked {
        for friend in ["friend.ana", "friend.ben"] {
            let basis = sha256_tagged(b"synthetic basis");
            let said = Observation::NoContact;
            let st = attestation_statement(&digest, 0, &nonce, friend, said, &basis, &expires_at);
            log.push(LogEntry {
                seq: log.len() as u64,
                at: format_instant(open + DAY + HOUR),
                source: "simulator".into(),
                evidence: Evidence::Attestation {
                    friend: friend.into(),
                    cycle: 0,
                    nonce: nonce.clone(),
                    observation: said,
                    basis_digest: basis,
                    expires_at: expires_at.clone(),
                    signature: sign_statement(&test_signing_key(friend), &st),
                },
            });
        }
    }
    evaluate_with(&p, &report, &log, open + 8 * DAY)
}

/// Whatever the validator refuses on a path through duress, the engine refuses on the path it
/// took, and names the invariant.
#[test]
fn the_runtime_refuses_what_the_validator_refuses_after_duress() {
    let grant = Effect::GrantAccess {
        resource: "repo.archive".into(),
        recipients: vec!["rcpt.lawyer".into()],
        access: Access::Read,
        purpose: "keep it running".into(),
    };
    let publish = Effect::SimulatedPublish {
        document: "doc.dossier".into(),
    };
    let notice = |reason| Effect::SafetyNotice {
        recipients: vec!["rcpt.lawyer".into()],
        reason,
    };
    let corr = Some(corroborated());
    let mut asks_again = duress_plan(to_lawyer(), corr.clone());
    for e in &mut asks_again.edges {
        if e.on == "duress" {
            e.to = "again".into();
        }
    }
    let mut again = asks_again.node("challenge").unwrap().clone();
    again.id = "again".into();
    asks_again.nodes.push(again);
    asks_again.edges.push(edge("again", "issued", "help"));
    asks_again.edges.push(edge("again", "unknown", "review"));
    let mut unpinned = guarded_duress_plan(to_lawyer(), corr.clone());
    unpinned.documents[0].manifest_digest = None;
    for (what, p, rule) in [
        (
            "a grant",
            guarded_duress_plan(grant, corr.clone()),
            "invariant.r1b",
        ),
        (
            "a publication",
            guarded_duress_plan(publish, corr.clone()),
            "invariant.r1b",
        ),
        (
            "no quorum",
            duress_plan(to_lawyer(), corr.clone()),
            "invariant.r1b",
        ),
        (
            "another notice",
            duress_plan(notice(NoticeReason::ContactLost), corr.clone()),
            "invariant.r1b",
        ),
        ("a second question", asks_again, "invariant.r1b"),
        (
            "no stand-down rule",
            guarded_duress_plan(to_lawyer(), None),
            "invariant.semantics_2",
        ),
        (
            "a plain stand-down",
            guarded_duress_plan(to_lawyer(), Some(StandDown::Plain)),
            "invariant.semantics_2",
        ),
        ("an unpinned document", unpinned, "invariant.semantics_2"),
    ] {
        let t = bypass(p);
        assert!(has(&t, rule), "{what}: {:?}", rules(&t));
        assert!(effects(&t).is_empty(), "{what}");
        assert_eq!(states(&t), ["paused"], "{what}");
        assert_eq!(t.cycles[0].result, "confirmed", "{what}");
    }
    // A duress edge that leads nowhere ends the track where it is.
    let mut nowhere = guarded_duress_plan(to_lawyer(), corr);
    nowhere.edges.retain(|e| e.on != "duress");
    assert_eq!(states(&bypass(nowhere)), ["paused"]);
}

/// Off a duress path semantics 2 is checked at runtime too: a corroborated rule, a publication and
/// a guarded effect nobody can stand down are refused on silence.
#[test]
fn the_runtime_refuses_what_the_validator_refuses_on_silence() {
    type Change = fn(&mut Plan);
    let change: [(&str, Change); 4] = [
        ("a corroborated rule", |p| {
            if let NodeSpec::Action { stand_down, .. } = node_mut(p, "release") {
                *stand_down = Some(corroborated());
            }
        }),
        ("a publication", |p| {
            if let NodeSpec::Action { effect, .. } = node_mut(p, "release") {
                *effect = Effect::SimulatedPublish {
                    document: "doc.dossier".into(),
                };
            }
        }),
        ("codes only", |p| {
            if let NodeSpec::Challenge { channels, .. } = node_mut(p, "challenge") {
                channels.retain(|c| c != "ch.git");
            }
        }),
        ("a duress notice", |p| {
            if let NodeSpec::Action { effect, hold, .. } = node_mut(p, "release") {
                *effect = Effect::SafetyNotice {
                    recipients: vec!["rcpt.lawyer".into()],
                    reason: NoticeReason::Duress,
                };
                *hold = "0m".into();
            }
        }),
    ];
    for (what, change) in change {
        let mut p = v2();
        change(&mut p);
        assert!(!errors(&p).is_empty(), "{what}");
        // The log of the accepted plan answers other nonces, so the refused plan is simulated as
        // if it were accepted: only the report differs.
        let t = silent_bypass(p);
        let refused = t.events.iter().find(|e| e.kind == "violation");
        let rule = refused.map(|e| e.rule.as_str());
        let expect = match what {
            "a duress notice" => "invariant.r1b",
            _ => "invariant.semantics_2",
        };
        assert_eq!(rule, Some(expect), "{what}: {:?}", rules(&t));
        assert!(effects(&t).is_empty());
        assert_eq!(t.status.state, "paused");
    }
}

/// Evaluate a refused plan as if it had been accepted, over a healthy silent window and two
/// friends without contact.
fn silent_bypass(p: Plan) -> Trace {
    let p = authorize(p, &test_signing_key("key.principal"));
    let report = Report {
        ok: true,
        errors: vec![],
        ..validate(&p)
    };
    let digest = report.digest.clone().unwrap();
    let open = parse_instant("2027-01-04T09:00:00Z").unwrap();
    let mut log: Vec<LogEntry> = vec![];
    let mut push = |at: i64, evidence| {
        log.push(LogEntry {
            seq: log.len() as u64,
            at: format_instant(at),
            source: "simulator".into(),
            evidence,
        });
        log.clone()
    };
    let mut heard = vec![];
    for channel in ["ch.email", "ch.sms", "ch.git"] {
        heard = push(
            open + 7 * DAY,
            Evidence::ChannelHealth {
                channel: channel.into(),
                from: format_instant(open),
                to: format_instant(open + 7 * DAY),
                status: HealthStatus::Healthy,
                complete: true,
            },
        );
    }
    let asked = evaluate_with(&p, &report, &heard, open + 8 * DAY);
    let (nonce, expires_at) = (asked.requests.iter())
        .find_map(|r| match r {
            Request::Escalation {
                nonce, expires_at, ..
            } => Some((nonce.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap();
    for friend in ["friend.ana", "friend.ben"] {
        let basis = sha256_tagged(b"synthetic basis");
        let said = Observation::NoContact;
        let st = attestation_statement(&digest, 0, &nonce, friend, said, &basis, &expires_at);
        heard = push(
            open + 8 * DAY,
            Evidence::Attestation {
                friend: friend.into(),
                cycle: 0,
                nonce: nonce.clone(),
                observation: said,
                basis_digest: basis,
                expires_at: expires_at.clone(),
                signature: sign_statement(&test_signing_key(friend), &st),
            },
        );
    }
    evaluate_with(&p, &report, &heard, open + 13 * DAY)
}

// --- The corroborated stand-down ------------------------------------------------------------

/// On the duress track a stand-down stops the action only with the listed friends' corroboration,
/// in either order and on a tie at the end of the hold. Alone it is recorded, and the effect
/// follows.
#[test]
fn a_corroborated_stand_down_waits_for_the_listed_friends() {
    let p = guarded();
    let he = hold_end(&play(&p, "8d", duress_track(vec![])).trace, "help");
    let of = |events: Vec<SimEvent>| play(&p, "8d", duress_track(events));
    let (ana, ben) = ("friend.ana", "friend.ben");
    let stopped = [
        vec![
            cancel(&by(he, -600)),
            corroborate(&by(he, -300), ana, None),
            corroborate(&by(he, -120), ben, None),
        ],
        vec![
            corroborate(&by(he, -600), ana, None),
            corroborate(&by(he, -500), ben, None),
            signed_reply(&by(he, -120)),
        ],
        vec![
            cancel(&by(he, -600)),
            corroborate(&by(he, -300), ana, None),
            corroborate(&by(he, 0), ben, None),
        ],
    ];
    for events in stopped {
        let r = of(events);
        assert!(
            has(&r.trace, "cancel.corroborated"),
            "{:?}",
            rules(&r.trace)
        );
        assert!(effects(&r.trace).is_empty());
        assert_eq!(states(&r.trace), ["cancelled"]);
        assert_eq!(r.trace.cycles[0].result, "confirmed");
        replay_is_exact(&p, &r);
    }
    let goes_on = [
        // The principal alone, twice: whoever forced the reply can force this too.
        vec![cancel(&by(he, -600)), signed_reply(&by(he, -500))],
        // The friends alone: nobody asked for a stop.
        vec![
            corroborate(&by(he, -600), ana, None),
            corroborate(&by(he, -500), ben, None),
        ],
        // One of two, twice, and one friend the action does not list.
        vec![
            cancel(&by(he, -600)),
            corroborate(&by(he, -500), ana, None),
            corroborate(&by(he, -400), ana, None),
            corroborate(&by(he, -300), "friend.cyril", None),
        ],
        // A second duress reply asks for no stop.
        vec![
            duress(&by(he, -700), "ch.git", None),
            corroborate(&by(he, -600), ana, None),
            corroborate(&by(he, -500), ben, None),
        ],
    ];
    for events in goes_on {
        let r = of(events);
        assert_eq!(
            effects(&r.trace),
            ["simulated_release"],
            "{:?}",
            rules(&r.trace)
        );
    }
    // A minute late the effect stands.
    let r = of(vec![
        cancel(&by(he, -600)),
        corroborate(&by(he, -300), ana, None),
        corroborate(&by(he, 1), ben, None),
    ]);
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    assert!(has(&r.trace, "cancel.awaiting_corroboration"));
}

/// The rule holds on a path through duress and nowhere else. On silence the person alone stands
/// the plan down, so a plan that says otherwise, or reaches one action both ways, is refused.
#[test]
fn a_corroborated_rule_holds_only_on_duress() {
    let p = guarded();
    let r = play(&p, "13d", silent(vec![cancel("10d12h")]));
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
    assert_eq!(r.trace.cycles[0].result, "cancelled");
    let mut shared = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    for e in &mut shared.edges {
        if e.to == "release" {
            e.to = "help".into();
        }
    }
    shared.nodes.retain(|n| n.id != "release");
    let codes = errors(&shared);
    for code in ["corroborated_off_duress", "mixed_duress_path"] {
        assert!(codes.contains(&code.to_string()), "{codes:?}");
    }
    let t = silent_bypass(shared);
    assert!(has(&t, "invariant.semantics_2") && effects(&t).is_empty());
}

/// One friend who says that they spoke with the person does not end a track whose stand-down
/// needs two: it is the same word, asked at another step.
#[test]
fn one_contact_ends_no_track_that_needs_two() {
    let one = |p: &mut Plan| {
        if let NodeSpec::Attestation {
            contact_threshold, ..
        } = node_mut(p, "friends-d")
        {
            *contact_threshold = 1;
        }
    };
    let mut weak = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    one(&mut weak);
    assert!(errors(&weak).contains(&"contact_below_corroboration".to_string()));
    let p = guarded();
    let events = vec![duress("1d", "ch.git", None), contact("1d1h", "friend.ana")];
    let r = play(&p, "8d", events.clone());
    assert_eq!(states(&r.trace), ["paused"], "{:?}", rules(&r.trace));
    let mut events = events;
    events.push(contact("1d2h", "friend.ben"));
    assert_eq!(states(&play(&p, "8d", events).trace), ["confirmed"]);
}

/// A stand-down that waits for a friend whose key is gone can no longer be decided: no effect.
#[test]
fn a_stand_down_nobody_can_corroborate_any_more_pauses() {
    let p = guarded();
    let gone = vec![revoke("4d2h", "friend.ben", None, None), cancel("4d3h")];
    let r = play(&p, "8d", duress_track(gone.clone()));
    assert!(
        has(&r.trace, "cancel.corroboration_undecided"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    assert_eq!(states(&r.trace), ["paused"]);
    // Nobody asked for a stop, so nothing is undecided, and the quorum stands on other friends.
    let words = [
        duress("1d", "ch.git", None),
        attest("1d1h", "friend.ana"),
        attest("1d2h", "friend.cyril"),
    ];
    let r = play(&p, "8d", [&words[..], &gone[..1]].concat());
    assert_eq!(effects(&r.trace), ["simulated_release"]);
}

/// Every binding of a corroboration is checked, and an attestation never stands in for one.
#[test]
fn a_corroboration_is_its_own_statement() {
    let p = guarded();
    let digest = validate(&p).digest.unwrap();
    let base = play(&p, "8d", duress_track(vec![cancel("5d")]));
    let when = opened(&base.trace) + hold_end(&base.trace, "help") - HOUR;
    let (nonce, expires) = corroboration_request(&base.trace);
    let ev = |friend: &str, cycle, action: &str, nonce: &str, expires: &str| {
        let st = corroborate_statement(&digest, cycle, action, nonce, friend, expires);
        Evidence::Corroboration {
            friend: friend.into(),
            cycle,
            action: action.into(),
            nonce: nonce.into(),
            expires_at: expires.into(),
            signature: sign_statement(&test_signing_key(friend), &st),
        }
    };
    let basis = sha256_tagged(b"synthetic basis");
    let said = Observation::Contact;
    let st = attestation_statement(&digest, 0, &nonce, "friend.ana", said, &basis, &expires);
    let mut attested = ev("friend.ana", 0, "help", &nonce, &expires);
    if let Evidence::Corroboration { signature, .. } = &mut attested {
        *signature = sign_statement(&test_signing_key("friend.ana"), &st);
    }
    for (e, code) in [
        (
            ev("friend.cyril", 0, "help", &nonce, &expires),
            "not_registered_friend",
        ),
        (ev("friend.ana", 1, "help", &nonce, &expires), "wrong_cycle"),
        (
            ev("friend.ana", 0, "release", &nonce, &expires),
            "wrong_action",
        ),
        (ev("friend.ana", 0, "help", "00", &expires), "wrong_nonce"),
        (ev("friend.ana", 0, "help", &nonce, "never"), "wrong_expiry"),
        (attested, "signature_mismatch"),
    ] {
        let t = evaluate(&p, &with_entry(&base.log, when, e), now(&base.trace));
        assert!(
            has(&t, &format!("evidence.rejected.{code}")),
            "{code}: {:?}",
            rules(&t)
        );
        assert_eq!(effects(&t), ["simulated_release"], "{code}");
    }
    // The right one is signed by the friend it names, and no device can sign it for another.
    let good = ev("friend.ana", 0, "help", &nonce, &expires);
    let (signer, st) = good.statement(&p, &digest).unwrap();
    assert_eq!(signer, "friend.ana");
    let Evidence::Corroboration { signature, .. } = &good else {
        unreachable!()
    };
    assert!(verify_statement(&test_public_key("friend.ana"), &st, signature).is_ok());
    // One that comes when nobody was asked is named and read by nothing.
    let t = evaluate(
        &p,
        &with_entry(&base.log, opened(&base.trace) + HOUR, good),
        now(&base.trace),
    );
    assert!(t
        .events
        .iter()
        .any(|e| e.detail.contains("nobody had been asked for it")));
}

// --- Cancel under semantics 2 ---------------------------------------------------------------

/// A cancel names a challenge that was issued and expires soon. The nonce follows from the plan,
/// so a cancel signed before the challenge went out verifies if its expiry fits: the nonce says
/// which cycle is meant, and only the expiry bounds how long the signature can be kept.
#[test]
fn a_cancel_names_an_issued_challenge_and_expires_soon() {
    let p = sign(v2());
    let digest = validate(&p).digest.unwrap();
    let base = play(&p, "13d", silent(vec![]));
    let when = opened(&base.trace) + 10 * DAY;
    let key = test_signing_key("key.principal");
    let nonce = derive_nonce(&digest, 0, "challenge", "liveness");
    let ev = |nonce: Option<&str>, expires: Option<&str>, v1: bool| {
        let (n, e) = (nonce.unwrap_or(""), expires.unwrap_or(""));
        let st = match v1 {
            true => cancel_statement(&digest, 0),
            false => cancel_statement_v2(&p.id, &digest, 0, n, e),
        };
        Evidence::Cancel {
            cycle: 0,
            nonce: nonce.map(String::from),
            expires_at: expires.map(String::from),
            signature: sign_statement(&key, &st),
        }
    };
    let time = |s: i64| format_instant(when + s);
    let n = Some(nonce.as_str());
    for (e, code) in [
        (ev(None, None, true), "needs_nonce_and_expiry"),
        (ev(n, None, false), "needs_nonce_and_expiry"),
        (ev(n, Some(&time(HOUR)), true), "signature_mismatch"),
        (
            ev(Some("00"), Some(&time(HOUR)), false),
            "challenge_not_issued",
        ),
        (ev(n, Some(&time(-1)), false), "expired"),
        (ev(n, Some("tomorrow"), false), "bad_time"),
        (
            ev(n, Some(&time(CANCEL_FRESH + 1)), false),
            "expires_too_late",
        ),
    ] {
        let t = evaluate(&p, &with_entry(&base.log, when, e), now(&base.trace));
        assert!(
            has(&t, &format!("evidence.rejected.{code}")),
            "{code}: {:?}",
            rules(&t)
        );
        assert_eq!(effects(&t), ["simulated_release"], "{code}");
    }
    for expires in [0, CANCEL_FRESH] {
        let good = ev(n, Some(&time(expires)), false);
        let t = evaluate(&p, &with_entry(&base.log, when, good), now(&base.trace));
        assert!(effects(&t).is_empty(), "{expires}: {:?}", rules(&t));
    }
    // Before its challenge went out the same bytes stop nothing: the next cycle's nonce is not
    // issued yet, though anyone with the plan can compute it.
    let p2 = sign(v2());
    let ahead = Act::Cancel {
        of_cycle: Some(1),
        tamper: None,
    };
    let r = play(&p2, "13d", silent(vec![at("9d", ahead)]));
    assert_eq!(
        effects(&r.trace),
        ["simulated_release"],
        "{:?}",
        rules(&r.trace)
    );
}

/// A plain stand-down at or before the end of the hold wins, a tie included; one after it is
/// recorded and takes nothing back. A late reply by code stands nothing down.
#[test]
fn a_plain_stand_down_wins_until_the_hold_ends() {
    let mut p = v2();
    if let NodeSpec::Action { stand_down, .. } = node_mut(&mut p, "release") {
        *stand_down = Some(StandDown::Plain);
    }
    let p = sign(p);
    let he = hold_end(&play(&p, "13d", silent(vec![])).trace, "release");
    for (offset, stops) in [(-60, true), (0, true), (1, false)] {
        for stop in [cancel(&by(he, offset)), signed_reply(&by(he, offset))] {
            let r = play(&p, "13d", silent(vec![stop]));
            assert_eq!(
                effects(&r.trace).is_empty(),
                stops,
                "{offset}: {:?}",
                rules(&r.trace)
            );
            assert_eq!(has(&r.trace, "cancel.after_effect"), !stops);
        }
    }
    let code = at(
        &by(he, -60),
        Act::Confirm {
            channel: "ch.sms".into(),
            tamper: None,
        },
    );
    let r = play(&p, "13d", silent(vec![code]));
    assert_eq!(effects(&r.trace), ["simulated_release"]);
    assert!(has(&r.trace, &format!("evidence.rejected.{CODE_LATE}")));
}

/// A cancel for a cycle that closed already says so the same way with a sealed track and without.
#[test]
fn a_cancel_for_a_closed_cycle_says_that_it_stays_closed() {
    let p = guarded();
    let r = play(&p, "8d", vec![signed_reply("1d"), cancel("2d")]);
    let e = (r.trace.events.iter())
        .find(|e| e.detail.contains("is closed already"))
        .unwrap();
    assert!(
        e.detail.ends_with("that cycle stays as it closed"),
        "{}",
        e.detail
    );
}

// --- Revocation -----------------------------------------------------------------------------

/// A revocation signed by the key itself, or by the principal for a friend or a coordinator,
/// refuses every later entry of that key. One signed by anyone else, or held back for two days,
/// takes no key away.
#[test]
fn a_revoked_key_signs_nothing_more() {
    let p = sign(v2());
    for by in [None, Some("key.principal")] {
        let r = play(
            &p,
            "13d",
            silent(vec![revoke("1h", "friend.ana", by, None)]),
        );
        assert!(has(&r.trace, "revocation.accepted"), "{by:?}");
        assert!(has(&r.trace, "evidence.rejected.revoked"), "{by:?}");
        assert!(
            effects(&r.trace).is_empty(),
            "{by:?}: {:?}",
            rules(&r.trace)
        );
    }
    for (by, tamper, code) in [
        (None, Some("wrong_key"), "signature_mismatch"),
        (Some("friend.ben"), None, "signature_mismatch"),
        (None, Some("stale"), "expired"),
        (Some("key.principal"), Some("stale"), "expired"),
    ] {
        let r = play(
            &p,
            "13d",
            silent(vec![revoke("3d", "friend.ana", by, tamper)]),
        );
        assert!(
            has(&r.trace, &format!("evidence.rejected.{code}")),
            "{:?}",
            rules(&r.trace)
        );
        assert!(!has(&r.trace, "revocation.accepted"));
        assert_eq!(effects(&r.trace), ["simulated_release"]);
    }
    // Two coordinators remain of three and are enough; one is not, and the threshold stays.
    let two = vec![revoke("1h", "coord.a", Some("key.principal"), None)];
    let mut one = two.clone();
    one.push(revoke("1h", "coord.b", Some("key.principal"), None));
    assert_eq!(
        effects(&play(&p, "13d", silent(two)).trace),
        ["simulated_release"]
    );
    let r = play(&p, "13d", silent(one));
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.status.state, "paused");
}

/// What a revocation has to bind, and that no text from the log reaches the trace with it.
#[test]
fn a_revocation_is_bound_and_fresh() {
    let p = sign(v2());
    let base = play(&p, "13d", silent(vec![]));
    // After the acknowledgments, which name the log position of their round.
    let when = opened(&base.trace) + hold_end(&base.trace, "release") - HOUR;
    let ev = |who: &str, signer: &str, issued: &str| Evidence::Revocation {
        verifier: who.into(),
        issued_at: issued.into(),
        signature: sign_statement(
            &test_signing_key(signer),
            &revoke_statement(&p.id, who, issued),
        ),
    };
    let time = |s: i64| format_instant(when + s);
    for (e, code) in [
        (ev("<b>x</b>", "friend.ana", &time(0)), "unknown_verifier"),
        (ev("friend.ana", "friend.ana", "soon"), "bad_time"),
        (ev("friend.ana", "friend.ana", &time(1)), "not_yet_valid"),
        (
            ev("friend.ana", "friend.ana", &time(-REVOCATION_FRESH - 1)),
            "expired",
        ),
        // Nobody but the principal's own key revokes the principal's.
        (
            ev("key.principal", "friend.ana", &time(0)),
            "signature_mismatch",
        ),
    ] {
        let t = evaluate(&p, &with_entry(&base.log, when, e), now(&base.trace));
        assert!(
            has(&t, &format!("evidence.rejected.{code}")),
            "{code}: {:?}",
            rules(&t)
        );
        assert_eq!(effects(&t), ["simulated_release"], "{code}");
        assert!(t.events.iter().all(|e| !e.detail.contains('<')));
    }
    let fresh = ev("friend.ana", "friend.ana", &time(-REVOCATION_FRESH));
    let t = evaluate(
        &p,
        &with_entry(&base.log, when, fresh.clone()),
        now(&base.trace),
    );
    assert!(has(&t, "revocation.accepted"));
    let (signer, st) = fresh.statement(&p, "").unwrap();
    assert_eq!(
        (signer.as_str(), st["plan"].as_str()),
        ("friend.ana", Some(p.id.as_str()))
    );
}

/// A threshold is never lowered to fit who remains: with two of three keys gone the quorum is
/// unknown, and an attestation signed before its key was revoked stops counting.
#[test]
fn a_quorum_is_never_lowered_after_revocation() {
    let p = sign(v2());
    let gone = |f: &str| revoke("1h", f, Some("key.principal"), None);
    let r = play(
        &p,
        "13d",
        silent(vec![gone("friend.ana"), attest("8d2h", "friend.cyril")]),
    );
    assert!(has(&r.trace, "quorum.met"), "{:?}", rules(&r.trace));
    let asked = r.trace.requests.iter().find_map(|q| match q {
        Request::Escalation { friends, .. } => Some(friends.clone()),
        _ => None,
    });
    assert_eq!(asked.unwrap(), ["friend.ben", "friend.cyril"]);
    let r = play(
        &p,
        "13d",
        silent(vec![
            gone("friend.ana"),
            gone("friend.ben"),
            attest("8d2h", "friend.cyril"),
        ]),
    );
    assert!(
        has(&r.trace, "quorum.too_few_eligible"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(effects(&r.trace).is_empty());
    let after = vec![revoke("9d", "friend.ana", Some("key.principal"), None)];
    let r = play(&p, "13d", silent(after));
    assert!(has(&r.trace, "quorum.unmet"), "{:?}", rules(&r.trace));
    assert!(effects(&r.trace).is_empty());
}

/// Once the principal revoked their own key, silence proves nothing, for they could not answer:
/// nothing guarded follows, and a notice that contact was lost may still go. The revoked key
/// answers nothing and revokes nobody.
#[test]
fn silence_after_the_principals_own_revocation_releases_nothing() {
    let p = sign(v2());
    let own = || revoke("1h", "key.principal", None, None);
    let r = play(&p, "13d", silent(vec![own(), signed_reply("1d")]));
    assert!(has(&r.trace, "principal.revoked"), "{:?}", rules(&r.trace));
    assert!(effects(&r.trace).is_empty());
    assert_eq!(r.trace.status.state, "paused");
    let window = r
        .trace
        .events
        .iter()
        .find(|e| e.rule == "window.elapsed_healthy");
    assert!(window.unwrap().detail.contains("rejected 1"), "{window:?}");
    let mut notice = v2();
    if let NodeSpec::Action { effect, hold, .. } = node_mut(&mut notice, "release") {
        *effect = Effect::SafetyNotice {
            recipients: vec!["rcpt.lawyer".into()],
            reason: NoticeReason::ContactLost,
        };
        *hold = "0m".into();
    }
    let r = play(&sign(notice), "13d", silent(vec![own()]));
    assert_eq!(effects(&r.trace), ["simulated_safety_notice"]);
    let others = vec![
        own(),
        revoke("2h", "friend.ana", Some("key.principal"), None),
        own(),
    ];
    let r = play(&p, "2d", others);
    let count = |rule: &str| r.trace.events.iter().filter(|e| e.rule == rule).count();
    assert_eq!(count("revocation.accepted"), 1, "{:?}", rules(&r.trace));
    assert_eq!(count("evidence.rejected.revoked"), 1);
}

/// On a duress track the principal's key takes nobody's away: whoever forced the reply could
/// force that too. It is read as a wish to stop, which waits for the friends, and the key that
/// signed it can still ask again.
#[test]
fn a_revocation_after_a_duress_reply_is_a_wish_to_stop() {
    let p = guarded();
    let he = hold_end(&play(&p, "8d", duress_track(vec![])).trace, "help");
    for who in ["coord.a", "friend.ana", "key.principal"] {
        let gone = revoke("1d3h", who, Some("key.principal"), None);
        let also = revoke("1d4h", "coord.b", Some("key.principal"), None);
        let r = play(&p, "8d", duress_track(vec![gone.clone(), also]));
        assert_eq!(
            effects(&r.trace),
            ["simulated_release"],
            "{who}: {:?}",
            rules(&r.trace)
        );
        assert!(has(&r.trace, "cancel.awaiting_corroboration"));
        let r = play(
            &p,
            "8d",
            duress_track(vec![
                gone,
                corroborate(&by(he, -300), "friend.ana", None),
                corroborate(&by(he, -200), "friend.ben", None),
            ]),
        );
        assert!(
            has(&r.trace, "cancel.corroborated"),
            "{who}: {:?}",
            rules(&r.trace)
        );
        assert!(effects(&r.trace).is_empty());
    }
    // What the key signs after its own revocation is not even a wish.
    let after = vec![revoke("1d3h", "key.principal", None, None), cancel("1d4h")];
    let t = play(&p, "8d", duress_track(after)).trace;
    let waits = rules(&t).into_iter();
    assert_eq!(
        waits
            .filter(|r| *r == "cancel.awaiting_corroboration")
            .count(),
        1
    );
    assert!(has(&t, "evidence.rejected.revoked"), "{:?}", rules(&t));
    assert_eq!(effects(&t), ["simulated_release"]);
    // A friend's own revocation binds there as anywhere.
    let r = play(
        &p,
        "8d",
        duress_track(vec![revoke("1d3h", "friend.ana", None, None)]),
    );
    assert!(effects(&r.trace).is_empty(), "{:?}", rules(&r.trace));
}

// --- What revocation data covers ------------------------------------------------------------

/// Under `revocation: required` attestations and acknowledgments count only when complete data,
/// received after them, covers them; otherwise the quorum is unknown and no round agrees.
#[test]
fn required_data_covers_attestations_and_acknowledgments() {
    let mut p = v2();
    p.revocation = Some(RevocationPolicy::Required);
    let p = sign(p);
    let of = |more: Vec<SimEvent>| play(&p, "13d", silent(more)).trace;
    let t = of(vec![]);
    assert!(has(&t, "evidence.revocation_unverified"), "{:?}", rules(&t));
    assert!(effects(&t).is_empty());
    let t = of(vec![status("7d", "3d", true)]);
    assert!(has(&t, "quorum.met"), "{:?}", rules(&t));
    assert!(!has(&t, "coordination.agreed") && effects(&t).is_empty());
    let t = of(vec![status("7d", "3d", true), status("10d", "2h", true)]);
    assert!(has(&t, "coordination.agreed"), "{:?}", rules(&t));
    assert_eq!(effects(&t), ["simulated_release"]);
    // Data served before the word came says nothing of it.
    let t = of(vec![status("7d", "23h", true)]);
    assert!(!has(&t, "quorum.met"));
}

/// Two coordinators who disagree on whether the data is complete leave it uncovered, whoever
/// spoke first; and a word taken back in the middle of a round counts no more.
#[test]
fn conflicting_data_covers_nothing() {
    let mut p = v2();
    p.revocation = Some(RevocationPolicy::Required);
    let p = sign(p);
    let says = |issuer: &str, after: &str, span: &str, complete: bool, received: &str| {
        at(
            after,
            Act::RevocationStatus {
                span: span.into(),
                complete,
                received: Some(received.into()),
                issuer: Some(issuer.into()),
            },
        )
    };
    for (yes, no) in [("10d", "9d12h"), ("9d12h", "10d")] {
        // The complete data is never received before its span is over.
        let (span, _) = ("2d", ());
        let events = vec![
            says("coord.a", "7d", span, true, yes),
            says("coord.b", "7d", span, false, no),
        ];
        let t = play(&p, "13d", silent(events)).trace;
        assert!(!has(&t, "quorum.met"), "{yes} {no}: {:?}", rules(&t));
        assert!(has(&t, "evidence.revocation_unverified"));
        assert!(effects(&t).is_empty());
    }
    // The first acknowledgment is covered, then the data that covered it is called incomplete.
    let base = play(&p, "13d", silent(vec![status("7d", "3d", true)]));
    let first = (base.log.iter())
        .find(|e| matches!(e.evidence, Evidence::Ack { .. }))
        .expect("an acknowledgment");
    let acked = parse_instant(&first.at).unwrap() - opened(&base.trace);
    let (from, soon) = (format_span(acked - MINUTE), by(acked, 1));
    let t = play(
        &p,
        "13d",
        silent(vec![
            status("7d", "3d", true),
            says("coord.a", &from, "2m", true, &soon),
            says("coord.b", &from, "2m", false, &by(acked, 1)),
        ]),
    )
    .trace;
    assert!(effects(&t).is_empty(), "{:?}", rules(&t));
}

/// Data from a coordinator whose key was revoked covers nothing, nor does data nobody entitled
/// signed.
#[test]
fn a_revoked_or_foreign_issuer_covers_nothing() {
    let mut p = v2();
    p.revocation = Some(RevocationPolicy::Required);
    let p = sign(p);
    let data = || vec![status("7d", "3d", true), status("10d", "2h", true)];
    assert_eq!(
        effects(&play(&p, "13d", silent(data())).trace),
        ["simulated_release"]
    );
    let mut events = data();
    for who in ["coord.a", "coord.b"] {
        events.push(revoke("1h", who, Some("key.principal"), None));
    }
    let t = play(&p, "13d", silent(events)).trace;
    assert!(!has(&t, "quorum.met"), "{:?}", rules(&t));
    assert!(effects(&t).is_empty());
    let base = play(&p, "13d", silent(vec![]));
    let when = opened(&base.trace) + 10 * DAY;
    let (from, to) = (format_instant(when - 3 * DAY), format_instant(when));
    let ev = |issuer: &str, signer: &str, from: &str| Evidence::RevocationStatus {
        issuer: issuer.into(),
        from: from.into(),
        to: to.clone(),
        complete: true,
        signature: sign_statement(
            &test_signing_key(signer),
            &revocation_status_statement(&p.id, issuer, from, &to, true),
        ),
    };
    for (e, code) in [
        (
            ev("friend.ana", "friend.ana", &from),
            "not_registered_coordinator",
        ),
        (ev("coord.z", "coord.a", &from), "unknown_verifier"),
        (ev("coord.a", "coord.b", &from), "signature_mismatch"),
        (ev("coord.a", "coord.a", "then"), "bad_time"),
    ] {
        let t = evaluate(&p, &with_entry(&base.log, when, e), now(&base.trace));
        assert!(
            has(&t, &format!("evidence.rejected.{code}")),
            "{code}: {:?}",
            rules(&t)
        );
        assert!(!has(&t, "quorum.met"), "{code}");
    }
    let good = ev("coord.a", "coord.a", &from);
    let second = ev("coord.b", "coord.b", &from);
    let (signer, st) = good.statement(&p, "").unwrap();
    assert_eq!(
        (signer.as_str(), st["issuer"].as_str()),
        ("coord.a", Some("coord.a"))
    );
    let log = with_entry(&with_entry(&base.log, when, good), when, second);
    let t = evaluate(&p, &log, now(&base.trace));
    assert!(has(&t, "quorum.met"), "{:?}", rules(&t));
}

/// On a duress track the friends' corroborations and contacts need the same cover, a later report
/// may bring it, and what would stop the action but is not covered gives no effect either.
#[test]
fn a_corroboration_and_a_contact_need_cover_on_the_track() {
    let p = guarded_covered();
    let data = |more: Vec<SimEvent>| {
        let mut v = duress_track(vec![status("1d", "2d", true), status("4d", "2h", true)]);
        v.extend(more);
        play(&p, "8d", v)
    };
    let base = data(vec![]);
    assert_eq!(
        effects(&base.trace),
        ["simulated_release"],
        "{:?}",
        rules(&base.trace)
    );
    let he = hold_end(&base.trace, "help");
    let stop = || {
        vec![
            cancel(&by(he, -600)),
            corroborate(&by(he, -300), "friend.ana", None),
            corroborate(&by(he, -200), "friend.ben", None),
        ]
    };
    let r = data(stop());
    assert!(
        !has(&r.trace, "cancel.corroborated"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(has(&r.trace, "cancel.corroboration_undecided"));
    assert!(effects(&r.trace).is_empty());
    let mut covered = stop();
    covered.push(status(&by(he, -400), "4h", true));
    let r = data(covered.clone());
    assert!(
        has(&r.trace, "cancel.corroborated"),
        "{:?}",
        rules(&r.trace)
    );
    assert_eq!(states(&r.trace), ["cancelled"]);
    // Two contacts nothing covers: the track cannot tell, and pauses. Covered, they close it.
    let met = |more: Vec<SimEvent>| {
        let mut v = vec![
            duress("1d", "ch.git", None),
            contact("1d1h", "friend.ana"),
            contact("1d2h", "friend.ben"),
        ];
        v.extend(more);
        play(&p, "8d", v)
    };
    let r = met(vec![]);
    assert!(
        has(&r.trace, "evidence.revocation_unverified"),
        "{:?}",
        rules(&r.trace)
    );
    assert_eq!(states(&r.trace), ["paused"]);
    assert_eq!(
        states(&met(vec![status("1d", "1d", true)]).trace),
        ["confirmed"]
    );
}

/// A friend corroborates, is covered, and then loses the key or the cover: the word is withdrawn.
#[test]
fn a_corroboration_is_withdrawn_with_its_key_or_its_cover() {
    let p = guarded();
    let he = hold_end(&play(&p, "8d", duress_track(vec![])).trace, "help");
    let r = play(
        &p,
        "8d",
        duress_track(vec![
            corroborate(&by(he, -500), "friend.ana", None),
            revoke(&by(he, -400), "friend.ana", None, None),
            corroborate(&by(he, -300), "friend.ben", None),
            cancel(&by(he, -200)),
        ]),
    );
    assert!(
        has(&r.trace, "corroboration.withdrawn"),
        "{:?}",
        rules(&r.trace)
    );
    assert!(!has(&r.trace, "cancel.corroborated"));
    assert!(effects(&r.trace).is_empty(), "undecided is not permission");
}

// --- Revisions and pinned content -----------------------------------------------------------

/// The authorization pins the content and the recipients: a change to either after signing makes
/// it invalid, and the plan pauses.
#[test]
fn content_and_recipients_are_pinned_by_the_authorization() {
    let signed = guarded();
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
        let t = play(&changed, "8d", vec![]).trace;
        assert_eq!(t.status.state, "paused");
        assert!(has(&t, "plan.unauthorized") && effects(&t).is_empty());
    }
}

/// A revision is signed by the principal's key of the revision it replaces, names that one, comes
/// right after it and never lowers the semantics. A friend's revocation outlives the revision.
#[test]
fn a_revision_is_signed_by_the_key_it_replaces() {
    let prev = sign(v2());
    let digest = validate(&prev).digest.unwrap();
    let child = |p: &Plan| {
        let mut n = p.clone();
        n.revision = prev.revision + 1;
        n.parent_digest = Some(digest.clone());
        n.authorization = None;
        n
    };
    let codes = |n: &Plan| -> Vec<String> {
        let found = validate_revision(&prev, n).into_iter();
        found.map(|i| i.code).collect()
    };
    let next = sign(child(&prev));
    assert_eq!(codes(&next), Vec::<String>::new());
    // Another key names itself the principal: alone that plan looks authorized.
    let mut forged = child(&prev);
    for v in &mut forged.verifiers {
        if v.id == "key.principal" {
            v.public_key = test_public_key("key.attacker");
        }
    }
    let forged = authorize(forged, &test_signing_key("key.attacker"));
    assert_eq!(validate(&forged).authorization, AuthState::Valid);
    assert_eq!(codes(&forged), ["revision_not_signed_by_parent"]);
    assert_eq!(codes(&child(&prev)), ["revision_not_signed_by_parent"]);
    let down = sign(child(&fixture("journalist")));
    assert_eq!(codes(&down), ["semantics_downgrade"]);
    let mut other = prev.clone();
    other.id = "another-plan".into();
    other.revision = u32::MAX;
    let all = codes(&other);
    for code in [
        "revision_other_plan",
        "revision_parent_mismatch",
        "revision_not_next",
    ] {
        assert!(all.contains(&code.to_string()), "{code}: {all:?}");
    }
    let r = play(
        &prev,
        "13d",
        silent(vec![revoke("1h", "friend.cyril", None, None)]),
    );
    let t = evaluate(&next, &r.log, now(&r.trace));
    assert!(has(&t, "revocation.accepted"), "{:?}", rules(&t));
}

/// A coordinator whose key is revoked between its acknowledgment and the next one counts no more:
/// the round that had one and gets one has one, and nothing is agreed.
#[test]
fn an_acknowledgment_is_withdrawn_with_its_key() {
    let p = sign(v2());
    let base = play(&p, "13d", silent(vec![]));
    assert_eq!(effects(&base.trace), ["simulated_release"]);
    let is_ack = |e: &&LogEntry| matches!(e.evidence, Evidence::Ack { .. });
    let acks: Vec<&LogEntry> = base.log.iter().filter(is_ack).collect();
    let Evidence::Ack { coordinator, .. } = &acks[0].evidence else {
        unreachable!("filtered above")
    };
    let came = parse_instant(&acks[0].at).unwrap();
    let issued_at = format_instant(came);
    let st = revoke_statement(&p.id, coordinator, &issued_at);
    let revocation = Evidence::Revocation {
        verifier: coordinator.clone(),
        issued_at,
        signature: sign_statement(&test_signing_key("key.principal"), &st),
    };
    // The entries before the round stay as they were; one acknowledgment follows the revocation.
    let until = base.log.iter().position(|e| e == acks[0]).unwrap();
    let mut log = with_entry(&base.log[..=until], came + 1, revocation);
    log = with_entry(&log, came + 2, acks[1].evidence.clone());
    let t = evaluate(&p, &log, now(&base.trace));
    assert!(has(&t, "coordination.ack_withdrawn"), "{:?}", rules(&t));
    assert!(!has(&t, "coordination.agreed") && effects(&t).is_empty());
}

// --- The words -------------------------------------------------------------------------------

/// A plan in words says what a duress reply starts and who has to confirm a stand-down, in both
/// languages, and never that one signature stops such an action.
#[test]
fn the_words_say_what_a_duress_reply_starts_and_what_stops_it() {
    for lang in ["cs", "en"] {
        let file = root().join(format!("site/static/gen/words.{lang}.json"));
        let dictionary: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let words = |key: &str| match dictionary.get(key) {
            Some(said) => said.clone(),
            None => panic!("{lang}: no words for {key}"),
        };
        let keys = |p: &Plan| {
            let described = gf_model::describe::describe(p, &validate(p), &words).to_string();
            let said = |key: &&str| {
                let words = words(key);
                let parts = words.split(['{', '}']).step_by(2);
                parts.into_iter().all(|part| described.contains(part))
            };
            let all = [
                "say_duress",
                "say_hold_corroborated",
                "say_hold",
                "say_late",
                "say_late_signed",
                "say_notice_duress",
                "say_then_notice_duress",
            ];
            all.iter().filter(|k| said(k)).copied().collect::<Vec<_>>()
        };
        assert_eq!(keys(&fixture("journalist")), ["say_hold", "say_late"]);
        assert_eq!(
            keys(&guarded()),
            [
                "say_duress",
                "say_hold_corroborated",
                "say_hold",
                "say_late_signed"
            ]
        );
        let notice = Effect::SafetyNotice {
            recipients: vec!["rcpt.lawyer".into()],
            reason: NoticeReason::Duress,
        };
        let told = keys(&duress_plan(notice, Some(corroborated())));
        for key in [
            "say_notice_duress",
            "say_then_notice_duress",
            "say_hold_corroborated",
        ] {
            assert!(told.contains(&key), "{lang} {key}: {told:?}");
        }
        assert_eq!(
            words("outcome_duress"),
            ["pod nátlakem", "under duress"][usize::from(lang == "en")]
        );
    }
}

// --- The simulator --------------------------------------------------------------------------

/// The acts of this family are written and read back, and one that makes no sense is refused with
/// its reason, not skipped.
#[test]
fn the_simulator_plays_the_defensive_acts() {
    let p = guarded();
    let refused = |e: SimEvent| {
        let r = run(&p, &scenario(&p, "8d", duress_track(vec![e])));
        assert_eq!(r.unmaterialized.len(), 1);
        r.unmaterialized[0].clone()
    };
    for e in [
        revoke("2d", "friend.ana", None, Some("odd")),
        corroborate("4d6h", "friend.ana", Some("odd")),
    ] {
        assert!(refused(e).contains("unknown tamper 'odd'"));
    }
    let early = at(
        "2d",
        Act::RevocationStatus {
            span: "1d".into(),
            complete: true,
            received: Some("2d1h".into()),
            issuer: None,
        },
    );
    assert!(refused(early).contains("cannot be received"));
    let nobody = vec![
        corroborate("1h", "friend.ana", None),
        contact("1h", "friend.ana"),
    ];
    let r = run(&p, &scenario(&p, "8d", nobody));
    assert!(r.unmaterialized[0].contains("no corroboration was asked"));
    assert!(r.unmaterialized[1].contains("no escalation was opened"));
    for (act, text) in [
        (
            revoke("1h", "friend.ana", None, None).act,
            r#"{"do":"revoke","verifier":"friend.ana"}"#,
        ),
        (
            corroborate("1h", "friend.ana", Some("wrong_nonce")).act,
            r#"{"do":"corroborate","friend":"friend.ana","tamper":"wrong_nonce"}"#,
        ),
    ] {
        let written = serde_json::to_value(&act).unwrap();
        let back: Act = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(
            (back == act, &written),
            (true, &serde_json::from_str(text).unwrap())
        );
    }
    // A forged corroboration is played and refused by the engine.
    let he = hold_end(&play(&p, "8d", duress_track(vec![])).trace, "help");
    for (tamper, code) in [
        ("wrong_nonce", "wrong_nonce"),
        ("wrong_key", "signature_mismatch"),
    ] {
        let forged = corroborate(&by(he, -60), "friend.ana", Some(tamper));
        let t = play(&p, "8d", duress_track(vec![forged])).trace;
        assert!(
            has(&t, &format!("evidence.rejected.{code}")),
            "{:?}",
            rules(&t)
        );
    }
    // A scenario says how each track ended.
    let expect = |duress: &[&str]| {
        let mut s = scenario(&p, "8d", duress_track(vec![]));
        let text = serde_json::json!({"state": "awaiting", "duress": duress});
        s.expect = Some(serde_json::from_value::<Expect>(text).unwrap());
        run(&p, &s).failures.len()
    };
    assert_eq!((expect(&["effected"]), expect(&[])), (0, 1));
}

/// A plan whose principal answers by nothing that signs issues no cancel under semantics 2 without
/// a challenge, and a plan without coordinators has nobody to serve revocation data.
#[test]
fn a_cancel_and_a_status_need_somebody_to_speak_to() {
    let p = sign(v2());
    let s = scenario(&p, "2d", vec![cancel("1d"), status("1d", "1h", true)]);
    let mut quiet = p.clone();
    quiet.verifiers.retain(|v| v.role != Role::Coordinator);
    let r = run(&quiet, &s);
    assert!(!r.trace.events.is_empty() && !has(&r.trace, "revocation.accepted"));
}

// --- Over random logs -----------------------------------------------------------------------

fn noise() -> impl Strategy<Value = SimEvent> {
    let after = (0i64..(6 * 24 * 4)).prop_map(|q| format_span(q * 15 * MINUTE));
    let channel = prop_oneof![Just("ch.email"), Just("ch.sms"), Just("ch.git")];
    let tamper = prop_oneof![
        Just(None),
        Just(Some("wrong_nonce")),
        Just(Some("wrong_key")),
        Just(Some("wrong_cycle"))
    ];
    let friend = prop_oneof![Just("friend.ana"), Just("friend.ben"), Just("friend.cyril")];
    let key = prop_oneof![
        Just("friend.ana"),
        Just("friend.ben"),
        Just("coord.a"),
        Just("coord.b"),
        Just("key.principal")
    ];
    let act = prop_oneof![
        (channel.clone(), tamper.clone()).prop_map(|(c, t)| duress("0h", c, t).act),
        (channel, tamper).prop_map(|(c, t)| Act::Confirm {
            channel: c.into(),
            tamper: t.map(String::from)
        }),
        friend.clone().prop_map(|f| corroborate("0h", f, None).act),
        friend.clone().prop_map(|f| attest("0h", f).act),
        friend.prop_map(|f| contact("0h", f).act),
        (key, any::<bool>())
            .prop_map(|(k, own)| { revoke("0h", k, (!own).then_some("key.principal"), None).act }),
        (1u32..50, any::<bool>()).prop_map(|(h, c)| status("0h", &format!("{h}h"), c).act),
        Just(cancel("0h").act),
    ];
    (after, act, 1u32..=2).prop_map(|(after, act, repeat)| SimEvent {
        cycle: 0,
        after,
        act,
        repeat,
    })
}

/// The outcomes of a path as the validator's flags.
fn path_flags(c: &CycleSummary) -> u8 {
    let on = |kind: &str, o: &str| c.path.iter().any(|s| s.kind == kind && s.outcome == o);
    let reply = c.path.iter().position(|s| s.outcome == "duress");
    let after = reply.is_some_and(|i| c.path[i..].iter().any(|s| s.outcome == "met"));
    u8::from(on("window", "elapsed"))
        | u8::from(on("quorum", "met")) << 1
        | u8::from(c.path.iter().any(|s| s.outcome == "unknown")) << 2
        | u8::from(on("window", "sos")) << 3
        | u8::from(on("window", "duress")) << 4
        | u8::from(after) << 5
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever arrives, in any order, repeated or cut off: every effect follows a path the
    /// validator allows, a signed duress reply opens at most one track a window, an unsigned plan
    /// gives nothing, and the same log gives the same trace.
    #[test]
    fn no_log_gives_an_effect_off_its_path(
        extra in proptest::collection::vec(noise(), 0..14),
        forced in any::<bool>(),
        signed in any::<bool>(),
        required in any::<bool>(),
        cut in 1i64..(14 * 24),
    ) {
        let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
        p.revocation = required.then_some(RevocationPolicy::Required);
        let p = if signed { sign(p) } else { p };
        let base = if forced { duress_track(extra) } else { silent(extra) };
        let r = run(&p, &scenario(&p, &format_span(cut * HOUR), base));
        for i in r.trace.intents.iter().filter(|i| i.kind == "simulated_release") {
            prop_assert!(signed);
            let NodeSpec::Action { effect, .. } = &p.node(&i.node).unwrap().spec else { unreachable!() };
            let of = match i.sealed {
                true => r.trace.duress.iter().map(|d| &d.cycle).find(|c| c.cycle == i.cycle),
                false => r.trace.cycles.iter().find(|c| c.cycle == i.cycle),
            };
            let flags = path_flags(of.unwrap());
            prop_assert!(path_refusal(effect, flags).is_none(), "{flags}");
            prop_assert_eq!(flags & 16 != 0, i.sealed);
        }
        let windows: std::collections::BTreeSet<_> =
            r.trace.duress.iter().map(|d| (d.cycle.cycle, &d.window)).collect();
        prop_assert_eq!(windows.len(), r.trace.duress.len());
        let again = evaluate(&p, &r.log, now(&r.trace));
        prop_assert_eq!(again.trace_digest, r.trace.trace_digest);
    }

    /// An ordinary reply and a duress reply at the same moment give the principal the same view,
    /// whatever else arrives and whenever the run is cut.
    #[test]
    fn no_log_shows_the_principal_what_a_reply_was(
        extra in proptest::collection::vec(noise(), 0..10),
        quarter in 0i64..(13 * 24 * 4),
        cut in 1i64..(20 * 24),
    ) {
        let p = guarded();
        let when = format_span(quarter * 15 * MINUTE);
        // What a track asks of friends depends on it, so only the log both runs share is added.
        let base = run(&p, &scenario(&p, &format_span(20 * DAY), silent(extra)));
        let digest = validate(&p).digest.unwrap();
        let open = opened(&base.trace);
        let nonce = derive_nonce(&digest, 0, "challenge", "liveness");
        let expires = format_instant(open + 7 * DAY);
        let at = open + gf_model::time::parse_span(&when).unwrap();
        let view = |statement: fn(&str, &str, u32, &str, &str, &str, &str, &str) -> serde_json::Value| {
            let key = "key.principal";
            let st = statement(&p.id, &digest, 0, "liveness", &nonce, "ch.git", key, &expires);
            let reply = Evidence::Response {
                channel: "ch.git".into(), cycle: 0, nonce: nonce.clone(), purpose: "liveness".into(),
                verifier: key.into(), expires_at: expires.clone(),
                proof: sign_statement(&test_signing_key(key), &st),
            };
            let end = open + cut * HOUR;
            let mut log = with_entry(&base.log, at, reply);
            log.retain(|e| parse_instant(&e.at).unwrap() <= end);
            let t = evaluate(&p, &log, end);
            principal_view(&p, &log, &t)
        };
        prop_assert_eq!(view(response_statement), view(duress_statement));
    }
}

// --- What the adversarial review of 2 January 2027 found --------------------------------------

/// A log written entry by entry against a plan, accepted or not: each answer reads its request from
/// the trace so far.
struct Hand {
    p: Plan,
    report: Report,
    digest: String,
    log: Vec<LogEntry>,
}

impl Hand {
    fn new(p: Plan) -> Hand {
        let p = authorize(p, &test_signing_key("key.principal"));
        let report = Report {
            ok: true,
            errors: vec![],
            ..validate(&p)
        };
        let digest = report.digest.clone().unwrap();
        let log = vec![];
        Hand {
            p,
            report,
            digest,
            log,
        }
    }

    fn time(after: &str) -> i64 {
        parse_instant("2027-01-04T09:00:00Z").unwrap() + parse_span(after).unwrap()
    }

    fn at(&self, after: &str) -> Trace {
        evaluate_with(&self.p, &self.report, &self.log, Hand::time(after))
    }

    fn say(&mut self, after: &str, evidence: Evidence) {
        self.log = with_entry(&self.log, Hand::time(after), evidence);
    }

    fn healthy(&mut self, from: &str, to: &str) {
        for channel in ["ch.email", "ch.sms", "ch.git"] {
            let report = Evidence::ChannelHealth {
                channel: channel.into(),
                from: format_instant(Hand::time(from)),
                to: format_instant(Hand::time(to)),
                status: HealthStatus::Healthy,
                complete: true,
            };
            self.say(to, report);
        }
    }

    fn attest(&mut self, after: &str, said: Observation, friends: &[&str]) {
        let asked = self.at(after).requests.into_iter().rev();
        let (nonce, expires_at) = asked
            .filter_map(|r| match r {
                Request::Escalation {
                    nonce, expires_at, ..
                } => Some((nonce, expires_at)),
                _ => None,
            })
            .next()
            .unwrap();
        for friend in friends {
            self.say(
                after,
                attestation(&self.digest, friend, 0, said, &nonce, &expires_at),
            );
        }
    }

    fn reply_under_duress(&mut self, after: &str) {
        let asked = self.at(after).requests.into_iter().rev();
        let (nonce, expires_at) = asked
            .filter_map(|r| match r {
                Request::Challenge {
                    nonce, expires_at, ..
                } => Some((nonce, expires_at)),
                _ => None,
            })
            .next()
            .unwrap();
        let said = reply(&self.p, &self.digest, true, "ch.git", &nonce, &expires_at);
        self.say(after, said);
    }

    fn acknowledge(&mut self, after: &str, coordinators: &[&str]) {
        let asked = self.at(after).requests.into_iter().rev();
        let Some(round) = asked
            .filter(|r| matches!(r, Request::Round { .. }))
            .collect::<Vec<_>>()
            .into_iter()
            .next()
        else {
            return;
        };
        for c in coordinators {
            self.say(after, acknowledgment(&self.digest, c, &round));
        }
    }
}

fn attestation(
    digest: &str,
    friend: &str,
    cycle: u32,
    said: Observation,
    nonce: &str,
    expires_at: &str,
) -> Evidence {
    let basis = sha256_tagged(b"synthetic basis");
    let st = attestation_statement(digest, cycle, nonce, friend, said, &basis, expires_at);
    Evidence::Attestation {
        friend: friend.into(),
        cycle,
        nonce: nonce.into(),
        observation: said,
        basis_digest: basis,
        expires_at: expires_at.into(),
        signature: sign_statement(&test_signing_key(friend), &st),
    }
}

/// The principal's answer to a question of cycle 0, as a duress reply or an ordinary one.
fn reply(
    p: &Plan,
    digest: &str,
    duress: bool,
    channel: &str,
    nonce: &str,
    expires_at: &str,
) -> Evidence {
    let key = "key.principal";
    let statement = [response_statement, duress_statement][usize::from(duress)];
    let st = statement(
        &p.id, digest, 0, "liveness", nonce, channel, key, expires_at,
    );
    Evidence::Response {
        channel: channel.into(),
        cycle: 0,
        nonce: nonce.into(),
        purpose: "liveness".into(),
        verifier: key.into(),
        expires_at: expires_at.into(),
        proof: sign_statement(&test_signing_key(key), &st),
    }
}

fn acknowledgment(digest: &str, coordinator: &str, asked: &Request) -> Evidence {
    let Request::Round {
        cycle,
        action,
        round,
        evidence_position,
        deadline,
        ..
    } = asked
    else {
        unreachable!("only a round is acknowledged")
    };
    let vote = Vote::Proceed;
    let st = ack_statement(
        digest,
        *cycle,
        action,
        *round,
        *evidence_position,
        deadline,
        coordinator,
        vote,
    );
    Evidence::Ack {
        coordinator: coordinator.into(),
        cycle: *cycle,
        action: action.clone(),
        round: *round,
        evidence_position: *evidence_position,
        deadline: deadline.clone(),
        vote,
        signature: sign_statement(&test_signing_key(coordinator), &st),
    }
}

/// A node copied under another name.
fn copy(p: &Plan, id: &str, name: &str) -> Node {
    let mut n = p.node(id).unwrap().clone();
    n.id = name.into();
    n
}

/// A second question after `from` ends with `on`, a day long, whose duress reply leads to `to`.
fn ask_again(p: &mut Plan, from: &str, on: &str, elapsed: &str, to: &str) {
    let (again, mut window) = (copy(p, "challenge", "again"), copy(p, "window", "window-2"));
    window.spec = NodeSpec::Window {
        challenge: "again".into(),
        duration: "1d".into(),
        required_confirmations: 1,
        min_healthy_channels: 2,
        duress: true,
    };
    p.nodes.extend([again, window]);
    p.edges.retain(|e| !(e.from == from && e.on == on));
    p.edges.extend([
        edge(from, on, "again"),
        edge("again", "issued", "window-2"),
        edge("again", "unknown", "review"),
        edge("window-2", "confirmed", "confirmed"),
        edge("window-2", "elapsed", elapsed),
        edge("window-2", "unknown", "review"),
        edge("window-2", "duress", to),
    ]);
}

/// B1. The friends met before the person asked for help said nothing about that: a quorum counts
/// for a duress reply only after it, in the validator and on the path a track took.
#[test]
fn a_quorum_met_before_the_duress_reply_is_not_the_one_after_it() {
    let mut p = v2();
    let help = action(&p, "help", to_lawyer(), Some(corroborated()));
    p.nodes.push(help);
    ask_again(&mut p, "quorum", "met", "release", "help");
    let found = validate(&p).errors;
    let at_help: Vec<_> = (found.iter())
        .map(|e| (e.code.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(at_help, [("class_boundary", "nodes.help")]);
    let mut h = Hand::new(p);
    h.healthy("0h", "7d");
    h.attest(
        "7d1h",
        Observation::NoContact,
        &["friend.ana", "friend.ben"],
    );
    h.reply_under_duress("10d1h");
    h.acknowledge("10d2h", &["coord.a", "coord.b"]);
    let t = h.at("13d");
    assert!(
        has(&t, "quorum.met") && has(&t, "invariant.r1b"),
        "{:?}",
        rules(&t)
    );
    assert_eq!((effects(&t).len(), states(&t)), (0, vec!["paused"]));
}

/// B2. The principal's key cannot keep a person from giving up their own: on the track, where the
/// principal's revocation does not bind, the person's own one does.
#[test]
fn a_key_gives_itself_up_after_the_principal_revoked_it() {
    let p = guarded();
    for who in ["coord.b", "friend.ana"] {
        let mut s = scenario(
            &p,
            "8d",
            duress_track(vec![
                revoke("1d3h", who, Some("key.principal"), None),
                revoke("1d5h", who, None, None),
                revoke("1d6h", who, None, None),
            ]),
        );
        let away = serde_json::json!({"offline_rounds": [0, 1]});
        (s.coordinators).insert("coord.c".into(), serde_json::from_value(away).unwrap());
        let t = run(&p, &s).trace;
        assert!(effects(&t).is_empty(), "{who}: {:?}", rules(&t));
        let count = |rule: &str| rules(&t).into_iter().filter(|r| *r == rule).count();
        assert_eq!(
            (count("revocation.accepted"), count("evidence.duplicate")),
            (2, 1)
        );
    }
}

/// A plan whose cycle asks twice, each time for a duress reply that leads to the same friends: one
/// of two confirmations in the first day is no answer.
fn twice() -> Plan {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    if let NodeSpec::Window {
        duration,
        required_confirmations,
        ..
    } = node_mut(&mut p, "window")
    {
        *duration = "1d".into();
        *required_confirmations = 2;
    }
    ask_again(&mut p, "window", "elapsed", "friends", "friends-d");
    p.nodes.retain(|n| n.id != "policy");
    p.edges.retain(|e| e.from != "policy");
    sign(p)
}

fn healthy(after: &str, span: &str) -> Vec<SimEvent> {
    (["ch.email", "ch.sms", "ch.git"].into_iter())
        .map(|c| health(after, c, span, HealthStatus::Healthy))
        .collect()
}

fn health(after: &str, channel: &str, span: &str, status: HealthStatus) -> SimEvent {
    at(
        after,
        Act::Health {
            channel: channel.into(),
            span: span.into(),
            status,
            complete: true,
            received: None,
        },
    )
}

/// S1. A second duress reply while help is under way joins it: the two can neither undo each other
/// nor give one effect twice, however fast the coordinators are.
#[test]
fn two_duress_replies_in_a_cycle_start_one_help() {
    let p = twice();
    for delay in ["10m", "1h", "5h"] {
        let mut events = healthy("0h", "1d");
        events.extend([duress("20h", "ch.git", None), duress("26h", "ch.git", None)]);
        events.extend([attest("21h", "friend.ana"), attest("22h", "friend.ben")]);
        events.extend([attest("27h", "friend.cyril")]);
        let mut s = scenario(&p, "9d", events);
        for c in ["coord.a", "coord.b", "coord.c"] {
            let fast = serde_json::json!({ "delay": delay });
            (s.coordinators).insert(c.into(), serde_json::from_value(fast).unwrap());
        }
        let t = run(&p, &s).trace;
        assert_eq!(states(&t), ["effected"], "{delay}: {:?}", rules(&t));
        assert_eq!(effects(&t), ["simulated_release"], "{delay}");
        assert!(has(&t, "duress.help_is_under_way"), "{delay}");
    }
    // Help that ended without an effect can be asked for again, by a late reply too, and an
    // acknowledgment of a round of the first help disputes none of the second.
    let two = ["friend.ana", "friend.ben"];
    let (no, yes) = (Observation::NoContact, Observation::Contact);
    for (said, state, again) in [(yes, "confirmed", "26h"), (no, "paused", "6d")] {
        let mut h = Hand::new(twice());
        h.healthy("0h", "1d");
        h.reply_under_duress("20h");
        h.attest("21h", said, &two);
        // The coordinators hear of the first help only when its rounds are over.
        let asked = h.at("3d21h").requests.into_iter().rev();
        let old: Vec<Request> = asked
            .filter(|r| matches!(r, Request::Round { .. }))
            .collect();
        h.reply_under_duress(again);
        h.attest(&format!("{again}1m"), no, &two);
        let opened = match again {
            "26h" => "4d2h1m",
            _ => "9d1m",
        };
        for r in &old {
            h.say(opened, acknowledgment(&h.digest.clone(), "coord.c", r));
        }
        h.acknowledge(opened, &["coord.a", "coord.b"]);
        let t = h.at("11d");
        assert_eq!(states(&t), [state, "effected"], "{again}: {:?}", rules(&t));
        assert_eq!(effects(&t), ["simulated_release"]);
        assert_eq!(has(&t, "coordination.another_round"), !old.is_empty());
    }
}

/// At most one effect of each kind in a run (ADR 0019 decision 9): replies in two cycles and a
/// silence in the third give one sealed release and one everybody sees.
#[test]
fn a_run_gives_one_sealed_effect_and_one_visible() {
    let p = guarded();
    let mut events = duress_track(vec![]);
    events.extend(duress_track(vec![]).into_iter().map(|e| in_cycle(1, e)));
    events.extend(silent(vec![]).into_iter().map(|e| in_cycle(2, e)));
    let r = run(&p, &scenario(&p, "42d", events));
    let given = (r.trace.intents.iter()).filter(|i| i.kind == "simulated_release");
    let sealed: Vec<(u32, bool)> = given.map(|i| (i.cycle, i.sealed)).collect();
    assert_eq!(sealed.len(), 2, "{:?}", rules(&r.trace));
    assert!(
        sealed.contains(&(0, true)) && sealed.contains(&(2, false)),
        "{sealed:?}"
    );
}

/// The guarded plan whose window wants two confirmations, so a cycle with one goes on in silence
/// beside the track.
fn two_confirmations() -> Plan {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    if let NodeSpec::Window {
        required_confirmations,
        ..
    } = node_mut(&mut p, "window")
    {
        *required_confirmations = 2;
    }
    sign(p)
}

/// S2. The words friends and coordinators give a track stand in the log, and nothing the principal
/// is shown counts them: no evidence position and no number of an entry.
#[test]
fn the_principal_sees_no_position_a_track_moved() {
    let p = two_confirmations();
    let ordinary = play(&p, "15d", silent(vec![signed_reply("1d"), cancel("14d")]));
    let mut events = silent(vec![duress("1d", "ch.git", None), cancel("14d")]);
    events.extend([attest("1d1h", "friend.ana"), attest("1d2h", "friend.ben")]);
    let forced = play(&p, "15d", events);
    let releases = |t: &Trace| effects(t).len();
    assert_eq!((releases(&ordinary.trace), releases(&forced.trace)), (1, 2));
    let round = |t: &Trace| {
        let of = |e: &&gf_engine::eval::Event| !e.sealed && e.rule == "coordination.round_opened";
        t.events.iter().find(of).unwrap().detail.clone()
    };
    assert_ne!(round(&ordinary.trace), round(&forced.trace));
    let of = |r: &SimResult| principal_view(&p, &r.log, &r.trace);
    assert_eq!(of(&forced), of(&ordinary));
}

/// S3. What a person says counts until the effect is given: a key given up in the hold, or data
/// called incomplete there, takes its word back on silence and on the track alike.
#[test]
fn a_word_taken_back_in_the_hold_stops_the_effect() {
    let p = guarded();
    let covered = guarded_covered();
    let data = || {
        vec![
            status("7d", "3d", true),
            status("10d", "2h", true),
            status("1d", "2d", true),
            status("4d", "2h", true),
        ]
    };
    type Log = fn(Vec<SimEvent>) -> Vec<SimEvent>;
    let on: [(&str, &str, Log); 2] = [("release", "15d", silent), ("help", "8d", duress_track)];
    for (node, until, log) in on {
        let he = hold_end(&play(&p, until, log(vec![])).trace, node);
        let of = |more: Vec<SimEvent>| play(&p, until, log(more)).trace;
        let gone = |who: &[&str], when: i64| {
            of((who.iter().map(|w| revoke(&by(he, when), w, None, None))).collect())
        };
        // Two of the three coordinators who acknowledged, or one of the two friends who met.
        for who in [
            &["coord.a", "coord.b"][..],
            &["coord.b", "coord.c"],
            &["friend.ana"],
            &["friend.ben"],
        ] {
            for when in [-120, 0] {
                let t = gone(who, when);
                assert!(
                    effects(&t).is_empty(),
                    "{node} {who:?} {when}: {:?}",
                    rules(&t)
                );
                assert!(
                    has(&t, "hold.word_taken_back"),
                    "{node} {who:?}: {:?}",
                    rules(&t)
                );
            }
            let late = gone(who, 1);
            assert_eq!(effects(&late), ["simulated_release"], "{node} {who:?}");
        }
        // Whose word was not needed takes nothing back: the third coordinator of a round of two
        // stands for one who left.
        for who in ["coord.a", "coord.b", "coord.c", "friend.cyril"] {
            for when in [-120, 0] {
                let t = gone(&[who], when);
                assert_eq!(effects(&t), ["simulated_release"], "{node} {who} {when}");
            }
        }
        let with = |more: Vec<SimEvent>| {
            let mut v = data();
            v.extend(more);
            run(&covered, &scenario(&covered, until, log(v))).trace
        };
        let he = hold_end(&with(vec![]), node);
        assert_eq!(effects(&with(vec![])), ["simulated_release"], "{node}");
        let t = with(vec![says(
            "coord.c",
            "1h",
            &format_span(he),
            false,
            &by(he, -60),
        )]);
        assert!(effects(&t).is_empty(), "{node}: {:?}", rules(&t));
        assert!(has(&t, "hold.word_taken_back"), "{node}: {:?}", rules(&t));
    }
}

fn says(issuer: &str, after: &str, span: &str, complete: bool, received: &str) -> SimEvent {
    at(
        after,
        Act::RevocationStatus {
            span: span.into(),
            complete,
            received: Some(received.into()),
            issuer: Some(issuer.into()),
        },
    )
}

/// The journalist plan that asks for revocation data.
fn required() -> Plan {
    let mut p = v2();
    p.revocation = Some(RevocationPolicy::Required);
    sign(p)
}

/// S4. Data says nothing of a moment after it came, whatever span it names, and nothing any more
/// once its issuer's key is gone: one coordinator cannot block a plan for good.
#[test]
fn a_report_of_incomplete_data_ends_with_its_receipt_and_its_key() {
    let p = required();
    let with = |more: Vec<SimEvent>| {
        let mut v = vec![status("7d", "3d", true), status("10d", "2h", true)];
        v.extend(more);
        play(&p, "13d", silent(v)).trace
    };
    let long = says("coord.c", "0h", "3650d", false, "1h");
    assert_eq!(effects(&with(vec![long])), ["simulated_release"]);
    let blocks = || says("coord.c", "0h", "3650d", false, "9d");
    assert!(effects(&with(vec![blocks()])).is_empty());
    for by in [None, Some("key.principal")] {
        let t = with(vec![blocks(), revoke("9d1h", "coord.c", by, None)]);
        assert_eq!(
            effects(&t),
            ["simulated_release"],
            "{by:?}: {:?}",
            rules(&t)
        );
    }
    // So does data that vouched: a key that is gone vouches for nothing.
    let t = with(vec![
        revoke("9d1h", "coord.b", None, None),
        revoke("9d1h", "coord.c", None, None),
    ]);
    assert!(!has(&t, "quorum.met"), "{:?}", rules(&t));
}

/// S4. Vouching takes as many coordinators as an effect needs acknowledgments: one key alone turns
/// "nothing counts" into nothing.
#[test]
fn one_coordinator_vouches_for_nothing_alone() {
    let p = required();
    let of = |issuers: &[&str]| {
        let mut v = vec![];
        for i in issuers {
            v.push(says(i, "7d", "3d", true, "10d"));
            v.push(says(i, "10d", "2h", true, "10d2h"));
            // Saying it twice is still one voice.
            v.push(says(i, "7d", "2d", true, "9d"));
        }
        play(&p, "13d", silent(v)).trace
    };
    for alone in ["coord.a", "coord.c"] {
        let t = of(&[alone]);
        assert!(has(&t, "evidence.revocation_unverified"), "{:?}", rules(&t));
        assert!(!has(&t, "quorum.met") && effects(&t).is_empty());
    }
    assert_eq!(effects(&of(&["coord.a", "coord.c"])), ["simulated_release"]);
}

/// S5. Whoever revoked a listed friend with the principal's key made the corroboration impossible,
/// and gains nothing by it: the stand-down waits in vain and the help goes on. A friend who gave up
/// their own key leaves it undecided.
#[test]
fn a_key_that_made_corroboration_impossible_gains_nothing() {
    let p = guarded();
    let of = |by: Option<&str>| {
        let events = vec![
            revoke("1h", "friend.ben", by, None),
            duress("1d", "ch.git", None),
            attest("1d1h", "friend.ana"),
            attest("1d2h", "friend.cyril"),
            cancel("4d3h"),
        ];
        play(&p, "8d", events).trace
    };
    let t = of(Some("key.principal"));
    assert_eq!(effects(&t), ["simulated_release"], "{:?}", rules(&t));
    assert!(has(&t, "cancel.awaiting_corroboration"));
    let t = of(None);
    assert!(has(&t, "cancel.corroboration_undecided"), "{:?}", rules(&t));
    assert!(effects(&t).is_empty());
}

/// S6. Silence counts before a guarded effect only when a channel the person could have stopped it
/// on was healthy: with codes alone nobody could have said anything that stops the plan.
#[test]
fn silence_needs_a_channel_that_can_stop_the_plan() {
    let p = sign(v2());
    let words = || vec![attest("8d", "friend.ana"), attest("8d6h", "friend.ben")];
    let of = |git: HealthStatus| {
        let mut v = vec![
            health("0h", "ch.email", "7d", HealthStatus::Healthy),
            health("0h", "ch.sms", "7d", HealthStatus::Healthy),
            health("0h", "ch.git", "7d", git),
        ];
        v.extend(words());
        run(&p, &scenario(&p, "13d", v)).trace
    };
    assert_eq!(effects(&of(HealthStatus::Healthy)), ["simulated_release"]);
    let t = of(HealthStatus::Down);
    assert!(has(&t, "window.unknown_observation"), "{:?}", rules(&t));
    assert!(effects(&t).is_empty());
    assert_eq!(t.status.state, "paused");
    let said = t
        .events
        .iter()
        .find(|e| e.rule == "window.unknown_observation");
    assert!(
        said.unwrap().detail.contains("stand the plan down"),
        "{said:?}"
    );
    // The same when the outage is told later, in the friends' time.
    let late = at(
        "2d",
        Act::Health {
            channel: "ch.git".into(),
            span: "1d".into(),
            status: HealthStatus::Down,
            complete: true,
            received: Some("8d1h".into()),
        },
    );
    let t = play(&p, "13d", silent(vec![late])).trace;
    assert!(has(&t, "pause.silence_withdrawn"), "{:?}", rules(&t));
    assert!(effects(&t).is_empty());
    // A notice that contact was lost hands nothing over, so it asks for no such channel.
    let mut notice = v2();
    if let NodeSpec::Action { effect, hold, .. } = node_mut(&mut notice, "release") {
        *effect = Effect::SafetyNotice {
            recipients: vec!["rcpt.lawyer".into()],
            reason: NoticeReason::ContactLost,
        };
        *hold = "0m".into();
    }
    let mut v = vec![
        health("0h", "ch.email", "7d", HealthStatus::Healthy),
        health("0h", "ch.sms", "7d", HealthStatus::Healthy),
    ];
    v.extend(words());
    let t = play(&sign(notice), "13d", v).trace;
    assert_eq!(effects(&t), ["simulated_safety_notice"], "{:?}", rules(&t));
}

/// S7. A duress reply that comes late opens its track too, under the same conditions: friends who
/// speak after it, acknowledgments and a hold. The quorum of the silence counts for nothing there,
/// and the cycle everybody sees is stood down as by any late reply.
#[test]
fn a_late_duress_reply_asks_for_help_too() {
    let p = guarded();
    let words = |a: &str, b: &str| vec![attest(a, "friend.ana"), attest(b, "friend.ben")];
    for (after, until, more) in [
        ("9d", "15d", words("9d1h", "9d2h")),
        ("10d12h", "16d", words("10d13h", "10d14h")),
        ("20d", "26d", words("20d1h", "20d2h")),
    ] {
        let mut events = vec![duress(after, "ch.git", None)];
        let alone = play(&p, until, silent(events.clone())).trace;
        let sealed = |t: &Trace| t.intents.iter().filter(|i| i.node == "help").count();
        assert_eq!(
            (states(&alone), sealed(&alone)),
            (vec!["paused"], 0),
            "{after}"
        );
        events.extend(more);
        let t = play(&p, until, silent(events)).trace;
        assert_eq!(
            (states(&t), sealed(&t)),
            (vec!["effected"], 1),
            "{after}: {:?}",
            rules(&t)
        );
        assert!(has(&t, "evidence.accepted.late_duress_reply"), "{after}");
        let stopped = t.cycles[0].result == "cancelled";
        assert_eq!(stopped, after != "20d", "{after}");
    }
    // Of a late reply and one in time the earlier opens the track, whichever question it answers.
    let p = twice();
    let mut events = healthy("0h", "1d");
    events.extend([duress("20h", "ch.git", None), duress("26h", "ch.git", None)]);
    let base = play(&p, "2d", events);
    let t = &base.trace;
    let digest = validate(&p).digest.unwrap();
    let (nonce, expires) = (t.requests.iter())
        .find_map(|r| match r {
            Request::Challenge {
                nonce, expires_at, ..
            } => Some((nonce.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap();
    let late = reply(&p, &digest, true, "ch.git", &nonce, &expires);
    let log: Vec<LogEntry> = (base.log.iter())
        .filter(|e| e.evidence != late)
        .cloned()
        .collect();
    for (hour, first) in [(25, "window"), (27, "window-2")] {
        let log = with_entry(&log, opened(t) + hour * HOUR, late.clone());
        let t = evaluate(&p, &log, now(t));
        assert_eq!(t.duress.len(), 1, "{:?}", rules(&t));
        assert_eq!(t.duress[0].window, first);
        assert!(has(&t, "duress.help_is_under_way"));
    }
}

/// A third friend's word nobody can vouch for yet takes nothing from two that count.
#[test]
fn an_uncovered_word_undoes_no_quorum() {
    let p = required();
    let t = play(
        &p,
        "13d",
        silent(vec![
            status("7d", "2d", true),
            attest("9d12h", "friend.cyril"),
            status("10d", "2h", true),
        ]),
    )
    .trace;
    assert!(has(&t, "quorum.met"), "{:?}", rules(&t));
    assert_eq!(effects(&t), ["simulated_release"]);
}

/// A reply and a duress reply that ask the same friends at the same step would show whoever watches
/// the plan which of the two it was, so the validator refuses it.
#[test]
fn a_reply_and_a_duress_reply_ask_no_friends_in_common() {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    for e in &mut p.edges {
        if e.from == "window" && e.on == "confirmed" {
            e.to = "friends-d".into();
        }
    }
    let found = errors(&p);
    assert!(
        found.contains(&"duress_shares_friends".to_string()),
        "{found:?}"
    );
}

/// A duress reply by code is told what any wrong code is told, and nothing else follows it.
#[test]
fn a_duress_reply_by_code_looks_like_a_wrong_code() {
    let p = guarded();
    let wrong = at(
        "1d",
        Act::Confirm {
            channel: "ch.email".into(),
            tamper: Some("bad_proof".into()),
        },
    );
    let of = |e: SimEvent| {
        let r = play(&p, "15d", silent(vec![e]));
        principal_view(&p, &r.log, &r.trace)
    };
    assert_eq!(of(duress("1d", "ch.email", None)), of(wrong));
}

/// What a track asks of others carries the same mark as what it says and gives.
#[test]
fn the_requests_of_a_track_are_sealed() {
    let p = two_confirmations();
    let mut events = silent(vec![duress("1d", "ch.git", None)]);
    events.extend([attest("1d1h", "friend.ana"), attest("1d2h", "friend.ben")]);
    let t = play(&p, "15d", events).trace;
    let asked = serde_json::to_value(&t.requests).unwrap();
    let marked: Vec<(String, bool)> = (asked.as_array().unwrap().iter())
        .map(|r| (r["type"].as_str().unwrap().into(), r["sealed"] == true))
        .collect();
    let of = |kind: &str, sealed: bool| {
        let same = |m: &&(String, bool)| m.0 == kind && m.1 == sealed;
        marked.iter().filter(same).count()
    };
    assert_eq!(
        (of("challenge", false), of("challenge", true)),
        (1, 0),
        "{marked:?}"
    );
    assert_eq!((of("escalation", false), of("escalation", true)), (1, 1));
    assert_eq!((of("round", false), of("round", true)), (1, 1));
    assert_eq!(
        (of("corroboration", false), of("corroboration", true)),
        (0, 1)
    );
}

/// Semantics 1 takes no field it refused before there were others: neither a duress reply that is
/// declined in writing nor a cancel with an expiry nobody signed.
#[test]
fn semantics_1_takes_no_new_field() {
    let file = root().join("fixtures/plans/journalist.plan.json");
    let mut text: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    for n in text["nodes"].as_array_mut().unwrap() {
        if n["id"] == "window" {
            n["spec"]["duress"] = false.into();
        }
    }
    let (_, r) = parse_and_validate(&text.to_string());
    assert!(!r.ok, "a duress reply declined in writing");
    let p = fixture("journalist");
    let digest = validate(&p).digest.unwrap();
    let base = play(&p, "13d", silent(vec![]));
    let when = opened(&base.trace) + 10 * DAY;
    let st = cancel_statement(&digest, 0);
    let signature = sign_statement(&test_signing_key("key.principal"), &st);
    let said = |nonce: Option<&str>, expires_at: Option<&str>| {
        let e = Evidence::Cancel {
            cycle: 0,
            nonce: nonce.map(String::from),
            expires_at: expires_at.map(String::from),
            signature: signature.clone(),
        };
        evaluate(&p, &with_entry(&base.log, when, e), now(&base.trace))
    };
    assert!(effects(&said(None, None)).is_empty());
    for (nonce, expires) in [(Some("00"), None), (None, Some("2027-02-01T00:00:00Z"))] {
        let t = said(nonce, expires);
        assert!(
            has(&t, "evidence.rejected.needs_semantics_2"),
            "{:?}",
            rules(&t)
        );
        assert_eq!(effects(&t), ["simulated_release"]);
    }
}

// --- Changes to the engine that no test noticed before ------------------------------------------

/// Data received before a word vouches for nothing it says about later, and data received in the
/// same second does.
#[test]
fn data_vouches_for_no_word_that_came_after_it() {
    let p = required();
    let base = play(&p, "13d", silent(vec![]));
    let open = opened(&base.trace);
    // The last attestation the quorum needs came 8 days and 6 hours in.
    let of = |received: i64| {
        let (from, to) = (
            format_instant(open + 7 * DAY),
            format_instant(open + 10 * DAY),
        );
        let mut log = base.log.clone();
        for issuer in ["coord.a", "coord.b"] {
            let st = revocation_status_statement(&p.id, issuer, &from, &to, true);
            let e = Evidence::RevocationStatus {
                issuer: issuer.into(),
                from: from.clone(),
                to: to.clone(),
                complete: true,
                signature: sign_statement(&test_signing_key(issuer), &st),
            };
            log = with_entry(&log, open + received, e);
        }
        has(&evaluate(&p, &log, now(&base.trace)), "quorum.met")
    };
    let word = 8 * DAY + 6 * HOUR;
    assert_eq!([of(word - 1), of(word), of(word + 1)], [false, true, true]);
}

/// A revocation the principal signed before the reply binds on the track too: only what is signed
/// after it may have been forced.
#[test]
fn a_revocation_before_the_duress_reply_binds_on_its_track() {
    let p = guarded();
    let gone = |after: &str| {
        let of = |who| revoke(after, who, Some("key.principal"), None);
        play(&p, "8d", duress_track(vec![of("coord.a"), of("coord.b")])).trace
    };
    assert_eq!(effects(&gone("1d1h")), ["simulated_release"]);
    let t = gone("1h");
    assert!(effects(&t).is_empty(), "{:?}", rules(&t));
    assert_eq!(states(&t), ["paused"]);
}

/// Whoever makes the person answer twice is told the same of a duress reply and an ordinary one,
/// in either order, in a window that wants two answers.
#[test]
fn a_second_answer_tells_nobody_what_the_first_was() {
    let p = two_confirmations();
    let of = |first: bool, second: bool| {
        let say = |d: bool, after| match d {
            true => duress(after, "ch.git", None),
            false => signed_reply(after),
        };
        let r = play(&p, "6d", vec![say(first, "1d"), say(second, "2d")]);
        principal_view(&p, &r.log, &r.trace)
    };
    let ordinary = of(false, false);
    for (first, second) in [(true, false), (false, true), (true, true)] {
        assert_eq!(of(first, second), ordinary, "{first} {second}");
    }
}

/// A key that gave itself up stands nothing down in the hold: the plan pauses because silence
/// proves nothing any more, not because the revoked key said so.
#[test]
fn a_revoked_key_stands_nothing_down_in_the_hold() {
    let p = sign(v2());
    let own = revoke("1h", "key.principal", None, None);
    let t = play(&p, "13d", silent(vec![own, cancel("10d12h")])).trace;
    assert_eq!(t.cycles[0].result, "paused", "{:?}", rules(&t));
    assert!(has(&t, "principal.revoked") && !has(&t, "cancel.stand_down"));
}

/// Another duress reply, on another channel, is no wish to stop the help, even when the friends say
/// that they spoke with the person.
#[test]
fn a_duress_reply_on_another_channel_asks_for_no_stop() {
    // In a window that wants two answers the second one is counted there too, and it is the same
    // word on the track.
    for p in [guarded(), two_confirmations()] {
        answers_on_another_channel(p);
    }
}

/// The plan with a second channel the person signs on.
fn signed_on_two(mut p: Plan) -> Plan {
    let mut second = p.channel("ch.git").unwrap().clone();
    second.id = "ch.git2".into();
    p.channels.push(second);
    if let NodeSpec::Challenge { channels, .. } = node_mut(&mut p, "challenge") {
        channels.push("ch.git2".into());
    }
    sign(p)
}

fn answers_on_another_channel(p: Plan) {
    let p = signed_on_two(p);
    let he = hold_end(&play(&p, "8d", duress_track(vec![])).trace, "help");
    let of = |more: SimEvent| {
        let t = play(
            &p,
            "8d",
            duress_track(vec![
                more,
                corroborate(&by(he, -300), "friend.ana", None),
                corroborate(&by(he, -200), "friend.ben", None),
            ]),
        );
        effects(&t.trace).len()
    };
    let signed = at(
        &by(he, -400),
        Act::Confirm {
            channel: "ch.git2".into(),
            tamper: None,
        },
    );
    assert_eq!(
        (of(duress(&by(he, -400), "ch.git2", None)), of(signed)),
        (1, 0)
    );
}

/// The same signed reply sent again is no new call for help: whoever holds the log could repeat it.
#[test]
fn a_repeated_duress_reply_opens_no_second_track() {
    let mut h = Hand::new(twice());
    h.healthy("0h", "1d");
    h.reply_under_duress("20h");
    h.attest("21h", Observation::Contact, &["friend.ana", "friend.ben"]);
    let t = h.at("1d");
    assert_eq!(states(&t), ["confirmed"], "{:?}", rules(&t));
    let sent = (h
        .log
        .iter()
        .find(|e| matches!(e.evidence, Evidence::Response { .. })))
    .unwrap();
    let again = sent.evidence.clone();
    for after in ["22h", "30h"] {
        h.say(after, again.clone());
    }
    assert_eq!(states(&h.at("2d")), ["confirmed"]);
}

/// What the cycle everybody sees stands on is no ground of the track: neither an outage that takes its
/// silence back nor a friend of its quorum who gives up their key stops the help.
#[test]
fn the_silence_and_its_friends_hold_no_track_back() {
    let down = at(
        "2h",
        Act::Health {
            channel: "ch.git".into(),
            span: "1h".into(),
            status: HealthStatus::Down,
            complete: true,
            received: Some("30h".into()),
        },
    );
    let mut events = healthy("0h", "1d");
    events.extend([down, duress("26h", "ch.git", None)]);
    events.extend([attest("27h", "friend.ana"), attest("28h", "friend.ben")]);
    let t = play(&twice(), "9d", events).trace;
    assert_eq!(states(&t), ["effected"], "{:?}", rules(&t));
    // The friends of the silence were two, and its effect is given; of the track, one of them and a
    // third.
    let events = silent(vec![
        duress("20d", "ch.git", None),
        attest("20d1h", "friend.ben"),
        attest("20d2h", "friend.cyril"),
        revoke("20d3h", "friend.ana", None, None),
    ]);
    let t = play(&guarded(), "26d", events).trace;
    assert_eq!(t.status.state, "effected");
    assert_eq!(states(&t), ["effected"], "{:?}", rules(&t));
}

// --- What the second reading found no test for ------------------------------------------------

/// A seized phone that was locked asks for nothing: after the principal's key gave itself up, a
/// duress reply signed with it opens no track.
#[test]
fn a_revoked_key_asks_for_no_help() {
    let events = vec![
        revoke("1h", "key.principal", None, None),
        duress("1d", "ch.git", None),
    ];
    let t = play(&guarded(), "8d", events).trace;
    assert!(has(&t, "evidence.rejected.revoked"), "{:?}", rules(&t));
    assert!(t.duress.is_empty() && effects(&t).is_empty());
}

/// A cycle stands on its own friends: one who met for the cycle before and then gave up her key
/// takes nothing from two others.
#[test]
fn an_earlier_cycles_quorum_is_none_of_the_next_ones() {
    let mut events = silent(vec![
        signed_reply("10d12h"),
        revoke("12d", "friend.ana", None, None),
    ]);
    let mut next = silent(vec![]);
    next.retain(|e| !matches!(e.act, Act::Attest { .. }));
    next.extend([attest("8d", "friend.ben"), attest("8d6h", "friend.cyril")]);
    events.extend(next.into_iter().map(|e| in_cycle(1, e)));
    let t = play(&guarded(), "28d", events).trace;
    assert_eq!(t.cycles[0].result, "cancelled");
    assert_eq!(effects(&t), ["simulated_release"], "{:?}", rules(&t));
}

/// What a trace said at one time it says at every later one: a late answer on a track
/// belongs to a challenge of its own cycle, also when a later cycle has asked since.
#[test]
fn a_track_reads_the_challenges_of_its_own_cycle() {
    let p = signed_on_two(guarded());
    let answer = Act::Confirm {
        channel: "ch.git2".into(),
        tamper: None,
    };
    let r = play(&p, "20d", duress_track(vec![at("1d3h", answer)]));
    let base = opened(&r.trace);
    let early = evaluate(&p, &r.log, base + 2 * 24 * HOUR);
    assert!(has(&early, "cancel.awaiting_corroboration"));
    assert!(r.trace.cycles.len() > early.cycles.len());
    for e in &early.events {
        assert!(r.trace.events.contains(e), "{e:?}");
    }
}

/// Help that pauses is under way until it pauses, not only until the reply that asked for it: a
/// reply to the second question meanwhile joins it, whenever the log is read.
#[test]
fn a_reply_before_help_paused_opens_no_second_track() {
    let mut h = Hand::new(twice());
    h.healthy("0h", "1d");
    h.reply_under_duress("20h");
    h.attest("21h", Observation::NoContact, &["friend.ana", "friend.ben"]);
    h.reply_under_duress("26h");
    let t = h.at("11d");
    assert_eq!(states(&t), ["paused"], "{:?}", rules(&t));
    assert!(has(&t, "duress.help_is_under_way"));
}

/// The data has to satisfy the action that asks for the most acknowledgments, whichever action a
/// cycle then reaches.
#[test]
fn the_most_demanding_action_says_how_many_vouch() {
    let mut p = guarded_covered();
    if let NodeSpec::Action { coordination, .. } = node_mut(&mut p, "help") {
        coordination.threshold = 3;
    }
    let p = sign(p);
    let of = |issuers: &[&str]| {
        let said = |i: &&str| {
            [
                says(i, "7d", "3d", true, "10d"),
                says(i, "10d", "2h", true, "10d2h"),
            ]
        };
        play(&p, "13d", silent(issuers.iter().flat_map(said).collect())).trace
    };
    let t = of(&["coord.a", "coord.b"]);
    assert!(!has(&t, "quorum.met"), "{:?}", rules(&t));
    let all = of(&["coord.a", "coord.b", "coord.c"]);
    assert_eq!(effects(&all), ["simulated_release"], "{:?}", rules(&all));
}

// --- The alarm is heard every time (I0544) ----------------------------------------------------

/// The journalist plan whose duress reply sends a private notice, without asking the friends.
fn notice_plan() -> Plan {
    sign(duress_plan(
        Effect::SafetyNotice {
            recipients: vec!["rcpt.lawyer".into()],
            reason: NoticeReason::Duress,
        },
        Some(corroborated()),
    ))
}

/// The cycles whose duress reply gave an effect.
fn helped(t: &Trace) -> Vec<u32> {
    let sealed = t.intents.iter().filter(|i| i.sealed && i.node == "help");
    sealed.map(|i| i.cycle).collect()
}

/// A notice ends the help it was sent for. A duress reply in a later cycle is a new alarm and is
/// told again, and nothing of it shows to the principal.
#[test]
fn a_later_duress_reply_sends_its_own_notice() {
    let p = notice_plan();
    let of = |say: fn(&str) -> SimEvent| {
        let events = [0, 1, 2].map(|k| in_cycle(k, say("1d"))).to_vec();
        play(&p, "40d", events)
    };
    let forced = of(|after| duress(after, "ch.git", None));
    let t = &forced.trace;
    assert_eq!(helped(t), [0, 1, 2], "{:?}", rules(t));
    assert_eq!(states(t), ["effected"; 3]);
    assert!(!has(t, "duress.help_was_given") && !has(t, "duress.help_is_under_way"));
    let ids: std::collections::BTreeSet<&String> = (t.intents.iter().filter(|i| i.sealed))
        .map(|i| &i.effect_id)
        .collect();
    assert_eq!(ids.len(), 3, "each notice is an effect of its own");
    let free = of(signed_reply);
    assert_eq!(
        principal_view(&p, &forced.log, t),
        principal_view(&p, &free.log, &free.trace)
    );
}

/// A second duress reply in a cycle whose notice was sent would send the same notice again, which an
/// executor takes for the one it has. It starts nothing, and the trace says so by a rule of its own.
#[test]
fn a_notice_goes_once_in_a_cycle() {
    let p = signed_on_two(notice_plan());
    let twice = |second: &str| {
        let events = vec![
            duress("1d", "ch.git", None),
            duress(second, "ch.git2", None),
        ];
        play(&p, "3d", events).trace
    };
    let before = twice("24h30m");
    assert!(
        has(&before, "duress.help_is_under_way"),
        "{:?}",
        rules(&before)
    );
    for t in [before, twice("2d")] {
        assert_eq!(helped(&t), [0], "{:?}", rules(&t));
        assert_eq!(states(&t), ["effected"]);
    }
    let after = twice("2d");
    let told: Vec<_> = (after.events.iter())
        .filter(|e| e.rule == "duress.help_was_given")
        .collect();
    assert_eq!(told.len(), 1);
    assert!(told[0].sealed && told[0].evidence.is_some());
}

/// A release after a duress reply happens once in a run. A later reply asks no friend for an effect
/// that can no longer come.
#[test]
fn a_reply_after_the_release_says_that_it_was_given() {
    let mut events = duress_track(vec![]);
    events.extend(duress_track(vec![]).into_iter().map(|e| in_cycle(1, e)));
    let t = run(&guarded(), &scenario(&guarded(), "28d", events)).trace;
    assert_eq!((helped(&t), states(&t)), (vec![0], vec!["effected"]));
    assert!(has(&t, "duress.help_was_given"), "{:?}", rules(&t));
    let asked = t
        .requests
        .iter()
        .filter(|r| matches!(r, Request::Escalation { sealed: true, .. }));
    assert_eq!(asked.count(), 1);
}

/// Where a duress reply can end in a release or, when the friends do not agree, in a notice, the
/// release stays one in a run and the notice does not.
#[test]
fn a_spent_release_leaves_the_notice_of_its_other_branch() {
    let mut p = guarded_duress_plan(to_lawyer(), Some(corroborated()));
    let warn = Effect::SafetyNotice {
        recipients: vec!["rcpt.lawyer".into()],
        reason: NoticeReason::Duress,
    };
    let warn = action(&p, "warn", warn, Some(corroborated()));
    p.nodes.push(warn);
    (p.edges.iter_mut())
        .filter(|e| e.from == "quorum-d" && e.on == "unmet")
        .for_each(|e| e.to = "warn".into());
    let p = sign(p);
    let mut events = duress_track(vec![]);
    events.extend(duress_track(vec![]).into_iter().map(|e| in_cycle(1, e)));
    events.push(in_cycle(2, duress("1d", "ch.git", None)));
    let t = run(&p, &scenario(&p, "42d", events)).trace;
    assert_eq!(
        states(&t),
        ["effected", "paused", "effected"],
        "{:?}",
        rules(&t)
    );
    let given: Vec<(u32, &str)> = (t.intents.iter().filter(|i| i.sealed))
        .filter(|i| i.kind != "simulated_escalation_notice")
        .map(|i| (i.cycle, i.node.as_str()))
        .collect();
    assert_eq!(given, [(0, "help"), (2, "warn")]);
    assert!(has(&t, "duress.help_was_given"));
}

/// Who counts in the hold is who acknowledged the round that agreed, in time and with a good
/// signature: an answer after its deadline, a vote to hold, another round, a copy or a coordinator
/// nobody named stands for nobody who left (I0547).
#[test]
fn only_the_agreed_round_adds_acknowledgments_in_the_hold() {
    let p = guarded();
    let digest = validate(&p).digest.unwrap();
    let mut s = scenario(&p, "8d", duress_track(vec![]));
    let away = serde_json::json!({"offline_rounds": [0, 1]});
    s.coordinators
        .insert("coord.c".into(), serde_json::from_value(away).unwrap());
    let base = run(&p, &s);
    let round = (base.trace.requests.iter())
        .find(|r| matches!(r, Request::Round { .. }))
        .unwrap();
    let Request::Round {
        opened_at,
        deadline,
        ..
    } = round
    else {
        unreachable!()
    };
    let (open, end) = (
        parse_instant(opened_at).unwrap(),
        parse_instant(deadline).unwrap(),
    );
    let gone = Evidence::Revocation {
        verifier: "coord.a".into(),
        issued_at: format_instant(end + HOUR),
        signature: sign_statement(
            &test_signing_key("coord.a"),
            &revoke_statement(&p.id, "coord.a", &format_instant(end + HOUR)),
        ),
    };
    let with = |at: i64, ack: Evidence| {
        let log = with_entry(&with_entry(&base.log, at, ack), end + HOUR, gone.clone());
        let t = evaluate(&p, &log, now(&base.trace));
        let given = effects(&t).len();
        assert_eq!(
            has(&t, "hold.word_taken_back"),
            given == 0,
            "{:?}",
            rules(&t)
        );
        assert_eq!(has(&t, "coordination.ack_in_hold"), given == 1);
        given
    };
    let good = acknowledgment(&digest, "coord.c", round);
    assert_eq!(with(open + 2 * HOUR, good.clone()), 1);
    assert_eq!(with(end - 1, good.clone()), 1);
    assert_eq!(with(end, good.clone()), 0, "after its deadline");
    let change = |f: fn(&mut Evidence)| {
        let mut e = good.clone();
        f(&mut e);
        // Signed again over what it says now, so only its words are judged.
        let (_, st) = e.statement(&p, &digest).unwrap();
        if let Evidence::Ack { signature, .. } = &mut e {
            *signature = sign_statement(&test_signing_key("coord.c"), &st);
        }
        e
    };
    let others: [fn(&mut Evidence); 4] = [
        |e| {
            if let Evidence::Ack { vote, .. } = e {
                *vote = Vote::Hold;
            }
        },
        |e| {
            if let Evidence::Ack { round, .. } = e {
                *round += 1;
            }
        },
        |e| {
            if let Evidence::Ack {
                evidence_position, ..
            } = e
            {
                *evidence_position += 1;
            }
        },
        |e| {
            if let Evidence::Ack { coordinator, .. } = e {
                *coordinator = "coord.b".into();
            }
        },
    ];
    for f in others {
        assert_eq!(with(open + 2 * HOUR, change(f)), 0);
    }
    let mut forged = good.clone();
    if let Evidence::Ack { signature, .. } = &mut forged {
        *signature = "00".into();
    }
    assert_eq!(with(open + 2 * HOUR, forged), 0);
}

/// Whoever votes to hold the round that agreed stands in for nobody who leaves, whichever of the two
/// votes came first; the agreement itself stays, so nothing changes while nobody leaves (I0547).
#[test]
fn a_coordinator_who_says_hold_stands_in_for_nobody() {
    let p = guarded();
    let digest = validate(&p).digest.unwrap();
    let mut s = scenario(&p, "8d", duress_track(vec![]));
    let away = serde_json::json!({"offline_rounds": [0, 1]});
    s.coordinators
        .insert("coord.c".into(), serde_json::from_value(away).unwrap());
    let base = run(&p, &s);
    let round = (base.trace.requests.iter())
        .find(|r| matches!(r, Request::Round { .. }))
        .unwrap();
    let Request::Round { opened_at, .. } = round else {
        unreachable!()
    };
    let open = parse_instant(opened_at).unwrap();
    let word = |who: &str, v: Vote| {
        let mut e = acknowledgment(&digest, who, round);
        if let Evidence::Ack { vote, .. } = &mut e {
            *vote = v;
        }
        let (_, st) = e.statement(&p, &digest).unwrap();
        if let Evidence::Ack { signature, .. } = &mut e {
            *signature = sign_statement(&test_signing_key(who), &st);
        }
        e
    };
    let at = format_instant(open + 4 * HOUR);
    let gone = Evidence::Revocation {
        verifier: "coord.a".into(),
        issued_at: at.clone(),
        signature: sign_statement(
            &test_signing_key("coord.a"),
            &revoke_statement(&p.id, "coord.a", &at),
        ),
    };
    let given = |leaves: bool, votes: &[Evidence]| {
        let mut log = base.log.clone();
        for (n, v) in votes.iter().enumerate() {
            log = with_entry(&log, open + 2 * HOUR + n as i64, v.clone());
        }
        if leaves {
            log = with_entry(&log, open + 4 * HOUR, gone.clone());
        }
        let t = evaluate(&p, &log, now(&base.trace));
        (effects(&t).len(), has(&t, "coordination.hold"))
    };
    let (yes, no) = (word("coord.c", Vote::Proceed), word("coord.c", Vote::Hold));
    assert_eq!(
        given(true, std::slice::from_ref(&yes)),
        (1, false),
        "the control"
    );
    assert_eq!(given(true, std::slice::from_ref(&no)), (0, true));
    assert_eq!(given(true, &[yes.clone(), no.clone()]), (0, true));
    assert_eq!(given(true, &[no.clone(), yes.clone()]), (0, true));
    for votes in [
        vec![no.clone()],
        vec![yes.clone(), no.clone()],
        vec![no, yes],
    ] {
        assert_eq!(given(false, &votes), (1, true), "nobody left");
    }
    // One whose word the round stood on already is no stand-in, and its agreement stays.
    assert_eq!(given(false, &[word("coord.b", Vote::Hold)]), (1, false));
}

/// Semantics 1 counts the acknowledgments up to the agreement and no further, as before.
#[test]
fn semantics_1_reads_no_acknowledgment_in_the_hold() {
    let t = play(&fixture("journalist"), "13d", silent(vec![])).trace;
    assert_eq!(effects(&t), ["simulated_release"]);
    assert!(!has(&t, "coordination.ack_in_hold"));
}

/// Only a coordinator some action asks may speak of the revocation data: one the plan lists and no
/// action names neither vouches for a word nor blocks it (I0548).
#[test]
fn a_coordinator_no_action_names_neither_vouches_nor_blocks() {
    let mut p = v2();
    p.revocation = Some(RevocationPolicy::Required);
    p.verifiers.push(Verifier {
        id: "coord.spare".into(),
        public_key: test_public_key("coord.spare"),
        ..p.verifier("coord.c").unwrap().clone()
    });
    let p = sign(p);
    let of = |more: Vec<SimEvent>| play(&p, "13d", silent(more)).trace;
    let whole = |i: &str| {
        vec![
            says(i, "7d", "3d", true, "10d"),
            says(i, "10d", "2h", true, "10d2h"),
        ]
    };
    let vouches = of([whole("coord.a"), whole("coord.spare")].concat());
    assert!(has(&vouches, "evidence.rejected.coordinator_not_named"));
    assert!(!has(&vouches, "quorum.met"), "{:?}", rules(&vouches));
    let blocks = says("coord.spare", "0h", "3650d", false, "9d");
    let t = of([whole("coord.a"), whole("coord.b"), vec![blocks]].concat());
    assert_eq!(effects(&t), ["simulated_release"], "{:?}", rules(&t));
}

/// The log completed by people who answer every request of its trace, earliest first: the friends of
/// a track an hour after they are asked, two coordinators an hour after each round opens.
fn answered(p: &Plan, log: &[LogEntry], until: i64) -> (Vec<LogEntry>, Trace) {
    let digest = validate(p).digest.unwrap();
    let mut log = log.to_vec();
    let mut done: Vec<String> = vec![];
    loop {
        let t = evaluate(p, &log, until);
        let next = (t.requests.iter())
            .filter_map(|r| {
                let asks = serde_json::to_value(r).unwrap();
                let sealed = asks["sealed"] == true;
                let answers = match r {
                    Request::Round { .. } => true,
                    Request::Escalation { .. } => sealed,
                    _ => false,
                };
                // Entries before a round move its position, so it is known by its time.
                let key = format!("{} {} {sealed}", asks["type"], asks["opened_at"]);
                let when = parse_instant(asks["opened_at"].as_str()?).ok()? + HOUR;
                (answers && when <= until && !done.contains(&key)).then(|| (when, key, r.clone()))
            })
            .min_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let Some((when, key, asked)) = next else {
            return (log, t);
        };
        done.push(key);
        for n in 0..2 {
            let said = match &asked {
                Request::Escalation {
                    cycle,
                    nonce,
                    expires_at,
                    ..
                } => {
                    let friend = ["friend.ana", "friend.ben"][n];
                    let said = Observation::NoContact;
                    attestation(&digest, friend, *cycle, said, nonce, expires_at)
                }
                round => acknowledgment(&digest, ["coord.a", "coord.b"][n], round),
            };
            log = with_entry(&log, when, said);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, failure_persistence: None, ..ProptestConfig::default() })]

    /// The view again, with the track's own people answering it: their words move every position
    /// after them, and the principal is shown none of it.
    #[test]
    fn no_answered_track_shows_in_the_principals_view(
        extra in proptest::collection::vec(noise(), 0..3),
        quarter in 1i64..(13 * 24 * 4),
        two in any::<bool>(),
        cut in 24i64..(20 * 24),
    ) {
        let p = if two { two_confirmations() } else { guarded() };
        let mut s = scenario(&p, "20d", silent(extra));
        for c in ["coord.a", "coord.b", "coord.c"] {
            let away = serde_json::json!({"offline_rounds": [0, 1]});
            s.coordinators.insert(c.into(), serde_json::from_value(away).unwrap());
        }
        let base = run(&p, &s);
        let digest = validate(&p).digest.unwrap();
        let open = opened(&base.trace);
        let nonce = derive_nonce(&digest, 0, "challenge", "liveness");
        let expires = format_instant(open + 7 * DAY);
        let view = |duress: bool| {
            let said = reply(&p, &digest, duress, "ch.git", &nonce, &expires);
            let log = with_entry(&base.log, open + quarter * 15 * MINUTE, said);
            let (log, t) = answered(&p, &log, open + cut * HOUR);
            principal_view(&p, &log, &t)
        };
        prop_assert_eq!(view(true), view(false));
    }
}
