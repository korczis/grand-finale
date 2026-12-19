//! A passkey's answer: a WebAuthn assertion (W3C Web Authentication Level 3, §7.2 "Verifying an
//! Authentication Assertion") by the credential the plan registers.
//!
//! The page that asks for the assertion passes [`challenge`] to `navigator.credentials.get`:
//! base64url of SHA-256 over the statement's GF-CJ1 bytes. The proof is the three byte strings of
//! the response, each base64url without padding, joined by dots:
//! `authenticatorData.clientDataJSON.signature`.
//!
//! What is checked, in the order of §7.2:
//! - the client data is a `webauthn.get` ceremony;
//! - its challenge is this statement's;
//! - its origin is one the channel lists, and it was not made in a frame of another origin;
//! - the authenticator data is scoped to the channel's RP ID (`rpIdHash`);
//! - the authenticator saw the user present (UP) and verified them (UV);
//! - the backup flags agree (BS only with BE), no attested credential data is present (AT), and
//!   the length matches the extension flag (ED);
//! - the signature over `authenticatorData ‖ SHA-256(clientDataJSON)` is the registered key's:
//!   ES256 (`p256`, DER) or EdDSA (`ed25519-dalek`, strict).
//!
//! The signature counter is not judged here. Synced passkeys always report 0, and noticing a
//! clone needs the last counter, which the host's passkey connector keeps (ADR 0020).

use super::ProofError;
use crate::canonical::{hex, unhex};
use crate::plan::RelyingParty;
use base64ct::{Base64UrlUnpadded, Encoding};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// A passkey with a P-256 key (COSE ES256): its SEC1 uncompressed point, 65 bytes, lowercase hex.
pub const ES256: &str = "webauthn-es256";
/// A passkey with an Ed25519 key (COSE EdDSA): 32 bytes, lowercase hex.
pub const ED25519: &str = "webauthn-ed25519";
/// The longest proof read: authenticator data, client data and signature, base64url.
pub const MAX_PROOF: usize = 16 * 1024;
/// `rpIdHash` (32 bytes), flags (1) and the signature counter (4).
const AUTH_DATA_MIN: usize = 37;

/// The flags of authenticator data (§6.1).
pub struct Flags;

impl Flags {
    pub const USER_PRESENT: u8 = 0x01;
    pub const USER_VERIFIED: u8 = 0x04;
    pub const BACKUP_ELIGIBLE: u8 = 0x08;
    pub const BACKED_UP: u8 = 0x10;
    pub const ATTESTED: u8 = 0x40;
    pub const EXTENSIONS: u8 = 0x80;
    /// What a passkey sets when the person unlocked it: present and verified.
    pub const VERIFIED: u8 = Self::USER_PRESENT | Self::USER_VERIFIED;
}

/// The challenge a page asks the authenticator to sign: base64url (no padding) of SHA-256 over
/// the statement's GF-CJ1 bytes.
pub fn challenge(statement: &[u8]) -> String {
    Base64UrlUnpadded::encode_string(&Sha256::digest(statement))
}

/// The client data fields §7.2 reads. Any other member is ignored, as the specification says.
#[derive(Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    ceremony: String,
    challenge: String,
    origin: String,
    #[serde(rename = "crossOrigin", default)]
    cross_origin: bool,
    #[serde(rename = "topOrigin", default)]
    top_origin: Option<String>,
}

fn decode(part: &str) -> Result<Vec<u8>, ProofError> {
    Base64UrlUnpadded::decode_vec(part).map_err(|_| ProofError::BadEncoding)
}

