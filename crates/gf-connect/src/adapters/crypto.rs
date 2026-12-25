//! Replies that prove who sent them by a signature with a key registered in the plan: a signed
//! webhook from the person's own tool, and a commit that carries a signed response. The evaluator
//! verifies the signature; these connectors only take it out of the provider's envelope.

use super::formats::{parse, require_json, verify_hmac, SignedReply};
use super::reads;
use crate::descriptor::{Capability, Descriptor};
use crate::generated;
use crate::{ConnectorError, Context, Inbound, RawEvent, Reading};
use gf_model::plan::ResponseProof;
use gf_model::Evidence;
use serde::Deserialize;

fn channel<'a>(ctx: &Context<'a>) -> &'a str {
    ctx.channel
        .expect("the gateway names the channel of a connector that reads channels")
}

// --- signed webhook ----------------------------------------------------------------------------

pub const SIGNED_WEBHOOK: Descriptor = reads(
    "signed-webhook",
    "authenticator",
    &["podepsany-webhook"],
    &[Capability::Read("response"), Capability::Read("malformed")],
    generated::SIGNED_WEBHOOK,
    Some(ResponseProof::Signature),
    true,
    8 * 1024,
);

/// The person's tool posts its signed answer; the signature is the whole proof, so the request
/// needs no provider signature. A time the tool claims is not read: the host's receive time counts.
pub struct SignedWebhook;

impl Inbound for SignedWebhook {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a signed webhook")?;
        let evidence = match parse::<SignedReply>(&event.body) {
            Ok(r) => r.evidence(channel(ctx)),
            Err(e) => Evidence::Malformed {
                reason: format!("signed webhook: {e}"),
            },
        };
        Ok(Reading {
            evidence,
            origin: format!("signed webhook {}", event.event_id),
        })
    }
}

// --- signed git commit -------------------------------------------------------------------------

pub const GIT: Descriptor = reads(
    "git-signed-commit",
    "authenticator",
    &["podepsany-git-commit", "signed-git-commit"],
    &[
        Capability::Read("response"),
        Capability::Read("activity"),
        Capability::Read("malformed"),
    ],
    generated::GIT_SIGNED_COMMIT,
    Some(ResponseProof::Signature),
    true,
    64 * 1024,
);

/// The trailer a response commit carries: the signed response as one line of JSON.
pub const TRAILER: &str = "Grand-Finale-Response:";

#[derive(Deserialize)]
struct Push {
    commit: Commit,
}

#[derive(Deserialize)]
struct Commit {
    id: String,
    message: String,
}

/// One commit of a push to the watched repository, as the forge's webhook reports it. A commit
/// that carries no response trailer is routine work: activity, never an answer, whatever its date.
pub struct GitSignedCommit;

impl Inbound for GitSignedCommit {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a forge push event")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-hub-signature-256",
            "sha256=",
            &[&event.body],
        )?;
        let push: Push = match parse(&event.body) {
            Ok(p) => p,
            Err(e) => {
                return Ok(Reading {
                    evidence: Evidence::Malformed {
                        reason: format!("forge push: {e}"),
                    },
                    origin: "forge push".into(),
                })
            }
        };
        let origin = format!("commit {}", push.commit.id);
        let trailer = push
            .commit
            .message
            .lines()
            .rev()
            .find_map(|l| l.trim().strip_prefix(TRAILER));
        let evidence = match trailer {
            None => Evidence::Activity {
                source: "a commit without a response".into(),
            },
            Some(json) => match parse::<SignedReply>(json.trim().as_bytes()) {
                Ok(r) => r.evidence(channel(ctx)),
                Err(e) => Evidence::Malformed {
                    reason: format!("response trailer: {e}"),
                },
            },
        };
        Ok(Reading { evidence, origin })
    }
}
