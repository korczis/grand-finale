//! Connectors: how evidence comes in from a provider and how an authorized effect goes out to one.
//!
//! Every connector of `modules/connectors/` has exactly one [`Descriptor`] in [`registry::ALL`]:
//! its id, the versions of the contract and of its configuration, its role, the capabilities it
//! declares, where it may run, its aliases and its limits. A connector that is not built yet says
//! so and by which issue; it declares nothing it cannot do.
//!
//! The core decides; a connector translates. An [`Inbound`] connector maps one provider event to
//! evidence the evaluator then judges ([`gf_model::Evidence`]); it never decides that a person
//! confirmed. An [`Outbound`] connector turns an intent the evaluator authorized into one provider
//! request and reports what came back. Every entry point (CLI, API, MCP, WebMCP, a library call)
//! goes through the same [`gateway::Gateway`], which checks the plan, the pinned policy, the
//! binding, the recipients and the limits, writes the intent to the [`journal::Journal`] before
//! anything is sent, and holds an unknown outcome instead of sending twice.
//!
//! Nothing here opens a socket, reads a clock or a file: time is passed in, and a provider is
//! reached through a [`transport::Transport`] the host gives. Tests and the simulator give the
//! emulators of [`emulator`].

pub mod adapters;
pub mod binding;
pub mod descriptor;
pub mod emulator;
pub mod error;
pub mod gateway;
#[rustfmt::skip]
pub mod generated;
pub mod journal;
pub mod modules;
pub mod notice;
pub mod registry;
pub mod surface;
pub mod transport;
pub mod trial;

pub use binding::Binding;
pub use descriptor::{Capability, Descriptor, Direction, Limits, Runtime};
pub use error::ConnectorError;
pub use gateway::Gateway;

use gf_engine::eval::Intent;
use gf_model::plan::Plan;
use gf_model::time::Instant;
use gf_model::Evidence;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The version of this contract. A descriptor names the version it was written against, and the
/// registry refuses one written against another.
pub const CONTRACT_VERSION: u32 = 1;

/// One provider event as the host received it. The host assigns `received_at` from its own
/// monotonic clock; a time the provider claims inside the body is never used to place evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEvent {
    /// The provider's own id of the event, used to drop a second delivery of the same event.
    pub event_id: String,
    pub received_at: Instant,
    /// Lowercase header names.
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

/// What an inbound connector read from one event: evidence for the log, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading {
    pub evidence: Evidence,
    /// What the provider said about the event, for the audit trail; never read by the evaluator.
    pub origin: String,
}

/// The host's secrets, by reference. A connector asks for one only to compare a value of an event
/// with it (a sender, a provider's signing key); it never returns, logs or stores what it got.
pub trait Secrets {
    fn resolve(&self, reference: &str) -> Option<String>;
}

/// No secrets at all: what the simulator and the browser have.
pub struct NoSecrets;

impl Secrets for NoSecrets {
    fn resolve(&self, _reference: &str) -> Option<String> {
        None
    }
}

/// A challenge the plan sent, as the evaluator reports it at the time an event was received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub cycle: u32,
    pub nonce: String,
    pub purpose: String,
    pub channels: Vec<String>,
    pub expires_at: String,
}

/// What an inbound connector may know while it reads one event.
pub struct Context<'a> {
    pub binding: &'a Binding,
    pub plan: &'a Plan,
    pub plan_digest: &'a str,
    /// The plan channel the event came in on, for a connector that reads channels.
    pub channel: Option<&'a str>,
    /// Every challenge sent up to the event's receive time, oldest first, expired ones included,
    /// so that a late reply is judged late rather than unrecognized.
    pub challenges: Vec<Challenge>,
    pub secrets: &'a dyn Secrets,
}

impl Context<'_> {
    /// The value a setting of the binding refers to, resolved by the host.
    pub fn secret(&self, setting: &str) -> Result<String, ConnectorError> {
        let reference =
            self.binding.settings.get(setting).ok_or_else(|| {
                ConnectorError::validation(format!("settings.{setting} is not set"))
            })?;
        self.secrets
            .resolve(reference)
            .ok_or_else(|| ConnectorError::Unavailable {
                why: format!("the host cannot resolve settings.{setting}"),
            })
    }
}

/// An inbound connector.
pub trait Inbound: Sync {
    /// Read one event into evidence. A connector refuses an event whose origin it cannot verify
    /// (`denied`), records one it cannot read as `malformed`, and never decides that it confirms.
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError>;

