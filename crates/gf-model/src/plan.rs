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
    /// Whether an attestation or an acknowledgment counts only inside a span a complete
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
    /// A friend's attestation of no contact and a coordinator's acknowledgment count only when a
    /// complete revocation status received at or after them covers their receive time.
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

/// How a signed cancel or a valid late reply stops an action inside its hold (ADR 0019
/// decision 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum StandDown {
    /// Today's rule: a stand-down at or before the end of the hold wins, a tie included.
    Plain,
    /// A stand-down stops the action only together with `threshold` `contact` attestations from
    /// the listed friends for this cycle; until then it is recorded as awaiting corroboration.
    Corroborated {
        friends: Vec<String>,
        threshold: u32,
    },
}

/// The separate policy a class D publication needs (ADR 0019 decision 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Publication {
    /// The approved text: the manifest digest of the published document.
    pub content_digest: String,
    /// A document id: the preview the principal approved.
    pub preview: String,
    /// When, after the hold starts, the publication becomes decisive. At least the hold: a
    /// stand-down is read until that moment.
    pub decisive_after: String,
    /// How a stand-down stops it.
    pub withdraw: Withdraw,
    /// The principal's own approval of this publication: an Ed25519 signature over
    /// `gf.publish/v1` (plan, action, content digest and the preview's manifest digest), apart
    /// from the plan's signature, so signing a plan never approves a text by the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Withdraw {
    /// The action's stand-down rule, read until the decisive moment.
    StandDown,
}

/// A second delivery an action declares for a failed one: the same document, a subset of the
/// recipients (ADR 0019 decision 8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Fallback {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    pub recipients: Vec<String>,
    /// How long after the primary delivery started a failure may still start the fallback
    /// (default [`FALLBACK_WITHIN`]). A failure reported later starts nothing: the fallback is a
    /// new effect with its own deadline, not a standing promise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
}

/// The deadline of a fallback that declares none.
pub const FALLBACK_WITHIN: &str = "1d";

/// The words a semantics 2 notify effect may carry, each derived from a declared purpose (ADR
/// 0019, review M6). A template names one of these texts exactly; free text, which could threaten,
/// expose or retaliate against someone, is refused by the validator.
pub const NOTIFY_MESSAGES: [(&str, &str); 2] = [
    (
        "verify_change",
        "SIMULATED: verify independently the change asked of this protection plan before it is applied.",
    ),
    (
        "bounded_instructions",
        "SIMULATED: bounded instructions for 14 days; they expire then and control returns to the principal.",
    ),
];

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
    /// The window could not be decided (a window's `unknown` outcome, semantics 2): an outage or
    /// a missing proof of reachability. It says that contact cannot be verified, nothing more,
    /// and is its own policy: never silence, never a release (I0419).
    Unverified,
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
            NoticeReason::Unverified => {
                "SIMULATED safety notice: contact with the principal cannot be verified (an \
                 outage or no proof of reachability). The cause is unknown; this is not a \
                 missed check-in."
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
        /// outcome `duress`.
        #[serde(default, skip_serializing_if = "is_false")]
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
        /// The publication policy a class D effect needs (semantics 2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        publication: Option<Publication>,
        /// A second delivery for a failed one (semantics 2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback: Option<Fallback>,
    },
    /// Stop the plan safely until a new authorized revision.
    Pause { reason: String },
    /// Close the cycle. `confirmed` resets the miss counter; `missed` increments it.
    Complete { result: CycleResult },
}

fn is_false(b: &bool) -> bool {
    !*b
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
