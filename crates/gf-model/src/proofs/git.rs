//! A git commit's answer: a commit signed with the SSH key the person signs commits with
//! (`gpg.format = ssh`), carrying the statement's digest in a trailer.
//!
//! The person commits with `git commit -S --trailer "Grand-Finale-Statement: <digest>"`. The
//! digest is [`trailer_value`]: SHA-256 over the statement's GF-CJ1 bytes, lowercase hex. The proof
//! is the raw commit object (`git cat-file commit <id>`), base64url without padding.
//!
//! It proves itself when two things hold:
//! - the commit's own signature, the one `git verify-commit` checks, is the registered key's
//!   SSHSIG in the `git` namespace over the payload git signs;
//! - the trailer, in the message's last paragraph, names this statement, once.
//!
//! An ordinary commit without the trailer proves nothing. Neither does a commit signed by another
//! key (a forge's web-flow key, a bot's), nor one that carries another statement's trailer, however
//! it was pushed: a force-push or a replayed history brings no new signature over a new statement.

use super::ProofError;
use crate::canonical::hex;
use base64ct::{Base64UrlUnpadded, Encoding};
use sha2::{Digest, Sha256};
use ssh_key::private::Ed25519Keypair;
use ssh_key::{Algorithm, HashAlg, LineEnding, PrivateKey, PublicKey, SshSig};

/// A verifier that is an SSH Ed25519 key: its OpenSSH public key line, without a comment.
pub const SSH_ED25519: &str = "ssh-ed25519";
/// The trailer key the commit message carries.
pub const TRAILER: &str = "Grand-Finale-Statement";
/// The SSHSIG namespace git signs commits in.
pub const NAMESPACE: &str = "git";
/// The longest proof read, base64url.
pub const MAX_PROOF: usize = 64 * 1024;
/// The id of the empty tree, which the test commits point at.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// The trailer value for a statement: SHA-256 over its GF-CJ1 bytes, lowercase hex.
pub fn trailer_value(statement: &[u8]) -> String {
    hex(&Sha256::digest(statement))
}

/// A signed commit, split.
#[derive(Debug, PartialEq, Eq)]
pub struct Signed {
    /// The bytes git signs: the commit without its signature headers.
    pub payload: Vec<u8>,
    /// The signature the `gpgsig` header carries, its continuation lines unfolded.
    pub signature: Vec<u8>,
}

