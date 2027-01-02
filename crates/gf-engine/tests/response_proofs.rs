//! Response proofs made with the person's own key, through the engine (I0301, ADR 0020).
//!
//! The reference plan gains a page, a chain and a git channel, each naming the passkey, the wallet
//! or the SSH key that answers on it. A proof each key makes closes its cycle. A proof by another
//! key of the same kind, a malformed proof, a stale nonce, a reply by a key the channel does not
//! name and a replay are refused, each with its own rule. Plans without such a channel replay as
//! before: semantics.rs pins every fixture's trace.
//!
//! A response key answers inside the window and nothing else (ADR 0020 §4): its late answer stands
//! no cycle down, and a cancel, an SOS, an attestation, an acknowledgment or a plan revision signed
//! with it is refused, each beside the same evidence made by its own signer, which is accepted.

use gf_engine::eval::{evaluate, Trace};
use gf_engine::sim::{run, Act, Scenario, SimEvent, SimResult, SCENARIO_SCHEMA};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::proofs::{self, eip191, git, webauthn};
use gf_model::time::{format_instant, parse_instant, DAY};
use gf_model::validate::{authorize, parse_and_validate, validate, AuthState};
use gf_model::*;
use serde_json::{json, Value};
use std::path::PathBuf;

const ACCEPTED: &str = "evidence.accepted.deliberate_confirmation";

/// The reference plan with a passkey, a wallet and an SSH key, each answering on its own channel
/// that the challenge names, signed again by the principal.
fn plan() -> Plan {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans/journalist.plan.json");
    let mut p: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let key = |alg: &str, id: &str| proofs::test_public_key(alg, id).unwrap();
    let verifiers = p["verifiers"].as_array_mut().unwrap();
    for (id, alg) in [
        ("key.passkey", webauthn::ES256),
        ("key.wallet", eip191::ALGORITHM),
        ("key.ssh", git::SSH_ED25519),
    ] {
        let mut v = json!({"id": id, "label": id, "role": "principal", "algorithm": alg,
                           "public_key": key(alg, id)});
        if alg == webauthn::ES256 {
            v["credential_id"] = "AAECAwQFBgcICQoLDA0ODw".into();
        }
        verifiers.push(v);
    }
    let channels = p["channels"].as_array_mut().unwrap();
    channels.push(json!({
        "id": "ch.page", "label": "Passkey", "kind": "page", "proof": "webauthn",
        "carrier": "simulated", "verifier": "key.passkey",
        "relying_party": {"id": "example.org", "origins": ["https://example.org"]},
    }));
    channels.push(json!({
        "id": "ch.wallet", "label": "Wallet", "kind": "chain", "proof": "eip191",
        "carrier": "simulated", "verifier": "key.wallet",
    }));
    channels.push(json!({
        "id": "ch.commit", "label": "Signed commit", "kind": "git", "proof": "git_commit",
        "carrier": "simulated", "verifier": "key.ssh",
    }));
    let challenge = p["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["spec"]["type"] == "challenge")
        .unwrap();
    for c in ["ch.page", "ch.wallet", "ch.commit"] {
        challenge["spec"]["channels"]
            .as_array_mut()
            .unwrap()
            .push(c.into());
    }
    let plan: Plan = serde_json::from_value(p).unwrap();
    let plan = authorize(plan, &test_signing_key("key.principal"));
    let (parsed, report) = parse_and_validate(&serde_json::to_string(&plan).unwrap());
    assert!(report.ok, "{:?}", report.errors);
    assert_eq!(report.authorization, AuthState::Valid);
    parsed.unwrap()
}

fn confirm(cycle: u32, after: &str, channel: &str, tamper: Option<&str>) -> SimEvent {
    SimEvent {
        cycle,
        after: after.into(),
        act: Act::Confirm {
            channel: channel.into(),
            tamper: tamper.map(String::from),
        },
        repeat: 1,
    }
}

fn simulate(plan: &Plan, events: Vec<SimEvent>) -> SimResult {
    let s = Scenario {
        schema: SCENARIO_SCHEMA.into(),
        id: "own-keys".into(),
        title: "Answers made with the person's own keys".into(),
        summary: "Synthetic answers by a passkey, a wallet and an SSH key.".into(),
        plan: "journalist".into(),
        until: "40d".into(),
        events,
        coordinators: Default::default(),
        expect: None,
    };
    let r = run(plan, &s);
    assert!(r.unmaterialized.is_empty(), "{:?}", r.unmaterialized);
    r
}

/// The rule the engine wrote for each response in the log, in the log's order, with its channel
/// and the verifier the response names.
fn verdicts(log: &[LogEntry], t: &Trace) -> Vec<(String, String, String)> {
    log.iter()
        .filter_map(|e| match &e.evidence {
            Evidence::Response {
                channel, verifier, ..
            } => {
                let rule = t
                    .events
                    .iter()
                    .find(|x| x.evidence == Some(e.seq) && x.rule.starts_with("evidence."))
                    .map_or("none".to_string(), |x| x.rule.clone());
                Some((channel.clone(), verifier.clone(), rule))
            }
            _ => None,
        })
        .collect()
}

fn end(plan: &Plan) -> i64 {
    match &plan.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap() + 40 * DAY,
        _ => unreachable!(),
    }
}

