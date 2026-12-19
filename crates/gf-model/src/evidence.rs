//! Evidence log `grand-finale.evidence/v1` and the statements evidence carries.
//!
//! The log is append-only. The host assigns each entry its position (`seq`) and its receive time
//! (`at`) on ingestion; a sender's claimed timestamp is never used to place evidence in a window.
//! Entries whose `at` is earlier than the entry before them are refused as `non_monotonic`.

use crate::plan::{Plan, ResponseProof};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const EVIDENCE_SCHEMA: &str = "grand-finale.evidence/v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LogEntry {
    /// Position in the log, from 0, assigned by the host.
    pub seq: u64,
    /// Host receive time (virtual), canonical instant.
    pub at: String,
    /// Who produced the entry: `simulator`, or `browser` for evidence signed with a key the
    /// reader's browser made (I0097). The evaluator does not read it.
    pub source: String,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Observation {
    /// The friend reached the principal deliberately during the window.
    Contact,
    /// The friend tried and could not reach the principal.
    NoContact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Vote {
    Proceed,
    Hold,
}

/// What a simulated delivery reported about one effect (ADR 0019 decision 8). `prepared` and
/// `started` are the runtime's own states; these three come from the carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    Acknowledged,
    Failed,
    /// The carrier cannot say whether it arrived: never retried blindly.
    Unclear,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Evidence {
    /// A deliberate response to a challenge. `proof` is the code typed back (code channels) or the
    /// principal's signature (signature channels) over the response statement.
    Response {
        channel: String,
        cycle: u32,
        nonce: String,
        purpose: String,
        verifier: String,
        expires_at: String,
        proof: String,
    },
    /// A link in a challenge message was fetched (e.g. by a mail security scanner). Never a
    /// confirmation.
    LinkFetch { channel: String },
    /// Routine activity (a commit, a post, a hashtag, a chain transaction). Never a confirmation.
    Activity { source: String },
    /// Simulator input: the channel's verified health and delivery completeness over [from, to).
    ChannelHealth {
        channel: String,
        from: String,
        to: String,
        status: HealthStatus,
        complete: bool,
    },
    /// A friend's signed attestation for one cycle's escalation.
    Attestation {
        friend: String,
        cycle: u32,
        nonce: String,
        observation: Observation,
        /// SHA-256 of the friend's free-text basis of observation; the text stays with the friend.
        basis_digest: String,
        expires_at: String,
        signature: String,
    },
    /// A coordinator's signed acknowledgment of one decision round.
    Ack {
        coordinator: String,
        cycle: u32,
        action: String,
        round: u32,
        evidence_position: u64,
        deadline: String,
        vote: Vote,
        signature: String,
    },
    /// The principal's signed stand-down for a cycle: cancels anything not yet executed.
    Cancel { cycle: u32, signature: String },
    /// The principal's signed SOS for a cycle: a deliberate call for help, never inferred from
    /// silence or activity. It can only raise a class A safety notice (ADR 0015 decision 4).
    Sos { cycle: u32, signature: String },
    /// A verifier's key revoked for the rest of the plan (semantics 2), signed over
    /// `gf.revoke/v1` by that key, or by the principal for a friend or a coordinator.
    Revocation { verifier: String, signature: String },
    /// Simulator input: whether the revocation data received covers [from, to) completely
    /// (semantics 2, a plan with `revocation: required`).
    RevocationStatus {
        from: String,
        to: String,
        complete: bool,
    },
    /// Simulator input: what the carrier reported about one effect it was given (semantics 2).
    Delivery {
        effect: String,
        state: DeliveryState,
    },
    /// Input that could not be parsed as evidence; recorded, never interpreted.
    Malformed { reason: String },
}

impl Evidence {
    pub fn kind(&self) -> &'static str {
        match self {
            Evidence::Response { .. } => "response",
            Evidence::LinkFetch { .. } => "link_fetch",
            Evidence::Activity { .. } => "activity",
            Evidence::ChannelHealth { .. } => "channel_health",
            Evidence::Attestation { .. } => "attestation",
            Evidence::Ack { .. } => "ack",
            Evidence::Cancel { .. } => "cancel",
            Evidence::Sos { .. } => "sos",
            Evidence::Revocation { .. } => "revocation",
            Evidence::RevocationStatus { .. } => "revocation_status",
            Evidence::Delivery { .. } => "delivery",
            Evidence::Malformed { .. } => "malformed",
        }
    }

    /// Who signs this evidence and the statement they sign, so a key the engine never holds (in a
    /// browser or on a device) can sign what the evaluator will verify. The signature the evidence
    /// carries is not read. `None` for evidence nobody signs, a reply with a code among it.
    pub fn statement(&self, plan: &Plan, plan_digest: &str) -> Option<(String, Value)> {
        let principal = || plan.principal.verifier.clone();
        Some(match self {
            Evidence::Response {
                channel,
                cycle,
                nonce,
                purpose,
                verifier,
                expires_at,
                ..
            } => {
                if plan.channel(channel)?.proof != ResponseProof::Signature {
                    return None;
                }
                let st = response_statement(
                    &plan.id,
                    plan_digest,
                    *cycle,
                    purpose,
                    nonce,
                    channel,
                    verifier,
                    expires_at,
                );
                (verifier.clone(), st)
            }
            Evidence::Attestation {
                friend,
                cycle,
                nonce,
                observation,
                basis_digest,
                expires_at,
                ..
            } => {
                let st = attestation_statement(
                    plan_digest,
                    *cycle,
                    nonce,
                    friend,
                    *observation,
                    basis_digest,
                    expires_at,
                );
                (friend.clone(), st)
            }
            Evidence::Ack {
                coordinator,
                cycle,
                action,
                round,
                evidence_position,
                deadline,
                vote,
                ..
            } => {
                let st = ack_statement(
                    plan_digest,
                    *cycle,
                    action,
                    *round,
                    *evidence_position,
                    deadline,
                    coordinator,
                    *vote,
                );
                (coordinator.clone(), st)
            }
            Evidence::Cancel { cycle, .. } => (principal(), cancel_statement(plan_digest, *cycle)),
            Evidence::Sos { cycle, .. } => (principal(), sos_statement(plan_digest, *cycle)),
            // Signed by the revoked key itself; a principal revoking a friend's or a coordinator's
            // key signs the same statement.
            Evidence::Revocation { verifier, .. } => (
                verifier.clone(),
                revoke_statement(&plan.id, plan_digest, verifier),
            ),
            _ => return None,
        })
    }
}

