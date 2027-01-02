//! The plan document `grand-finale.plan/v1`: declared intent as a typed, acyclic graph of one
//! cycle. Recurrence lives in the schedule node, never in an edge.
//!
//! Unknown fields are refused everywhere (`deny_unknown_fields`); the editor keeps layout in each
//! node's `ui`, which is excluded from the authorized digest (see [`crate::canonical`]).

use serde::{Deserialize, Serialize};

pub const PLAN_SCHEMA: &str = "grand-finale.plan/v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// Always `grand-finale.plan/v1`.
    pub schema: String,
    /// Stable plan id, `^[a-z][a-z0-9._-]{0,63}$`.
    pub id: String,
    /// Monotonic revision; every authorized change increments it.
    pub revision: u32,
    /// The semantics the plan runs under (ADR 0019). Absent means 1, exactly as before the
    /// defensive fields existed, and is never serialized, so every older digest stays the same.
    /// Every field ADR 0019 adds is accepted only under `2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantics: Option<u32>,
    /// Digest of the authorized revision this one replaces (absent for revision 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_digest: Option<String>,
    pub title: String,
    /// The person whose deliberate confirmation keeps the plan idle.
    pub principal: Principal,
    /// Every key that may sign anything in this plan.
    pub verifiers: Vec<Verifier>,
    /// Response carriers. In this release every carrier is `simulated`.
    pub channels: Vec<Channel>,
    pub recipients: Vec<Recipient>,
    /// Synthetic documents a simulated release may name. Never real content.
    pub documents: Vec<Document>,
    /// Rhai policy modules, pinned by the plan digest.
    pub policies: Vec<Policy>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Whether a statement of a friend or a coordinator counts only inside a span a complete
    /// revocation status covers (ADR 0019 decision 7, semantics 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revocation: Option<RevocationPolicy>,
    /// The principal's signature over the plan digest. Without it the runtime pauses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<Authorization>,
}

/// How a plan treats revocation data (ADR 0019 decision 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RevocationPolicy {
    /// An attestation, an acknowledgment and a corroboration count only when a complete
    /// revocation status covers the time they were received.
    Required,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Principal {
    pub label: String,
    /// The verifier (role `principal`) whose key signs confirmations, cancellations and revisions.
    pub verifier: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Principal,
    Friend,
    Coordinator,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Verifier {
    pub id: String,
    pub label: String,
    pub role: Role,
    /// `ed25519` signs every statement. A response key (ADR 0020) only answers challenges:
    /// `webauthn-es256` or `webauthn-ed25519` (a passkey), `eip191` (an Ethereum account) or
    /// `ssh-ed25519` (the key a person signs git commits with).
    pub algorithm: String,
    /// The key, encoded as its algorithm says: 32 bytes in lowercase hex for `ed25519` and
    /// `webauthn-ed25519`, the 65-byte SEC1 uncompressed point for `webauthn-es256`, the 20-byte
    /// address for `eip191`, the OpenSSH public key line without a comment for `ssh-ed25519`.
    pub public_key: String,
    /// The passkey's credential id (base64url), which a page asks the authenticator for. Only a
    /// `webauthn-*` verifier has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    Email,
    Sms,
    Git,
    Social,
    Chain,
    /// The plan's own web page, where the person answers with a passkey.
    Page,
}

/// How a deliberate response proves itself on a channel. Every proof binds the same GF-CJ1
/// response statement; the kinds differ only in how the person's key signs it (ADR 0020).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ResponseProof {
    /// The reply carries the code derived from the fresh challenge statement.
    Code,
    /// The reply carries an Ed25519 signature by the principal over the challenge statement.
    Signature,
    /// A WebAuthn assertion by the registered passkey, whose challenge is the statement's digest.
    Webauthn,
    /// An EIP-191 `personal_sign` signature over the statement by the registered address.
    Eip191,
    /// A git commit signed with the registered SSH key whose trailer carries the statement's
    /// digest.
    GitCommit,
}

