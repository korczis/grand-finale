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
    attestation_statement, cancel_statement, cancel_statement_v2, corroborate_statement,
    duress_statement, response_statement, revocation_status_statement, revoke_statement,
    CANCEL_FRESH, REVOCATION_FRESH,
};
use gf_model::time::{format_instant, format_span, parse_instant, DAY, HOUR, MINUTE};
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

/// Each window opens one track, for its first duress reply, and each cycle has a window of its
/// own: a track that ended in an earlier cycle does not use up the next one.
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
                || has(&r.trace, "evidence.late_duress_reply")
        };
        assert!(knows(&forced) && !knows(&ordinary), "{after}");
    }
}

/// A duress reply after its window opens no track, for what comes late decides nothing, and it
/// stands the cycle down as any signed late reply does.
#[test]
fn a_late_duress_reply_opens_no_track_and_is_kept() {
    let p = guarded();
    let r = play(&p, "13d", silent(vec![duress("9d", "ch.git", None)]));
    let late: Vec<_> = (r.trace.events.iter())
        .filter(|e| e.rule == "evidence.late_duress_reply")
        .collect();
    assert_eq!(late.len(), 1, "{:?}", rules(&r.trace));
    assert!(late[0].sealed);
    assert!(r.trace.duress.is_empty() && effects(&r.trace).is_empty());
    assert_eq!(r.trace.cycles[0].result, "cancelled");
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
    // Nobody asked for a stop, so nothing is undecided.
    let r = play(&p, "8d", duress_track(gone[..1].to_vec()));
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
    events.push(revoke("1h", "coord.a", Some("key.principal"), None));
    let t = play(&p, "13d", silent(events)).trace;
    assert!(!has(&t, "quorum.met"), "{:?}", rules(&t));
    assert!(effects(&t).is_empty());
    // Revoked after it served the data: what it said before stands, as any word does.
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
    let (signer, st) = good.statement(&p, "").unwrap();
    assert_eq!(
        (signer.as_str(), st["issuer"].as_str()),
        ("coord.a", Some("coord.a"))
    );
    let t = evaluate(&p, &with_entry(&base.log, when, good), now(&base.trace));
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
    u8::from(on("window", "elapsed"))
        | u8::from(on("quorum", "met")) << 1
        | u8::from(c.path.iter().any(|s| s.outcome == "unknown")) << 2
        | u8::from(on("window", "sos")) << 3
        | u8::from(on("window", "duress")) << 4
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