/// Check that `proof` is the assertion of the passkey `public_key` (of `algorithm`) for
/// `statement`, made on a page of `rp`.
pub fn verify(
    algorithm: &str,
    public_key: &str,
    rp: &RelyingParty,
    statement: &[u8],
    proof: &str,
) -> Result<(), ProofError> {
    if proof.len() > MAX_PROOF {
        return Err(ProofError::TooLarge);
    }
    let parts: Vec<&str> = proof.split('.').collect();
    let [auth, client, signature] = parts.as_slice() else {
        return Err(ProofError::BadEncoding);
    };
    let (auth, client, signature) = (decode(auth)?, decode(client)?, decode(signature)?);
    let data: ClientData = serde_json::from_slice(&client).map_err(|_| ProofError::BadEncoding)?;
    if data.ceremony != "webauthn.get" {
        return Err(ProofError::WrongCeremony);
    }
    if data.challenge != challenge(statement) {
        return Err(ProofError::WrongChallenge);
    }
    if !rp.origins.contains(&data.origin) {
        return Err(ProofError::WrongOrigin);
    }
    if data.cross_origin || data.top_origin.is_some() {
        return Err(ProofError::CrossOrigin);
    }
    if auth.len() < AUTH_DATA_MIN {
        return Err(ProofError::BadAuthenticatorData);
    }
    if auth[..32] != Sha256::digest(rp.id.as_bytes())[..] {
        return Err(ProofError::WrongRelyingParty);
    }
    let flags = auth[32];
    if flags & Flags::USER_PRESENT == 0 {
        return Err(ProofError::UserNotPresent);
    }
    if flags & Flags::USER_VERIFIED == 0 {
        return Err(ProofError::UserNotVerified);
    }
    let backed_up_not_eligible =
        flags & Flags::BACKED_UP != 0 && flags & Flags::BACKUP_ELIGIBLE == 0;
    let length_fits = if flags & Flags::EXTENSIONS == 0 {
        auth.len() == AUTH_DATA_MIN
    } else {
        auth.len() > AUTH_DATA_MIN
    };
    if backed_up_not_eligible || flags & Flags::ATTESTED != 0 || !length_fits {
        return Err(ProofError::BadAuthenticatorData);
    }
    let mut signed = auth;
    signed.extend_from_slice(&Sha256::digest(&client));
    match algorithm {
        ES256 => es256(public_key, &signed, &signature),
        ED25519 => eddsa(public_key, &signed, &signature),
        _ => Err(ProofError::WrongAlgorithm),
    }
}

/// ECDSA P-256 with SHA-256, DER-encoded as authenticators send it. Authenticators do not
/// normalize `s`; either form of a signature is the same signature, so a high `s` is folded to low
/// before checking. Malleating a signature cannot change the statement it answers.
fn es256(public_key: &str, signed: &[u8], signature: &[u8]) -> Result<(), ProofError> {
    use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
    let key = unhex(public_key).ok_or(ProofError::BadKey)?;
    let key = VerifyingKey::from_sec1_bytes(&key).map_err(|_| ProofError::BadKey)?;
    let signature = Signature::from_der(signature).map_err(|_| ProofError::BadEncoding)?;
    let signature = signature.normalize_s().unwrap_or(signature);
    key.verify(signed, &signature)
        .map_err(|_| ProofError::Mismatch)
}

/// EdDSA over Ed25519, strict verification (RFC 8032 with small-order keys refused).
fn eddsa(public_key: &str, signed: &[u8], signature: &[u8]) -> Result<(), ProofError> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let key: [u8; 32] = unhex(public_key)
        .and_then(|b| b.try_into().ok())
        .ok_or(ProofError::BadKey)?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| ProofError::BadKey)?;
    let signature: [u8; 64] = signature.try_into().map_err(|_| ProofError::BadEncoding)?;
    key.verify_strict(signed, &Signature::from_bytes(&signature))
        .map_err(|_| ProofError::Mismatch)
}

/// The published test key (ES256) of a verifier id. A SHA-256 seed is a valid P-256 scalar except
/// with probability about 2^-32; no fixture id is such a seed, and a test would show it.
fn es256_key(verifier_id: &str) -> p256::ecdsa::SigningKey {
    p256::ecdsa::SigningKey::from_bytes(&super::test_seed(ES256, verifier_id).into())
        .expect("the seed of a test id is a P-256 scalar")
}

/// The published test key (EdDSA) of a verifier id.
fn ed25519_key(verifier_id: &str) -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&super::test_seed(ED25519, verifier_id))
}

/// The public key of a passkey test key, as a plan registers it.
pub fn test_public_key(algorithm: &str, verifier_id: &str) -> Option<String> {
    match algorithm {
        ES256 => Some(hex(es256_key(verifier_id)
            .verifying_key()
            .to_encoded_point(false)
            .as_bytes())),
        ED25519 => Some(hex(ed25519_key(verifier_id).verifying_key().as_bytes())),
        _ => None,
    }
}

