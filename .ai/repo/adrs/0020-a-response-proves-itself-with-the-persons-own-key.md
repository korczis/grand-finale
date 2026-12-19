---
schema: adr/v1
id: adr-0020
kind: adr
title: "A response proves itself with a key the person already uses"
status: proposed
date: 2026-12-19
tags:
  - engine
  - connectors
  - crypto
provenance:
  origin: authored
---

# 20. A response proves itself with a key the person already uses

- **Status:** proposed, until its independent review.
  - Written for I0301 (response proofs, milestone M020) on the owner's order of 2026-12-19:
    "Grand Finale — dokončení všech konektorů" and "vezmi si kryptografické konektory".
  - It builds on the connector contract (ADR 0018) and leaves every existing plan's meaning
    unchanged.
- **Date:** 2026-12-19
- **Scope:**
  - `crates/gf-model`: the plan types, the `proofs` module, validation and the response statement;
  - `crates/gf-engine`: the evaluator's response check and the simulator's test proofs;
  - `formal/`: the Lean model of the response check;
  - the plan issues I0301, I0312 (git-signed-commit), I0313 (passkey-webauthn),
    I0314 (pgp-signed-challenge) and I0315 (blockchain-signed-message).
- **Slices:**
  - **A (I0301, this change):** passkeys, Ethereum messages and SSH-signed git commits, verified
    by the engine.
  - **B (I0314):** OpenPGP.
  - **The connectors (I0312, I0313, I0315):** they carry the proofs in from their providers.

## Context

A plan knows two ways a deliberate response proves itself (`ResponseProof`):

- **a code** derived from the fresh challenge, typed back on a code channel;
- **an Ed25519 signature** over the GF-CJ1 response statement, by the key of the plan's principal.

Four catalog connectors promise the person a proof made with a key they already hold:

- **a passkey** (WebAuthn);
- **an OpenPGP signature** of the challenge;
- **an Ethereum `personal_sign` message**;
- **a git commit** signed with the key they sign commits with.

ADR 0018 lists three of them as pending on this issue. Its git connector carries an Ed25519
signature in a commit trailer, which is not the signature git itself verifies.

## Decision

1. **Three added proof kinds now: `webauthn`, `eip191` and `git_commit`.** `openpgp` follows in
   slice B (I0314).
   - Existing values keep their meaning. No field of an existing plan, evidence or trace changes,
     so their canonical bytes and digests stay the same (`crates/gf-engine/tests/fixtures.rs`
     pins them).
   - An engine that does not know an added kind fails closed: it refuses the plan as unreadable
     and never treats the reply as valid.

2. **One statement, whatever the scheme.** Every proof binds the same GF-CJ1 response statement:
   `gf.confirm/v1`, plan, plan digest, cycle, purpose, nonce, channel, verifier and expiry. The
   scheme changes only how the person's key signs it.

   | Kind | What the key signs | Checked (`crates/gf-model/src/proofs/`) |
   |---|---|---|
   | `webauthn` | The authenticator data and the hash of the client data whose `challenge` is base64url(SHA-256(statement)) | The W3C WebAuthn Level 3 §7.2 assertion steps. The ceremony is `webauthn.get`. The challenge is this statement's. The origin is one the channel lists, not in a frame of another origin. `rpIdHash` is SHA-256 of the channel's RP ID. The user-present and user-verified flags are set, and the backup flags agree. The ES256 or EdDSA signature is the registered key's. |
   | `eip191` | `"\x19Ethereum Signed Message:\n" + len + statement` (EIP-191 version 0x45, `personal_sign`) | `v` is 27, 28, 0 or 1. `s` is in the lower half of the curve order (EIP-2). The address recovered with Keccak-256 and secp256k1 is the registered one. |
   | `git_commit` | The commit object without its `gpgsig` header, as `git verify-commit` checks it | The SSH signature (SSHSIG, namespace `git`) is the registered `ssh-ed25519` key's. The message's last paragraph carries the trailer `Grand-Finale-Statement: <SHA-256 of the statement, lowercase hex>` exactly once. |

   A routine commit, a heartbeat, a push notification shown on screen, a scanned link and an
   ordinary blockchain transaction carry no proof. They stay `Activity` or `LinkFetch`.

   The parents of a commit and its dates are not read. The trailer binds the cycle and the nonce,
   so a force-push or a replayed history brings no new signature over a new statement.

   No chain is read, so finality and reorganisations do not arise. A contract account (ERC-1271)
   would need such a read and is not accepted.

