//! Response proofs made with the person's own key, through the engine (I0301, ADR 0020).
//!
//! The reference plan gains a page, a chain and a git channel, each naming the passkey, the wallet
//! or the SSH key that answers on it. A proof each key makes closes its cycle. A proof by another
//! key of the same kind, a malformed proof, a stale nonce, a reply by a key the channel does not
//! name and a replay are refused, each with its own rule. Plans without such a channel replay as
//! before: semantics.rs pins every fixture's trace.

use gf_engine::eval::{evaluate, Trace};
use gf_engine::sim::{run, Act, Scenario, SimEvent, SimResult, SCENARIO_SCHEMA};
use gf_model::crypto::test_signing_key;
use gf_model::proofs::{self, eip191, git, webauthn};
use gf_model::time::{parse_instant, DAY};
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
