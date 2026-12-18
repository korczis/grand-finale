---
schema: adr/v1
id: adr-0011
kind: adr
title: "Ghost Mesh: Grand Finale without a server or a central authority"
status: proposed
date: 2026-12-18
tags:
  - engine
  - architecture
provenance:
  origin: authored
---

# 11. Ghost Mesh: Grand Finale without a server or a central authority

- **Status:** proposed (design; nothing here is implemented, and this release stays simulated)
- **Date:** 2026-12-18
- **Source:** the owner's proposal, knowledge record `ghost-mesh-proposal-2026-12-18`
- **Extends:** ADR 0007 (evidence), ADR 0008 (unknown and coordination), ADR 0009 (threshold custody)

## Context

Every safety check of the runtime today runs on one host: the host orders evidence and stamps its
receive time (`grand-finale.evidence/v1`), and the challenge nonce is derived, hence predictable
(`derive_nonce`, `crates/gf-engine/src/eval.rs`). A plan that must survive its operator, GitHub
and one compromised node cannot rest on that host.

## Decision

1. **Decentralise five things separately:** storage (IPFS, replicated, encrypted bundles only),
   delivery (Nostr relays, several, receipts verified by witnesses), verification (Rust, the same
   engine in CLI and WASM), decision (an independent witness mesh with a BFT certificate), effect
   (threshold custody: shares released to a named recipient against the final certificate).
2. **The engine stays pure.** Fresh challenge randomness enters as signed evidence (a beacon
   round plus witness signatures) that the engine verifies; the engine never generates it.
3. **Evidence v2 beside v1:** content-addressed events with origin signatures, witness receipts,
   a deterministic Merkle checkpoint over the agreed set, and coordinator certificates over
   checkpoint, policy version, effect and decision instant. v1 keeps the simulator.
4. **Safety over liveness.** Incomplete or conflicting observation is `unknown` and pauses; no
   certificate, no key share.
5. **Each effect owns its key, recipients and conditions.** Authorisation (FROST, RFC 9591) and
   decryption custody (shares, HPKE, RFC 9180) are separate mechanisms. No timelock release.
6. **Accountless and pseudonymous by default;** strong network anonymity is an explicit,
   separately tested transport option, never a default promise.
7. **Blockchain only as optional anchoring** of checkpoint digests (OpenTimestamps first); no
   personal data, recipient or content on any chain.
8. **AI operates the editor, never the release:** generated WebMCP tools are validate, simulate,
   explain, mesh diagnostics and release preview; no execute tool, no key export.

## Consequences

- New crates are needed (proposed names: `gf-identity`, `gf-crypto`, `gf-transport`,
  `gf-storage`, `gf-witness`, `gf-anchors`, a `gf-webmcp` bridge), each behind the inert-adapter
  rule until its phase is verified.
- The Lean model needs distributed properties of its own (checkpoint agreement, no release
  without a certificate under partition); a proof about the model is not a proof about the code.
- If no witness and no replica is available, nothing is executed: that is the design, stated to
  every user.
- Plan: milestone M009, issues I0051-I0058, one phase each.