3. **Registered keys** (`Verifier.algorithm`), each with exactly one accepted spelling.
   - With one spelling per key, the same key cannot be registered twice under two spellings and
     slip past `shared_key`. Any other spelling is `bad_public_key`.
   - `ed25519` is unchanged: 32 bytes, 64 lowercase hex digits.
   - `webauthn-es256`: the SEC1 uncompressed P-256 point, 65 bytes, 130 lowercase hex digits. It is
     a point on the curve, read at registration from the credential's `getPublicKey()` SPKI.
   - `webauthn-ed25519`: 32 bytes, 64 lowercase hex digits.
   - A passkey also names its `credential_id`: base64url without padding, 16 to 1023 bytes. Only a
     passkey has one (`no_credential_id`, `credential_id_not_passkey`, `bad_credential_id`).
   - `eip191`: the 20-byte address, 40 lowercase hex digits, without `0x`.
   - `ssh-ed25519`: the OpenSSH line `ssh-ed25519 <base64>`, without a comment, exactly as OpenSSH
     writes it. Other SSH key types are refused.
   - Any other algorithm is `bad_algorithm`.

4. **Who answers on a channel.**
   - A channel may name the verifier that answers on it (`Channel.verifier`). Without that field it
     is the principal's verifier, as before (`Plan::answering`).
   - That verifier has role `principal` (`response_key_role`) and is a key of the plan
     (`bad_channel_verifier`).
   - The plan's principal verifier stays `ed25519` (`principal_key_not_ed25519`).
   - A key of another algorithm is a response credential: it answers challenges on the channels
     that name it and nothing else. It signs no cancellation, revision, attestation or
     acknowledgment, because those checks use the principal's Ed25519 key or the keys of friends
     and coordinators.
   - A stolen passkey can postpone a release by answering. It cannot cancel or rewrite the plan.
   - Its answer counts inside the window only. After the window a valid answer made with a
     response key is refused as `response_key_cannot_stand_down`, while the principal's own
     Ed25519 key or code still stands the cycle down there (`late_confirmation`), because a stand-down
     of a running cycle is a cancellation. Lean: `standDown_response_needs_principal`.
   - A code channel names no verifier (`code_channel_names_verifier`): a code proves no key, so a
     reply would name a key that proved nothing, and revoking that key would stop nothing.
   - A reply that names any other key is refused as `not_principal`, before its proof is read.

