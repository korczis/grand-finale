/-!
# A connector's own rules

A connector is a folder with rules of its own (`modules/connectors/<id>/rules.rhai`, ADR 0026). They
judge a configuration after the contract's checks have judged it. This file models that step as
`crates/gf-connect/src/binding.rs` (`Binding::problems`) and `modules.rs` (`Module::judge`) do it: the
findings of the rules are added to the contract's, and rules that fail to answer refuse.

What a rule answers is arbitrary here, so the theorems hold for every rule anyone writes.
-/

namespace GrandFinale.Modules

universe u v

/-- What running a connector's rules gives: its refusals, or a failure (an error, a limit, an answer
of another shape, a refusal its folder does not declare). -/
inductive Answer (Problem : Type u) where
  | refusals (found : List Problem)
  | failed (why : Problem)

/-- The findings an answer adds. A failure is a finding. -/
def Answer.findings {Problem : Type u} : Answer Problem → List Problem
  | .refusals found => found
  | .failed why => [why]

variable {Binding : Type v} {Problem : Type u}

/-- Every finding on a binding: the contract's, then those of the connector's rules. -/
def problems (contract : Binding → List Problem) (rules : Binding → Answer Problem)
    (b : Binding) : List Problem :=
  contract b ++ (rules b).findings

/-- A binding is accepted when nothing is wrong with it. -/
def accepted (contract : Binding → List Problem) (rules : Binding → Answer Problem)
    (b : Binding) : Prop :=
  problems contract rules b = []

/-- No rule removes a finding of the contract. -/
theorem contract_findings_stay (contract : Binding → List Problem)
    (rules : Binding → Answer Problem) (b : Binding) {p : Problem} (h : p ∈ contract b) :
    p ∈ problems contract rules b :=
  List.mem_append_left _ h

/-- Rules that fail refuse the binding. -/
theorem failed_rules_refuse (contract : Binding → List Problem)
    (rules : Binding → Answer Problem) (b : Binding) {why : Problem}
    (h : rules b = .failed why) : ¬ accepted contract rules b := by
  simp [accepted, problems, h, Answer.findings]

/-- What is accepted is accepted by both. -/
theorem accepted_iff (contract : Binding → List Problem) (rules : Binding → Answer Problem)
    (b : Binding) : accepted contract rules b ↔ contract b = [] ∧ (rules b).findings = [] := by
  simp [accepted, problems]

/-- A silent rule changes nothing. -/
theorem silent_rules_change_nothing (contract : Binding → List Problem)
    (rules : Binding → Answer Problem) (b : Binding) (h : rules b = .refusals []) :
    problems contract rules b = contract b := by
  simp [problems, h, Answer.findings]

end GrandFinale.Modules

namespace GrandFinale

/-- INV-016. A connector's own rules can only refuse: whatever they are, a binding accepted with
them is one the contract accepts, and the rules answered without a finding or a failure. -/
theorem inv016_connector_rules_only_refuse {Binding Problem : Type}
    (contract : Binding → List Problem) (rules : Binding → Modules.Answer Problem) (b : Binding)
    (h : Modules.accepted contract rules b) :
    contract b = [] ∧ rules b = .refusals [] := by
  obtain ⟨hc, hr⟩ := (Modules.accepted_iff contract rules b).mp h
  refine ⟨hc, ?_⟩
  cases hb : rules b with
  | refusals found => rw [hb] at hr; simpa [Modules.Answer.findings] using hr
  | failed why => rw [hb] at hr; simp [Modules.Answer.findings] at hr

end GrandFinale
