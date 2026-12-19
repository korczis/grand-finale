//! An Ethereum account's answer: an EIP-191 signed message (version `0x45`, `personal_sign`) by
//! the externally owned account the plan registers by its address.
//!
//! The wallet shows the statement's GF-CJ1 text and signs Keccak-256 over
//! `"\x19Ethereum Signed Message:\n" + len(statement) + statement`. The prefix keeps a message apart
//! from a transaction, and the statement names the plan, its digest, the cycle, the purpose and
//! the nonce, so the signature answers this challenge and nothing else. The proof is the 65-byte
//! signature `r ‖ s ‖ v`, hex with a `0x` prefix, as `personal_sign` returns it.
//!
//! What is checked: `v` is 27, 28, 0 or 1; `s` is in the lower half of the order (EIP-2); the
//! address recovered with `k256` is the registered one. Nothing is read from a chain, so there is no
//! finality to wait for. A contract account (ERC-1271) would need such a read and is not
//! accepted, and an ordinary transaction is no answer.

use super::ProofError;
use crate::canonical::{hex, unhex};
use k256::ecdsa::{RecoveryId, Signature, SigningKey, VerifyingKey};
use sha3::{Digest, Keccak256};

/// A verifier that is an Ethereum address: 20 bytes, lowercase hex, without `0x`.
pub const ALGORITHM: &str = "eip191";
/// `0x` and 65 bytes in hex.
pub const PROOF_LEN: usize = 2 + 2 * 65;

/// The bytes a wallet hashes for `personal_sign` of a statement.
pub fn message(statement: &[u8]) -> Vec<u8> {
    let mut m = format!("\x19Ethereum Signed Message:\n{}", statement.len()).into_bytes();
    m.extend_from_slice(statement);
    m
}

/// The address of a public key: the last 20 bytes of Keccak-256 over its uncompressed point.
pub fn address(key: &VerifyingKey) -> [u8; 20] {
    let point = key.to_encoded_point(false);
    let hash = Keccak256::digest(&point.as_bytes()[1..]);
    let mut a = [0u8; 20];
    a.copy_from_slice(&hash[12..]);
    a
}

/// Check that `proof` is a signature of `statement` by the account `address_hex`.
pub fn verify(address_hex: &str, statement: &[u8], proof: &str) -> Result<(), ProofError> {
    let want: [u8; 20] = unhex(address_hex)
        .and_then(|b| b.try_into().ok())
        .ok_or(ProofError::BadKey)?;
    if proof.len() > PROOF_LEN {
        return Err(ProofError::TooLarge);
    }
    let bytes: [u8; 65] = proof
        .strip_prefix("0x")
        .and_then(unhex)
        .and_then(|b| b.try_into().ok())
        .ok_or(ProofError::BadEncoding)?;
    let parity = match bytes[64] {
        27 | 28 => bytes[64] - 27,
        0 | 1 => bytes[64],
        _ => return Err(ProofError::BadEncoding),
    };
    let signature = Signature::from_slice(&bytes[..64]).map_err(|_| ProofError::BadEncoding)?;
    if signature.normalize_s().is_some() {
        return Err(ProofError::HighS);
    }
    let id = RecoveryId::from_byte(parity).expect("0 and 1 are recovery ids");
    let digest = Keccak256::digest(message(statement));
    let key = VerifyingKey::recover_from_prehash(&digest, &signature, id)
        .map_err(|_| ProofError::Mismatch)?;
    if address(&key) == want {
        Ok(())
    } else {
        Err(ProofError::Mismatch)
    }
}

/// The published test key of a verifier id. A SHA-256 seed is a valid secp256k1 scalar except with
/// probability about 2^-128.
fn key(verifier_id: &str) -> SigningKey {
    SigningKey::from_bytes(&super::test_seed(ALGORITHM, verifier_id).into())
        .expect("the seed of a test id is a secp256k1 scalar")
}

/// The address of a test key, as a plan registers it.
pub fn test_address(verifier_id: &str) -> String {
    hex(&address(key(verifier_id).verifying_key()))
}