5. **Pairs the validator accepts.**
   - A key's proof kind and the channel's kind must agree (`proof_kind_mismatch`):
     - `code` fits any channel kind and needs no key;
     - `signature` fits any channel kind;
     - `webauthn` needs the new channel kind `page` (the plan's own page);
     - `eip191` needs `chain`;
     - `git_commit` needs `git`.
   - The answering key must make the channel's proof (`proof_key_mismatch`):
     - `signature` needs `ed25519`;
     - `webauthn` needs `webauthn-es256` or `webauthn-ed25519`;
     - `eip191` needs `eip191`;
     - `git_commit` needs `ssh-ed25519`.
   - A `webauthn` channel states its relying party (`no_relying_party`), and only such a channel
     does (`relying_party_not_passkey`).
     - Its `id` is a lowercase domain (`bad_rp_id`).
     - It lists 1 to 8 origins (`bad_origins`), each `https://host[:port]` with the host equal to
       the RP ID or under it.
     - `http` is accepted only for `localhost` (`bad_origin`).

6. **The evaluator checks, the connector carries** (ADR 0018 §6).
   - Every proof is verified in `gf-engine`'s response check through `proofs::verify`, so the CLI,
     the browser, the host, the API and MCP decide the same way.
   - A connector only lifts the proof out of the provider's envelope: an assertion posted to the
     plan's page, a wallet's signature, a push event's commit.
   - A proof string is untrusted data, bounded before it is decoded:
     - a WebAuthn proof at 16 KiB;
     - a commit at 64 KiB;
     - an EIP-191 signature at its fixed 65 bytes.
   - Every refusal has its own code, which the trace carries as `evidence.rejected.<code>`.

7. **Established libraries only.** All are pure Rust under `Apache-2.0 OR MIT` (read from each
   crate's manifest):
   - `p256` 0.13.2 for ES256, and the existing `ed25519-dalek` 2 for EdDSA;
   - `k256` 0.13.4 with `sha3` 0.10 (Keccak-256) for address recovery;
   - `ssh-key` 0.6.7 for SSHSIG;
   - `base64ct` for base64url.

   What is written by hand is only the framing each standard defines: the WebAuthn assertion
   steps, the EIP-191 prefix and git's signed payload. `crates/gf-model/tests/proofs_interop.rs`
   holds each against an independent implementation:
   - a commit that git 2.56.1 signed with an `ssh-keygen` key, which `git verify-commit` accepts;
   - ES256 and EdDSA assertions that Chromium 160's virtual authenticator made through the
     DevTools WebAuthn domain;
   - the example message of `web3.eth.accounts.sign` from the web3.js 1.10.0 documentation.

   None of these crates turns on `std`, and `ed25519-dalek` moves from `std` to `alloc`.
   - Next to the ECDSA crates, `signature` carries `rand_core`, and `ed25519/std` would turn on
     `rand_core/std` with OS randomness.
   - The browser build cannot compile that randomness, and nothing here uses it.
   - `getrandom` 0.2 and `wasi` 0.11 leave the lockfile.

   **Measured cost of slice A.** The release wasm engine, measured against the engine production
   served at `53b23d8c` on 2026-12-19:

   | | Before (bytes) | After (bytes) | Change |
   |---|---|---|---|
   | Raw | 3,082,207 | 3,316,070 | +233,863 (+7.6 %) |
   | gzip -9 | 818,829 | 895,905 | +77,076 (+9.4 %) |
   | brotli -q 11 | 576,241 | 630,802 | +54,561 (+9.5 %) |

   The engine loads on use, never on a page's first load (`tests/e2e/weight.spec.mjs`), so no
   page's first-load budget changes.

   **OpenPGP (slice B, I0314)** is not in the engine module yet.
   - Its size has not been measured. It is measured before slice B chooses between building it in
     and a separate module loaded only for a plan that names an `openpgp` channel.
   - Either way, the browser and the CLI must give the same verdict. The simulator refuses to
     decide an OpenPGP plan without its verifier.

8. **Test keys.** Every scheme has published, deterministic test keys.
   - The seed is SHA-256("grand-finale/test-key/v1:" + algorithm + ":" + verifier id).
   - The keys are valid against no service.
   - The simulator signs with them (`proofs::sign_test`), so fixtures and the browser engine produce
     real, verifiable proofs of every kind.
   - No private key of the interop tests is in the repository. The SSH key was deleted after
     signing, and Chromium's virtual authenticator kept its keys inside the browser process and
     dropped them when it closed. The web3.js example key is not copied either: only its address
     and signature are.

9. **What a proof does not prove.** The pages say this where the proof is offered.
   - **A passkey** proves that the registered authenticator signed for this page with user
     verification.
     - It does not show whether the person acted freely or under pressure.
     - It does not prove that a synced passkey's cloud account was not taken over.
   - **An `eip191` signature** proves control of the address's key, not of a person.
   - **A signed commit** proves the key. Neither the forge's push time nor the commit date is the
     receive time.
   - **The nonce is derived, not random.**
     - It comes from `derive_nonce` in `eval.rs`: SHA-256 over the plan digest, the cycle, the node
       and the purpose. So anyone who holds the plan can compute a later cycle's statement in
       advance.
     - A key held for a moment can sign answers to later cycles. Examples: an unlocked
       authenticator, a wallet, or a page on an origin the channel lists.
     - The expiry bounds when an answer counts, not when it was signed.
     - This holds for the existing Ed25519 signature and code as well. A challenge the host issues
       with fresh randomness would close it; that needs its own issue and ADR.

10. **Passkey recovery.** A lost or replaced passkey is changed by a plan revision that the
    principal's Ed25519 key signs, naming the new credential.
    - From that revision the old passkey answers nothing.
    - Until then, the plan's other channels answer.
    - A passkey cannot recover itself, because it signs no revision.
    - The registration ceremony and the revision flow belong to the passkey connector (I0313),
      including keeping the last signature counter to notice a cloned authenticator. Synced
      passkeys report 0, so the counter is judged there and not in the stateless engine. I0313
      carries it as an acceptance criterion; until it lands, the engine does not judge the counter.

## Alternatives rejected

- **Checking proofs in the connector.** That gives one copy of the rules per connector and an
  evaluator that trusts its carriers (ADR 0018, alternatives).
- **A WebAuthn relying-party library such as `webauthn-rs`.** Read from crates.io on 2026-12-19:
  - `webauthn-rs-core` is MPL-2.0;
  - 0.5.4 depends on `openssl` and `openssl-sys`;
  - 0.6.3 depends on `crypto-glue` 0.2.3, an MPL-2.0 facade that brings AES, Argon2, RSA, P-384,
    P-521 and X.509 among others;
  - both keep registration and attestation state the plan already holds.

  Verifying an assertion needs P-256 or Ed25519 and SHA-256.
- **A hand-written OpenPGP parser.** OpenPGP is not ours to reimplement (RFC 9580). Slice B uses
  an established implementation.
- **New proof kinds only under plan semantics 2 (ADR 0019).** The added values change no meaning
  that a semantics-1 plan can hold. Until now they were values such a plan could not contain.

## Consequences

- **The plan format** stays `grand-finale.plan/v1`. The JSON Schema derived from the types gains
  the added values.
- **The capability registry** (`crates/gf-engine/src/adapters.rs`) names
  `crypto.webauthn.verify`, `crypto.eip191.verify`, `crypto.sshsig.verify` and
  `channel.page.simulated`.
- **The Lean model** (`formal/GrandFinale/`) gains:
  - the three kinds;
  - `Channel.verifier`, `Plan.answering` and the abstract `Crypto.answer`;
  - INV-004, INV-005 and INV-006 over the answering key.

  These theorems assume nothing about `answer`. They show that the engine accepts only what
  `answer`, `verify` or the code accept, under the key that answers on the channel. That each
  scheme cannot be forged is the libraries' and the standards' assumption, not proven here.
  `Crypto.revoking` refuses a revoked key for every kind (`revoking_refuses_proof`).
- **Tests:**
  - every validator code is refused by its own mutation (`crates/gf-model/tests/proofs_validate.rs`);
  - each own key closes its cycle through the engine, and a forged, malformed, stale, misattributed
    or replayed answer is refused with its rule (`crates/gf-engine/tests/response_proofs.rs`);
  - the interop tests above.

  Every line the change adds runs in a test, and every code region on those lines too (measured
  with `cargo llvm-cov`, line and region). Branch coverage needs a nightly toolchain and was not
  measured for this slice.
- **Pending, by issue:**
  - the connectors that carry these proofs, each with its own transport, page or UI, tests and
    evidence: I0312 (git), I0313 (passkey: registration, the page that asks for the assertion, the
    signature counter, recovery) and I0315 (Ethereum message);
  - OpenPGP: I0314;
  - the browser key ring (`site/static/js/gf-keys.js`) answers only on a `signature` channel with
    the principal's key, so answering with a passkey, a wallet or an SSH key from a page is part
    of those connectors.
