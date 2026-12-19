//! What the connector tests share: fixture plans and scenarios of the repository, run by the engine.
#![allow(dead_code)]

use gf_connect::binding::{Binding, BINDING_SCHEMA};
use gf_connect::RawEvent;
use gf_engine::eval::Request;
use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::crypto::{sign_statement, test_signing_key};
use gf_model::evidence::response_statement;
use gf_model::plan::{Effect, NodeSpec, Plan};
use gf_model::time::{parse_instant, Instant};
use gf_model::validate::validate;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn fixture(path: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap()
}

pub fn journalist() -> Plan {
    serde_json::from_str(&fixture("fixtures/plans/journalist.plan.json")).unwrap()
}

/// The journalist plan with its release turned into a notice to the same recipients.
pub fn notifying() -> Plan {
    let mut plan = journalist();
    for node in &mut plan.nodes {
        if let NodeSpec::Action { effect, .. } = &mut node.spec {
            if let Effect::SimulatedRelease { recipients, .. } = effect {
                *effect = Effect::SimulatedNotify {
                    recipients: recipients.clone(),
                    message: "Synthetic notice: the plan acted.".into(),
                };
            }
        }
    }
    // A changed plan is a new revision: signed again with the principal's published test key.
    let key = gf_model::crypto::test_signing_key(&plan.principal.verifier);
    gf_model::validate::authorize(plan, &key)
}

pub fn digest(plan: &Plan) -> String {
    validate(plan).digest.unwrap()
}

pub fn scenario(plan: &Plan, name: &str) -> SimResult {
    let s = parse_scenario(&fixture(&format!(
        "fixtures/scenarios/{name}.scenario.json"
    )))
    .unwrap();
    run(plan, &s)
}

pub fn now(r: &SimResult) -> Instant {
    parse_instant(&r.trace.now).unwrap()
}

pub fn inbound(plan: &Plan, channels: &[&str]) -> Binding {
    Binding {
        schema: BINDING_SCHEMA.into(),
        connector: "signed-webhook".into(),
        config_version: 1,
        plan_digest: digest(plan),
        channels: channels.iter().map(|c| c.to_string()).collect(),
        recipients: BTreeMap::new(),
        settings: BTreeMap::new(),
    }
}

pub fn outbound(plan: &Plan) -> Binding {
    Binding {
        schema: BINDING_SCHEMA.into(),
        connector: "team-notification".into(),
        config_version: 1,
        plan_digest: digest(plan),
        channels: vec![],
        recipients: [
            ("rcpt.editor", "secret:editor-webhook"),
            ("rcpt.lawyer", "secret:lawyer-webhook"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect(),
        settings: BTreeMap::new(),
    }
}

/// The first challenge of a run: its cycle, nonce, purpose and expiry.
pub fn challenge(r: &SimResult) -> (u32, String, String, String) {
    r.trace
        .requests
        .iter()
        .find_map(|q| match q {
            Request::Challenge {
                cycle,
                nonce,
                purpose,
                expires_at,
                ..
            } => Some((*cycle, nonce.clone(), purpose.clone(), expires_at.clone())),
            _ => None,
        })
        .unwrap()
}

/// A webhook body answering a challenge, signed by `signer`'s test key for `verifier`.
pub fn answer(
    plan: &Plan,
    channel: &str,
    verifier: &str,
    signer: &str,
    c: &(u32, String, String, String),
) -> Vec<u8> {
    let statement = response_statement(
        &plan.id,
        &digest(plan),
        c.0,
        &c.2,
        &c.1,
        channel,
        verifier,
        &c.3,
    );
    let signature = sign_statement(&test_signing_key(signer), &statement);
    serde_json::to_vec(&serde_json::json!({
        "cycle": c.0, "nonce": c.1, "purpose": c.2, "verifier": verifier, "expires_at": c.3, "signature": signature,
    }))
    .unwrap()
}

pub fn event(id: &str, at: Instant, body: Vec<u8>) -> RawEvent {
    RawEvent {
        event_id: id.into(),
        received_at: at,
        headers: [(
            "content-type".to_string(),
            "application/json; charset=utf-8".to_string(),
        )]
        .into_iter()
        .collect(),
        body,
    }
}

/// The host's secrets in a test: synthetic values only.
pub struct Vault(pub BTreeMap<String, String>);

impl gf_connect::Secrets for Vault {
    fn resolve(&self, reference: &str) -> Option<String> {
        self.0.get(reference).cloned()
    }
}

pub fn vault(pairs: &[(&str, &str)]) -> Vault {
    Vault(
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

/// A binding of any inbound connector to the plan: its channels and settings.
pub fn bind(plan: &Plan, connector: &str, channels: &[&str], settings: &[(&str, &str)]) -> Binding {
    Binding {
        schema: BINDING_SCHEMA.into(),
        connector: connector.into(),
        config_version: 1,
        plan_digest: digest(plan),
        channels: channels.iter().map(|c| c.to_string()).collect(),
        recipients: BTreeMap::new(),
        settings: settings
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

/// The code a code channel's reply types back for a challenge.
pub fn code(plan: &Plan, channel: &str, c: &(u32, String, String, String)) -> String {
    let st = response_statement(
        &plan.id,
        &digest(plan),
        c.0,
        &c.2,
        &c.1,
        channel,
        &plan.principal.verifier,
        &c.3,
    );
    gf_model::crypto::response_code(&st)
}

/// An event with headers.
pub fn with(mut e: RawEvent, headers: &[(&str, &str)]) -> RawEvent {
    for (k, v) in headers {
        e.headers.insert(k.to_string(), v.to_string());
    }
    e
}

/// The journalist plan with its release turned into a publication of the same document.
pub fn publishing() -> Plan {
    let mut plan = journalist();
    for node in &mut plan.nodes {
        if let NodeSpec::Action { effect, .. } = &mut node.spec {
            if let Effect::SimulatedRelease { document, .. } = effect {
                *effect = Effect::SimulatedPublish {
                    document: document.clone(),
                };
            }
        }
    }
    let key = gf_model::crypto::test_signing_key(&plan.principal.verifier);
    gf_model::validate::authorize(plan, &key)
}

/// A binding of an outbound connector: its recipients' references and its settings.
pub fn sender(
    plan: &Plan,
    connector: &str,
    recipients: &[(&str, &str)],
    settings: &[(&str, &str)],
) -> Binding {
    Binding {
        schema: BINDING_SCHEMA.into(),
        connector: connector.into(),
        config_version: 1,
        plan_digest: digest(plan),
        channels: vec![],
        recipients: recipients
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        settings: settings
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

/// The journal's key of one recipient of the first intent of a kind in a run.
pub fn part(plan: &Plan, r: &SimResult, kind: &str, recipient: &str) -> String {
    let intent = r.trace.intents.iter().find(|i| i.kind == kind).unwrap();
    gf_connect::gateway::part_key(&gf_connect::gateway::operation(plan, intent), recipient)
}

/// When a plan's schedule opens its first challenge.
pub fn first(plan: &Plan) -> Instant {
    match &plan.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap(),
        _ => unreachable!("schedule() returns the schedule"),
    }
}