#[test]
fn each_own_key_closes_its_cycle_on_its_own_channel() {
    let plan = plan();
    let r = simulate(
        &plan,
        vec![
            confirm(0, "1d", "ch.page", None),
            confirm(1, "1d", "ch.wallet", None),
            confirm(2, "1d", "ch.commit", None),
        ],
    );
    let v = verdicts(&r.log, &r.trace);
    let want = [
        ("ch.page", "key.passkey"),
        ("ch.wallet", "key.wallet"),
        ("ch.commit", "key.ssh"),
    ];
    assert_eq!(v.len(), want.len(), "{v:?}");
    for ((channel, verifier, rule), (c, k)) in v.iter().zip(want) {
        assert_eq!(
            (channel.as_str(), verifier.as_str(), rule.as_str()),
            (c, k, ACCEPTED)
        );
    }
    let confirmed = r
        .trace
        .events
        .iter()
        .filter(|e| e.rule == "window.confirmed");
    assert_eq!(confirmed.count(), 3);
}

/// A reply made with a key names the statement that key signs, the one the engine checks, so a
/// browser or a device can sign it without the engine ever holding the key. A reply with a code,
/// or on a channel the plan does not have, names none.
#[test]
fn a_reply_names_the_statement_its_key_signs() {
    let plan = plan();
    let digest = validate(&plan).digest.unwrap();
    let r = simulate(
        &plan,
        vec![
            confirm(0, "1d", "ch.page", None),
            confirm(0, "1d1h", "ch.email", None),
            confirm(0, "1d2h", "ch.git", None),
            confirm(1, "1d", "ch.wallet", None),
            confirm(2, "1d", "ch.commit", None),
        ],
    );
    let mut named = Vec::new();
    for e in &r.log {
        let Evidence::Response { channel, proof, .. } = &e.evidence else {
            continue;
        };
        let chan = plan.channel(channel).unwrap();
        match e.evidence.statement(&plan, &digest) {
            Some((signer, st)) => {
                assert_eq!(signer, plan.answering(channel));
                let key = plan.verifier(&signer);
                assert_eq!(proofs::verify(key, chan, &st, proof), Ok(()), "{channel}");
                named.push(channel.as_str());
            }
            None => assert_eq!(chan.proof, ResponseProof::Code, "{channel}"),
        }
        let mut elsewhere = e.evidence.clone();
        if let Evidence::Response { channel, .. } = &mut elsewhere {
            *channel = "ch.none".into();
        }
        assert_eq!(elsewhere.statement(&plan, &digest), None);
    }
    assert_eq!(named, ["ch.page", "ch.git", "ch.wallet", "ch.commit"]);
}

