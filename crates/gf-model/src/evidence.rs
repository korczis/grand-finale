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
    /// The principal's signed stand-down for a cycle: cancels anything not yet executed. Under
    /// semantics 2 it also binds one of the cycle's challenge nonces and an expiry
    /// (`gf.cancel/v2`), so a cancel signed before its challenge existed, or kept for later,
    /// stops nothing.
    Cancel {
        cycle: u32,
        signature: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nonce: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<String>,
    },
    /// The principal's signed SOS for a cycle: a deliberate call for help, never inferred from
    /// silence or activity. It can only raise a class A safety notice (ADR 0015 decision 4).
    Sos { cycle: u32, signature: String },
    /// A verifier's key revoked for the rest of the plan, every revision included (semantics 2),
    /// signed over `gf.revoke/v2` by that key, or by the principal for a friend or a coordinator.
    /// It counts only within [`REVOCATION_FRESH`] after `issued_at`, so one signed long ago and
    /// held back fires nothing.
    Revocation {
        verifier: String,
        issued_at: String,
        signature: String,
    },
    /// Whether the revocation data received covers [from, to) completely (semantics 2, a plan
    /// with `revocation: required`), signed by the coordinator that serves it over
    /// `gf.revocation_status/v1`.
    RevocationStatus {
        issuer: String,
        from: String,
        to: String,
        complete: bool,
        signature: String,
    },
    /// A listed friend's signed contact with the principal for a corroborated stand-down of one
    /// action (semantics 2), over its own statement `gf.corroborate/v1`: an attestation for an
    /// escalation never stands in for it.
    Corroboration {
        friend: String,
        cycle: u32,
        action: String,
        nonce: String,
        expires_at: String,
        signature: String,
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
            Evidence::Corroboration { .. } => "corroboration",
            Evidence::Delivery { .. } => "delivery",
            Evidence::Malformed { .. } => "malformed",
        }
    }

    /// Who signs this evidence and the statement they sign, so a key the engine never holds (in a
    /// browser or on a device) can sign what the evaluator will verify. The signature the evidence
    /// carries is not read. `None` for evidence nobody signs, a reply with a code among it, and for
    /// a reply on a channel the plan does not have.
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
                if plan.channel(channel)?.proof == ResponseProof::Code {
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
            Evidence::Cancel {
                cycle,
                nonce: Some(nonce),
                expires_at: Some(expires_at),
                ..
            } => (
                principal(),
                cancel_statement_v2(&plan.id, plan_digest, *cycle, nonce, expires_at),
            ),
            Evidence::Cancel { cycle, .. } => (principal(), cancel_statement(plan_digest, *cycle)),
            Evidence::Sos { cycle, .. } => (principal(), sos_statement(plan_digest, *cycle)),
            // Signed by the revoked key itself; a principal revoking a friend's or a coordinator's
            // key signs the same statement.
            Evidence::Revocation {
                verifier,
                issued_at,
                ..
            } => (
                verifier.clone(),
                revoke_statement(&plan.id, verifier, issued_at),
            ),
            Evidence::RevocationStatus {
                issuer,
                from,
                to,
                complete,
                ..
            } => (
                issuer.clone(),
                revocation_status_statement(&plan.id, issuer, from, to, *complete),
            ),
            Evidence::Corroboration {
                friend,
                cycle,
                action,
                nonce,
                expires_at,
                ..
            } => (
                friend.clone(),
                corroborate_statement(
                    &plan.id,
                    plan_digest,
                    *cycle,
                    action,
                    nonce,
                    friend,
                    expires_at,
                ),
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

/// How long after its `issued_at` a revocation counts (review M3): one held back longer fires
/// nothing.
pub const REVOCATION_FRESH: i64 = 86_400;

/// The statement that revokes a verifier's key for the rest of the plan. It binds the plan id,
/// not one revision's digest, so a new revision never quietly gives a revoked key back (review
/// B3), and the time it was signed (review M3).
pub fn revoke_statement(plan_id: &str, verifier: &str, issued_at: &str) -> Value {
    json!({"type": "gf.revoke/v2", "plan": plan_id, "verifier": verifier, "issued_at": issued_at})
}

/// The statement a coordinator signs over the revocation data it serves.
pub fn revocation_status_statement(
    plan_id: &str,
    issuer: &str,
    from: &str,
    to: &str,
    complete: bool,
) -> Value {
    json!({"type": "gf.revocation_status/v1", "plan": plan_id, "issuer": issuer,
        "from": from, "to": to, "complete": complete})
}

/// The statement a listed friend signs to corroborate a stand-down of one action.
pub fn corroborate_statement(
    plan_id: &str,
    plan_digest: &str,
    cycle: u32,
    action: &str,
    nonce: &str,
    friend: &str,
    expires_at: &str,
) -> Value {
    json!({"type": "gf.corroborate/v1", "plan": plan_id, "plan_digest": plan_digest,
        "cycle": cycle, "action": action, "nonce": nonce, "friend": friend,
        "expires_at": expires_at})
}

/// The principal's approval of one publication: the action, the approved text and the preview
/// shown, apart from the plan's own signature (review M4).
pub fn publish_statement(
    plan_id: &str,
    action: &str,
    content_digest: &str,
    preview_digest: &str,
) -> Value {
    json!({"type": "gf.publish/v1", "plan": plan_id, "action": action,
        "content_digest": content_digest, "preview_digest": preview_digest})
}

/// A semantics 2 cancel: one of the cycle's challenge nonces and an expiry, so it cannot be
/// signed before the challenge exists nor kept for later (review M2).
pub fn cancel_statement_v2(
    plan_id: &str,
    plan_digest: &str,
    cycle: u32,
    nonce: &str,
    expires_at: &str,
) -> Value {
    json!({"type": "gf.cancel/v2", "plan": plan_id, "plan_digest": plan_digest, "cycle": cycle,
        "nonce": nonce, "expires_at": expires_at})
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
