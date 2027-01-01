//! Private messages to named people: a team's channel, e-mail, SMS, a secure messenger, an outside
//! workflow, and the escalation that asks friends whether they reached the person. Each sends only
//! the intents it declares, only to the recipients its binding approves, and only on a host the
//! person runs (ADR 0013). None of these providers keeps an idempotency key the contract relies
//! on, so a send whose answer was lost is held, never repeated.

use super::formats::hmac_hex;
use crate::descriptor::{Capability, Descriptor, Direction, Field, Limits, Runtime};
use crate::generated;
use crate::notice::{Notice, SKIPPED};
use crate::transport::Request;
use crate::{sha256_hex, Command, ConnectorError, Order, Outbound, Part, CONTRACT_VERSION};
use gf_engine::eval::Request as Asked;
use gf_model::plan::{Effect, NodeSpec};
use serde_json::{json, Value};

/// The descriptor of a connector that sends private messages.
pub(crate) const fn sends(
    id: &'static str,
    role: &'static str,
    aliases: &'static [&'static str],
    capabilities: &'static [Capability],
    settings: &'static [Field],
    max_body_bytes: usize,
) -> Descriptor {
    Descriptor {
        id,
        contract: CONTRACT_VERSION,
        config_version: 1,
        direction: Direction::Outbound,
        role,
        capabilities,
        runtimes: &[Runtime::Host],
        aliases,
        limits: Limits {
            max_body_bytes,
            per_minute: 30,
            attempts: 3,
        },
        settings,
        proof: None,
        channels: false,
        idempotency_window: None,
        public: false,
        awaits: &[],
        verified_live: None,
    }
}

const NOTIFIES: &[Capability] = &[Capability::Execute("simulated_notify")];
const NOTIFIES_AND_WARNS: &[Capability] = &[
    Capability::Execute("simulated_notify"),
    Capability::Execute("simulated_safety_notice"),
];

pub const TEAM_NOTIFICATION: Descriptor = sends(
    "team-notification",
    "notification",
    &["oznameni-tymu"],
    NOTIFIES,
    generated::TEAM_NOTIFICATION,
    16 * 1024,
);
pub const TEAM_ESCALATION: Descriptor = sends(
    "team-escalation",
    "notification",
    &["upozorneni-tymu"],
    NOTIFIES,
    generated::TEAM_ESCALATION,
    16 * 1024,
);
pub const EMAIL: Descriptor = sends(
    "email-message",
    "notification",
    &["e-mailova-zprava"],
    NOTIFIES_AND_WARNS,
    generated::EMAIL_MESSAGE,
    64 * 1024,
);
pub const SMS: Descriptor = sends(
    "sms-retrieval-notice",
    "notification",
    &["sms-oznameni-o-vyzvednuti"],
    NOTIFIES_AND_WARNS,
    generated::SMS_RETRIEVAL_NOTICE,
    1024,
);
pub const MESSENGER: Descriptor = sends(
    "secure-messenger-notice",
    "notification",
    &["oznameni-v-messengeru"],
    NOTIFIES_AND_WARNS,
    generated::SECURE_MESSENGER_NOTICE,
    16 * 1024,
);
pub const WORKFLOW: Descriptor = sends(
    "external-workflow-webhook",
    "notification",
    &["webhook-externiho-workflow"],
    NOTIFIES,
    generated::EXTERNAL_WORKFLOW_WEBHOOK,
    16 * 1024,
);
pub const ESCALATION: Descriptor = sends(
    "emergency-escalation",
    "notification",
    &["nouzova-eskalace"],
    &[Capability::Execute("simulated_escalation_notice")],
    generated::EMERGENCY_ESCALATION,
    16 * 1024,
);

/// The most an SMS notice may say: three concatenated segments. Nothing a valid plan words
/// reaches it (a test builds the longest), so no notice is ever cut.
pub const SMS_CHARACTERS: usize = 459;

/// How each provider wants the message.
#[derive(Debug, Clone, Copy)]
pub enum Format {
    /// A chat's incoming webhook: `{"text"}`.
    Chat,
    /// An e-mail API: `{"subject", "text"}`.
    Mail,
    /// An SMS gateway: `{"text"}`, never longer than [`SMS_CHARACTERS`].
    Sms,
    /// A messenger bridge: `{"message"}`.
    Messenger,
    /// An outside workflow: the intent as data, signed with the binding's key.
    Workflow,
    /// A friend's tool: the question and the escalation it answers.
    Escalation,
}

pub struct Message {
    pub descriptor: &'static Descriptor,
    pub format: Format,
}

pub static TEAM_NOTIFICATION_SENDER: Message = Message {
    descriptor: &TEAM_NOTIFICATION,
    format: Format::Chat,
};
pub static TEAM_ESCALATION_SENDER: Message = Message {
    descriptor: &TEAM_ESCALATION,
    format: Format::Chat,
};
pub static EMAIL_SENDER: Message = Message {
    descriptor: &EMAIL,
    format: Format::Mail,
};
pub static SMS_SENDER: Message = Message {
    descriptor: &SMS,
    format: Format::Sms,
};
pub static MESSENGER_SENDER: Message = Message {
    descriptor: &MESSENGER,
    format: Format::Messenger,
};
pub static WORKFLOW_SENDER: Message = Message {
    descriptor: &WORKFLOW,
    format: Format::Workflow,
};
pub static ESCALATION_SENDER: Message = Message {
    descriptor: &ESCALATION,
    format: Format::Escalation,
};

