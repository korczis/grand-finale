//! Code: a repository made public, a repository or a domain handed to a successor, and a
//! collaborator's access. Each executes one effect of I0302 (`gf_model::plan::Effect`): a state
//! change (class D), an ownership transfer or an access grant (class C), guarded like a release.
//!
//! A binding names the plan's resource it acts on (`resource`), and an effect on any other
//! resource is refused. An access or an ownership goes to each recipient through the reference the
//! binding approves for that person; a public change goes to the binding's `target`. Every one of
//! these connectors waits for signed bindings (ADR 0018): until a binding is signed, the host's
//! configuration alone says which account gets an access or an ownership, so they run only in the
//! simulator, against their providers' emulators, and are not operational.

use crate::descriptor::{
    Await, Capability, Descriptor, Direction, Field, Limits, Runtime, FOREVER,
};
use crate::generated;
use crate::notice::Notice;
use crate::transport::Request;
use crate::{sha256_hex, Command, ConnectorError, Order, Outbound, Part, CONTRACT_VERSION};
use gf_model::plan::{Access, Effect, NodeSpec};
use serde_json::{json, Value};

pub(crate) const GRANTS: &[Capability] = &[Capability::Execute("simulated_grant_access")];
const TRANSFERS: &[Capability] = &[Capability::Execute("simulated_transfer_ownership")];
const CHANGES: &[Capability] = &[Capability::Execute("simulated_state_change")];

/// The descriptor of a connector that delegates, grants access or changes state.
pub(crate) const fn delegates(
    id: &'static str,
    role: &'static str,
    aliases: &'static [&'static str],
    capabilities: &'static [Capability],
    settings: &'static [Field],
    idempotency_window: Option<i64>,
    public: bool,
) -> Descriptor {
    Descriptor {
        id,
        contract: CONTRACT_VERSION,
        config_version: 1,
        direction: Direction::Outbound,
        role,
        capabilities,
        runtimes: &[Runtime::Simulator],
        aliases,
        limits: Limits {
            max_body_bytes: 16 * 1024,
            per_minute: 6,
            attempts: 3,
        },
        settings,
        proof: None,
        channels: false,
        idempotency_window,
        public,
        awaits: &[Await::SignedBindings],
        verified_live: None,
    }
}

/// Setting the visibility again to public changes nothing: a repeat never acts twice.
pub const REPOSITORY_VISIBILITY: Descriptor = delegates(
    "repository-visibility",
    "state-change",
    &["repository-visibility-change", "zverejneni-repozitare"],
    CHANGES,
    generated::REPOSITORY_VISIBILITY,
    Some(FOREVER),
    true,
);
/// A transfer the provider took cannot be asked for again with the same effect.
pub const REPOSITORY_SUCCESSION: Descriptor = delegates(
    "repository-succession",
    "state-change",
    &[
        "predani-repozitare-nastupci",
        "repository-transfer-to-successor",
    ],
    TRANSFERS,
    generated::REPOSITORY_SUCCESSION,
    None,
    false,
);
/// Putting a collaborator with the same permission again changes nothing.
pub const COLLABORATOR_ACCESS: Descriptor = delegates(
    "collaborator-access",
    "controlled-access",
    &["collaborator-access-grant", "pristup-spolupracovnika"],
    GRANTS,
    generated::COLLABORATOR_ACCESS,
    Some(FOREVER),
    false,
);
pub const DOMAIN_DNS_HANDOVER: Descriptor = delegates(
    "domain-dns-handover",
    "delegation",
    &["domain-and-dns-handover", "predani-domeny-a-dns"],
    TRANSFERS,
    generated::DOMAIN_DNS_HANDOVER,
    None,
    false,
);

/// How each provider wants the delegation.
#[derive(Debug, Clone, Copy)]
pub enum Format {
    /// Set a repository's visibility to public.
    Visibility,
    /// Transfer a repository to a new owner.
    RepositoryTransfer,
    /// Put a collaborator with a permission.
    Collaborator,
    /// Transfer a domain and its DNS zone.
    DomainTransfer,
    /// Authorize a person's SSH key on a host, with its access.
    SshKey,
    /// Give an emergency contact of a password manager access to view the vault, never to take it over.
    EmergencyAccess,
    /// Issue an API token with scopes to a person; the provider hands it to them, never to us.
    ApiToken,
}

pub struct Delegation {
    pub descriptor: &'static Descriptor,
    pub format: Format,
}

pub static REPOSITORY_VISIBILITY_CHANGER: Delegation = Delegation {
    descriptor: &REPOSITORY_VISIBILITY,
    format: Format::Visibility,
};
pub static REPOSITORY_SUCCESSION_TRANSFER: Delegation = Delegation {
    descriptor: &REPOSITORY_SUCCESSION,
    format: Format::RepositoryTransfer,
};
pub static COLLABORATOR_ACCESS_GRANTOR: Delegation = Delegation {
    descriptor: &COLLABORATOR_ACCESS,
    format: Format::Collaborator,
};
pub static DOMAIN_DNS_TRANSFER: Delegation = Delegation {
    descriptor: &DOMAIN_DNS_HANDOVER,
    format: Format::DomainTransfer,
};