#[test]
fn a_forged_malformed_or_stale_answer_is_refused_with_its_rule() {
    let plan = plan();
    let r = simulate(
        &plan,
        vec![
            confirm(0, "1d", "ch.page", Some("wrong_key")),
            confirm(0, "1d1h", "ch.wallet", Some("wrong_key")),
            confirm(0, "1d2h", "ch.commit", Some("wrong_key")),
            confirm(0, "1d3h", "ch.page", Some("bad_proof")),
            confirm(0, "1d4h", "ch.wallet", Some("bad_proof")),
            confirm(0, "1d5h", "ch.commit", Some("bad_proof")),
            confirm(0, "1d6h", "ch.page", Some("wrong_nonce")),
            confirm(0, "1d7h", "ch.commit", Some("wrong_digest")),
        ],
    );
    let rules: Vec<String> = verdicts(&r.log, &r.trace)
        .into_iter()
        .map(|(_, _, rule)| rule)
        .collect();
    let mismatch = "evidence.rejected.signature_mismatch";
    let encoding = "evidence.rejected.bad_proof_encoding";
    assert_eq!(rules[..3], [mismatch, mismatch, mismatch]);
    assert_eq!(rules[3..5], [encoding, encoding]);
    // Zeros in place of a commit decode as base64url or not, by the commit's length: either way
    // no signed commit comes of them.
    assert!(
        [encoding, "evidence.rejected.commit_not_signed"].contains(&rules[5].as_str()),
        "{}",
        rules[5]
    );
    assert_eq!(rules[6], "evidence.rejected.wrong_nonce");
    // A commit signed for another revision of the plan carries another statement's trailer.
    assert_eq!(rules[7], "evidence.rejected.commit_wrong_trailer");
    assert!(!rules.iter().any(|r| r == ACCEPTED), "{rules:?}");
}

#[test]
fn a_reply_by_a_key_the_channel_does_not_name_is_not_the_principals() {
    let plan = plan();
    // The principal's Ed25519 key does not answer on the passkey's channel, and the passkey does
    // not answer on the principal's code channel. Each reply is accepted as it was made and
    // refused once it claims the other key: the refusal is the verifier's, not the proof's.
    for (channel, other) in [("ch.page", "key.principal"), ("ch.email", "key.passkey")] {
        let r = simulate(&plan, vec![confirm(0, "1d", channel, None)]);
        let made: Vec<String> = verdicts(&r.log, &r.trace)
            .into_iter()
            .map(|v| v.2)
            .collect();
        assert_eq!(made, [ACCEPTED], "{channel}");
        let mut log = r.log.clone();
        for e in &mut log {
            if let Evidence::Response { verifier, .. } = &mut e.evidence {
                *verifier = other.into();
            }
        }
        let t = evaluate(&plan, &log, end(&plan));
        let claimed: Vec<String> = verdicts(&log, &t).into_iter().map(|v| v.2).collect();
        assert_eq!(claimed, ["evidence.rejected.not_principal"], "{channel}");
    }
}

#[test]
fn an_answer_replayed_in_a_later_cycle_closes_nothing() {
    let plan = plan();
    let r = simulate(
        &plan,
        vec![
            confirm(0, "1d", "ch.page", None),
            SimEvent {
                cycle: 1,
                after: "1d".into(),
                act: Act::Replay {
                    channel: "ch.page".into(),
                    of_cycle: 0,
                    duress: false,
                },
                repeat: 1,
            },
        ],
    );
    let v = verdicts(&r.log, &r.trace);
    assert_eq!(v[0].2, ACCEPTED);
    assert!(
        ["evidence.duplicate", "evidence.rejected.wrong_cycle"].contains(&v[1].2.as_str()),
        "{v:?}"
    );
    let confirmed = r
        .trace
        .events
        .iter()
        .filter(|e| e.rule == "window.confirmed");
    assert_eq!(confirmed.count(), 1);
}

/// The Ed25519 key behind the person's SSH key (`key.ssh`). An ssh-agent signs any bytes with it
/// for any process that reaches its socket, without asking the person.
fn ssh_key() -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&proofs::test_seed(git::SSH_ED25519, "key.ssh"))
}

