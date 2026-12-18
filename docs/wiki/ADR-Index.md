# ADR Index: the architecture and product decisions, where they live, and their status

Grand Finale keeps two sets of decision records. The engine's architecture decisions are under
`docs/adr/`; the product and repository decisions recorded through Majordomus are under
`.ai/repo/adrs/`. This page links each one by its repository path and does not copy them: the
record is the source.

> **Landing note.** `docs/adr/0001` to `0006` land with PR #2 (`feat/bilingual-site`); until it
> merges, their links below answer 404. The three `.ai/repo/adrs/` records are on `main`.
> The reader's version: [Architecture overview](https://korczis.github.io/grand-finale/en/architecture/) in Mechanisms and principles.

## Engine and architecture (`docs/adr/`)

| ADR | Decision | Record state | Capability status |
|---|---|---|---|
| [0001](https://github.com/korczis/grand-finale/blob/main/docs/adr/0001-rhai-policies-no-native-libraries.md) | Rhai for changeable policy, pinned by the plan digest; native dynamic libraries are never loaded. | accepted | implemented |
| [0002](https://github.com/korczis/grand-finale/blob/main/docs/adr/0002-plan-model-and-authorization.md) | One plan model, GF-CJ1 canonical digest without layout, authorized revisions, S1 and R1. | accepted | implemented; reauthorization rules for riskier changes proposed |
| [0003](https://github.com/korczis/grand-finale/blob/main/docs/adr/0003-evidence-and-confirmation.md) | Deliberate confirmation only, evidence binding by domain tags, host time, the stand-down. | accepted | implemented |
| [0004](https://github.com/korczis/grand-finale/blob/main/docs/adr/0004-unknown-state-and-coordination.md) | Unknown is not silence; node agreement rounds bound to the evidence position; partitions. | accepted for the simulation; the production protocol is a design | simulated; network protocol proposed |
| [0005](https://github.com/korczis/grand-finale/blob/main/docs/adr/0005-threshold-custody.md) | Per-recipient encryption, threshold release of the content key, no operator with a publishing credential. | proposed | proposed |
| [0006](https://github.com/korczis/grand-finale/blob/main/docs/adr/0006-majordomus-prismatic-algoglyph.md) | What is reused from AlgoGlyph, Majordomus and Prismatic, at which revision and licence. | accepted | see [[Ecosystem Dependencies]] |

"Record state" quotes the record's own field (accepted, proposed). "Capability status" uses the five
labels of `project.honest-status` for what the decision describes.

## Product and repository (`.ai/repo/adrs/`)

| ADR | Decision | Record state |
|---|---|---|
| [0001](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0001-a-module-is-a-folder-markdown-lean-rhai-wiring-front-end-and.md) | A module is a folder (Markdown, Lean, Rhai, wiring, front end, meta), discovered by convention. | proposed |
| [0002](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0002-grand-finale-is-a-safeguard-for-when-a-person-cannot-act-not.md) | Grand Finale is a safeguard for when a person cannot act, not a dead man's switch. | proposed |
| [0003](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0003-the-content-atlas-is-a-typed-bilingual-registry-projected-in.md) | The content atlas is a typed bilingual registry projected into Zola. | proposed |

The two sets number independently: "ADR 0001" on another page of this wiki means
`docs/adr/0001` unless it says `.ai`.

## The rules the decisions serve

The project rules under
[`.ai/repo/rules/project/`](https://github.com/korczis/grand-finale/tree/main/.ai/repo/rules/project)
bind every change: `silence-is-not-death`, `honest-status`, `publication-safety`,
`one-engine-for-simulation`, `bilingual-parity`, `content-is-a-typed-graph`,
`stories-are-fictional-and-dignified`, `every-folder-has-a-readme`, `visual-stack`. The site
explains the engine's own rules at <https://korczis.github.io/grand-finale/en/rules/> (PR #2).

## Which page covers which decision

| Decision | Pages |
|---|---|
| docs/adr 0001 | [[Rhai Policy Sandbox]], [[Adapter Authoring]] |
| docs/adr 0002 | [[Plan Schema]], [[WASM and Browser Editor]] |
| docs/adr 0003 | [[Evidence and Trust]], [[Actions and Recovery]] |
| docs/adr 0004 | [[Coordination and Distribution]], [[Cycle Evaluation]] |
| docs/adr 0005 | [[Actions and Recovery]], [[Threat Model]] |
| docs/adr 0006 | [[Ecosystem Dependencies]] |
| .ai 0001 to 0003 | [[Roadmap]] |
