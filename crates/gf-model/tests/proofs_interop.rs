//! Response proofs against independent implementations (I0301, ADR 0020): a commit that git itself
//! signed with an SSH key, passkey assertions that a browser's authenticator made and a message
//! that web3.js signed verify; changing any byte of them, their statement, their page or their key
//! does not.
//!
//! The commit below was made on 2026-12-19 with git 2.56.1 and OpenSSH's `ssh-keygen`, from a
//! throwaway key whose private half was deleted afterwards:
//!
//! ```text
//! ssh-keygen -t ed25519 -N "" -C "" -f key
//! git config gpg.format ssh; git config user.signingkey key.pub
//! GIT_AUTHOR_DATE=2026-12-19T00:00:00Z GIT_COMMITTER_DATE=2026-12-19T00:00:00Z \
//!   git commit --allow-empty -S -m "I answer the challenge" \
//!   --trailer "Grand-Finale-Statement: $(printf '%s' "$STATEMENT" | shasum -a 256 | cut -c1-64)"
//! git verify-commit HEAD    # Good "git" signature ... with ED25519 key
//! git cat-file commit HEAD
//! ```

use base64ct::{Base64UrlUnpadded, Encoding};
use gf_model::canonical::to_canonical;
use gf_model::proofs::{self, eip191, git, webauthn, ProofError};
use gf_model::RelyingParty;

/// The statement, as GF-CJ1 text.
const STATEMENT: &str = r#"{"channel":"ch.git","cycle":3,"expires_at":"2026-12-20T00:00:00Z","nonce":"0123456789abcdef0123456789abcdef","plan":"plan.fixture","plan_digest":"sha256:5b1b0d0e8a0b2f6f0e7c1d2a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e","purpose":"liveness","type":"gf.confirm/v1","verifier":"key.git"}"#;

/// The public key, as `key.pub` holds it without its comment.
const KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIPY+uitk/ZxpGrF9eanxkwq3W+5ADKfW55uCuPU/J4x1";

/// `git cat-file commit HEAD`, byte for byte.
const COMMIT: &str = "tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904\n\
author Grand Finale test <test@example.invalid> 1797638400 +0000\n\
committer Grand Finale test <test@example.invalid> 1797638400 +0000\n\
gpgsig -----BEGIN SSH SIGNATURE-----\n \
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAg9j66K2T9nGkasX15qfGTCrdb7k\n \
AMp9bnm4K49T8njHUAAAADZ2l0AAAAAAAAAAZzaGE1MTIAAABTAAAAC3NzaC1lZDI1NTE5\n \
AAAAQLlxLSe9q3Xcf8rXtL2qxN2Zn2WrMnHeupqVeaD9FAVR9JHWlJ0v6xsNCzx8yG9cYs\n \
bxoUJ9FA6WF3SbJE1x9Qw=\n \
-----END SSH SIGNATURE-----\n\
\n\
I answer the challenge\n\
\n\
Grand-Finale-Statement: 9c5b314611b0aa1837631e55b1e7e33451fad7d3eb948c12e59737bc48d68dfb\n";

fn proof(commit: &str) -> String {
    Base64UrlUnpadded::encode_string(commit.as_bytes())
}

#[test]
fn the_statement_is_already_canonical() {
    let value: serde_json::Value = serde_json::from_str(STATEMENT).unwrap();
    assert_eq!(to_canonical(&value).unwrap(), STATEMENT);
    assert_eq!(
        git::trailer_value(STATEMENT.as_bytes()),
        "9c5b314611b0aa1837631e55b1e7e33451fad7d3eb948c12e59737bc48d68dfb"
    );
}

#[test]
fn a_commit_git_signed_with_an_ssh_key_answers_its_statement() {
    assert_eq!(
        git::verify(KEY, STATEMENT.as_bytes(), &proof(COMMIT)),
        Ok(())
    );
}