/// The relying party a passkey answers for (W3C WebAuthn): the RP ID the credential is scoped to
/// and the origins a page that asks for an assertion may have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RelyingParty {
    pub id: String,
    pub origins: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub id: String,
    pub label: String,
    pub kind: ChannelKind,
    pub proof: ResponseProof,
    /// Always `simulated` in this release; real carriers are inert adapters.
    pub carrier: String,
    /// The verifier that answers on this channel (role `principal`); the principal's own
    /// verifier when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifier: Option<String>,
    /// The relying party of a `webauthn` channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relying_party: Option<RelyingParty>,
}

impl Channel {
    /// The verifier that answers on this channel.
    pub fn answering<'a>(&'a self, principal: &'a Principal) -> &'a str {
        self.verifier.as_deref().unwrap_or(&principal.verifier)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Recipient {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub id: String,
    pub label: String,
    /// Must be `true`: the scaffold only ever releases synthetic documents.
    pub synthetic: bool,
    /// `sha256:<hex>` of the document's synthetic content manifest (semantics 2). The plan digest
    /// covers it, so the authorization pins the content an effect hands over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub id: String,
    /// Always `rhai`.
    pub language: String,
    /// Policy author's version label; the digest pins the exact source.
    pub version: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Authorization {
    pub verifier: String,
    /// The digest the signature covers (GF-CJ1 of the plan without `authorization` and `ui`).
    pub digest: String,
    /// Ed25519 over the statement `{"type":"gf.plan/v1","plan":id,"revision":n,"digest":d}`.
    pub signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub spec: NodeSpec,
    /// Editor layout; excluded from the authorized digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<Ui>,
}

/// How a stand-down stops an action before its effect (ADR 0019 decision 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum StandDown {
    /// A stand-down at or before the end of the hold wins, a tie included.
    Plain,
    /// The principal's stand-down stops the action only together with signed corroborations from
    /// `threshold` distinct friends of this list; until then it is recorded as awaiting them.
    Corroborated {
        friends: Vec<String>,
        threshold: u32,
    },
}

/// A Rhai function the host calls, with the bounds it enforces on the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PolicyCall {
    pub policy: String,
    pub function: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Release a synthetic document to recipients (simulated: written to a local outbox).
    SimulatedRelease {
        document: String,
        recipients: Vec<String>,
    },
    /// Notify recipients (simulated: written to a local outbox).
    SimulatedNotify {
        recipients: Vec<String>,
        message: String,
    },
    /// Publish a synthetic document to the public (simulated: written to a local outbox). Class D:
    /// it names no recipients, because everyone is.
    SimulatedPublish { document: String },
    /// A class A private safety notice (simulated). Its text is derived from `reason`, never
    /// written by the plan, so it states only what the evidence shows.
    SafetyNotice {
        recipients: Vec<String>,
        reason: NoticeReason,
    },
    /// Give recipients access to a resource the principal controls (simulated): a collaborator on
    /// a repository, an emergency contact of a password manager, an SSH key or an API token.
    /// Class C, and revocable: the access can be withdrawn later. The resource is the plan's own
    /// id for it; which account or repository it is, is the host's binding.
    GrantAccess {
        resource: String,
        recipients: Vec<String>,
        access: Access,
        purpose: String,
    },
    /// Hand a resource over to recipients for good (simulated): a repository to a successor, a
    /// domain to its new holder. Class C, and irreversible.
    TransferOwnership {
        resource: String,
        recipients: Vec<String>,
        purpose: String,
    },
    /// Change the state of a resource (simulated). Its class follows the change: making a
    /// private resource public is class D and names no recipients, because everyone is.
    ChangeState {
        resource: String,
        change: StateChange,
        purpose: String,
    },
}

/// What a granted access allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Read only.
    Read,
    /// Read and change.
    Write,
    /// Everything the principal could do, short of owning it.
    Admin,
}

/// A change of a resource's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum StateChange {
    /// A private resource becomes readable by everyone (a repository's visibility).
    MakePublic,
}

/// Whether an effect can be taken back once given. Derived from its type, never declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Reversibility {
    /// It can be withdrawn later (an access is revoked).
    Revocable,
    /// What it gave cannot be taken back (a message read, a document copied, an owner changed).
    Irreversible,
}

/// Why a class A notice is raised; each reason has exactly one trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum NoticeReason {
    /// A verified SOS from the principal (a window's `sos` outcome), without a friend quorum.
    Sos,
    /// A missed check-in (a window's `elapsed` outcome): unable to establish contact, nothing
    /// more.
    ContactLost,
    /// The reply the principal agreed beforehand for duress (a window's `duress` outcome,
    /// semantics 2). It proves only that this signal was received for this challenge.
    Duress,
}