/// Every challenged channel reports itself healthy for the whole first window, so its silence is
/// verified and the cycle goes on to the friends after it (as the silent-release scenario).
fn verified_silence() -> Vec<SimEvent> {
    [
        "ch.email",
        "ch.sms",
        "ch.git",
        "ch.page",
        "ch.wallet",
        "ch.commit",
    ]
    .into_iter()
    .map(|channel| SimEvent {
        cycle: 0,
        after: "0h".into(),
        act: Act::Health {
            channel: channel.into(),
            span: "7d".into(),
            status: HealthStatus::Healthy,
            complete: true,
            received: None,
        },
        repeat: 1,
    })
    .collect()
}

/// The kind and rule of every trace event about the entry `seq`.
fn about(t: &Trace, seq: u64) -> Vec<(String, String)> {
    t.events
        .iter()
        .filter(|e| e.evidence == Some(seq))
        .map(|e| (e.kind.clone(), e.rule.clone()))
        .collect()
}

fn first_of(log: &[LogEntry], kind: &str) -> u64 {
    let e = log.iter().find(|e| e.evidence.kind() == kind);
    e.unwrap_or_else(|| panic!("no {kind} in {log:?}")).seq
}

fn result(t: &Trace, cycle: u32) -> &str {
    &t.cycles.iter().find(|c| c.cycle == cycle).unwrap().result
}

/// The log with the entry `seq` signed again by the SSH key, as `who` when it names its signer,
/// and the engine's trace of it.
fn signed_by_ssh(plan: &Plan, log: &[LogEntry], seq: u64, who: Option<&str>) -> Trace {
    let digest = validate(plan).digest.unwrap();
    let mut log = log.to_vec();
    let e = log.iter_mut().find(|e| e.seq == seq).unwrap();
    match (&mut e.evidence, who) {
        (Evidence::Attestation { friend: id, .. }, Some(w))
        | (
            Evidence::Ack {
                coordinator: id, ..
            },
            Some(w),
        ) => *id = w.into(),
        (_, None) => {}
        (ev, Some(_)) => panic!("{} names no signer", ev.kind()),
    }
    let (_, statement) = e.evidence.statement(plan, &digest).unwrap();
    let forged = sign_statement(&ssh_key(), &statement);
    match &mut e.evidence {
        Evidence::Attestation { signature, .. }
        | Evidence::Ack { signature, .. }
        | Evidence::Cancel { signature, .. }
        | Evidence::Sos { signature, .. } => *signature = forged,
        ev => panic!("{} carries no signature", ev.kind()),
    }
    evaluate(plan, &log, end(plan))
}

/// A late answer stands the cycle down when the principal's own key or code made it. Made with a
/// passkey, a wallet or an SSH key it is refused with its own rule, and the cycle goes on.
#[test]
fn a_response_key_answers_inside_the_window_only() {
    let plan = plan();
    let late = "evidence.accepted.late_confirmation";
    let refused = "evidence.rejected.response_key_cannot_stand_down";
    // The window is 7 days; 8d is in the friends' time after it, before any release.
    for (channel, rule) in [
        ("ch.email", late),
        ("ch.git", late),
        ("ch.page", refused),
        ("ch.wallet", refused),
        ("ch.commit", refused),
    ] {
        let mut events = verified_silence();
        events.push(confirm(0, "8d", channel, None));
        let r = simulate(&plan, events);
        let opened = r
            .trace
            .events
            .iter()
            .any(|e| e.rule == "window.elapsed_healthy");
        assert!(opened, "{channel}: the window's silence was not verified");
        let seq = first_of(&r.log, "response");
        let said = about(&r.trace, seq);
        assert!(said.iter().any(|(_, r)| r == rule), "{channel}: {said:?}");
        if rule == late {
            assert_eq!(result(&r.trace, 0), "cancelled", "{channel}");
        } else {
            assert!(
                !said.iter().any(|(kind, _)| kind == "accepted"),
                "{channel}: {said:?}"
            );
            assert_ne!(result(&r.trace, 0), "cancelled", "{channel}");
            let detail = &r
                .trace
                .events
                .iter()
                .find(|e| e.rule == refused)
                .unwrap()
                .detail;
            assert!(detail.contains("inside the window only"), "{detail}");
        }
    }
}

