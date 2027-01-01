//! The versioned descriptor every connector has, built or not.

use gf_model::plan::ResponseProof;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Evidence comes in (registry family `detection`).
    Inbound,
    /// An effect goes out (registry family `release`).
    Outbound,
}

/// What a connector declares it does. The contract suite runs each one, and the gateway refuses
/// anything a connector did not declare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "op", content = "kind", rename_all = "snake_case")]
pub enum Capability {
    /// It reads events into evidence of this kind (`gf_model::Evidence::kind`).
    Read(&'static str),
    /// It executes intents of this kind (`gf_engine::eval::Intent::kind`).
    Execute(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Runtime {
    /// The simulator and the browser: emulated providers only, nothing leaves the process.
    Simulator,
    /// A host the person runs: it may reach a provider through the transport it gives.
    Host,
}

/// The bounds of one connector on one host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Limits {
    /// The largest event body it reads.
    pub max_body_bytes: usize,
    /// Calls per minute, per connector, so one connector's flood leaves the others their share.
    pub per_minute: u32,
    /// Sends of one effect before a passing failure counts as final.
    pub attempts: u32,
}

/// One setting of a binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Field {
    pub name: &'static str,
    pub required: bool,
    /// Given only as a secret reference, never as a value.
    pub secret: bool,
    /// Several values, separated by commas.
    pub list: bool,
    pub about: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Descriptor {
    /// The id of its folder under `modules/connectors/`.
    pub id: &'static str,
    /// The contract version it was written against.
    pub contract: u32,
    /// The version of its binding's settings.
    pub config_version: u32,
    pub direction: Direction,
    /// The registry's `role`.
    pub role: &'static str,
    pub capabilities: &'static [Capability],
    pub runtimes: &'static [Runtime],
    /// Other names it is loaded under: the page slugs of the registry.
    pub aliases: &'static [&'static str],
    pub limits: Limits,
    pub settings: &'static [Field],
    /// Inbound: the proof a channel it carries must expect.
    pub proof: Option<ResponseProof>,
    /// Whether its bindings name plan channels: a connector that carries replies or reports on a
    /// channel does; one that carries attestations, acknowledgments or activity does not.
    pub channels: bool,
    /// How long the provider drops a second request with the same idempotency key, in seconds:
    /// `None` when it does not, [`FOREVER`] when a repeat can never act twice (a PUT of the same
    /// content). A send whose answer was lost is repeated only inside this window; after it, the
    /// part is held as unknown.
    pub idempotency_window: Option<i64>,
    /// Whether it publishes to everyone: its bindings name no recipients, only a `target`.
    pub public: bool,
    /// What its safety still waits for before it may act on a real provider; empty when nothing.
    /// A connector that waits is built and verified against its provider's emulator, declares
    /// only the simulator as its runtime, and is not [operational](Descriptor::operational): the
    /// gateway refuses it on a host (ADR 0018 records signed bindings as open).
    pub awaits: &'static [Await],
    /// The record of a run against the real provider, by its path in this repository; `None` while
    /// only an emulator has answered. Running on a host is a capability of the code and proves
    /// nothing about a provider, so without this record nothing is
    /// [operational](Descriptor::operational).
    pub verified_live: Option<&'static str>,
}

/// Something a connector's safety waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Await {
    /// A binding the principal signs (ADR 0018, open): until then the host's own configuration
    /// says which account receives an access or an ownership, and a changed one is caught only
    /// once a part was intended.
    SignedBindings,
}

impl Descriptor {
    /// Whether a plan's host accepts a binding for it: it runs on a host and its safety waits for
    /// nothing. It says what the gateway does, not that a provider was ever reached.
    pub fn host_accepts(&self) -> bool {
        self.runs_on(Runtime::Host) && self.awaits.is_empty()
    }

    /// Whether it is known to work with its real provider: a host accepts it and a run against the
    /// provider is on record. A test against an emulator is not such a run.
    pub fn operational(&self) -> bool {
        self.host_accepts() && self.verified_live.is_some()
    }

    pub fn answers_to(&self, name: &str) -> bool {
        self.id == name || self.aliases.contains(&name)
    }

    /// Whether it declares reading evidence of this kind.
    pub fn reads(&self, kind: &str) -> bool {
        self.capabilities
            .iter()
            .any(|c| matches!(c, Capability::Read(k) if *k == kind))
    }

    /// Whether it declares executing intents of this kind.
    pub fn executes(&self, kind: &str) -> bool {
        self.capabilities
            .iter()
            .any(|c| matches!(c, Capability::Execute(k) if *k == kind))
    }

    pub fn runs_on(&self, runtime: Runtime) -> bool {
        self.runtimes.contains(&runtime)
    }
}

/// The limits most connectors start with.
/// An idempotency window with no end.
pub const FOREVER: i64 = i64::MAX;

pub const DEFAULT_LIMITS: Limits = Limits {
    max_body_bytes: 64 * 1024,
    per_minute: 60,
    attempts: 5,
};
