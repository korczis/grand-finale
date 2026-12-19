//! The registry: every connector of `registry/connectors/`, built or pending, once.
//!
//! A test reads `registry/connectors/*.toml` and refuses a connector missing here, one here and not
//! there, a duplicate id or alias, and a role or direction that differs. A pending connector names
//! the issue that builds it and what it waits for, and declares no capability.

use crate::adapters::{signed_webhook, team_notification};
use crate::descriptor::{Descriptor, Direction, DEFAULT_LIMITS};
use crate::{Inbound, Outbound, CONTRACT_VERSION};

#[derive(Clone, Copy)]
pub enum Adapter {
    In(&'static dyn Inbound),
    Out(&'static dyn Outbound),
}

pub enum Connector {
    Built {
        descriptor: Descriptor,
        adapter: Adapter,
    },
    Pending {
        descriptor: Descriptor,
        issue: &'static str,
        blocker: &'static str,
    },
}

impl Connector {
    pub fn descriptor(&self) -> &Descriptor {
        match self {
            Connector::Built { descriptor, .. } | Connector::Pending { descriptor, .. } => {
                descriptor
            }
        }
    }

    /// `built`, or `pending` with its issue and blocker.
    pub fn status(&self) -> serde_json::Value {
        match self {
            Connector::Built { .. } => serde_json::json!({"state": "built"}),
            Connector::Pending { issue, blocker, .. } => {
                serde_json::json!({"state": "pending", "issue": issue, "blocker": blocker})
            }
        }
    }
}

const fn pending(
    id: &'static str,
    role: &'static str,
    direction: Direction,
    aliases: &'static [&'static str],
    issue: &'static str,
    blocker: &'static str,
) -> Connector {
    Connector::Pending {
        descriptor: Descriptor {
            id,
            contract: CONTRACT_VERSION,
            config_version: 0,
            direction,
            role,
            capabilities: &[],
            runtimes: &[],
            aliases,
            limits: DEFAULT_LIMITS,
            settings: &[],
            proof: None,
            idempotent_provider: false,
        },
        issue,
        blocker,
    }
}

pub static ALL: &[Connector] = &[
    Connector::Built {
        descriptor: signed_webhook::DESCRIPTOR,
        adapter: Adapter::In(&signed_webhook::SignedWebhook),
    },
    Connector::Built {
        descriptor: team_notification::DESCRIPTOR,
        adapter: Adapter::Out(&team_notification::TeamNotification),
    },
    pending(
        "email-check-in",
        "transport",
        Direction::Inbound,
        &["potvrzeni-e-mailem"],
        "I0306",
        "not built yet",
    ),
    pending(
        "sms-check-in",
        "transport",
        Direction::Inbound,
        &["potvrzeni-sms"],
        "I0307",
        "not built yet",
    ),
    pending(
        "mobile-push",
        "transport",
        Direction::Inbound,
        &["mobile-push-check-in", "oznameni-v-telefonu"],
        "I0308",
        "not built yet",
    ),
    pending(
        "telegram-bot",
        "transport",
        Direction::Inbound,
        &["telegram-bot-check-in"],
        "I0309",
        "not built yet",
    ),
    pending(
        "matrix-check-in",
        "transport",
        Direction::Inbound,
        &["potvrzeni-pres-matrix"],
        "I0310",
        "not built yet",
    ),
    pending(
        "team-chat-check-in",
        "transport",
        Direction::Inbound,
        &["potvrzeni-pres-slack-a-discord", "slack-discord-check-in"],
        "I0311",
        "not built yet",
    ),
    pending(
        "git-signed-commit",
        "authenticator",
        Direction::Inbound,
        &["podepsany-git-commit", "signed-git-commit"],
        "I0312",
        "not built yet",
    ),
    pending(
        "passkey-webauthn",
        "authenticator",
        Direction::Inbound,
        &["passkey-check-in", "pristupovy-klic"],
        "I0313",
        "waits for response proofs beyond Ed25519 (I0301)",
    ),
    pending(
        "pgp-signed-challenge",
        "authenticator",
        Direction::Inbound,
        &["vyzva-podepsana-pgp"],
        "I0314",
        "waits for response proofs beyond Ed25519 (I0301)",
    ),
    pending(
        "blockchain-signed-message",
        "authenticator",
        Direction::Inbound,
        &["podepsana-zprava-na-blockchainu"],
        "I0315",
        "waits for response proofs beyond Ed25519 (I0301)",
    ),
    pending(
        "event-webhook",
        "transport",
        Direction::Inbound,
        &["generic-event-webhook", "obecny-webhook-udalosti"],
        "I0317",
        "not built yet",
    ),
    pending(
        "scheduled-heartbeat",
        "evidence",
        Direction::Inbound,
        &["pravidelny-heartbeat"],
        "I0318",
        "not built yet",
    ),
    pending(
        "monitoring-window-observer",
        "observer",
        Direction::Inbound,
        &["check-in-window-observer", "pozorovatel-okna"],
        "I0319",
        "not built yet",
    ),
    pending(
        "provider-health-observer",
        "observer",
        Direction::Inbound,
        &["pozorovatel-zdravi-poskytovatele"],
        "I0320",
        "not built yet",
    ),
    pending(
        "distributed-node-observation",
        "agreement",
        Direction::Inbound,
        &["distributed-node-agreement", "shoda-nezavislych-uzlu"],
        "I0321",
        "not built yet",
    ),
    pending(
        "trusted-friend-attestation",
        "attestation",
        Direction::Inbound,
        &["potvrzeni-od-duveryhodnych-pratel"],
        "I0322",
        "not built yet",
    ),
    pending(
        "emergency-contact",
        "attestation",
        Direction::Inbound,
        &["nouzovy-kontakt"],
        "I0323",
        "not built yet",
    ),
    pending(
        "independent-witness",
        "attestation",
        Direction::Inbound,
        &["nezavisly-svedek"],
        "I0324",
        "not built yet",
    ),
    pending(
        "legal-document-verification",
        "evidence",
        Direction::Inbound,
        &["overeni-pravniho-dokumentu"],
        "I0325",
        "waits for the owner's decision on outside documents (I0304)",
    ),
    pending(
        "death-record-evidence",
        "evidence",
        Direction::Inbound,
        &["doklad-o-umrti"],
        "I0326",
        "waits for the owner's decision on outside documents (I0304)",
    ),
    pending(
        "repository-visibility",
        "state-change",
        Direction::Outbound,
        &["repository-visibility-change", "zverejneni-repozitare"],
        "I0327",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "repository-succession",
        "state-change",
        Direction::Outbound,
        &[
            "predani-repozitare-nastupci",
            "repository-transfer-to-successor",
        ],
        "I0328",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "collaborator-access",
        "controlled-access",
        Direction::Outbound,
        &["collaborator-access-grant", "pristup-spolupracovnika"],
        "I0329",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "github-release",
        "public-disclosure",
        Direction::Outbound,
        &["github-release-publication", "vydani-na-githubu"],
        "I0330",
        "not built yet",
    ),
    pending(
        "source-archive",
        "private-delivery",
        Direction::Outbound,
        &["archiv-zdrojoveho-kodu", "source-code-archive"],
        "I0331",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "pages-publication",
        "public-disclosure",
        Direction::Outbound,
        &["github-pages-publication", "zverejneni-github-pages"],
        "I0332",
        "not built yet",
    ),
    pending(
        "domain-dns-handover",
        "delegation",
        Direction::Outbound,
        &["domain-and-dns-handover", "predani-domeny-a-dns"],
        "I0333",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "infrastructure-runbook",
        "private-delivery",
        Direction::Outbound,
        &[
            "infrastructure-runbook-handover",
            "provozni-prirucka-infrastruktury",
        ],
        "I0334",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "operational-handover",
        "delegation",
        Direction::Outbound,
        &["provozni-predani"],
        "I0335",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "team-escalation",
        "notification",
        Direction::Outbound,
        &["upozorneni-tymu"],
        "I0336",
        "not built yet",
    ),
    pending(
        "authorized-workflow",
        "state-change",
        Direction::Outbound,
        &[
            "authorized-workflow-execution",
            "spusteni-schvaleneho-postupu",
        ],
        "I0337",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "recovery-procedure",
        "state-change",
        Direction::Outbound,
        &["recovery-procedure-activation", "spusteni-postupu-obnovy"],
        "I0338",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "multi-recipient-package",
        "private-delivery",
        Direction::Outbound,
        &["balicek-pro-vice-prijemcu"],
        "I0339",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "private-document-handover",
        "private-delivery",
        Direction::Outbound,
        &["predani-soukromych-dokumentu"],
        "I0340",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "encrypted-archive",
        "private-delivery",
        Direction::Outbound,
        &["sifrovany-archiv"],
        "I0341",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "photo-video-delivery",
        "private-delivery",
        Direction::Outbound,
        &["photo-and-video-delivery", "predani-fotek-a-videi"],
        "I0342",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "personal-recording",
        "private-delivery",
        Direction::Outbound,
        &["osobni-nahravka"],
        "I0343",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "cloud-drive-delegation",
        "delegation",
        Direction::Outbound,
        &["delegace-cloudoveho-disku"],
        "I0344",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "object-storage-delivery",
        "controlled-access",
        Direction::Outbound,
        &["pristup-k-objektovemu-ulozisti"],
        "I0345",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "email-message",
        "notification",
        Direction::Outbound,
        &["e-mailova-zprava"],
        "I0346",
        "not built yet",
    ),
    pending(
        "sms-retrieval-notice",
        "notification",
        Direction::Outbound,
        &["sms-oznameni-o-vyzvednuti"],
        "I0347",
        "not built yet",
    ),
    pending(
        "secure-messenger-notice",
        "notification",
        Direction::Outbound,
        &["oznameni-v-messengeru"],
        "I0348",
        "not built yet",
    ),
    pending(
        "emergency-escalation",
        "notification",
        Direction::Outbound,
        &["nouzova-eskalace"],
        "I0350",
        "not built yet",
    ),
    pending(
        "personal-letters",
        "private-delivery",
        Direction::Outbound,
        &["osobni-dopisy"],
        "I0351",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "static-website",
        "public-disclosure",
        Direction::Outbound,
        &["static-website-publication", "zverejneni-webove-stranky"],
        "I0352",
        "not built yet",
    ),
    pending(
        "blog-post",
        "public-disclosure",
        Direction::Outbound,
        &["blog-post-publication", "clanek-na-blogu"],
        "I0353",
        "not built yet",
    ),
    pending(
        "social-post",
        "public-disclosure",
        Direction::Outbound,
        &["prispevek-na-socialni-siti", "social-media-post"],
        "I0354",
        "not built yet",
    ),
    pending(
        "public-document",
        "public-disclosure",
        Direction::Outbound,
        &["public-document-release", "zverejneni-dokumentu"],
        "I0355",
        "not built yet",
    ),
    pending(
        "public-evidence-archive",
        "public-disclosure",
        Direction::Outbound,
        &["verejny-archiv-dukazu"],
        "I0356",
        "not built yet",
    ),
    pending(
        "content-addressed-storage",
        "public-disclosure",
        Direction::Outbound,
        &["obsahove-adresovane-uloziste"],
        "I0357",
        "not built yet",
    ),
    pending(
        "external-workflow-webhook",
        "notification",
        Direction::Outbound,
        &["webhook-externiho-workflow"],
        "I0358",
        "not built yet",
    ),
    pending(
        "credential-handover",
        "private-delivery",
        Direction::Outbound,
        &["predani-prihlasovacich-udaju"],
        "I0359",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "api-token-handover",
        "controlled-access",
        Direction::Outbound,
        &["predani-api-tokenu"],
        "I0360",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "ssh-key-handover",
        "delegation",
        Direction::Outbound,
        &["predani-ssh-pristupu"],
        "I0361",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "crypto-key-handover",
        "private-delivery",
        Direction::Outbound,
        &[
            "cryptographic-key-handover",
            "predani-kryptografickych-klicu",
        ],
        "I0362",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "recovery-codes",
        "private-delivery",
        Direction::Outbound,
        &["kody-pro-obnovu"],
        "I0363",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
    pending(
        "password-manager-emergency-access",
        "delegation",
        Direction::Outbound,
        &["nouzovy-pristup-spravce-hesel"],
        "I0364",
        "waits for effect types for delegation and state change (I0302)",
    ),
    pending(
        "recovery-package",
        "private-delivery",
        Direction::Outbound,
        &["balicek-pro-obnovu"],
        "I0365",
        "waits for ADR 0009's encrypted bundle (I0098) and bundle delivery (I0303)",
    ),
];

/// The connector a name means: its id or one of its aliases.
pub fn find(name: &str) -> Option<&'static Connector> {
    ALL.iter().find(|c| c.descriptor().answers_to(name))
}

/// Find it among these connectors, or say why it cannot run.
pub fn connector_in(
    all: &'static [Connector],
    name: &str,
) -> Result<(&'static Descriptor, Adapter), crate::ConnectorError> {
    match all.iter().find(|c| c.descriptor().answers_to(name)) {
        None => Err(crate::ConnectorError::validation(format!(
            "no connector {name}"
        ))),
        Some(Connector::Pending {
            descriptor,
            issue,
            blocker,
        }) => Err(crate::ConnectorError::denied(format!(
            "{} is not built ({issue}: {blocker})",
            descriptor.id
        ))),
        Some(Connector::Built {
            descriptor,
            adapter,
        }) => Ok((descriptor, *adapter)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pending` runs when the registry is compiled; here it runs once more, so that what it builds
    /// is seen to be what the registry holds.
    #[test]
    fn a_pending_entry_is_what_pending_builds() {
        let held = find("passkey-webauthn").unwrap();
        let d = held.descriptor();
        let built = pending(
            d.id,
            d.role,
            d.direction,
            d.aliases,
            "I0313",
            "waits for response proofs beyond Ed25519 (I0301)",
        );
        assert_eq!(format!("{:?}", built.descriptor()), format!("{d:?}"));
        assert_eq!(built.status(), held.status());
    }
}