impl NoticeReason {
    /// The notice text: what is known, what is not, labelled SIMULATED (ADR 0015 decision 5).
    pub fn message(self) -> &'static str {
        match self {
            NoticeReason::Sos => {
                "SIMULATED safety notice: the principal sent a verified SOS. This is an incident \
                 candidate; the cause is unknown."
            }
            NoticeReason::ContactLost => {
                "SIMULATED safety notice: unable to establish contact. The cause is unknown."
            }
            NoticeReason::Duress => {
                "SIMULATED safety notice: the principal sent the reply agreed beforehand for \
                 duress. This is an incident candidate; it proves nothing more."
            }
        }
    }
}

/// The four authorization classes of ADR 0015 decision 4, each enforced separately.
///
/// A class is derived from the effect's type, never declared by the plan, so an author cannot
/// lower an effect's class by labelling it. Every effect of `grand-finale.plan/v1` before Safety
/// Sessions is class C or D and keeps the static invariant S1 and the runtime invariant R1
/// exactly as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum EffectClass {
    /// (a) A time-bounded private safety notice.
    SafetyNotice,
    /// (b) A private location disclosure.
    LocationDisclosure,
    /// (c) The release of a sensitive document.
    SensitiveRelease,
    /// (d) A public disclosure.
    PublicDisclosure,
}

impl EffectClass {
    pub const ALL: [EffectClass; 4] = [
        EffectClass::SafetyNotice,
        EffectClass::LocationDisclosure,
        EffectClass::SensitiveRelease,
        EffectClass::PublicDisclosure,
    ];

    /// The letter ADR 0015 names the class by.
    pub fn letter(self) -> char {
        match self {
            EffectClass::SafetyNotice => 'a',
            EffectClass::LocationDisclosure => 'b',
            EffectClass::SensitiveRelease => 'c',
            EffectClass::PublicDisclosure => 'd',
        }
    }

    /// Classes C and D: guarded by S1 and R1 (window elapsed, friends' quorum met, no unknown,
    /// coordination and a hold), and never reachable from a safety trigger.
    pub fn guarded(self) -> bool {
        matches!(
            self,
            EffectClass::SensitiveRelease | EffectClass::PublicDisclosure
        )
    }
}

impl Effect {
    /// The authorization class of this effect, derived from its type.
    pub fn class(&self) -> EffectClass {
        match self {
            // Both existing effects run only behind the full S1/R1 path: a release hands over a
            // document, and a notify tells recipients that the plan acted. Both are class C.
            Effect::SimulatedRelease { .. } | Effect::SimulatedNotify { .. } => {
                EffectClass::SensitiveRelease
            }
            Effect::SimulatedPublish { .. } => EffectClass::PublicDisclosure,
            Effect::SafetyNotice { .. } => EffectClass::SafetyNotice,
            // Access and ownership go to named people: class C, guarded like a release.
            Effect::GrantAccess { .. } | Effect::TransferOwnership { .. } => {
                EffectClass::SensitiveRelease
            }
            Effect::ChangeState {
                change: StateChange::MakePublic,
                ..
            } => EffectClass::PublicDisclosure,
        }
    }

    /// Whether what it gives can be taken back, derived from its type.
    pub fn reversibility(&self) -> Reversibility {
        match self {
            Effect::GrantAccess { .. } => Reversibility::Revocable,
            Effect::SimulatedRelease { .. }
            | Effect::SimulatedNotify { .. }
            | Effect::SimulatedPublish { .. }
            | Effect::SafetyNotice { .. }
            | Effect::TransferOwnership { .. }
            | Effect::ChangeState { .. } => Reversibility::Irreversible,
        }
    }

    /// The recipients it names: none for a class D effect, which reaches everyone.
    pub fn recipients(&self) -> &[String] {
        match self {
            Effect::SimulatedRelease { recipients, .. }
            | Effect::SimulatedNotify { recipients, .. }
            | Effect::SafetyNotice { recipients, .. }
            | Effect::GrantAccess { recipients, .. }
            | Effect::TransferOwnership { recipients, .. } => recipients,
            Effect::SimulatedPublish { .. } | Effect::ChangeState { .. } => &[],
        }
    }

