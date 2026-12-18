---
schema: knowledge/v1
id: ghost-mesh-proposal-2026-12-18
kind: knowledge
class: fact
title: "Ghost Mesh: the owner's architecture proposal for Grand Finale without a central authority (2026-12-18)"
description: "The owner pasted an architecture and security review on 2026-12-18: decentralise storage, delivery, verification, decision and effect; Rust/WASM/Rhai/WebMCP client, Nostr transport, IPFS storage, an independent witness mesh, threshold custody, blockchain only as optional anchoring. Distilled here with the claims checked against the code."
status: verified
epistemics: observed
date: 2026-12-18
tags: [architecture, decentralisation, security, owner]
route: project
provenance:
  origin: authored
---

# Ghost Mesh: the proposal, distilled

Source: a document the owner pasted into session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on
2026-12-18 ("Grand Finale: architektura bez centrální autority", security review of `main` at
7538cbb2). Its own words for the target principle (verbatim): "Ani výpadek GitHubu, ani zánik
provozovatele Grand Finale, ani kompromitace jednoho uzlu nesmí samy o sobě způsobit ztrátu
připravených dat nebo neoprávněné zveřejnění." (Neither a GitHub outage, nor the operator's
disappearance, nor one compromised node may by itself lose prepared data or cause an unauthorised
release.) Its status line: the architecture is designed and compared with the repository; no
distributed runtime and no production security is implemented or verified.

## What it decides

1. **Five things are decentralised:** storage, event delivery, evidence verification, decision,
   effect execution. Adding IPFS or a blockchain alone is not enough.
2. **Layers:** Rust → WASM → Rhai → WebMCP (local editor, identity, encryption, validation,
   simulation); Nostr relays (delivery; NIP-17 with NIP-44 encryption and NIP-59 wrapping; a relay
   may drop messages); IPFS (content-addressed encrypted bundles; no persistence without
   replication and pinning); an independent witness mesh (signed receipts, node agreement, holds,
   threshold custody); blockchain only as optional anchoring; threshold release.
3. **Accountless:** no e-mail, phone, password, account or wallet; a local key per purpose,
   invitations by QR, a recovery bundle. Three privacy levels: no registration (achievable),
   pseudonymity (achievable), strong network anonymity (needs Tor or similar, never promised).
4. **Custody:** each effect has its own key, recipients and conditions; the content key is split
   (for example Shamir 5 of 7) and each share is released only against a final authorisation
   certificate, encrypted to the named recipient (HPKE, RFC 9180). Threshold authorisation (FROST,
   RFC 9591) is a separate mechanism from decryption custody. Timelock encryption (drand) is not
   used for release, because it cannot be revoked.
5. **Challenge freshness:** `derive_nonce()` is predictable; a production challenge needs fresh,
   verifiable randomness bound to the cycle (candidate: the drand beacon plus witness signatures).
6. **Evidence v2:** `grand-finale.evidence/v1` lets one host assign position and receive time;
   seven nodes see messages in different orders. v2: canonical event id, origin signature,
   witness receipts, a deterministic Merkle checkpoint over the agreed set, coordinator-signed
   certificates; a BFT protocol (for example 5 of 7, tolerating 2) handling conflicting decisions,
   locks, view change and partition. Safety over liveness: incomplete or conflicting evidence
   never releases.
7. **Blockchain:** no names, addresses, recipients or documents on chain. Bitcoin and
   OpenTimestamps preferred for optional anchoring; Ethereum or an L2 later; a timestamp never
   proves that a person did not answer.
8. **Workspace:** `gf-model` and `gf-engine` stay the source of truth; proposed new crates
   `gf-identity`, `gf-crypto`, `gf-transport`, `gf-storage`, `gf-witness`, `gf-anchors`, and a
   `gf-webmcp` bridge (names are proposals). Rhai stays policy, never authority: no transport,
   clock, network or key is exposed to it.
9. **WebMCP tools** (generated from one registry, experimental browser API, with a fallback):
   `gf.plan.validate`, `gf.plan.simulate`, `gf.plan.explain`, `gf.mesh.diagnostics`,
   `gf.release.preview`. Never a release-execute tool, never a private-key export; a `readOnly`
   declaration is not a security mechanism.
10. **Phases** (one issue, branch, PR, CI and evidence each): protocol ADR; accountless client;
    P2P transport; witness mesh; threshold custody; WebMCP and UX; independent anchors; security
    release. The first real milestone is a safe private handover of an encrypted bundle without an
    account or our server, through network outage, stand-down and a compromised custodian; public
    release only after that.

## Checked against the code (main at da0bcf7)

- `crates/gf-engine/src/eval.rs:187` `derive_nonce` is SHA-256 over
  `gf-nonce/v1|digest|cycle|node|purpose`: deterministic and predictable. True. The engine must stay
  pure (no randomness in it, README invariant), so fresh randomness enters as signed evidence
  (a beacon round and witness signatures) that the engine verifies, never as a value it generates.
- `crates/gf-model/src/evidence.rs:3`: the host assigns each entry its position (`seq`) and
  receive time. True; evidence v2 is a new versioned contract beside v1, keeping the simulator.
- ADR 0009 (threshold custody, proposed, 2026-12-17) already decides per-recipient encryption,
  threshold release of the content key and no operator publishing credential; the proposal extends
  it (separate keys per effect, HPKE, FROST kept apart from custody, no timelock release).

## Tension with standing orders

The proposal says to stop expanding the connector catalogue. The owner's own order of the same
day says to finish the detector catalogue (a detailed page per detector). The typed order stands;
the proposal's point is kept as a priority: the first Ghost Mesh phase delivers one working path,
not more catalogue entries.
