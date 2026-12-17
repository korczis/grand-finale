//! Signed statements: what a principal, a friend or a coordinator signs, and how it is checked.
//!
//! Every statement is a JSON object serialized in GF-CJ1 and signed with Ed25519
//! (`ed25519-dalek`, RFC 8032); nothing here invents a primitive. A statement names its type, the
//! plan digest, the cycle and the fresh nonce it answers, so a signature cannot be reused for
//! another plan, cycle, purpose or challenge.
//!
//! **Test keys.** The simulator signs with keys derived from a public seed
//! (`SHA-256("grand-finale/test-key/v1:" + verifier_id)`). They are published on purpose, are
//! valid against no service, and exist only so fixtures and the browser editor can produce
//! genuinely verifiable signatures. A plan meant for real use registers keys the owner generated.

use crate::canonical::{hex, to_canonical, unhex};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const TEST_KEY_PREFIX: &str = "grand-finale/test-key/v1:";

/// The published, test-only signing key of a verifier id.
pub fn test_signing_key(verifier_id: &str) -> SigningKey {
    let seed: [u8; 32] =
        Sha256::digest(format!("{TEST_KEY_PREFIX}{verifier_id}").as_bytes()).into();
    SigningKey::from_bytes(&seed)
}

/// Hex public key of the test key of a verifier id.
pub fn test_public_key(verifier_id: &str) -> String {
    hex(test_signing_key(verifier_id).verifying_key().as_bytes())
}

/// Sign a statement (GF-CJ1 bytes) and return the hex signature.
pub fn sign_statement(key: &SigningKey, statement: &Value) -> String {
    let bytes = to_canonical(statement).expect("statements are canonical by construction");
    hex(&key.sign(bytes.as_bytes()).to_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigError {
    BadPublicKey,
    BadSignatureEncoding,
    NotCanonical,
    Mismatch,
}

impl SigError {
    pub fn code(&self) -> &'static str {
        match self {
            SigError::BadPublicKey => "bad_public_key",
            SigError::BadSignatureEncoding => "bad_signature_encoding",
            SigError::NotCanonical => "not_canonical",
            SigError::Mismatch => "signature_mismatch",
        }
    }
}

/// Verify a hex Ed25519 signature over a statement with a hex public key (strict verification).
pub fn verify_statement(
    public_key_hex: &str,
    statement: &Value,
    signature_hex: &str,
) -> Result<(), SigError> {
    let pk: [u8; 32] = unhex(public_key_hex)
        .and_then(|b| b.try_into().ok())
        .ok_or(SigError::BadPublicKey)?;
    let vk = VerifyingKey::from_bytes(&pk).map_err(|_| SigError::BadPublicKey)?;
    let sig: [u8; 64] = unhex(signature_hex)
        .and_then(|b| b.try_into().ok())
        .ok_or(SigError::BadSignatureEncoding)?;
    let bytes = to_canonical(statement).map_err(|_| SigError::NotCanonical)?;
    vk.verify_strict(bytes.as_bytes(), &Signature::from_bytes(&sig))
        .map_err(|_| SigError::Mismatch)?;
    Ok(())
}

/// The confirmation code a code-carrying channel (e-mail, SMS) expects: the first 10 hex digits of
/// SHA-256 over the GF-CJ1 statement. The challenge delivers the statement; a deliberate reply
/// types the code back. A link fetch carries no code.
pub fn response_code(statement: &Value) -> String {
    let bytes = to_canonical(statement).expect("canonical");
    hex(&Sha256::digest(bytes.as_bytes()))[..10].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sign_and_verify_with_test_keys() {
        let st = json!({"type": "gf.confirm/v1", "cycle": 0, "nonce": "ab"});
        let sig = sign_statement(&test_signing_key("key.principal"), &st);
        let pk = test_public_key("key.principal");
        assert_eq!(verify_statement(&pk, &st, &sig), Ok(()));
        let other = test_public_key("key.friend");
        assert_eq!(verify_statement(&other, &st, &sig), Err(SigError::Mismatch));
        let tampered = json!({"type": "gf.confirm/v1", "cycle": 1, "nonce": "ab"});
        assert_eq!(
            verify_statement(&pk, &tampered, &sig),
            Err(SigError::Mismatch)
        );
        assert_eq!(
            verify_statement("zz", &st, &sig),
            Err(SigError::BadPublicKey)
        );
        assert_eq!(
            verify_statement(&pk, &st, "00"),
            Err(SigError::BadSignatureEncoding)
        );
        assert_eq!(
            verify_statement(&pk, &json!({"a": 0.5}), &sig),
            Err(SigError::NotCanonical)
        );
    }

    #[test]
    fn code_is_bound_to_the_statement() {
        let a = response_code(&json!({"nonce": "1"}));
        let b = response_code(&json!({"nonce": "2"}));
        assert_eq!(a.len(), 10);
        assert_ne!(a, b);
    }
}
