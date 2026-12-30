//! The built connectors, grouped as the catalog groups them. A module holds its descriptors, its
//! provider's envelope and nothing the core decides; what several read the same way is in
//! [`formats`].

pub mod channels;
pub mod code;
pub mod crypto;
pub mod formats;
pub mod messages;
pub mod observation;
pub mod people;
pub mod publication;
pub mod secrets;

use crate::descriptor::{Capability, Descriptor, Direction, Field, Limits, Runtime};
use crate::CONTRACT_VERSION;
use gf_model::plan::ResponseProof;

/// The descriptor of an inbound connector: it reads in the simulator and on a host alike, because
/// reading changes nothing outside; it reads each event once.
#[allow(clippy::too_many_arguments)]
pub(crate) const fn reads(
    id: &'static str,
    role: &'static str,
    aliases: &'static [&'static str],
    capabilities: &'static [Capability],
    settings: &'static [Field],
    proof: Option<ResponseProof>,
    channels: bool,
    max_body_bytes: usize,
) -> Descriptor {
    Descriptor {
        id,
        contract: CONTRACT_VERSION,
        config_version: 1,
        direction: Direction::Inbound,
        role,
        capabilities,
        runtimes: &[Runtime::Simulator, Runtime::Host],
        aliases,
        limits: Limits {
            max_body_bytes,
            per_minute: 60,
            attempts: 1,
        },
        settings,
        proof,
        idempotency_window: None,
        public: false,
        awaits: &[],
        verified_live: None,
        channels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `reads` runs when the descriptors are compiled; here it runs once more, so
    /// that what it builds is seen to be what the registry holds.
    #[test]
    fn the_builders_build_what_the_registry_holds() {
        let d = channels::EMAIL;
        let again = reads(
            d.id,
            d.role,
            d.aliases,
            d.capabilities,
            d.settings,
            d.proof,
            d.channels,
            d.limits.max_body_bytes,
        );
        assert_eq!(format!("{again:?}"), format!("{d:?}"));
        let m = messages::WORKFLOW;
        let again = messages::sends(
            m.id,
            m.role,
            m.aliases,
            m.capabilities,
            m.settings,
            m.limits.max_body_bytes,
        );
        assert_eq!(format!("{again:?}"), format!("{m:?}"));
        let p = publication::SOCIAL;
        let again = publication::publishes(p.id, p.aliases, p.settings, p.idempotency_window);
        assert_eq!(format!("{again:?}"), format!("{p:?}"));
        for d in [code::REPOSITORY_VISIBILITY, secrets::API_TOKEN_HANDOVER] {
            let again = code::delegates(
                d.id,
                d.role,
                d.aliases,
                d.capabilities,
                d.settings,
                d.idempotency_window,
                d.public,
            );
            assert_eq!(format!("{again:?}"), format!("{d:?}"));
        }
    }
}