    /// The resource a delegation or state change acts on.
    pub fn resource(&self) -> Option<&str> {
        match self {
            Effect::GrantAccess { resource, .. }
            | Effect::TransferOwnership { resource, .. }
            | Effect::ChangeState { resource, .. } => Some(resource),
            _ => None,
        }
    }

    /// The purpose the plan states for a delegation or state change.
    pub fn purpose(&self) -> Option<&str> {
        match self {
            Effect::GrantAccess { purpose, .. }
            | Effect::TransferOwnership { purpose, .. }
            | Effect::ChangeState { purpose, .. } => Some(purpose),
            _ => None,
        }
    }

    /// The kind of the intent it yields (`gf_engine::eval::Intent::kind`), and of the capability a
    /// connector declares to execute it.
    pub fn intent_kind(&self) -> &'static str {
        match self {
            Effect::SimulatedRelease { .. } => "simulated_release",
            Effect::SimulatedNotify { .. } => "simulated_notify",
            Effect::SimulatedPublish { .. } => "simulated_publish",
            Effect::SafetyNotice { .. } => "simulated_safety_notice",
            Effect::GrantAccess { .. } => "simulated_grant_access",
            Effect::TransferOwnership { .. } => "simulated_transfer_ownership",
            Effect::ChangeState { .. } => "simulated_state_change",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Coordination {
    /// Verifiers with role `coordinator`: independent simulated nodes.
    pub coordinators: Vec<String>,
    /// Matching `proceed` acknowledgments required.
    pub threshold: u32,
    /// How long one round waits for acknowledgments.
    pub ack_window: String,
    /// Rounds before the action pauses (a later round can recover from a partition).
    pub rounds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum NodeSpec {
    /// Entry of every cycle. Cycle k is due at `first + k * every` (or at the first slot after the
    /// previous cycle closed).
    Schedule { every: String, first: String },
    /// Issue a fresh challenge on the listed channels.
    Challenge {
        channels: Vec<String>,
        purpose: String,
    },
    /// Wait for deliberate confirmation of `challenge`.
    Window {
        challenge: String,
        duration: String,
        /// Valid confirmations needed ("one is enough" = 1).
        required_confirmations: u32,
        /// Channels whose health must be verified for the whole window before silence counts as
        /// an elapsed healthy observation.
        min_healthy_channels: u32,
        /// The principal agreed a duress reply for this window (semantics 2): it adds the
        /// outcome `duress`. A window without one says nothing: `false` is refused, as the whole
        /// field was before semantics 2, and no digest would tell that it was written.
        #[serde(
            default,
            deserialize_with = "agreed",
            skip_serializing_if = "std::ops::Not::not"
        )]
        duress: bool,
    },
    /// A Rhai policy chooses one of `routes`.
    Branch {
        call: PolicyCall,
        routes: Vec<String>,
    },
    /// Escalate to registered friends and collect their signed attestations.
    Attestation {
        friends: Vec<String>,
        /// Default grace period; `grace` may propose another within [min_grace, max_grace].
        duration: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grace: Option<PolicyCall>,
        min_grace: String,
        max_grace: String,
        /// `contact` attestations that close the cycle as confirmed.
        contact_threshold: u32,
    },
    /// k distinct friends attested `no_contact`.
    Quorum {
        attestation: String,
        threshold: u32,
        /// May raise (never lower) the threshold.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        raise: Option<PolicyCall>,
    },
    /// A pre-authorized simulated effect, behind coordination and a hold.
    Action {
        effect: Effect,
        coordination: Coordination,
        hold: String,
        /// How a stand-down stops it (semantics 2); absent is `plain`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stand_down: Option<StandDown>,
    },
    /// Stop the plan safely until a new authorized revision.
    Pause { reason: String },
    /// Close the cycle. `confirmed` resets the miss counter; `missed` increments it.
    Complete { result: CycleResult },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CycleResult {
    Confirmed,
    Missed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    /// The outcome of `from` that takes this edge.
    pub on: String,
}

/// The node kinds, in palette order: the one list the editor, validator and docs derive from.
pub const NODE_KINDS: &[NodeKindInfo] = &[
    NodeKindInfo { kind: "schedule", outcomes: &["due"], terminal: false, summary: "Opens every cycle on the recurrence it declares." },
    NodeKindInfo { kind: "challenge", outcomes: &["issued", "unknown"], terminal: false, summary: "Issues a fresh, cycle-bound challenge on the chosen channels." },
    NodeKindInfo { kind: "window", outcomes: &["confirmed", "elapsed", "unknown", "sos"], terminal: false, summary: "Waits for deliberate confirmation; silence counts only when channel health is verified for the whole window." },
    NodeKindInfo { kind: "branch", outcomes: &["unknown"], terminal: false, summary: "A Rhai policy picks one declared route; any failure is unknown." },
    NodeKindInfo { kind: "attestation", outcomes: &["contact", "collected", "unknown"], terminal: false, summary: "Escalates to registered friends and collects signed attestations." },
    NodeKindInfo { kind: "quorum", outcomes: &["met", "unmet", "unknown"], terminal: false, summary: "Counts distinct friends attesting no contact against the threshold." },
    NodeKindInfo { kind: "action", outcomes: &[], terminal: true, summary: "A pre-authorized simulated effect behind coordination and a hold." },
    NodeKindInfo { kind: "pause", outcomes: &[], terminal: true, summary: "Stops safely until the principal authorizes a new revision." },
    NodeKindInfo { kind: "complete", outcomes: &[], terminal: true, summary: "Closes the cycle as confirmed or missed." },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NodeKindInfo {
    pub kind: &'static str,
    /// Fixed outcomes (a branch adds its declared routes).
    pub outcomes: &'static [&'static str],
    pub terminal: bool,
    pub summary: &'static str,
}

impl NodeSpec {
    pub fn kind(&self) -> &'static str {
        match self {
            NodeSpec::Schedule { .. } => "schedule",
            NodeSpec::Challenge { .. } => "challenge",
            NodeSpec::Window { .. } => "window",
            NodeSpec::Branch { .. } => "branch",
            NodeSpec::Attestation { .. } => "attestation",
            NodeSpec::Quorum { .. } => "quorum",
            NodeSpec::Action { .. } => "action",
            NodeSpec::Pause { .. } => "pause",
            NodeSpec::Complete { .. } => "complete",
        }
    }

    pub fn info(&self) -> &'static NodeKindInfo {
        let k = self.kind();
        NODE_KINDS
            .iter()
            .find(|i| i.kind == k)
            .expect("every kind is listed")
    }

