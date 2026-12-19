//! How a deliberate response proves itself (ADR 0020): one entry, [`verify`], for every
//! [`ResponseProof`] a channel names.
//!
//! Every proof binds the same GF-CJ1 response statement (`gf.confirm/v1`: plan, digest, cycle,
//! purpose, nonce, channel, verifier, expiry). The kinds differ only in how the person's key signs
//! it:
//!
//! - `code`: the first 10 hex digits of SHA-256 over the statement ([`response_code`]);
//! - `signature`: Ed25519 over the statement ([`verify_statement`]);
//! - `webauthn`: a passkey assertion whose challenge is SHA-256 over the statement
//!   ([`webauthn`]);
//! - `eip191`: an Ethereum `personal_sign` signature over the statement ([`eip191`]);
//! - `git_commit`: a git commit signed with an SSH key whose trailer carries SHA-256 over the
//!   statement ([`git`]).
//!
//! Nothing here invents a primitive. `p256` and `ed25519-dalek` check passkeys, `k256` with `sha3`
//! recovers Ethereum addresses, and `ssh-key` checks SSH signatures. What is written by hand is
//! the framing each standard defines: the WebAuthn assertion steps, the EIP-191 prefix and git's
//! signed-commit payload. `tests/proofs_interop.rs` holds each of them against an independent
//! implementation: a commit git signed, assertions Chromium's authenticator made and a message
//! web3.js signed.
//!
//! A proof string is untrusted. Its size is bounded before it is decoded, and every refusal has a
//! code of its own ([`ProofError::code`]), which the trace carries as `evidence.rejected.<code>`.

pub mod eip191;
pub mod git;
pub mod webauthn;

use crate::canonical::to_canonical;
use crate::crypto::{response_code, verify_statement, SigError, TEST_KEY_PREFIX};
use crate::plan::{Channel, ResponseProof, Verifier};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Why a response proof does not verify.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProofError {
    /// A code that is not the statement's code.
    BadCode,
    /// A proof that needs a key, by a verifier the plan does not register.
    UnknownVerifier,
    /// The Ed25519 path, with the codes it always had.
    Signature(SigError),
    /// The statement has no GF-CJ1 form.
    NotCanonical,
    /// The verifier's algorithm is not one this proof kind is made with.
    WrongAlgorithm,
    /// The registered key does not decode as its algorithm says.
    BadKey,
    /// The proof is longer than its kind allows; nothing of it was decoded.
    TooLarge,
    /// The proof does not decode as its kind says.
    BadEncoding,
    /// A `webauthn` channel without a relying party.
    NoRelyingParty,
    /// The client data is not a `webauthn.get` ceremony.
    WrongCeremony,
    /// The client data answers another challenge than this statement's.
    WrongChallenge,
    /// The client data names an origin the channel does not list.
    WrongOrigin,
    /// The assertion was made inside a frame of another origin.
    CrossOrigin,
    /// The authenticator data is scoped to another relying party.
    WrongRelyingParty,
    /// The authenticator did not see the user present.
    UserNotPresent,
    /// The authenticator did not verify the user.
    UserNotVerified,
    /// The authenticator data's flags or length contradict each other.
    BadAuthenticatorData,
    /// A secp256k1 signature with a high `s` (EIP-2).
    HighS,
    /// A commit without a `gpgsig` header.
    NotSigned,
    /// An SSH signature made for another purpose than git.
    WrongNamespace,
    /// A signed commit that carries no `Grand-Finale-Statement` trailer.
    NoTrailer,
    /// A trailer for another statement, or more than one.
    WrongTrailer,
    /// The signature is not the registered key's over this statement.
    Mismatch,
}

impl ProofError {
    /// The rejection code: the trace's `evidence.rejected.<code>`.
    pub fn code(&self) -> &'static str {
        match self {
            ProofError::BadCode => "bad_code",
            ProofError::UnknownVerifier => "unknown_verifier",
            ProofError::Signature(e) => e.code(),
            ProofError::NotCanonical => "not_canonical",
            ProofError::WrongAlgorithm => "proof_wrong_algorithm",
            ProofError::BadKey => "bad_public_key",
            ProofError::TooLarge => "proof_too_large",
            ProofError::BadEncoding => "bad_proof_encoding",
            ProofError::NoRelyingParty => "no_relying_party",
            ProofError::WrongCeremony => "webauthn_wrong_ceremony",
            ProofError::WrongChallenge => "webauthn_wrong_challenge",
            ProofError::WrongOrigin => "webauthn_wrong_origin",
            ProofError::CrossOrigin => "webauthn_cross_origin",
            ProofError::WrongRelyingParty => "webauthn_wrong_relying_party",
            ProofError::UserNotPresent => "webauthn_user_not_present",
            ProofError::UserNotVerified => "webauthn_user_not_verified",
            ProofError::BadAuthenticatorData => "webauthn_bad_authenticator_data",
            ProofError::HighS => "signature_high_s",
            ProofError::NotSigned => "commit_not_signed",
            ProofError::WrongNamespace => "signature_wrong_namespace",
            ProofError::NoTrailer => "commit_no_trailer",
            ProofError::WrongTrailer => "commit_wrong_trailer",
            ProofError::Mismatch => "signature_mismatch",
        }
    }
}