/// What a wallet holding the test key of `signer` returns for `personal_sign` of `statement`.
/// `k256` signs with RFC 6979 and a low `s`.
pub fn sign_test(signer: &str, statement: &[u8]) -> String {
    let digest = Keccak256::digest(message(statement));
    let (signature, id) = key(signer)
        .sign_prehash_recoverable(&digest)
        .expect("a 32-byte digest is signed");
    format!("0x{}{:02x}", hex(&signature.to_bytes()), 27 + id.to_byte())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATEMENT: &[u8] = br#"{"cycle":1,"type":"gf.confirm/v1"}"#;

    /// secp256k1's order n, big-endian.
    const N: [u8; 32] = [
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xfe, 0xba, 0xae, 0xdc, 0xe6, 0xaf, 0x48, 0xa0, 0x3b, 0xbf, 0xd2, 0x5e, 0x8c, 0xd0, 0x36,
        0x41, 0x41,
    ];

    #[test]
    fn a_wallet_answers_its_statement_in_either_form_of_v() {
        let address = test_address("key.wallet");
        let proof = sign_test("key.wallet", STATEMENT);
        assert_eq!(proof.len(), PROOF_LEN);
        assert_eq!(verify(&address, STATEMENT, &proof), Ok(()));
        // Some wallets and hardware signers return v as 0 or 1.
        let v = u8::from_str_radix(&proof[130..], 16).unwrap() - 27;
        let raw = format!("{}{v:02x}", &proof[..130]);
        assert_eq!(verify(&address, STATEMENT, &raw), Ok(()));
    }

    #[test]
    fn another_account_another_statement_or_a_flipped_v_is_refused() {
        let address = test_address("key.wallet");
        let attacker = sign_test("key.attacker", STATEMENT);
        assert_eq!(
            verify(&address, STATEMENT, &attacker),
            Err(ProofError::Mismatch)
        );
        let proof = sign_test("key.wallet", STATEMENT);
        assert_eq!(
            verify(&address, b"another statement", &proof),
            Err(ProofError::Mismatch)
        );
        let v = u8::from_str_radix(&proof[130..], 16).unwrap();
        // 27 and 28 swap places: the other recovery id names another key.
        let flipped = format!("{}{:02x}", &proof[..130], 55 - v);
        assert_eq!(
            verify(&address, STATEMENT, &flipped),
            Err(ProofError::Mismatch)
        );
    }

    #[test]
    fn a_high_s_is_refused_though_it_is_the_same_signature() {
        let proof = sign_test("key.wallet", STATEMENT);
        let bytes = unhex(&proof[2..]).unwrap();
        let mut s = [0u8; 32];
        let mut borrow = 0i16;
        for i in (0..32).rev() {
            let mut d = N[i] as i16 - bytes[32 + i] as i16 - borrow;
            borrow = i16::from(d < 0);
            if d < 0 {
                d += 256;
            }
            s[i] = d as u8;
        }
        let v = 55 - bytes[64];
        let high = format!("0x{}{}{v:02x}", hex(&bytes[..32]), hex(&s));
        assert_eq!(
            verify(&test_address("key.wallet"), STATEMENT, &high),
            Err(ProofError::HighS)
        );
    }

    #[test]
    fn a_malformed_proof_or_address_is_named() {
        let address = test_address("key.wallet");
        let proof = sign_test("key.wallet", STATEMENT);
        for (bad, want) in [
            (format!("{proof}0"), ProofError::TooLarge),
            (proof[2..].to_string(), ProofError::BadEncoding),
            (format!("0x{}", "zz".repeat(65)), ProofError::BadEncoding),
            (proof[..PROOF_LEN - 2].to_string(), ProofError::BadEncoding),
            (format!("{}1d", &proof[..130]), ProofError::BadEncoding),
            (format!("0x{}1b", "00".repeat(64)), ProofError::BadEncoding),
        ] {
            assert_eq!(verify(&address, STATEMENT, &bad), Err(want), "{bad}");
        }
        // r = 5 is a valid scalar but no x-coordinate of a point on the curve (5^3 + 7 is no
        // square modulo p): no key can be recovered from it.
        let no_point = format!("0x{}{}1b", "00".repeat(31) + "05", "00".repeat(31) + "01");
        assert_eq!(
            verify(&address, STATEMENT, &no_point),
            Err(ProofError::Mismatch)
        );
        for key in ["zz", "00", &format!("0x{address}")] {
            assert_eq!(
                verify(key, STATEMENT, &proof),
                Err(ProofError::BadKey),
                "{key}"
            );
        }
    }

    #[test]
    fn the_message_is_the_eip191_prefix_with_the_length_in_decimal() {
        assert_eq!(
            message(b"abc"),
            b"\x19Ethereum Signed Message:\n3abc".to_vec()
        );
        assert_eq!(
            message(&[b'x'; 12]),
            [&b"\x19Ethereum Signed Message:\n12"[..], &[b'x'; 12]].concat()
        );
    }
}
