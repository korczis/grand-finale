//! `signed-webhook`: the person's own tool signs the answer to the current challenge with a key
//! only it holds and posts it. The signature is the whole proof; the evaluator verifies it against
//! the key registered in the plan. This adapter only reads the body.

use crate::binding::Binding;
use crate::descriptor::{Capability, Descriptor, Direction, Limits, Runtime};
use crate::error::ConnectorError;
use crate::{Inbound, RawEvent, Reading, CONTRACT_VERSION};
use gf_model::plan::ResponseProof;
use gf_model::Evidence;
use serde::Deserialize;

pub const DESCRIPTOR: Descriptor = Descriptor {
    id: "signed-webhook",
    contract: CONTRACT_VERSION,
    config_version: 1,
    direction: Direction::Inbound,
    role: "authenticator",
    capabilities: &[Capability::Read("response"), Capability::Read("malformed")],
    runtimes: &[Runtime::Simulator, Runtime::Host],
    aliases: &["podepsany-webhook"],
    limits: Limits {
        max_body_bytes: 8 * 1024,
        per_minute: 30,
        attempts: 1,
    },
    settings: &[],
    proof: Some(ResponseProof::Signature),
    idempotent_provider: false,
};

/// The body the tool posts: the challenge it answers and its signature over the response
/// statement. A time the tool claims is not part of it: the host's receive time counts.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    cycle: u32,
    nonce: String,
    purpose: String,
    verifier: String,
    expires_at: String,
    signature: String,
}

pub struct SignedWebhook;

impl Inbound for SignedWebhook {
    fn read(
        &self,
        _binding: &Binding,
        channel: &str,
        event: &RawEvent,
    ) -> Result<Reading, ConnectorError> {
        let json = event.headers.get("content-type").is_some_and(|t| {
            t.split(';')
                .next()
                .is_some_and(|m| m.trim() == "application/json")
        });
        if !json {
            return Err(ConnectorError::validation(
                "a signed webhook is sent as application/json",
            ));
        }
        let origin = format!("signed webhook {}", event.event_id);
        let evidence = match serde_json::from_slice::<Body>(&event.body) {
            Ok(b) => Evidence::Response {
                channel: channel.into(),
                cycle: b.cycle,
                nonce: b.nonce,
                purpose: b.purpose,
                verifier: b.verifier,
                expires_at: b.expires_at,
                proof: b.signature,
            },
            // Recorded so that the attempt is visible, and never interpreted.
            Err(e) => Evidence::Malformed {
                reason: format!("signed webhook: {e}"),
            },
        };
        Ok(Reading { evidence, origin })
    }
}