/// The algorithms a verifier may have, each with the proof kinds it answers with.
pub const ALGORITHMS: &[(&str, &[ResponseProof])] = &[
    ("ed25519", &[ResponseProof::Signature]),
    (webauthn::ES256, &[ResponseProof::Webauthn]),
    (webauthn::ED25519, &[ResponseProof::Webauthn]),
    (eip191::ALGORITHM, &[ResponseProof::Eip191]),
    (git::SSH_ED25519, &[ResponseProof::GitCommit]),
];

/// Whether a key of `algorithm` makes proofs of `kind`. A code needs no key.
pub fn answers_with(algorithm: &str, kind: ResponseProof) -> bool {
    kind == ResponseProof::Code
        || ALGORITHMS
            .iter()
            .any(|(a, kinds)| *a == algorithm && kinds.contains(&kind))
}

/// Check a response proof: `proof` must be what `verifier`'s key makes, over `statement`, for
/// the kind `channel` names. A code needs no key, so a code channel never asks for the verifier;
/// every other kind refuses a verifier the plan does not register as `unknown_verifier`.
pub fn verify(
    verifier: Option<&Verifier>,
    channel: &Channel,
    statement: &Value,
    proof: &str,
) -> Result<(), ProofError> {
    let kind = channel.proof;
    if kind == ResponseProof::Code {
        return if proof == response_code(statement) {
            Ok(())
        } else {
            Err(ProofError::BadCode)
        };
    }
    let verifier = verifier.ok_or(ProofError::UnknownVerifier)?;
    // The key must answer with the channel's kind before any proof is read: a passkey's Ed25519
    // key on a signature channel would otherwise verify a raw signature it was never meant to make.
    if !answers_with(&verifier.algorithm, kind) {
        return Err(ProofError::WrongAlgorithm);
    }
    if kind == ResponseProof::Signature {
        return verify_statement(&verifier.public_key, statement, proof)
            .map_err(ProofError::Signature);
    }
    let bytes = to_canonical(statement).map_err(|_| ProofError::NotCanonical)?;
    let bytes = bytes.as_bytes();
    match kind {
        ResponseProof::Webauthn => {
            let rp = channel
                .relying_party
                .as_ref()
                .ok_or(ProofError::NoRelyingParty)?;
            webauthn::verify(&verifier.algorithm, &verifier.public_key, rp, bytes, proof)
        }
        ResponseProof::Eip191 => eip191::verify(&verifier.public_key, bytes, proof),
        _ => git::verify(&verifier.public_key, bytes, proof),
    }
}

/// The seed of the published, test-only key of `algorithm` for a verifier id:
/// `SHA-256("grand-finale/test-key/v1:" + algorithm + ":" + verifier_id)`. Like the Ed25519 test
/// keys it is valid against no service; the simulator and the fixtures sign with it.
pub fn test_seed(algorithm: &str, verifier_id: &str) -> [u8; 32] {
    Sha256::digest(format!("{TEST_KEY_PREFIX}{algorithm}:{verifier_id}").as_bytes()).into()
}

/// The public key of the test key of `algorithm` for a verifier id, encoded as the plan
/// registers it. `None` for an algorithm this module does not know.
pub fn test_public_key(algorithm: &str, verifier_id: &str) -> Option<String> {
    match algorithm {
        "ed25519" => Some(crate::crypto::test_public_key(verifier_id)),
        webauthn::ES256 | webauthn::ED25519 => webauthn::test_public_key(algorithm, verifier_id),
        eip191::ALGORITHM => Some(eip191::test_address(verifier_id)),
        git::SSH_ED25519 => Some(git::test_public_key(verifier_id)),
        _ => None,
    }
}