    /// Every outcome this node can produce.
    pub fn outcomes(&self) -> Vec<String> {
        let mut v: Vec<String> = self.info().outcomes.iter().map(|s| s.to_string()).collect();
        match self {
            NodeSpec::Branch { routes, .. } => v.extend(routes.iter().cloned()),
            NodeSpec::Window { duress: true, .. } => v.push("duress".into()),
            _ => {}
        }
        v
    }
}

/// Reads a field that is written only when it is true.
fn agreed<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    match bool::deserialize(d)? {
        true => Ok(true),
        false => Err(serde::de::Error::custom(
            "a window without a duress reply leaves the field out",
        )),
    }
}

impl Plan {
    /// The semantics the plan runs under: 1 unless it declares another.
    pub fn semantics(&self) -> u32 {
        self.semantics.unwrap_or(1)
    }
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn verifier(&self, id: &str) -> Option<&Verifier> {
        self.verifiers.iter().find(|v| v.id == id)
    }
    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }
    /// Whether `challenge` asks on a channel that `is` true of.
    pub fn asks_on(&self, challenge: &str, is: impl Fn(&Channel) -> bool) -> bool {
        let Some(NodeSpec::Challenge { channels, .. }) = self.node(challenge).map(|n| &n.spec)
        else {
            return false;
        };
        channels.iter().filter_map(|c| self.channel(c)).any(is)
    }
    /// Whether a late reply to `challenge` can stand a semantics 2 cycle down: one of its channels
    /// takes the signature of the principal's own key. A code proves nobody, and a response key
    /// answers inside the window only (ADR 0020).
    pub fn stands_down(&self, challenge: &str) -> bool {
        self.asks_on(challenge, |c| self.signs(c))
    }
    /// Whether the principal's own key signs on this channel.
    pub fn signs(&self, c: &Channel) -> bool {
        c.proof == ResponseProof::Signature
            && c.answering(&self.principal) == self.principal.verifier
    }
    /// The verifier that answers challenges on channel `id`: the one the channel names, or the
    /// principal's. An unknown channel is answered by the principal, as before channels could
    /// name a verifier, so the evaluator's order of refusals stays the same (ADR 0020).
    pub fn answering(&self, id: &str) -> &str {
        self.channel(id)
            .map_or(self.principal.verifier.as_str(), |c| {
                c.answering(&self.principal)
            })
    }
    pub fn policy(&self, id: &str) -> Option<&Policy> {
        self.policies.iter().find(|p| p.id == id)
    }
    /// Whether any edge leads to `node`.
    pub fn led_to(&self, node: &str) -> bool {
        self.edges.iter().any(|e| e.to == node)
    }
    /// Whether a route leads from an issued `challenge` to `node`. For a plan with no cycle.
    pub fn issued_reaches(&self, challenge: &str, node: &str) -> bool {
        let mut next: Vec<&str> = self
            .edge(challenge, "issued")
            .map(|e| e.to.as_str())
            .into_iter()
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        while let Some(at) = next.pop() {
            if at == node {
                return true;
            }
            if seen.insert(at) {
                let out = self.edges.iter().filter(|e| e.from == at);
                next.extend(out.map(|e| e.to.as_str()));
            }
        }
        false
    }
    /// The window that waits for the answer to `challenge`, and its duration: the first one an
    /// edge leads to, so a loose copy in the editor sets nobody's time.
    pub fn window_of(&self, challenge: &str) -> Option<(&Node, &str)> {
        self.nodes.iter().find_map(|n| match &n.spec {
            NodeSpec::Window {
                challenge: c,
                duration,
                ..
            } if c == challenge && self.led_to(&n.id) => Some((n, duration.as_str())),
            _ => None,
        })
    }
    /// The edge taken from `node` on `outcome`.
    pub fn edge(&self, node: &str, outcome: &str) -> Option<&Edge> {
        self.edges
            .iter()
            .find(|e| e.from == node && e.on == outcome)
    }
    pub fn schedule(&self) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|n| matches!(n.spec, NodeSpec::Schedule { .. }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What every effect says of itself, run in this crate: callers in other crates may inline
    /// these small functions, so only a test here shows that their own lines run.
    #[test]
    fn every_effect_says_its_class_reversibility_recipients_and_kind() {
        let to = || vec!["r".to_string()];
        let (resource, purpose) = ("res".to_string(), "p".to_string());
        let all = [
            Effect::SimulatedRelease {
                document: "d".into(),
                recipients: to(),
            },
            Effect::SimulatedNotify {
                recipients: to(),
                message: "m".into(),
            },
            Effect::SimulatedPublish {
                document: "d".into(),
            },
            Effect::SafetyNotice {
                recipients: to(),
                reason: NoticeReason::ContactLost,
            },
            Effect::GrantAccess {
                resource: resource.clone(),
                recipients: to(),
                access: Access::Read,
                purpose: purpose.clone(),
            },
            Effect::TransferOwnership {
                resource: resource.clone(),
                recipients: to(),
                purpose: purpose.clone(),
            },
            Effect::ChangeState {
                resource,
                change: StateChange::MakePublic,
                purpose,
            },
        ];
        let said: Vec<_> = all
            .iter()
            .map(|e| {
                (
                    e.class().letter(),
                    e.reversibility(),
                    e.recipients().len(),
                    e.resource().is_some(),
                    e.purpose().is_some(),
                    e.intent_kind(),
                )
            })
            .collect();
        use Reversibility::{Irreversible as I, Revocable as R};
        assert_eq!(
            said,
            [
                ('c', I, 1, false, false, "simulated_release"),
                ('c', I, 1, false, false, "simulated_notify"),
                ('d', I, 0, false, false, "simulated_publish"),
                ('a', I, 1, false, false, "simulated_safety_notice"),
                ('c', R, 1, true, true, "simulated_grant_access"),
                ('c', I, 1, true, true, "simulated_transfer_ownership"),
                ('d', I, 0, true, true, "simulated_state_change"),
            ]
        );
    }
}