#[test]
fn any_change_to_the_commit_its_statement_or_its_key_is_refused() {
    let changed = COMMIT.replace("I answer the challenge", "I answer the challenge!");
    assert_eq!(
        git::verify(KEY, STATEMENT.as_bytes(), &proof(&changed)),
        Err(ProofError::Mismatch)
    );
    let later = COMMIT.replace("1797638400 +0000\ncommitter", "1797638401 +0000\ncommitter");
    assert_eq!(
        git::verify(KEY, STATEMENT.as_bytes(), &proof(&later)),
        Err(ProofError::Mismatch)
    );
    let next_cycle = STATEMENT.replace(r#""cycle":3"#, r#""cycle":4"#);
    assert_eq!(
        git::verify(KEY, next_cycle.as_bytes(), &proof(COMMIT)),
        Err(ProofError::WrongTrailer)
    );
    let other_key = git::test_public_key("key.git");
    assert_eq!(
        git::verify(&other_key, STATEMENT.as_bytes(), &proof(COMMIT)),
        Err(ProofError::Mismatch)
    );
}

/// The statement a passkey answers on the plan's page, as GF-CJ1 text.
const PAGE_STATEMENT: &str = r#"{"channel":"ch.page","cycle":3,"expires_at":"2026-12-20T00:00:00Z","nonce":"0123456789abcdef0123456789abcdef","plan":"plan.fixture","plan_digest":"sha256:5b1b0d0e8a0b2f6f0e7c1d2a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e","purpose":"liveness","type":"gf.confirm/v1","verifier":"key.passkey"}"#;

/// Assertions recorded on 2026-12-19 from Chromium 160.0.8195.19 (Playwright 1.65.2, headless
/// shell) through the DevTools WebAuthn domain: a virtual CTAP2 platform authenticator with user
/// verification registered a credential for RP ID `localhost` with `navigator.credentials.create`,
/// then `navigator.credentials.get` signed with the challenge [`webauthn::challenge`] of
/// [`PAGE_STATEMENT`]. The key is the credential's `getPublicKey()`, the point without its SPKI
/// header; the private key never left the browser, and closing it discarded the key. Each tuple
/// is the algorithm, the public key, the page's origin and the proof
/// `authenticatorData.clientDataJSON.signature`. Chromium adds a member of its own to the
/// Ed25519 client data, which the verifier ignores, as WebAuthn §5.8.1 tells it to.
const ASSERTIONS: [(&str, &str, &str, &str); 2] = [
    (
        webauthn::ES256,
        "04dc49fdc2db1579554d5d1aa385589e2a415d2fa080eb97a54914d69e6551d00c3858568dfc524f0b6617a404f764054f72afec952ea443b6164664b9eda4b23b",
        "http://localhost:59096",
        "SZYN5YgOjGh0NBcPZHZgW4_krrmihjLHmVzzuoMdl2MFAAAAAg.eyJ0eXBlIjoid2ViYXV0aG4uZ2V0IiwiY2hhb\
GxlbmdlIjoibndfMXVrRS00ZzEydURzZkpjOTBCTVg4elJGcndFV1VHZlVoV0RmSEsxYyIsIm9yaWdpbiI6Imh0d\
HA6Ly9sb2NhbGhvc3Q6NTkwOTYiLCJjcm9zc09yaWdpbiI6ZmFsc2V9.MEUCIB0QPSMPz1oNabxoKqP72Qf_avjK\
U5SaiBZTvZLPwpVfAiEA--xanPprTjXGC9M3LSLWNAp0sMdjkQYJwRXqaGBhIHc",
    ),
    (
        webauthn::ED25519,
        "7759e7dd4322fb5920d1e14cd735d8341cbc7cf396254a3c080b09b32e552798",
        "http://localhost:59111",
        "SZYN5YgOjGh0NBcPZHZgW4_krrmihjLHmVzzuoMdl2MFAAAAAg.eyJ0eXBlIjoid2ViYXV0aG4uZ2V0IiwiY2hhb\
GxlbmdlIjoibndfMXVrRS00ZzEydURzZkpjOTBCTVg4elJGcndFV1VHZlVoV0RmSEsxYyIsIm9yaWdpbiI6Imh0d\
HA6Ly9sb2NhbGhvc3Q6NTkxMTEiLCJjcm9zc09yaWdpbiI6ZmFsc2UsIm90aGVyX2tleXNfY2FuX2JlX2FkZGVkX\
2hlcmUiOiJkbyBub3QgY29tcGFyZSBjbGllbnREYXRhSlNPTiBhZ2FpbnN0IGEgdGVtcGxhdGUuIFNlZSBodHRwc\
zovL2dvby5nbC95YWJQZXgifQ.LOzRb2zV-iQ3cmLWShERy42ff0hFD6Cc_dqjqupZqP5QCy-lxI_pxDgK3H3Afb\
YZK-kXHvXm3oz6LbtKNT0tAw",
    ),
];

fn page(origin: &str) -> RelyingParty {
    RelyingParty {
        id: "localhost".into(),
        origins: vec![origin.into()],
    }
}

#[test]
fn a_passkey_assertion_made_by_a_browser_answers_its_statement() {
    let value: serde_json::Value = serde_json::from_str(PAGE_STATEMENT).unwrap();
    assert_eq!(to_canonical(&value).unwrap(), PAGE_STATEMENT);
    assert_eq!(
        webauthn::challenge(PAGE_STATEMENT.as_bytes()),
        "nw_1ukE-4g12uDsfJc90BMX8zRFrwEWUGfUhWDfHK1c"
    );
    for (alg, key, origin, proof) in ASSERTIONS {
        let st = PAGE_STATEMENT.as_bytes();
        assert_eq!(
            webauthn::verify(alg, key, &page(origin), st, proof),
            Ok(()),
            "{alg}"
        );
    }
}

#[test]
fn any_change_to_the_assertion_its_statement_its_page_or_its_key_is_refused() {
    let next_cycle = PAGE_STATEMENT.replace(r#""cycle":3"#, r#""cycle":4"#);
    for (alg, key, origin, proof) in ASSERTIONS {
        let st = PAGE_STATEMENT.as_bytes();
        let answer = |key: &str, rp: &RelyingParty, st: &[u8], proof: &str| {
            webauthn::verify(alg, key, rp, st, proof)
        };
        assert_eq!(
            answer(key, &page(origin), next_cycle.as_bytes(), proof),
            Err(ProofError::WrongChallenge),
            "{alg}"
        );
        assert_eq!(
            answer(key, &page("https://localhost"), st, proof),
            Err(ProofError::WrongOrigin),
            "{alg}"
        );
        let elsewhere = RelyingParty {
            id: "example.org".into(),
            origins: vec![origin.into()],
        };
        assert_eq!(
            answer(key, &elsewhere, st, proof),
            Err(ProofError::WrongRelyingParty),
            "{alg}"
        );
        let other = proofs::test_public_key(alg, "key.passkey").unwrap();
        assert_eq!(
            answer(&other, &page(origin), st, proof),
            Err(ProofError::Mismatch),
            "{alg}"
        );
        // One bit of the signature counter, which the signature covers.
        let (auth, rest) = proof.split_once('.').unwrap();
        let mut bytes = Base64UrlUnpadded::decode_vec(auth).unwrap();
        bytes[36] ^= 1;
        let counted = format!("{}.{rest}", Base64UrlUnpadded::encode_string(&bytes));
        assert_eq!(
            answer(key, &page(origin), st, &counted),
            Err(ProofError::Mismatch),
            "{alg}"
        );
    }
}

/// The example of `web3.eth.accounts.sign` in the web3.js 1.10.0 documentation
/// (`web3-eth-accounts.html`, section "sign"): the message `Some data`, signed `r ‖ s ‖ v` with
/// the values the page lists, and the address the same page's examples give for that published
/// example key. The key is no account's; only its address and signature are here.
const WEB3_ADDRESS: &str = "2c7536e3605d9c16a7a3d7b1898e529396a65c23";
const WEB3_SIGNATURE: &str = "0x\
b91467e570a6466aa9e9876cbcd013baba02900b8979d43fe208a4a4f339f5fd\
6007e74cd82e037b800186422fc2da167c747ef045e5d18a5f5d4300f8e1a029\
1c";

#[test]
fn a_message_web3js_signed_recovers_its_address() {
    assert_eq!(
        eip191::verify(WEB3_ADDRESS, b"Some data", WEB3_SIGNATURE),
        Ok(())
    );
    assert_eq!(
        eip191::verify(WEB3_ADDRESS, b"Some data!", WEB3_SIGNATURE),
        Err(ProofError::Mismatch)
    );
    let other = eip191::test_address("key.wallet");
    assert_eq!(
        eip191::verify(&other, b"Some data", WEB3_SIGNATURE),
        Err(ProofError::Mismatch)
    );
}