/// The effect the plan authorized for this intent: on the intent's own node, of the intent's own
/// kind.
fn effect<'a>(order: &'a Order) -> Result<&'a Effect, ConnectorError> {
    let i = order.intent;
    match order.plan.node(&i.node).map(|n| &n.spec) {
        Some(NodeSpec::Action { effect, .. }) if effect.intent_kind() == i.kind => Ok(effect),
        _ => Err(ConnectorError::validation(format!(
            "node {} carries no {}",
            i.node, i.kind
        ))),
    }
}

/// What the provider is asked for, by format and access; nothing when the provider has no such level.
/// A password manager lets a contact view a vault or take it over. Taking over ends the owner's own
/// access, which no level of `Access` allows, so only reading is asked for.
fn ask(format: Format, access: Option<Access>) -> Option<Value> {
    // Only a grant asks for a level, and `prepare` has checked that the effect is one.
    let level =
        |read: &str, write: &str, admin: &str| match access.expect("a grant names its level") {
            Access::Read => read.to_string(),
            Access::Write => write.to_string(),
            Access::Admin => admin.to_string(),
        };
    Some(match format {
        Format::Visibility => json!({"visibility": "public"}),
        Format::RepositoryTransfer | Format::DomainTransfer => json!({"transfer": "ownership"}),
        Format::Collaborator => json!({"permission": level("pull", "push", "admin")}),
        Format::SshKey => json!({"access": level("read", "write", "admin")}),
        Format::EmergencyAccess if access == Some(Access::Read) => json!({"type": "view"}),
        Format::EmergencyAccess => return None,
        Format::ApiToken => json!({"scopes": level("read", "read write", "admin")}),
    })
}

impl Outbound for Delegation {
    /// Each changes something real in somebody's account: there is no message to send oneself and no
    /// file to keep, so a browser cannot try it.
    fn notice(&self) -> Option<Notice> {
        None
    }

    fn prepare(&self, order: &Order) -> Result<Command, ConnectorError> {
        let (d, i, plan) = (self.descriptor, order.intent, order.plan);
        let effect = effect(order)?;
        // The gateway checks this too; an adapter called directly must not turn a transfer into a grant.
        if !d.executes(effect.intent_kind()) {
            return Err(ConnectorError::validation(format!(
                "{} does not execute {}",
                d.id,
                effect.intent_kind()
            )));
        }
        let resource = effect.resource().expect("a delegation names its resource");
        let bound = order.binding.settings.get("resource").map(String::as_str);
        if bound != Some(resource) {
            return Err(ConnectorError::denied(format!(
                "the binding acts on {}, not on {resource}",
                bound.unwrap_or("no resource")
            )));
        }
        let access = match effect {
            Effect::GrantAccess { access, .. } => Some(*access),
            _ => None,
        };
        let Some(mut body) = ask(self.format, access) else {
            return Err(ConnectorError::denied(format!(
                "{} grants reading only: more would take {resource} over from its owner",
                d.id
            )));
        };
        body["plan"] = json!(plan.id);
        body["cycle"] = json!(i.cycle);
        body["effect_id"] = json!(i.effect_id);
        body["resource"] = json!(resource);
        let purpose = effect.purpose().expect("a delegation states its purpose");
        body["purpose"] = json!(purpose);
        let body = serde_json::to_vec(&body).expect("a JSON object serializes");
        if body.len() > d.limits.max_body_bytes {
            return Err(ConnectorError::validation(format!(
                "the request is larger than {} bytes",
                d.limits.max_body_bytes
            )));
        }
        let headers = vec![
            ("content-type".to_string(), "application/json".to_string()),
            ("idempotency-key".to_string(), i.effect_id.clone()),
        ];
        let method = match self.format {
            Format::Visibility => "PATCH",
            Format::Collaborator | Format::SshKey | Format::EmergencyAccess => "PUT",
            Format::RepositoryTransfer | Format::DomainTransfer | Format::ApiToken => "POST",
        };
        let request = |target: &String| Request {
            method,
            target: target.clone(),
            headers: headers.clone(),
            body: body.clone(),
        };
        // A public change goes to the resource; an access or an ownership to each recipient,
        // through the reference the binding approves for that person.
        let parts = if d.public {
            vec![Part {
                recipient: "public".into(),
                request: request(&order.binding.settings["target"]),
            }]
        } else {
            i.recipients
                .iter()
                .map(|r| Part {
                    recipient: r.clone(),
                    request: request(&order.binding.recipients[r]),
                })
                .collect()
        };
        let digest = sha256_hex(
            &serde_json::to_vec(&json!([
                i.effect_id,
                i.kind,
                i.recipients,
                resource,
                sha256_hex(&body)
            ]))
            .expect("serializes"),
        );
        Ok(Command {
            effect_id: i.effect_id.clone(),
            connector: d.id.into(),
            kind: i.kind.clone(),
            recipients: i.recipients.clone(),
            purpose: purpose.to_string(),
            idempotency_key: i.effect_id.clone(),
            parts,
            digest,
        })
    }
}
