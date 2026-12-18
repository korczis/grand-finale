---
schema: knowledge/v1
id: editor-graph-review-2026-12-18
kind: knowledge
class: fact
title: "Adversarial review of the editor's graph and explanations (I0184, 2026-12-18)"
description: "An independent read-only reviewer challenged the uncommitted editor-graph change on 2026-12-18 and returned 18 findings and 6 weak tests; the author checked them against the engine, repaired them in the same change and lists here what each one was and which test now holds it."
status: verified
epistemics: observed
date: 2026-12-18
tags: [review, editor, graph, golden-path]
route: project
provenance:
  origin: authored
---

# Review of the editor's graph (I0184)

Reviewer: a separate agent (a0a3a3f1d8d1f2a59) started by session
0c79eb9d-1937-449e-be67-a377694e6c2f with the diff and no conclusion. It edited nothing; F1 was
measured against the installed elkjs, the rest read from the code. The author checked the claims
about the engine in `crates/gf-engine/src/eval.rs` and `crates/gf-model/src/validate.rs` before
accepting them.

| Finding | Severity | What was wrong | Decision and repair | Held by |
|---|---|---|---|---|
| F1 | high | Removing or renaming a branch route made ELK reject the layout; the drawing froze on the old plan and said nothing | accepted: edges without both ends are left out, a failed drawing says it is behind and recovers | editor.spec "a route taken away or added", "a drawing that fails", "a first drawing that fails" |
| F2 | high | The friends' wait was shown as the plan's default although the `grace` policy replaces it; likewise `raise` and the threshold | accepted: the drawing names the bounds, the field says the policy may change it | gf-model `a_value_a_policy_may_move_is_drawn_as_its_bounds` |
| F3 | high | An unhandled outcome was called a safe pause; the validator refuses the plan | accepted: reworded, names the step and the outcome | editor.spec "a route taken away or added" |
| F4 | high | The friends' threshold read as consent to the handover; they attest that they could not reach the person | accepted: reworded | editor.spec graph test |
| F5 | high | The hold was said to stop "everything"; only the principal can stop it then | accepted: reworded | wording only |
| F6 | medium | Warnings and unreadable plans never reached the reader in words | accepted: own list of warnings, `validate` reports a plan it cannot read, the edit that caused it is named | gf-wasm `validate_reports_a_plan_it_cannot_read`, editor.spec |
| F7 | medium | A minority threshold was described as refused; it is a warning | accepted: reworded | wording only |
| F8 | medium | "Every edit shows at once" was not true, and the engine does not draw | accepted: the sentence was narrowed | wording only |
| F9 | medium | Confirmations count channels; the validator took more than there are channels, which no one could meet | accepted: reworded, and the validator refuses it | gf-engine `confirmations_never_exceed_the_channels_that_can_carry_them` |
| F10, F11 | medium | Advice on times and route names led to another refusal | accepted: the value, the range and the id rule are in the text | golden-path.spec, editor.spec |
| F12 | medium | Findings about a step had no way to it, or led to another field | accepted: every path form is read, the step is named | editor.spec |
| F13 | medium | A part that failed to load was reported as an invalid plan | accepted: told apart, and another plan's graph is not shown | editor.spec "the engine failing", "without its words" |
| F14 | medium | An older result stood beside a newer plan, signature or scenario | accepted: the result and its path go | editor.spec "a result goes" |
| F15 | medium | "Edit this step" in full screen focused a covered field | accepted: full screen closes first | editor.spec "full screen gives way" |
| F16 | medium | Screen readers got the engine's English text, and no field pointed to its message | accepted: the translated text is announced, `aria-describedby` added | editor.spec graph test |
| F17, F18 | low | Two sentences were narrower than the rule; "setkání" read as a meeting in person | accepted: reworded | wording only |
| T1 to T6 | medium, low | Tests that a wrong build would pass | accepted: the hidden fields are read from the editor, real input, exact values, the clean browser is watched, whole nodes are compared | the tests named |

The author's own look at the screens found one more: the command block was unreadable in the light
theme (contrast 1.1 to 1) because its template's surface classes won over the code window's.
reader.spec "code windows are readable in both themes" measured it failing before the repair.

The same look found that after a simulation the graph centred its last step and left half of the
canvas empty; the drawing's edge now stops at the canvas's edge (editor.spec "a result goes").

# Review of the maintainer story (pull request 78)

Reviewer: the session that owns `/jak-to-funguje/` (I0183), read-only, on commit 7cb218c: the merge
of `graph.html` against both parents, and seven variations of `maintainer-handover` through the CLI.
It found the merge sound and four sentences of `registry/audiences.toml` narrower or wider than the
engine; all four were accepted and repaired with I0184.

| Finding | Severity | Evidence | Repair |
|---|---|---|---|
| S1 | medium | One friend attesting contact closed the cycle (`contact_threshold` is 1), the page said only that no single voice decides | the page says that one voice cannot start the handover and can stop it |
| S2 | low to medium | With one of three channels unhealthy silence still counted (`min_healthy_channels` is 2) | "at least two of the three ways" |
| S3 | medium | The sentence on a real incident named no source in the repository | the incident is no longer cited; the sentence argues from the plan alone |
| S4 | low | The 7 days to answer and the friends' 3 days were missing | both are in the steps |

# Review of adding and removing steps (I0191, commit efe0848)

Reviewer: the session that owns `/jak-to-funguje/`, driving the built page in Chromium at 1280x900
and 390x844. It found nothing unsafe. Six findings were accepted and repaired with I0197; one
question is open.

| Finding | Severity | Evidence | Answer | Proof |
|---|---|---|---|---|
| R1 | medium | A double click on "Remove step" took two steps, the second unseen | accepted: the second click of a double click does nothing | editor.spec "a step that others rely on" |
| R2 | medium | A removed step that a window or a quorum names could not be replaced, and the text spoke of a wrong kind | accepted: the two references are fields, a missing step has a code and words of its own | the same test; gf-engine `a_reference_to_a_step_that_a_route_does_not_pass_is_reported` |
| R3 | medium | With the friends asked by a copy, the plan was valid and could never hand anything over, without a word | accepted: the validator warns `reference_not_passed` | the same two tests |
| R4 | low | A step and its copy looked the same in the drawing | accepted: steps that read the same carry their ids | editor.spec "told apart in the drawing" |
| R5 | low | The focus moved to the copy only once the engine had answered | accepted: it moves at once | editor.spec "steps are added and removed" checks where it lands, not the delay |
| R6 | low | After the last undo the focus was lost with the disabled button | accepted: it moves to redo, and the other way round | editor.spec "a step that others rely on" |
| R7 | open | A second quorum behind `quorum.unmet` is accepted with a lower threshold: "2 of 3, otherwise 1 of 3" passes without a finding | deferred: whether a weaker second vote deserves a warning or a refusal is a rule of the safety lane, not of the editor | none yet |