/// Split a commit object as git does for a SHA-1 repository (`parse_buffer_signed_by_header` in
/// git's `commit.c`). The `gpgsig` header and its continuation lines (each starting with a space)
/// are the signature. They and the other signature header git knows, `gpgsig-sha256`, are left out
/// of the payload, each matched by its whole name and the space after it, as git matches them: any
/// other header, `gpgsigx` too, stays in the payload, so a header added after signing breaks the
/// signature here as it does for `git verify-commit`. Everything from the blank line that ends the
/// headers is payload. `None` for an object that is no commit (a commit starts with its `tree`
/// header; a signed tag does not) or that carries no signature.
pub fn split(commit: &[u8]) -> Option<Signed> {
    const HEADER: &[u8] = b"gpgsig";
    const OTHER: &[u8] = b"gpgsig-sha256 ";
    if !commit.starts_with(b"tree ") {
        return None;
    }
    let (mut payload, mut signature) = (Vec::new(), Vec::new());
    let (mut in_signature, mut other) = (false, false);
    let mut line = 0;
    while line < commit.len() {
        let mut next = commit[line..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(commit.len(), |i| line + i + 1);
        let text = &commit[line..next];
        let start = if in_signature && text.first() == Some(&b' ') {
            Some(line + 1)
        } else if text.starts_with(HEADER) && text.get(HEADER.len()) == Some(&b' ') {
            other = false;
            Some(line + HEADER.len() + 1)
        } else {
            if text.starts_with(OTHER) {
                other = true;
            } else if other && text.first() != Some(&b' ') {
                other = false;
            }
            None
        };
        match start {
            Some(start) => {
                signature.extend_from_slice(&commit[start..next]);
                in_signature = true;
            }
            None => {
                if text.first() == Some(&b'\n') {
                    next = commit.len();
                }
                if !other {
                    payload.extend_from_slice(&commit[line..next]);
                }
                in_signature = false;
            }
        }
        line = next;
    }
    (!signature.is_empty()).then_some(Signed { payload, signature })
}

/// The trailer must stand once in the last paragraph of the message and name this statement.
fn trailer(payload: &[u8], want: &str) -> Result<(), ProofError> {
    let body = payload
        .windows(2)
        .position(|w| w == b"\n\n")
        .map_or(&[][..], |i| &payload[i + 2..]);
    let end = body.iter().rposition(|&b| b != b'\n').map_or(0, |i| i + 1);
    let body = &body[..end];
    let last = body
        .windows(2)
        .rposition(|w| w == b"\n\n")
        .map_or(body, |i| &body[i + 2..]);
    let prefix = format!("{TRAILER}: ");
    let values: Vec<&[u8]> = last
        .split(|&b| b == b'\n')
        .filter_map(|l| l.strip_prefix(prefix.as_bytes()))
        .collect();
    match values.as_slice() {
        [] => Err(ProofError::NoTrailer),
        [v] if *v == want.as_bytes() => Ok(()),
        _ => Err(ProofError::WrongTrailer),
    }
}

/// Check that `proof` is a commit signed by the SSH key `public_key` whose trailer names
/// `statement`.
pub fn verify(public_key: &str, statement: &[u8], proof: &str) -> Result<(), ProofError> {
    let key = PublicKey::from_openssh(public_key).map_err(|_| ProofError::BadKey)?;
    if key.algorithm() != Algorithm::Ed25519 {
        return Err(ProofError::BadKey);
    }
    if proof.len() > MAX_PROOF {
        return Err(ProofError::TooLarge);
    }
    let commit = Base64UrlUnpadded::decode_vec(proof).map_err(|_| ProofError::BadEncoding)?;
    let signed = split(&commit).ok_or(ProofError::NotSigned)?;
    let signature = SshSig::from_pem(&signed.signature).map_err(|_| ProofError::BadEncoding)?;
    match key.verify(NAMESPACE, &signed.payload, &signature) {
        Ok(()) => {}
        Err(ssh_key::Error::Namespace) => return Err(ProofError::WrongNamespace),
        Err(_) => return Err(ProofError::Mismatch),
    }
    trailer(&signed.payload, &trailer_value(statement))
}

/// The published test key of a verifier id.
fn key(verifier_id: &str) -> PrivateKey {
    PrivateKey::from(Ed25519Keypair::from_seed(&super::test_seed(
        SSH_ED25519,
        verifier_id,
    )))
}

/// The OpenSSH line of a test key, as a plan registers it.
pub fn test_public_key(verifier_id: &str) -> String {
    key(verifier_id)
        .public_key()
        .to_openssh()
        .expect("an Ed25519 key has an OpenSSH line")
}

/// Sign a commit payload with the test key of `signer` in `namespace` and put the signature in a
/// `gpgsig` header after the last header line, as `git commit -S` does.
fn signed_commit(signer: &str, namespace: &str, payload: &str) -> Vec<u8> {
    let pem = key(signer)
        .sign(namespace, HashAlg::Sha512, payload.as_bytes())
        .and_then(|s| s.to_pem(LineEnding::LF))
        .expect("an Ed25519 test key signs");
    let (headers, message) = payload.split_once("\n\n").expect("a commit has a message");
    format!(
        "{headers}\ngpgsig {}\n\n{message}",
        pem.trim_end().replace('\n', "\n ")
    )
    .into_bytes()
}

/// A commit payload of the test author whose message carries `trailer`.
fn test_payload(trailer_line: &str) -> String {
    let who = "Grand Finale test <test@example.invalid> 0 +0000";
    format!("tree {EMPTY_TREE}\nauthor {who}\ncommitter {who}\n\nI answer the challenge\n\n{trailer_line}\n")
}

/// The commit a person holding the test key of `signer` pushes to answer `statement`.
pub fn sign_test(signer: &str, statement: &[u8]) -> String {
    let line = format!("{TRAILER}: {}", trailer_value(statement));
    Base64UrlUnpadded::encode_string(&signed_commit(signer, NAMESPACE, &test_payload(&line)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATEMENT: &[u8] = br#"{"cycle":1,"type":"gf.confirm/v1"}"#;

    fn check(proof: &str) -> Result<(), ProofError> {
        verify(&test_public_key("key.git"), STATEMENT, proof)
    }

    fn commit(signer: &str, namespace: &str, payload: &str) -> String {
        Base64UrlUnpadded::encode_string(&signed_commit(signer, namespace, payload))
    }

    fn line() -> String {
        format!("{TRAILER}: {}", trailer_value(STATEMENT))
    }

    #[test]
    fn a_signed_commit_with_the_trailer_answers_its_statement() {
        assert_eq!(check(&sign_test("key.git", STATEMENT)), Ok(()));
        // Other trailers beside it are fine.
        let p = test_payload(&format!(
            "Signed-off-by: Test <t@example.invalid>\n{}",
            line()
        ));
        assert_eq!(check(&commit("key.git", NAMESPACE, &p)), Ok(()));
        assert!(test_public_key("key.git").starts_with("ssh-ed25519 AAAA"));
        assert!(
            !test_public_key("key.git").trim_end().contains(' ') || {
                // The line is the algorithm and the key, nothing after them.
                test_public_key("key.git").split(' ').count() == 2
            }
        );
    }

    #[test]
    fn a_header_added_after_signing_breaks_the_signature() {
        // Only `gpgsig` and `gpgsig-sha256` are signature headers, each by its whole name and the
        // space after it, as git reads them. Any other header, `gpgsigx` too, is payload, and git
        // verify-commit refuses a commit that gained one after it was signed: so is it here.
        let signed = Base64UrlUnpadded::decode_vec(&sign_test("key.git", STATEMENT)).unwrap();
        let at = signed.iter().position(|&b| b == b'\n').unwrap() + 1;
        let with = |header: &str| {
            let mut changed = signed[..at].to_vec();
            changed.extend_from_slice(header.as_bytes());
            changed.extend_from_slice(&signed[at..]);
            Base64UrlUnpadded::encode_string(&changed)
        };
        for header in ["gpgsigx extra\n more\n", "gpgsig-sha2560 x\n", "gpgsi x\n"] {
            assert_eq!(check(&with(header)), Err(ProofError::Mismatch), "{header}");
        }
        // The other signature header git knows is left out, so it may stand beside the signature.
        assert_eq!(check(&with("gpgsig-sha256 x\n y\n")), Ok(()));
    }

    #[test]
    fn a_commit_that_is_no_answer_is_refused_with_its_reason() {
        // Signed by another key: a forge's web-flow key, a bot, an attacker.
        assert_eq!(
            check(&sign_test("key.bot", STATEMENT)),
            Err(ProofError::Mismatch)
        );
        // Signed by the person, but as a file signature, not a commit's.
        let p = test_payload(&line());
        assert_eq!(
            check(&commit("key.git", "file", &p)),
            Err(ProofError::WrongNamespace)
        );
        // An ordinary signed commit: no trailer.
        let plain = test_payload("Signed-off-by: Test <t@example.invalid>");
        assert_eq!(
            check(&commit("key.git", NAMESPACE, &plain)),
            Err(ProofError::NoTrailer)
        );
        // The trailer is not in the last paragraph.
        let buried = test_payload(&format!("{}\n\nA note after it", line()));
        assert_eq!(
            check(&commit("key.git", NAMESPACE, &buried)),
            Err(ProofError::NoTrailer)
        );
        // Another statement's trailer: a replayed answer.
        assert_eq!(
            verify(
                &test_public_key("key.git"),
                b"another",
                &sign_test("key.git", STATEMENT)
            ),
            Err(ProofError::WrongTrailer)
        );
        // Two trailers, even one of them right.
        let two = test_payload(&format!("{}\n{TRAILER}: {}", line(), trailer_value(b"x")));
        assert_eq!(
            check(&commit("key.git", NAMESPACE, &two)),
            Err(ProofError::WrongTrailer)
        );
        // An unsigned commit.
        let unsigned = Base64UrlUnpadded::encode_string(test_payload(&line()).as_bytes());
        assert_eq!(check(&unsigned), Err(ProofError::NotSigned));
        // A commit changed after it was signed.
        let good = Base64UrlUnpadded::decode_vec(&sign_test("key.git", STATEMENT)).unwrap();
        let changed = String::from_utf8(good)
            .unwrap()
            .replace("I answer the challenge", "I answer another challenge");
        assert_eq!(
            check(&Base64UrlUnpadded::encode_string(changed.as_bytes())),
            Err(ProofError::Mismatch)
        );
    }

    #[test]
    fn a_malformed_proof_or_key_is_named() {
        let good = sign_test("key.git", STATEMENT);
        assert_eq!(check(&"A".repeat(MAX_PROOF + 1)), Err(ProofError::TooLarge));
        assert_eq!(check("!!"), Err(ProofError::BadEncoding));
        // A signature header that holds no SSH signature (an OpenPGP one, or garbage).
        let pgp =
            "tree x\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n -----END PGP SIGNATURE-----\n\nm\n";
        assert_eq!(
            check(&Base64UrlUnpadded::encode_string(pgp.as_bytes())),
            Err(ProofError::BadEncoding)
        );
        for key in ["", "ssh-ed25519", "ssh-ed25519 !!", "not a key at all"] {
            assert_eq!(
                verify(key, STATEMENT, &good),
                Err(ProofError::BadKey),
                "{key}"
            );
        }
        // A well-formed key of another algorithm: an RSA public key made by `ssh-keygen -t rsa`
        // for this test, its private half discarded.
        let rsa = "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABAQDuQokdSGZdVbiS/Nif8fB8C9YKZE3sBXYWty8NW0wproy203jiHlNzzm+e7/zOQ2MmMNcru9/MhQU5WJaXBoHK5zOuWG1fRrx8iWq+bC/XABslveH2gFsEg53EGYr01F0IHild57KyN42B1ZD3T0wjNoHsl0N+yB3ysZhC8bWd+9bf2sv/8UIZgwAy1xxW9cOHMWqGsW9uu4HiqAmCIdXN0glsJMV2mtCWXgOwv3USYQzl4oCeJ8RRqQXsYENuC4zJkIXOSNwS6fB1kNIDbjDqTYeWX0s2dJ3lJEy5dH5rra0rwsdr5ePKrg5I2uRDUqxU3sC4+qmW5F+BtgjjOW6h";
        assert_eq!(verify(rsa, STATEMENT, &good), Err(ProofError::BadKey));
    }

    #[test]
    fn the_payload_is_what_git_signs() {
        // Headers before and after the signature, another signature header with its continuation
        // lines, and a message that itself contains "gpgsig" and indented lines.
        let commit = b"tree t\nparent p\ngpgsig-sha256 -----BEGIN X-----\n other\n -----END X-----\nauthor a\ngpgsig -----BEGIN SSH SIGNATURE-----\n abc\n -----END SSH SIGNATURE-----\ncommitter c\n\nmessage\ngpgsig in the message\n indented\n";
        let s = split(commit).unwrap();
        assert_eq!(
            s.payload,
            b"tree t\nparent p\nauthor a\ncommitter c\n\nmessage\ngpgsig in the message\n indented\n"
        );
        assert_eq!(
            s.signature,
            b"-----BEGIN SSH SIGNATURE-----\nabc\n-----END SSH SIGNATURE-----\n"
        );
        // No newline at the end, and no signature at all.
        assert_eq!(split(b"tree t\n\nm"), None);
        let s = split(b"tree t\ngpgsig x\n y").unwrap();
        assert_eq!(
            (s.payload, s.signature),
            (b"tree t\n".to_vec(), b"x\ny".to_vec())
        );
        // An object that is no commit, a signed tag among them, answers nothing.
        assert_eq!(split(b"object o\ntype commit\ngpgsig x\n y\n\nm"), None);
        assert_eq!(split(b""), None);
        // An empty message: no trailer can stand in it.
        assert_eq!(trailer(b"tree t\n", "x"), Err(ProofError::NoTrailer));
        assert_eq!(trailer(b"tree t\n\n\n\n", "x"), Err(ProofError::NoTrailer));
    }

    #[test]
    fn the_trailer_value_is_the_statement_digest() {
        assert_eq!(
            trailer_value(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