/// Sign authenticator data and client data with a passkey test key: what an authenticator sends.
fn sign_raw(algorithm: &str, signer: &str, auth: &[u8], client: &[u8]) -> Option<String> {
    let mut signed = auth.to_vec();
    signed.extend_from_slice(&Sha256::digest(client));
    let signature = match algorithm {
        ES256 => {
            use p256::ecdsa::{signature::Signer, Signature};
            let s: Signature = es256_key(signer).sign(&signed);
            s.to_der().as_bytes().to_vec()
        }
        ED25519 => {
            use ed25519_dalek::Signer;
            ed25519_key(signer).sign(&signed).to_bytes().to_vec()
        }
        _ => return None,
    };
    let e = Base64UrlUnpadded::encode_string;
    Some(format!("{}.{}.{}", e(auth), e(client), e(&signature)))
}

/// The assertion a passkey test key makes for `statement` on the first origin of `rp`, with the
/// given authenticator flags and a zero counter (a synced passkey). `None` for a relying party
/// without an origin or an algorithm that is not a passkey's.
pub fn sign_test(
    algorithm: &str,
    signer: &str,
    rp: &RelyingParty,
    statement: &[u8],
    flags: u8,
) -> Option<String> {
    let origin = serde_json::to_string(rp.origins.first()?).expect("a string is JSON");
    let client = format!(
        r#"{{"type":"webauthn.get","challenge":"{}","origin":{origin},"crossOrigin":false}}"#,
        challenge(statement)
    );
    let mut auth = Sha256::digest(rp.id.as_bytes()).to_vec();
    auth.push(flags);
    auth.extend_from_slice(&0u32.to_be_bytes());
    sign_raw(algorithm, signer, &auth, client.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATEMENT: &[u8] = br#"{"cycle":1,"type":"gf.confirm/v1"}"#;

    fn rp() -> RelyingParty {
        RelyingParty {
            id: "example.test".into(),
            origins: vec![
                "https://example.test".into(),
                "https://app.example.test".into(),
            ],
        }
    }

    fn auth(rp_id: &str, flags: u8, tail: &[u8]) -> Vec<u8> {
        let mut a = Sha256::digest(rp_id.as_bytes()).to_vec();
        a.push(flags);
        a.extend_from_slice(&7u32.to_be_bytes());
        a.extend_from_slice(tail);
        a
    }

    fn client(ceremony: &str, challenge: &str, origin: &str, extra: &str) -> Vec<u8> {
        format!(r#"{{"type":"{ceremony}","challenge":"{challenge}","origin":"{origin}"{extra}}}"#)
            .into_bytes()
    }

    fn good_client() -> Vec<u8> {
        client(
            "webauthn.get",
            &challenge(STATEMENT),
            "https://example.test",
            "",
        )
    }

    fn check(algorithm: &str, proof: &str) -> Result<(), ProofError> {
        let key = test_public_key(algorithm, "key.passkey").unwrap();
        verify(algorithm, &key, &rp(), STATEMENT, proof)
    }

    fn made(algorithm: &str, auth: &[u8], client: &[u8]) -> String {
        sign_raw(algorithm, "key.passkey", auth, client).unwrap()
    }

    #[test]
    fn a_passkey_of_either_algorithm_answers_its_statement() {
        for alg in [ES256, ED25519] {
            let proof = sign_test(alg, "key.passkey", &rp(), STATEMENT, Flags::VERIFIED).unwrap();
            assert_eq!(check(alg, &proof), Ok(()), "{alg}");
            // A second listed origin, a backed-up passkey, extension data and a counter: all fine.
            let a = auth(
                "example.test",
                Flags::VERIFIED | Flags::BACKUP_ELIGIBLE | Flags::BACKED_UP | Flags::EXTENSIONS,
                &[0xa0],
            );
            let c = client(
                "webauthn.get",
                &challenge(STATEMENT),
                "https://app.example.test",
                r#","crossOrigin":false,"other_keys_can_be_added_here":"x""#,
            );
            assert_eq!(check(alg, &made(alg, &a, &c)), Ok(()), "{alg}");
        }
    }

    #[test]
    fn the_challenge_is_the_statement_digest_in_base64url() {
        assert_eq!(
            challenge(b"abc"),
            "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0"
        );
    }

    #[test]
    fn each_step_of_the_assertion_refuses_on_its_own() {
        let a = auth("example.test", Flags::VERIFIED, &[]);
        let ch = challenge(STATEMENT);
        let cases: Vec<(Vec<u8>, Vec<u8>, ProofError)> = vec![
            (
                a.clone(),
                client("webauthn.create", &ch, "https://example.test", ""),
                ProofError::WrongCeremony,
            ),
            (
                a.clone(),
                client(
                    "webauthn.get",
                    &challenge(b"other"),
                    "https://example.test",
                    "",
                ),
                ProofError::WrongChallenge,
            ),
            (
                a.clone(),
                client("webauthn.get", &ch, "https://evil.test", ""),
                ProofError::WrongOrigin,
            ),
            (
                a.clone(),
                client(
                    "webauthn.get",
                    &ch,
                    "https://example.test",
                    r#","crossOrigin":true"#,
                ),
                ProofError::CrossOrigin,
            ),
            (
                a.clone(),
                client(
                    "webauthn.get",
                    &ch,
                    "https://example.test",
                    r#","topOrigin":"https://evil.test""#,
                ),
                ProofError::CrossOrigin,
            ),
            (
                a[..36].to_vec(),
                good_client(),
                ProofError::BadAuthenticatorData,
            ),
            (
                auth("evil.test", Flags::VERIFIED, &[]),
                good_client(),
                ProofError::WrongRelyingParty,
            ),
            (
                auth("example.test", Flags::USER_VERIFIED, &[]),
                good_client(),
                ProofError::UserNotPresent,
            ),
            (
                auth("example.test", Flags::USER_PRESENT, &[]),
                good_client(),
                ProofError::UserNotVerified,
            ),
            (
                auth("example.test", Flags::VERIFIED | Flags::BACKED_UP, &[]),
                good_client(),
                ProofError::BadAuthenticatorData,
            ),
            (
                auth("example.test", Flags::VERIFIED | Flags::ATTESTED, &[]),
                good_client(),
                ProofError::BadAuthenticatorData,
            ),
            (
                auth("example.test", Flags::VERIFIED | Flags::EXTENSIONS, &[]),
                good_client(),
                ProofError::BadAuthenticatorData,
            ),
            (
                auth("example.test", Flags::VERIFIED, &[0]),
                good_client(),
                ProofError::BadAuthenticatorData,
            ),
            (
                a.clone(),
                br#"{"type":"webauthn.get"}"#.to_vec(),
                ProofError::BadEncoding,
            ),
            (
                a.clone(),
                br#"{"type":"webauthn.get","challenge":"x","origin":"y","crossOrigin":"no"}"#
                    .to_vec(),
                ProofError::BadEncoding,
            ),
        ];
        for alg in [ES256, ED25519] {
            for (i, (auth, client, want)) in cases.iter().enumerate() {
                assert_eq!(
                    check(alg, &made(alg, auth, client)),
                    Err(want.clone()),
                    "{alg} case {i}"
                );
            }
        }
    }

    #[test]
    fn a_signature_by_another_passkey_or_over_other_bytes_is_refused() {
        for alg in [ES256, ED25519] {
            let other = sign_test(alg, "key.attacker", &rp(), STATEMENT, Flags::VERIFIED).unwrap();
            assert_eq!(check(alg, &other), Err(ProofError::Mismatch), "{alg}");
            // The parts of two assertions do not mix: the signature covers the client data.
            let good = sign_test(alg, "key.passkey", &rp(), STATEMENT, Flags::VERIFIED).unwrap();
            let parts: Vec<&str> = good.split('.').collect();
            let c2 = Base64UrlUnpadded::encode_string(&client(
                "webauthn.get",
                &challenge(STATEMENT),
                "https://app.example.test",
                "",
            ));
            let mixed = format!("{}.{}.{}", parts[0], c2, parts[2]);
            assert_eq!(check(alg, &mixed), Err(ProofError::Mismatch), "{alg}");
        }
    }

    #[test]
    fn a_malformed_proof_or_key_is_named() {
        let good = sign_test(ES256, "key.passkey", &rp(), STATEMENT, Flags::VERIFIED).unwrap();
        let parts: Vec<&str> = good.split('.').collect();
        let (a, c) = (parts[0], parts[1]);
        assert_eq!(
            check(ES256, &"a".repeat(MAX_PROOF + 1)),
            Err(ProofError::TooLarge)
        );
        assert_eq!(
            check(ES256, &format!("{a}.{c}")),
            Err(ProofError::BadEncoding)
        );
        assert_eq!(
            check(ES256, &format!("{good}.x")),
            Err(ProofError::BadEncoding)
        );
        assert_eq!(
            check(ES256, &format!("{a}.{c}.!!")),
            Err(ProofError::BadEncoding)
        );
        assert_eq!(
            check(ES256, &format!("!!.{c}.{}", parts[2])),
            Err(ProofError::BadEncoding)
        );
        assert_eq!(
            check(ES256, &format!("{a}.!!.{}", parts[2])),
            Err(ProofError::BadEncoding)
        );
        // A signature that is no DER for ES256, and no 64 bytes for EdDSA.
        assert_eq!(
            check(ES256, &format!("{a}.{c}.AAAA")),
            Err(ProofError::BadEncoding)
        );
        let ed = sign_test(ED25519, "key.passkey", &rp(), STATEMENT, Flags::VERIFIED).unwrap();
        let ep: Vec<&str> = ed.split('.').collect();
        assert_eq!(
            check(ED25519, &format!("{}.{}.AAAA", ep[0], ep[1])),
            Err(ProofError::BadEncoding)
        );
        // Keys that do not decode: no hex, no point on the curve, no Ed25519 point.
        assert_eq!(
            verify(ES256, "zz", &rp(), STATEMENT, &good),
            Err(ProofError::BadKey)
        );
        assert_eq!(
            verify(
                ES256,
                &format!("04{}", "00".repeat(64)),
                &rp(),
                STATEMENT,
                &good
            ),
            Err(ProofError::BadKey)
        );
        assert_eq!(
            verify(ED25519, "zz", &rp(), STATEMENT, &ed),
            Err(ProofError::BadKey)
        );
        let not_a_point = (0u8..=255)
            .map(|i| [i; 32])
            .find(|k| ed25519_dalek::VerifyingKey::from_bytes(k).is_err())
            .unwrap();
        assert_eq!(
            verify(ED25519, &hex(&not_a_point), &rp(), STATEMENT, &ed),
            Err(ProofError::BadKey)
        );
        // An algorithm that is no passkey's makes and checks nothing.
        assert_eq!(
            verify("rsa", "00", &rp(), STATEMENT, &good),
            Err(ProofError::WrongAlgorithm)
        );
        assert_eq!(test_public_key("rsa", "key.passkey"), None);
        assert_eq!(
            sign_test("rsa", "key.passkey", &rp(), STATEMENT, Flags::VERIFIED),
            None
        );
        let no_origin = RelyingParty {
            id: "example.test".into(),
            origins: vec![],
        };
        assert_eq!(
            sign_test(ES256, "key.passkey", &no_origin, STATEMENT, Flags::VERIFIED),
            None
        );
    }

    /// P-256's order n, big-endian.
    const N: [u8; 32] = [
        0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63,
        0x25, 0x51,
    ];

    /// n - s, byte by byte.
    fn negate(s: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        let mut borrow = 0i16;
        for i in (0..32).rev() {
            let mut d = N[i] as i16 - s[i] as i16 - borrow;
            borrow = i16::from(d < 0);
            if d < 0 {
                d += 256;
            }
            out[i] = d as u8;
        }
        out
    }

    #[test]
    fn an_es256_signature_counts_in_either_form_of_s() {
        use p256::ecdsa::Signature;
        let good = sign_test(ES256, "key.passkey", &rp(), STATEMENT, Flags::VERIFIED).unwrap();
        let parts: Vec<&str> = good.split('.').collect();
        let der = Base64UrlUnpadded::decode_vec(parts[2]).unwrap();
        let sig = Signature::from_der(&der).unwrap();
        let bytes = sig.to_bytes();
        let flipped = Signature::from_scalars(
            *p256::FieldBytes::from_slice(&bytes[..32]),
            p256::FieldBytes::from(negate(&bytes[32..])),
        )
        .unwrap();
        // One of the two forms is high; both are accepted.
        assert!(sig.normalize_s().is_some() != flipped.normalize_s().is_some());
        let other = format!(
            "{}.{}.{}",
            parts[0],
            parts[1],
            Base64UrlUnpadded::encode_string(flipped.to_der().as_bytes())
        );
        assert_eq!(check(ES256, &good), Ok(()));
        assert_eq!(check(ES256, &other), Ok(()));
    }
}