/// A proof the test key of `algorithm` for `signer` makes over `statement` on `channel`: what a
/// person's authenticator, wallet or git would send. `None` for a code channel, a `webauthn`
/// channel without a relying party, or an algorithm that does not fit the channel's kind.
pub fn sign_test(
    algorithm: &str,
    signer: &str,
    channel: &Channel,
    statement: &Value,
) -> Option<String> {
    let kind = channel.proof;
    if kind == ResponseProof::Code || !answers_with(algorithm, kind) {
        return None;
    }
    if kind == ResponseProof::Signature {
        let key = crate::crypto::test_signing_key(signer);
        return Some(crate::crypto::sign_statement(&key, statement));
    }
    let bytes = to_canonical(statement).ok()?;
    let bytes = bytes.as_bytes();
    match kind {
        ResponseProof::Webauthn => {
            let rp = channel.relying_party.as_ref()?;
            webauthn::sign_test(algorithm, signer, rp, bytes, webauthn::Flags::VERIFIED)
        }
        ResponseProof::Eip191 => Some(eip191::sign_test(signer, bytes)),
        _ => Some(git::sign_test(signer, bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{ChannelKind, RelyingParty, Role};
    use serde_json::json;

    fn statement() -> Value {
        json!({"type": "gf.confirm/v1", "plan": "p", "plan_digest": "sha256:00", "cycle": 3,
               "purpose": "liveness", "nonce": "ab", "channel": "ch", "verifier": "key.me",
               "expires_at": "2026-01-01T00:00:00Z"})
    }

    fn verifier(algorithm: &str) -> Verifier {
        Verifier {
            id: "key.me".into(),
            label: "me".into(),
            role: Role::Principal,
            algorithm: algorithm.into(),
            public_key: test_public_key(algorithm, "key.me").unwrap(),
            credential_id: None,
        }
    }

    fn channel(kind: ChannelKind, proof: ResponseProof) -> Channel {
        Channel {
            id: "ch".into(),
            label: "ch".into(),
            kind,
            proof,
            carrier: "simulated".into(),
            verifier: None,
            relying_party: (proof == ResponseProof::Webauthn).then(|| RelyingParty {
                id: "example.test".into(),
                origins: vec!["https://example.test".into()],
            }),
        }
    }

    const KINDS: [(&str, ChannelKind, ResponseProof); 6] = [
        ("ed25519", ChannelKind::Email, ResponseProof::Signature),
        (webauthn::ES256, ChannelKind::Page, ResponseProof::Webauthn),
        (
            webauthn::ED25519,
            ChannelKind::Page,
            ResponseProof::Webauthn,
        ),
        (eip191::ALGORITHM, ChannelKind::Chain, ResponseProof::Eip191),
        (git::SSH_ED25519, ChannelKind::Git, ResponseProof::GitCommit),
        ("ed25519", ChannelKind::Sms, ResponseProof::Code),
    ];

    #[test]
    fn every_kind_verifies_its_own_proof_and_refuses_one_over_another_statement() {
        let st = statement();
        for (alg, kind, proof) in KINDS {
            let (v, c) = (verifier(alg), channel(kind, proof));
            let good = if proof == ResponseProof::Code {
                response_code(&st)
            } else {
                sign_test(alg, "key.me", &c, &st).unwrap()
            };
            assert_eq!(verify(Some(&v), &c, &st, &good), Ok(()), "{alg}");
            // Another cycle, another nonce, another purpose, another expiry, another channel,
            // another verifier, another plan: each is another statement, and the proof fails.
            for (field, value) in [
                ("cycle", json!(4)),
                ("nonce", json!("ac")),
                ("purpose", json!("other")),
                ("expires_at", json!("2026-01-02T00:00:00Z")),
                ("channel", json!("other")),
                ("verifier", json!("key.other")),
                ("plan", json!("other")),
                ("plan_digest", json!("sha256:01")),
            ] {
                let mut other = st.clone();
                other[field] = value;
                let err = verify(Some(&v), &c, &other, &good).unwrap_err();
                let want = match proof {
                    ResponseProof::Code => "bad_code",
                    ResponseProof::Webauthn => "webauthn_wrong_challenge",
                    ResponseProof::GitCommit => "commit_wrong_trailer",
                    _ => "signature_mismatch",
                };
                assert_eq!(err.code(), want, "{alg} {field}");
            }
        }
    }

    #[test]
    fn a_proof_made_with_another_key_of_the_same_kind_is_refused() {
        let st = statement();
        for (alg, kind, proof) in KINDS {
            if proof == ResponseProof::Code {
                continue;
            }
            let (v, c) = (verifier(alg), channel(kind, proof));
            let forged = sign_test(alg, "key.attacker", &c, &st).unwrap();
            assert_eq!(
                verify(Some(&v), &c, &st, &forged).unwrap_err().code(),
                "signature_mismatch",
                "{alg}"
            );
        }
    }

    #[test]
    fn a_key_answers_only_with_the_kinds_of_its_algorithm() {
        let st = statement();
        // A passkey cannot answer a signature or a git channel, an address cannot answer a passkey
        // channel, and so on: the pair is refused before any byte of the proof is read.
        for (alg, _, own) in KINDS {
            for (_, kind, proof) in KINDS {
                // The principal's Ed25519 key answers on a signature channel, and a code needs no key.
                let principal = alg == "ed25519" && proof == ResponseProof::Signature;
                if proof == own || proof == ResponseProof::Code || principal {
                    continue;
                }
                let (v, c) = (verifier(alg), channel(kind, proof));
                assert!(!answers_with(alg, proof), "{alg} {proof:?}");
                assert_eq!(
                    verify(Some(&v), &c, &st, "x"),
                    Err(ProofError::WrongAlgorithm)
                );
                assert_eq!(sign_test(alg, "key.me", &c, &st), None);
            }
        }
        assert!(answers_with("anything", ResponseProof::Code));
        assert_eq!(test_public_key("rsa", "key.me"), None);
    }

    #[test]
    fn a_passkeys_ed25519_key_makes_no_plain_signature() {
        // A passkey's key may be an Ed25519 key, and a raw signature by it over the statement
        // verifies as Ed25519. It is refused all the same, before the signature is read: a passkey
        // answers with an assertion on its page, never with a plain signature.
        let st = statement();
        let v = verifier(webauthn::ED25519);
        let key = ed25519_dalek::SigningKey::from_bytes(&test_seed(webauthn::ED25519, "key.me"));
        let raw = crate::crypto::sign_statement(&key, &st);
        assert_eq!(
            crate::crypto::verify_statement(&v.public_key, &st, &raw),
            Ok(())
        );
        let c = channel(ChannelKind::Email, ResponseProof::Signature);
        assert_eq!(
            verify(Some(&v), &c, &st, &raw),
            Err(ProofError::WrongAlgorithm)
        );
    }

    #[test]
    fn the_signature_path_keeps_its_codes() {
        let st = statement();
        let (v, c) = (
            verifier("ed25519"),
            channel(ChannelKind::Email, ResponseProof::Signature),
        );
        assert_eq!(
            verify(Some(&v), &c, &st, "00").unwrap_err().code(),
            "bad_signature_encoding"
        );
        let mut bad = v.clone();
        bad.public_key = "zz".into();
        assert_eq!(
            verify(Some(&bad), &c, &st, "00").unwrap_err().code(),
            "bad_public_key"
        );
    }

    #[test]
    fn a_statement_without_a_canonical_form_is_refused_before_the_proof_is_read() {
        let (v, c) = (
            verifier(eip191::ALGORITHM),
            channel(ChannelKind::Chain, ResponseProof::Eip191),
        );
        let st = json!({"a": 0.5});
        assert_eq!(
            verify(Some(&v), &c, &st, "x"),
            Err(ProofError::NotCanonical)
        );
        assert_eq!(sign_test(eip191::ALGORITHM, "key.me", &c, &st), None);
    }

    #[test]
    fn a_passkey_channel_without_its_relying_party_proves_nothing() {
        let st = statement();
        let v = verifier(webauthn::ES256);
        let mut c = channel(ChannelKind::Page, ResponseProof::Webauthn);
        let good = sign_test(webauthn::ES256, "key.me", &c, &st).unwrap();
        c.relying_party = None;
        assert_eq!(
            verify(Some(&v), &c, &st, &good),
            Err(ProofError::NoRelyingParty)
        );
        assert_eq!(sign_test(webauthn::ES256, "key.me", &c, &st), None);
    }

    #[test]
    fn a_code_needs_no_key_and_every_other_proof_needs_a_registered_one() {
        let st = statement();
        for (alg, kind, proof) in KINDS {
            let c = channel(kind, proof);
            let got = verify(None, &c, &st, &response_code(&st));
            if proof == ResponseProof::Code {
                assert_eq!(got, Ok(()));
            } else {
                assert_eq!(got, Err(ProofError::UnknownVerifier), "{alg}");
            }
        }
    }

    #[test]
    fn every_code_is_distinct_and_named() {
        let all = [
            ProofError::BadCode,
            ProofError::UnknownVerifier,
            ProofError::NotCanonical,
            ProofError::WrongAlgorithm,
            ProofError::BadKey,
            ProofError::TooLarge,
            ProofError::BadEncoding,
            ProofError::NoRelyingParty,
            ProofError::WrongCeremony,
            ProofError::WrongChallenge,
            ProofError::WrongOrigin,
            ProofError::CrossOrigin,
            ProofError::WrongRelyingParty,
            ProofError::UserNotPresent,
            ProofError::UserNotVerified,
            ProofError::BadAuthenticatorData,
            ProofError::HighS,
            ProofError::NotSigned,
            ProofError::WrongNamespace,
            ProofError::NoTrailer,
            ProofError::WrongTrailer,
            ProofError::Mismatch,
        ];
        let codes: std::collections::BTreeSet<_> = all.iter().map(ProofError::code).collect();
        assert_eq!(codes.len(), all.len());
        assert_eq!(
            ProofError::Signature(SigError::NotCanonical).code(),
            "not_canonical"
        );
    }
}
