---
title: "ADR 0005: Threshold custody of release material"
description: "Why a logical quorum does not bind an operator holding plaintext, and the per-recipient, threshold-released design."
---

# ADR 0005: Threshold custody of release material

- **Status:** proposed (design; nothing here is implemented)
- **Date:** 2026-12-17
- **Scope:** future release adapters; today every document is synthetic and every release is simulated

## Context

The runtime's k-of-n friends' quorum and node agreement are checks inside software an operator runs. An operator who
holds the plaintext of a bundle and a credential that can publish it can skip them. Today the logical quorum is
therefore advisory against the operator.

## Decision (proposed)

1. **Per-recipient encryption on the principal's device** (age or HPKE). The operator stores ciphertext only.
2. **Threshold release of the content key.** The key is split *k*-of-*n* among friends or independent nodes. Each share
   is released only on a signature over `(plan_digest, cycle, action_id, effect_id)` after the runtime's conditions
   hold.
3. **No operator holds a publishing credential.** A recipient decrypts locally; a public release, if a plan ever
   declares one, requires its own threshold.
4. **Rotation:** re-encrypt when recipients or shares change. Friend rotation takes effect at the next cycle.
5. **Reauthorization** for riskier changes (see ADR 0002): a signature plus a second channel, a cooling-off period and
   notice.

## Consequences

- Coercion of *k* share holders can still release early. The principal chooses *k* knowing this.
- Recovery when shares are lost needs a documented procedure before any real release exists.

## Not claimed

Grand Finale does not claim anonymity, censorship resistance or security of any deployment.
