//! What several connectors read the same way: a provider's request signature, a reply that types a
//! challenge's code back, a reply signed with a registered key, a friend's attestation and a
//! coordinator's acknowledgment. A connector module adds only its provider's envelope.

use crate::{Challenge, ConnectorError, Context, RawEvent};
use gf_model::crypto::response_code;
use gf_model::evidence::{response_statement, Observation, Vote};
use gf_model::{Evidence, Plan};
use hmac::{Hmac, Mac};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use sha2::Sha256;

/// Refuse a body that is not declared as JSON: a provider that sends something else is not the one
/// the binding names.
pub fn require_json(event: &RawEvent, what: &str) -> Result<(), ConnectorError> {
    let json = event
        .headers
        .get("content-type")
        .and_then(|t| t.split(';').next())
        .is_some_and(|m| m.trim() == "application/json");
    if json {
        Ok(())
    } else {
        Err(ConnectorError::validation(format!(
            "{what} is sent as application/json"
        )))
    }
}

/// Parse a body; the error text, when it is not what the provider sends, becomes `malformed`.
pub fn parse<T: DeserializeOwned>(body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body).map_err(|e| e.to_string())
}

/// HMAC-SHA256 of the parts, lowercase hex.
pub fn hmac_hex(key: &[u8], parts: &[&[u8]]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes a key of any length");
    for p in parts {
        mac.update(p);
    }
    gf_model::canonical::hex(&mac.finalize().into_bytes())
}

/// Check a provider's HMAC-SHA256 signature of the parts, given as `<prefix><hex>` in `header`,
/// with the key the binding's setting refers to. The comparison takes constant time.
pub fn verify_hmac(
    ctx: &Context,
    event: &RawEvent,
    setting: &str,
    header: &str,
    prefix: &str,
    parts: &[&[u8]],
) -> Result<(), ConnectorError> {
    let key = ctx.secret(setting)?;
    let given = event
        .headers
        .get(header)
        .ok_or_else(|| ConnectorError::denied(format!("the request carries no {header}")))?;
    let bytes = given
        .strip_prefix(prefix)
        .and_then(unhex)
        .ok_or_else(|| ConnectorError::denied(format!("{header} is not {prefix}<hex>")))?;
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("any length");
    for p in parts {
        mac.update(p);
    }
    mac.verify_slice(&bytes)
        .map_err(|_| ConnectorError::denied(format!("{header} does not match: not the provider")))
}

/// Whether two values are equal, in a time that does not depend on where they differ.
pub fn same(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    let mut diff = a.len() ^ b.len();
    for (x, y) in a.iter().zip(b) {
        diff |= (x ^ y) as usize;
    }
    diff == 0
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// The ten-digit hex codes a text holds, lowercased, in order.
pub fn codes(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() == 10 && w.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
        .collect()
}

fn statement(p: &Plan, digest: &str, c: &Challenge, channel: &str) -> serde_json::Value {
    response_statement(
        &p.id,
        digest,
        c.cycle,
        &c.purpose,
        &c.nonce,
        channel,
        &p.principal.verifier,
        &c.expires_at,
    )
}

/// The code that answers a challenge on a channel.
pub fn code_of(plan: &Plan, digest: &str, c: &Challenge, channel: &str) -> String {
    response_code(&statement(plan, digest, c, channel))
}

fn response(ctx: &Context, c: &Challenge, channel: &str, proof: String) -> Evidence {
    Evidence::Response {
        channel: channel.into(),
        cycle: c.cycle,
        nonce: c.nonce.clone(),
        purpose: c.purpose.clone(),
        verifier: ctx.plan.principal.verifier.clone(),
        expires_at: c.expires_at.clone(),
        proof,
    }
}

/// A message that types a code back. Its code is matched against every challenge sent on the
/// channel, newest first; a match becomes that challenge's response, and the evaluator judges
/// whether it was in time. A code that matches none is put to the newest challenge, so the
/// evaluator records it as a wrong code. A message without a code is activity: someone wrote, and
/// nothing says that it was a deliberate answer.
pub fn code_reply(ctx: &Context, channel: &str, text: &str) -> Evidence {
    let found = codes(text);
    if found.is_empty() {
        return Evidence::Activity {
            source: format!("a message on {channel} without a code"),
        };
    }
    let sent: Vec<&Challenge> = ctx
        .challenges
        .iter()
        .filter(|c| c.channels.iter().any(|x| x == channel))
        .collect();
    for c in sent.iter().rev() {
        let expected = code_of(ctx.plan, ctx.plan_digest, c, channel);
        if found.contains(&expected) {
            return response(ctx, c, channel, expected);
        }
    }
    match sent.last() {
        Some(c) => response(ctx, c, channel, found[0].clone()),
        None => Evidence::Malformed {
            reason: format!("a code on {channel}, where no challenge was sent"),
        },
    }
}

/// A reply signed with a registered key over the response statement.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedReply {
    pub cycle: u32,
    pub nonce: String,
    pub purpose: String,
    pub verifier: String,
    pub expires_at: String,
    pub signature: String,
}

impl SignedReply {
    pub fn evidence(self, channel: &str) -> Evidence {
        Evidence::Response {
            channel: channel.into(),
            cycle: self.cycle,
            nonce: self.nonce,
            purpose: self.purpose,
            verifier: self.verifier,
            expires_at: self.expires_at,
            proof: self.signature,
        }
    }
}

/// A friend's signed attestation, as the friend's tool sends it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attested {
    pub friend: String,
    pub cycle: u32,
    pub nonce: String,
    pub observation: Observation,
    pub basis_digest: String,
    pub expires_at: String,
    pub signature: String,
}

/// The attestation in the body of a request, from whoever signed it.
pub fn attested(body: &[u8], what: &str) -> Evidence {
    match parse::<Attested>(body) {
        Ok(a) => Evidence::Attestation {
            friend: a.friend,
            cycle: a.cycle,
            nonce: a.nonce,
            observation: a.observation,
            basis_digest: a.basis_digest,
            expires_at: a.expires_at,
            signature: a.signature,
        },
        Err(e) => Evidence::Malformed {
            reason: format!("{what}: {e}"),
        },
    }
}

/// Read an attestation from someone the binding accepts. `attesters`, when the setting is
/// present, is the comma-separated list of plan verifiers this connector takes attestations from:
/// an emergency contact's connector takes none from a friend who is not one.
pub fn attestation(
    ctx: &Context,
    event: &RawEvent,
    what: &str,
) -> Result<Evidence, ConnectorError> {
    require_json(event, what)?;
    let evidence = attested(&event.body, what);
    let list = ctx.binding.settings.get("attesters");
    if let (Evidence::Attestation { friend, .. }, Some(list)) = (&evidence, list) {
        if !list.split(',').map(str::trim).any(|f| f == friend) {
            return Err(ConnectorError::denied(format!(
                "{friend} is not one this binding takes attestations from"
            )));
        }
    }
    Ok(evidence)
}

/// A coordinator's signed acknowledgment of one decision round.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acked {
    pub coordinator: String,
    pub cycle: u32,
    pub action: String,
    pub round: u32,
    pub evidence_position: u64,
    pub deadline: String,
    pub vote: Vote,
    pub signature: String,
}

impl Acked {
    pub fn evidence(self) -> Evidence {
        Evidence::Ack {
            coordinator: self.coordinator,
            cycle: self.cycle,
            action: self.action,
            round: self.round,
            evidence_position: self.evidence_position,
            deadline: self.deadline,
            vote: self.vote,
            signature: self.signature,
        }
    }
}
