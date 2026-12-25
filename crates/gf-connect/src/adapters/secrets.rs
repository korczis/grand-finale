//! Secrets: an API token, an SSH key's access and a password manager's emergency access, each
//! granted to a named person. Each executes the access grant of I0302 (class C, revocable,
//! guarded like a release). No key, token or password passes through a connector: the provider
//! issues or authorizes it for the recipient, and the request carries only the plan's resource
//! id, the access and the purpose. Like the code connectors, they wait for signed bindings
//! (ADR 0018), run only in the simulator against their providers' emulators, and are not
//! operational.

use super::code::{delegates, Delegation, Format, GRANTS};
use crate::descriptor::{Descriptor, FOREVER};
use crate::generated;

/// Each create issues another token, and none keeps an idempotency key the contract relies on.
pub const API_TOKEN_HANDOVER: Descriptor = delegates(
    "api-token-handover",
    "controlled-access",
    &["predani-api-tokenu"],
    GRANTS,
    generated::API_TOKEN_HANDOVER,
    None,
    false,
);
/// Authorizing the same key with the same access again changes nothing.
pub const SSH_KEY_HANDOVER: Descriptor = delegates(
    "ssh-key-handover",
    "delegation",
    &["predani-ssh-pristupu"],
    GRANTS,
    generated::SSH_KEY_HANDOVER,
    Some(FOREVER),
    false,
);
/// Putting the same emergency contact with the same type again changes nothing.
pub const PASSWORD_MANAGER_EMERGENCY_ACCESS: Descriptor = delegates(
    "password-manager-emergency-access",
    "delegation",
    &["nouzovy-pristup-spravce-hesel"],
    GRANTS,
    generated::PASSWORD_MANAGER_EMERGENCY_ACCESS,
    Some(FOREVER),
    false,
);

pub static API_TOKEN_GRANTOR: Delegation = Delegation {
    descriptor: &API_TOKEN_HANDOVER,
    format: Format::ApiToken,
};
pub static SSH_KEY_GRANTOR: Delegation = Delegation {
    descriptor: &SSH_KEY_HANDOVER,
    format: Format::SshKey,
};
pub static EMERGENCY_ACCESS_GRANTOR: Delegation = Delegation {
    descriptor: &PASSWORD_MANAGER_EMERGENCY_ACCESS,
    format: Format::EmergencyAccess,
};