/// The plan with a second question of two days after the first window's verified silence.
fn asked_twice() -> Plan {
    let mut v = serde_json::to_value(plan()).unwrap();
    let nodes = v["nodes"].as_array_mut().unwrap();
    let node = |id: &str| nodes.iter().find(|n| n["id"] == id).unwrap().clone();
    let (mut challenge, mut window) = (node("challenge"), node("window"));
    challenge["id"] = "challenge-2".into();
    window["id"] = "window-2".into();
    window["spec"]["challenge"] = "challenge-2".into();
    window["spec"]["duration"] = "2d".into();
    nodes.extend([challenge, window]);
    let edges = v["edges"].as_array_mut().unwrap();
    for e in edges.iter_mut() {
        if e["from"] == "window" && e["on"] == "elapsed" {
            e["to"] = "challenge-2".into();
        }
    }
    for (from, on, to) in [
        ("challenge-2", "issued", "window-2"),
        ("challenge-2", "unknown", "review"),
        ("window-2", "confirmed", "confirmed"),
        ("window-2", "elapsed", "policy"),
        ("window-2", "unknown", "review"),
    ] {
        edges.push(json!({"from": from, "on": on, "to": to}));
    }
    let p: Plan = serde_json::from_value(v).unwrap();
    let p = authorize(p, &test_signing_key("key.principal"));
    assert!(validate(&p).ok, "{:?}", validate(&p).errors);
    p
}

/// The answer to the first question, received a day into the second window: the principal's own key
/// stands the cycle down there as it does after a window, and a response key is refused with the
/// rule that says why, not as an answer to the wrong question.
#[test]
fn a_late_answer_to_an_earlier_question_is_judged_by_its_key_in_a_later_window() {
    let plan = asked_twice();
    let received = end(&plan) - 32 * DAY;
    for (channel, rule, stands_down) in [
        ("ch.git", "evidence.accepted.late_confirmation", true),
        (
            "ch.page",
            "evidence.rejected.response_key_cannot_stand_down",
            false,
        ),
    ] {
        let mut events = verified_silence();
        events.push(confirm(0, "1d", channel, None));
        let mut log = simulate(&plan, events).log;
        let is = |e: &LogEntry| matches!(e.evidence, Evidence::Response { .. });
        log.iter_mut().find(|e| is(e)).unwrap().at = format_instant(received);
        log.sort_by_key(|e| parse_instant(&e.at).unwrap());
        for (i, e) in log.iter_mut().enumerate() {
            e.seq = i as u64;
        }
        let t = evaluate(&plan, &log, end(&plan));
        let said: Vec<_> = t
            .events
            .iter()
            .filter(|e| e.evidence == Some(first_of(&log, "response")))
            .map(|e| (e.node.as_deref(), e.rule.as_str()))
            .collect();
        assert_eq!(said, [(Some("window-2"), rule)], "{channel}");
        assert_eq!(result(&t, 0) == "cancelled", stands_down, "{channel}");
    }
}