    /// How a reader tries it in a browser, without its provider (ADR 0027). None: a browser cannot.
    fn trial(&self) -> Option<trial::Trial> {
        None
    }
}

/// One provider request, prepared from an authorized intent. Its digest binds the decision, the
/// content and the recipients: a retry must send the same digest, and a different one needs a new
/// approval.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Command {
    pub effect_id: String,
    pub connector: String,
    pub kind: String,
    /// Plan recipient ids, never their addresses.
    pub recipients: Vec<String>,
    pub purpose: String,
    /// The key the provider deduplicates on, when it does.
    pub idempotency_key: String,
    /// One request per recipient. Its target is a secret reference, so no address is here.
    #[serde(skip)]
    pub parts: Vec<Part>,
    pub digest: String,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command")
            .field("effect_id", &self.effect_id)
            .field("connector", &self.connector)
            .field("kind", &self.kind)
            .field("recipients", &self.recipients)
            .field("parts", &self.parts.len())
            .field("digest", &self.digest)
            .finish()
    }
}

/// The request for one recipient of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub recipient: String,
    pub request: transport::Request,
}

impl Part {
    /// What the journal compares across attempts: where it goes and what it says. A send whose
    /// target or content changed since its first attempt needs a new approval.
    pub fn digest(&self) -> String {
        let r = &self.request;
        let json = serde_json::to_vec(&serde_json::json!([
            r.method,
            r.target,
            sha256_hex(&r.body)
        ]))
        .expect("serializes");
        sha256_hex(&json)
    }
}

/// The gateway's permission to send one part of one command, given after it evaluated the plan
/// again at the decisive moment and wrote the intent. Only this crate can make one, so no code
/// outside it reaches a provider through an adapter around the guard:
///
/// ```compile_fail
/// let grant = gf_connect::Grant::new(0);
/// ```
///
/// ```compile_fail
/// let grant = gf_connect::Grant { part: 0, _sealed: () };
/// ```
#[derive(Debug)]
pub struct Grant {
    part: usize,
    _sealed: (),
}

impl Grant {
    pub(crate) fn new(part: usize) -> Grant {
        Grant { part, _sealed: () }
    }

    /// The part it lets the adapter send.
    pub fn part(&self) -> usize {
        self.part
    }
}

/// What one send ended in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Delivery {
    /// The provider says it carried out the request; `reference` is its own id of the operation,
    /// if any.
    Confirmed { reference: Option<String> },
    /// The provider took the request (202) and has not said whether it reached anyone. It is not
    /// sent again, and it is not reported as delivered.
    Accepted { reference: Option<String> },
    /// The provider refused, and nothing reached a recipient.
    Failed { error: ConnectorError },
    /// Some request may have reached the provider and its answer was lost: it may or may not
    /// have taken effect.
    Unknown { why: String },
}

/// What an outbound connector may know while it prepares one effect: the trace that authorized it
/// at the decisive moment (the friends' escalation nonce is in its requests), and the host's
/// secrets, for a provider that wants its request signed. A secret goes into a request only as
/// the signature it computes, never as itself.
pub struct Order<'a> {
    pub binding: &'a Binding,
    pub plan: &'a Plan,
    pub trace: &'a gf_engine::eval::Trace,
    pub intent: &'a Intent,
    pub secrets: &'a dyn Secrets,
}

/// An outbound connector.
pub trait Outbound: Sync {
    /// How a reader tries it in a browser, without its provider (ADR 0027). None: a browser cannot.
    fn notice(&self) -> Option<notice::Notice> {
        None
    }
    /// Turn an authorized intent into the provider requests, without sending anything.
    fn prepare(&self, order: &Order) -> Result<Command, ConnectorError>;
    /// Send the part a grant names. It returns `Unknown` whenever the request may have reached
    /// the provider without an answer, and never claims a confirmation it did not receive.
    fn send(
        &self,
        grant: &Grant,
        command: &Command,
        transport: &mut dyn transport::Transport,
    ) -> Delivery {
        transport::http_delivery(transport.send(&command.parts[grant.part()].request))
    }
}

/// The digest of a piece of evidence: how the journal names the log entry an event was read into.
pub fn evidence_digest(evidence: &gf_model::evidence::Evidence) -> String {
    sha256_hex(&serde_json::to_vec(evidence).expect("evidence serializes"))
}

/// SHA-256, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
