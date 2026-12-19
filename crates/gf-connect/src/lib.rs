//! Connectors: how evidence comes in from a provider and how an authorized effect goes out to one.
//!
//! Every connector of `registry/connectors/` has exactly one [`Descriptor`] in [`registry::ALL`]:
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
pub mod journal;
pub mod registry;
pub mod transport;

pub use binding::Binding;
pub use descriptor::{Capability, Descriptor, Direction, Limits, Runtime};
pub use error::ConnectorError;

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

/// An inbound connector.
pub trait Inbound: Sync {
    /// Read one event. `channel` is the plan channel the binding names.
    fn read(
        &self,
        binding: &Binding,
        channel: &str,
        event: &RawEvent,
    ) -> Result<Reading, ConnectorError>;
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

impl Command {
    /// The journal's key of one part: an effect and one of its recipients.
    pub fn part_key(&self, index: usize) -> String {
        format!("{}/{}", self.effect_id, self.parts[index].recipient)
    }
}

/// What one send ended in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Delivery {
    /// The provider accepted every request; `reference` is its own id of the operation, if any.
    Confirmed { reference: Option<String> },
    /// The provider refused, and nothing reached a recipient.
    Failed { error: ConnectorError },
    /// Some request may have reached the provider and its answer was lost: it may or may not
    /// have taken effect.
    Unknown { why: String },
}

/// An outbound connector.
pub trait Outbound: Sync {
    /// Turn an authorized intent into the provider requests, without sending anything.
    fn prepare(
        &self,
        binding: &Binding,
        plan: &Plan,
        intent: &Intent,
    ) -> Result<Command, ConnectorError>;
    /// Send one part. It returns `Unknown` whenever the request may have reached the provider
    /// without an answer, and never claims a confirmation it did not receive.
    fn send(
        &self,
        command: &Command,
        part: usize,
        transport: &mut dyn transport::Transport,
    ) -> Delivery {
        transport::http_delivery(transport.send(&command.parts[part].request))
    }
}

/// SHA-256, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