/// A cancel and an SOS are the principal's: signed with the SSH key they are refused, while the
/// same statements signed by the principal stand the cycle down and verify.
#[test]
fn a_response_key_signs_no_cancel_and_no_sos() {
    let plan = plan();
    for (act, kind, own) in [
        (
            Act::Cancel {
                of_cycle: None,
                tamper: None,
            },
            "cancel",
            "cancel.stand_down",
        ),
        (
            Act::Sos { tamper: None },
            "sos",
            "evidence.ignored.sos_not_routed",
        ),
    ] {
        let event = SimEvent {
            cycle: 0,
            after: "1d".into(),
            act,
            repeat: 1,
        };
        let r = simulate(&plan, vec![event]);
        let seq = first_of(&r.log, kind);
        let said = about(&r.trace, seq);
        assert!(said.iter().any(|(_, r)| r == own), "{kind}: {said:?}");
        let t = signed_by_ssh(&plan, &r.log, seq, None);
        let said = about(&t, seq);
        assert!(
            said.iter()
                .any(|(k, r)| k == "rejected" && r == "evidence.rejected.signature_mismatch"),
            "{kind}: {said:?}"
        );
        assert!(!said.iter().any(|(_, r)| r == own), "{kind}: {said:?}");
        if kind == "cancel" {
            assert_eq!(result(&r.trace, 0), "cancelled");
            assert_ne!(result(&t, 0), "cancelled");
        }
    }
}

/// An attestation is a friend's and an acknowledgment a coordinator's: the SSH key is neither,
/// under its own name or under theirs.
#[test]
fn a_response_key_attests_and_acknowledges_nothing() {
    let plan = plan();
    let attest = |friend: &str, after: &str| SimEvent {
        cycle: 0,
        after: after.into(),
        act: Act::Attest {
            friend: friend.into(),
            observation: Observation::NoContact,
            tamper: None,
        },
        repeat: 1,
    };
    let mut events = verified_silence();
    events.extend([attest("friend.ana", "8d"), attest("friend.ben", "8d6h")]);
    let r = simulate(&plan, events);
    for kind in ["attestation", "ack"] {
        let seq = first_of(&r.log, kind);
        let said = about(&r.trace, seq);
        assert!(
            said.iter().any(|(k, _)| k == "accepted"),
            "{kind}: {said:?}"
        );
        for who in [Some("key.ssh"), None] {
            let t = signed_by_ssh(&plan, &r.log, seq, who);
            let said = about(&t, seq);
            assert!(
                said.iter().any(|(k, _)| k == "rejected"),
                "{kind} {who:?}: {said:?}"
            );
            assert!(
                !said.iter().any(|(k, _)| k == "accepted"),
                "{kind} {who:?}: {said:?}"
            );
        }
    }
}

/// A plan revision is signed by the principal's Ed25519 key: the SSH key's signature over the same
/// plan does not authorize it.
#[test]
fn a_response_key_signs_no_revision() {
    let plan = plan();
    let (_, own) = parse_and_validate(&serde_json::to_string(&plan).unwrap());
    assert_eq!(own.authorization, AuthState::Valid);
    let forged = authorize(plan, &ssh_key());
    let (_, report) = parse_and_validate(&serde_json::to_string(&forged).unwrap());
    assert!(
        matches!(report.authorization, AuthState::Invalid { .. }),
        "{:?}",
        report.authorization
    );
}

/// A wallet writes the last byte of one signature in two ways. Both are true, and both are one
/// answer: a window that wants two channels is not closed by one channel heard twice.
#[test]
fn one_answer_written_in_two_ways_counts_once() {
    let mut p = plan();
    for n in &mut p.nodes {
        if let NodeSpec::Window {
            required_confirmations,
            ..
        } = &mut n.spec
        {
            *required_confirmations = 2;
        }
    }
    let p = authorize(p, &test_signing_key("key.principal"));
    let mut log = simulate(&p, vec![confirm(0, "1h", "ch.wallet", None)]).log;
    let mut again = log[0].clone();
    let Evidence::Response { proof, .. } = &mut again.evidence else {
        panic!("{again:?}");
    };
    let v = u8::from_str_radix(&proof[proof.len() - 2..], 16).unwrap();
    proof.truncate(proof.len() - 2);
    proof.push_str(&format!("{:02x}", v - 27));
    again.seq = 1;
    log.push(again);
    let t = evaluate(&p, &log, end(&p));
    assert_eq!(about(&t, 0), [("accepted".into(), ACCEPTED.into())]);
    let once = "evidence.counted_once".to_string();
    assert_eq!(about(&t, 1), [("ignored".into(), once)]);
    assert_ne!(result(&t, 0), "confirmed");
}