/// The statement a response answers (and the principal signs or the code derives from).
#[allow(clippy::too_many_arguments)]
pub fn response_statement(
    plan_id: &str,
    plan_digest: &str,
    cycle: u32,
    purpose: &str,
    nonce: &str,
    channel: &str,
    verifier: &str,
    expires_at: &str,
) -> Value {
    json!({
        "type": "gf.confirm/v1", "plan": plan_id, "plan_digest": plan_digest, "cycle": cycle,
        "purpose": purpose, "nonce": nonce, "channel": channel, "verifier": verifier,
        "expires_at": expires_at,
    })
}

/// The statement a duress reply answers (ADR 0019 decision 3): the same bindings as
/// [`response_statement`] under its own type, so neither proves the other.
#[allow(clippy::too_many_arguments)]
pub fn duress_statement(
    plan_id: &str,
    plan_digest: &str,
    cycle: u32,
    purpose: &str,
    nonce: &str,
    channel: &str,
    verifier: &str,
    expires_at: &str,
) -> Value {
    let mut st = response_statement(
        plan_id,
        plan_digest,
        cycle,
        purpose,
        nonce,
        channel,
        verifier,
        expires_at,
    );
    st["type"] = json!("gf.duress/v1");
    st
}

/// The statement that revokes a verifier's key for the rest of one plan revision.
pub fn revoke_statement(plan_id: &str, plan_digest: &str, verifier: &str) -> Value {
    json!({"type": "gf.revoke/v1", "plan": plan_id, "plan_digest": plan_digest, "verifier": verifier})
}

pub fn attestation_statement(
    plan_digest: &str,
    cycle: u32,
    nonce: &str,
    friend: &str,
    observation: Observation,
    basis_digest: &str,
    expires_at: &str,
) -> Value {
    json!({
        "type": "gf.attest/v1", "plan_digest": plan_digest, "cycle": cycle, "nonce": nonce,
        "friend": friend, "observation": observation, "basis_digest": basis_digest,
        "expires_at": expires_at,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn ack_statement(
    plan_digest: &str,
    cycle: u32,
    action: &str,
    round: u32,
    evidence_position: u64,
    deadline: &str,
    coordinator: &str,
    vote: Vote,
) -> Value {
    json!({
        "type": "gf.ack/v1", "plan_digest": plan_digest, "cycle": cycle, "action": action,
        "round": round, "evidence_position": evidence_position, "deadline": deadline,
        "coordinator": coordinator, "vote": vote,
    })
}

pub fn cancel_statement(plan_digest: &str, cycle: u32) -> Value {
    json!({"type": "gf.cancel/v1", "plan_digest": plan_digest, "cycle": cycle})
}

/// The statement the principal signs to raise an SOS in one cycle of one plan revision.
pub fn sos_statement(plan_digest: &str, cycle: u32) -> Value {
    json!({"type": "gf.sos/v1", "plan_digest": plan_digest, "cycle": cycle})
}

pub fn plan_statement(plan_id: &str, revision: u32, digest: &str) -> Value {
    json!({"type": "gf.plan/v1", "plan": plan_id, "revision": revision, "digest": digest})
}
