//! `team-notification`: a notice to a team's channel through its incoming webhook. The provider
//! keeps no idempotency key, so a send whose answer is lost is held as unknown, never repeated.

use crate::binding::Binding;
use crate::descriptor::{Capability, Descriptor, Direction, Field, Limits, Runtime};
use crate::error::ConnectorError;
use crate::transport::Request;
use crate::{sha256_hex, Command, Outbound, Part, CONTRACT_VERSION};
use gf_engine::eval::Intent;
use gf_model::plan::{Effect, NodeSpec, Plan};
use serde_json::json;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "team-notification",
    contract: CONTRACT_VERSION,
    config_version: 1,
    direction: Direction::Outbound,
    role: "notification",
    capabilities: &[Capability::Execute("simulated_notify")],
    // It sends: only a host the person runs may, never the simulator or the public app (ADR 0013).
    runtimes: &[Runtime::Host],
    aliases: &["oznameni-tymu"],
    limits: Limits {
        max_body_bytes: 16 * 1024,
        per_minute: 30,
        attempts: 3,
    },
    settings: &[Field {
        name: "prefix",
        required: false,
        secret: false,
        about: "Words put before each notice, such as the team's name.",
    }],
    proof: None,
    idempotent_provider: false,
    channels: false,
};

pub struct TeamNotification;

impl Outbound for TeamNotification {
    fn prepare(
        &self,
        binding: &Binding,
        plan: &Plan,
        intent: &Intent,
    ) -> Result<Command, ConnectorError> {
        let message = match plan.node(&intent.node).map(|n| &n.spec) {
            Some(NodeSpec::Action {
                effect: Effect::SimulatedNotify { message, .. },
                ..
            }) => message,
            _ => {
                return Err(ConnectorError::validation(format!(
                    "node {} does not notify",
                    intent.node
                )))
            }
        };
        let prefix = binding
            .settings
            .get("prefix")
            .map(|p| format!("{p} "))
            .unwrap_or_default();
        let text = format!(
            "{prefix}{message} (plan {}, cycle {})",
            plan.id, intent.cycle
        );
        let body = serde_json::to_vec(&json!({ "text": text })).expect("a JSON object serializes");
        if body.len() > DESCRIPTOR.limits.max_body_bytes {
            return Err(ConnectorError::validation(format!(
                "the notice is larger than {} bytes",
                DESCRIPTOR.limits.max_body_bytes
            )));
        }
        let digest = sha256_hex(
            &serde_json::to_vec(&json!([
                intent.effect_id,
                intent.kind,
                intent.recipients,
                text
            ]))
            .expect("serializes"),
        );
        let parts = intent
            .recipients
            .iter()
            .map(|r| Part {
                recipient: r.clone(),
                request: Request {
                    method: "POST",
                    target: binding.recipients[r].clone(),
                    headers: vec![
                        ("content-type".into(), "application/json".into()),
                        ("idempotency-key".into(), intent.effect_id.clone()),
                    ],
                    body: body.clone(),
                },
            })
            .collect();
        Ok(Command {
            effect_id: intent.effect_id.clone(),
            connector: DESCRIPTOR.id.into(),
            kind: intent.kind.clone(),
            recipients: intent.recipients.clone(),
            purpose: intent.reason.clone(),
            idempotency_key: intent.effect_id.clone(),
            parts,
            digest,
        })
    }
}