/// What the plan says, for the intent's own node: the notice it wrote, or the text the engine
/// derives for a safety notice (ADR 0015: a plan never words a class A notice).
fn words(order: &Order) -> Result<String, ConnectorError> {
    let i = order.intent;
    match (i.kind.as_str(), order.plan.node(&i.node).map(|n| &n.spec)) {
        (
            "simulated_notify",
            Some(NodeSpec::Action {
                effect: Effect::SimulatedNotify { message, .. },
                ..
            }),
        ) => Ok(message.clone()),
        (
            "simulated_safety_notice",
            Some(NodeSpec::Action {
                effect: Effect::SafetyNotice { reason, .. },
                ..
            }),
        ) => Ok(reason.message().to_string()),
        ("simulated_escalation_notice", _) => {
            let p = &order.plan.principal.label;
            Ok(format!("Have you been able to reach {p} yourself? Please answer with your own key, saying whether you reached them."))
        }
        _ => Err(ConnectorError::validation(format!(
            "node {} carries no {}",
            i.node, i.kind
        ))),
    }
}

/// The escalation the plan opened for this intent's cycle and node, as the trace reports it.
fn escalation(order: &Order) -> Result<Value, ConnectorError> {
    let i = order.intent;
    order
        .trace
        .requests
        .iter()
        .find_map(|r| match r {
            Asked::Escalation { cycle, node, nonce, expires_at, .. } if *cycle == i.cycle && *node == i.node => {
                Some(json!({"plan_digest": order.trace.plan_digest, "cycle": cycle, "nonce": nonce, "expires_at": expires_at}))
            }
            _ => None,
        })
        .ok_or_else(|| ConnectorError::validation(format!("no escalation is open for cycle {} at {}", i.cycle, i.node)))
}

impl Outbound for Message {
    fn notice(&self) -> Option<Notice> {
        let carrier = match self.format {
            Format::Mail => "notice_mail",
            Format::Sms => "notice_sms",
            Format::Messenger => "notice_messenger",
            Format::Chat => "notice_team",
            // Data for a program, and a question only a friend's own key can answer.
            Format::Workflow | Format::Escalation => return None,
        };
        Some(Notice {
            means: "message",
            carrier,
            skipped: SKIPPED,
        })
    }

    fn prepare(&self, order: &Order) -> Result<Command, ConnectorError> {
        let (d, i, plan) = (self.descriptor, order.intent, order.plan);
        let prefix = order
            .binding
            .settings
            .get("prefix")
            .map(|p| format!("{p} "))
            .unwrap_or_default();
        let text = format!(
            "{prefix}{} (plan {}, cycle {})",
            words(order)?,
            plan.id,
            i.cycle
        );
        let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
        let body = match self.format {
            Format::Chat => json!({"text": text}),
            Format::Mail => {
                json!({"subject": format!("{}: {}", plan.title, i.kind.trim_start_matches("simulated_").replace('_', " ")), "text": text})
            }
            // A valid plan's notice fits: the plan's words are at most MAX_LABEL bytes and its id
            // 64 characters, and a test proves the longest one within SMS_CHARACTERS.
            Format::Sms => json!({"text": text}),
            Format::Messenger => json!({"message": text}),
            Format::Workflow => {
                json!({"event": i.kind, "effect_id": i.effect_id, "plan": plan.id, "cycle": i.cycle, "reason": i.reason, "text": text})
            }
            Format::Escalation => json!({"text": text, "attest": escalation(order)?}),
        };
        let body = serde_json::to_vec(&body).expect("a JSON object serializes");
        if body.len() > d.limits.max_body_bytes {
            return Err(ConnectorError::validation(format!(
                "the message is larger than {} bytes",
                d.limits.max_body_bytes
            )));
        }
        let digest = sha256_hex(
            &serde_json::to_vec(&json!([
                i.effect_id,
                i.kind,
                i.recipients,
                sha256_hex(&body)
            ]))
            .expect("serializes"),
        );
        if let Format::Workflow = self.format {
            let reference = &order.binding.settings["signing_secret"];
            let key =
                order
                    .secrets
                    .resolve(reference)
                    .ok_or_else(|| ConnectorError::Unavailable {
                        why: "the host cannot resolve settings.signing_secret".into(),
                    })?;
            headers.push((
                "x-signature".into(),
                format!("sha256={}", hmac_hex(key.as_bytes(), &[&body])),
            ));
        }
        headers.push(("idempotency-key".into(), i.effect_id.clone()));
        let parts = i
            .recipients
            .iter()
            .map(|r| Part {
                recipient: r.clone(),
                request: Request {
                    method: "POST",
                    target: order.binding.recipients[r].clone(),
                    headers: headers.clone(),
                    body: body.clone(),
                },
            })
            .collect();
        Ok(Command {
            effect_id: i.effect_id.clone(),
            connector: d.id.into(),
            kind: i.kind.clone(),
            recipients: i.recipients.clone(),
            purpose: i.reason.clone(),
            idempotency_key: i.effect_id.clone(),
            parts,
            digest,
        })
    }
}
