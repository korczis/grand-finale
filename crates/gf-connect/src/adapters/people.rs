//! Attestations by people the person registered: friends, an emergency contact and an independent
//! witness. Each signs with their own key; the evaluator verifies it and counts the quorum. A
//! connector takes attestations only from the people its binding lists, so an emergency contact's
//! connector cannot carry a friend's word, and the reverse.

use super::formats::attestation;
use super::reads;
use crate::descriptor::{Capability, Descriptor, Field};
use crate::{ConnectorError, Context, Inbound, RawEvent, Reading};

const ATTESTS: &[Capability] = &[
    Capability::Read("attestation"),
    Capability::Read("malformed"),
];

pub(crate) const fn attesters(required: bool) -> Field {
    Field {
        name: "attesters",
        required,
        secret: false,
        about: "The plan verifiers, comma-separated, whose attestations this connector carries.",
    }
}

pub const FRIENDS: Descriptor = reads(
    "trusted-friend-attestation",
    "attestation",
    &["potvrzeni-od-duveryhodnych-pratel"],
    ATTESTS,
    &[attesters(false)],
    None,
    false,
    8 * 1024,
);

pub const EMERGENCY_CONTACT: Descriptor = reads(
    "emergency-contact",
    "attestation",
    &["nouzovy-kontakt"],
    ATTESTS,
    &[attesters(true)],
    None,
    false,
    8 * 1024,
);

pub const WITNESS: Descriptor = reads(
    "independent-witness",
    "attestation",
    &["nezavisly-svedek"],
    ATTESTS,
    &[attesters(true)],
    None,
    false,
    8 * 1024,
);

/// An attestation, as the attester's tool posts it.
pub struct Attestation(pub &'static str);

impl Inbound for Attestation {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        let evidence = attestation(ctx, event, self.0)?;
        Ok(Reading {
            evidence,
            origin: format!("{} {}", self.0, event.event_id),
        })
    }
}

pub static FRIEND: Attestation = Attestation("a friend's attestation");
pub static CONTACT: Attestation = Attestation("an emergency contact's attestation");
pub static WITNESSED: Attestation = Attestation("an independent witness's attestation");
