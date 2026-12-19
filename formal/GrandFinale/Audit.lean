import GrandFinale
import Lean

/-!
# Axiom audit

Run with `lake env lean Audit.lean` (the library build does not include this file).

1. `#print axioms` for each invariant theorem of `formal/invariants.toml`.
2. `#audit_axioms` walks every theorem whose name starts with `GrandFinale`, collects the
   axioms it depends on, fails on any axiom outside Lean's standard three (`propext`,
   `Classical.choice`, `Quot.sound`) and on any `axiom` declared in the project, and prints one
   summary line that `formal/check.py` reads.
-/

open Lean Elab Command

#print axioms GrandFinale.inv001_no_effect_without_authorization
#print axioms GrandFinale.inv002_missed_checkin_never_asserts_death
#print axioms GrandFinale.inv003_unknown_completeness_pauses
#print axioms GrandFinale.inv004_replay_isolation
#print axioms GrandFinale.inv005_identity_binding
#print axioms GrandFinale.inv006_invalid_or_revoked_proof_rejected
#print axioms GrandFinale.inv007_attestation_is_not_agreement
#print axioms GrandFinale.inv008_cycle_keeps_pinned_plan
#print axioms GrandFinale.inv009_recipient_authorization
#print axioms GrandFinale.inv010_private_never_implies_public
#print axioms GrandFinale.inv011_cancel_before_hold_end_wins
#print axioms GrandFinale.inv012_insufficient_evidence_never_authorizes
#print axioms GrandFinale.inv013_idempotent_effect_intent
#print axioms GrandFinale.inv014_wellformed_state_preserved
#print axioms GrandFinale.inv015_secret_needs_declassification
#print axioms GrandFinale.inv016_no_defensive_effect_without_authorization
#print axioms GrandFinale.inv017_duress_never_publishes
#print axioms GrandFinale.inv018_wrong_context_is_refused
#print axioms GrandFinale.inv019_missing_required_evidence_blocks
#print axioms GrandFinale.inv020_plain_stand_down_before_the_decisive_moment_wins
#print axioms GrandFinale.inv021_corroborated_stand_down_needs_its_friends
#print axioms GrandFinale.inv022_revoked_key_is_refused
#print axioms GrandFinale.inv023_no_blind_retry

/-- Check every theorem of the project against the allowed axioms. -/
elab "#audit_axioms" : command => do
  let env ← getEnv
  let allowed : List Name := [``propext, ``Classical.choice, ``Quot.sound]
  let mut theorems : Nat := 0
  let mut used : Array Name := #[]
  let mut bad : Array (Name × Name) := #[]
  let mut declared : Array Name := #[]
  for (name, ci) in env.constants.toList do
    if (`GrandFinale).isPrefixOf name then
      match ci with
      | .axiomInfo _ => declared := declared.push name
      | .thmInfo _ =>
        theorems := theorems + 1
        let axs ← liftCoreM (collectAxioms name)
        for a in axs do
          unless used.contains a do used := used.push a
          unless allowed.contains a do bad := bad.push (name, a)
      | _ => pure ()
  unless declared.isEmpty do
    throwError "project axioms declared: {declared}"
  unless bad.isEmpty do
    throwError "disallowed axioms: {bad}"
  let names := (used.map toString).qsort (· < ·)
  logInfo m!"AUDIT OK theorems={theorems} axioms={names.toList}"

#audit_axioms
