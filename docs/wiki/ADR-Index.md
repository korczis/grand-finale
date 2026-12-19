# ADR Index: the architecture and product decisions, where they live, and their status

Every decision of Grand Finale, product and engine alike, is one record under
`.ai/repo/adrs/`, numbered once and allocated by `majordomus adr next`. This page links each one
by its repository path and does not copy it: the record is the source. Engine decisions 0005 to
0010 were numbered 0001 to 0006 under `docs/adr/` until 2026-12-18.
The reader's version: [Architecture overview](https://korczis.github.io/grand-finale/en/architecture/) in Mechanisms and principles.

## Decisions

| ADR | Decision | Record state | Capability status |
|---|---|---|---|
| [0001](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0001-a-module-is-a-folder-markdown-lean-rhai-wiring-front-end-and.md) | A module is a folder (Markdown, Lean, Rhai, wiring, front end, meta), discovered by convention. | proposed | proposed |
| [0002](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0002-grand-finale-is-a-safeguard-for-when-a-person-cannot-act-not.md) | Grand Finale is a safeguard for when a person cannot act, not a dead man's switch. | proposed | — |
| [0003](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0003-the-content-atlas-is-a-typed-bilingual-registry-projected-in.md) | The content atlas is a typed bilingual registry projected into Zola. | proposed | implemented |
| [0004](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0004-the-public-site-sells-the-product-to-the-customer-the-techno.md) | The public site sells the product to the customer; the technology lives behind the engineers' door. | proposed | implemented |
| [0005](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0005-rhai-policies-no-native-libraries.md) | Rhai for changeable policy, pinned by the plan digest; native dynamic libraries are never loaded. | accepted | implemented |
| [0006](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0006-plan-model-and-authorization.md) | One plan model, GF-CJ1 canonical digest without layout, authorized revisions, S1 and R1. | accepted | implemented; reauthorization rules for riskier changes proposed |
| [0007](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0007-evidence-and-confirmation.md) | Deliberate confirmation only, evidence binding by domain tags, host time, the stand-down. | accepted | implemented |
| [0008](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0008-unknown-state-and-coordination.md) | Unknown is not silence; node agreement rounds bound to the evidence position; partitions. | accepted for the simulation; the production protocol is a design | simulated; network protocol proposed |
| [0009](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0009-threshold-custody.md) | Per-recipient encryption, threshold release of the content key, no operator with a publishing credential. | proposed | proposed |
| [0010](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0010-majordomus-prismatic-algoglyph.md) | What is reused from AlgoGlyph, Majordomus and Prismatic, at which revision and licence. | accepted | see [[Ecosystem Dependencies]] |
| [0011](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0011-ghost-mesh-no-central-authority.md) | Ghost Mesh: Grand Finale without a server or a central authority. | proposed | proposed |
| [0012](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0012-graph-island-svelte-flow-and-elk.md) | Node graphs are Cytoscape.js laid out by ELK, projected from the plan, in the existing component layer. | accepted | implemented |
| [0013](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0013-productization-maintainers-first-shadow-mode.md) | Productization: maintainers and founders first, one real path in shadow mode, open core. | proposed | — |
| [0014](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0014-owner-design-principles-mapped.md) | The owner's succession design principles, mapped onto the invariants. | proposed | — |
| [0015](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0015-safety-sessions-and-geofencing.md) | Safety Sessions and geofencing: time-bounded monitoring that never reads silence or a lost fix as an incident. | proposed | simulated |
| [0016](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0016-a-health-report-vouches-only-for-the-past.md) | A health report counts only up to its receive time; a window that ended waits up to an hour for true reports. | accepted | simulated |
| [0017](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0017-a-late-outage-report-withdraws-the-silence.md) | An outage reported after the window decided takes the channel away; with too few left the cycle pauses before any effect. | accepted | simulated |

"Record state" quotes the record's own field (accepted, proposed). "Capability status" uses the seven
labels of `project.honest-status` for what the decision describes.

## The rules the decisions serve

The project rules under
[`.ai/repo/rules/project/`](https://github.com/korczis/grand-finale/tree/main/.ai/repo/rules/project)
bind every change: `silence-is-not-death`, `honest-status`, `publication-safety`,
`one-engine-for-simulation`, `bilingual-parity`, `content-is-a-typed-graph`,
`stories-are-fictional-and-dignified`, `every-folder-has-a-readme`, `visual-stack`. The site
explains the engine's own rules at <https://korczis.github.io/grand-finale/en/rules/>.

## Which page covers which decision

| Decision | Pages |
|---|---|
| 0005 | [[Rhai Policy Sandbox]], [[Adapter Authoring]] |
| 0006 | [[Plan Schema]], [[WASM and Browser Editor]] |
| 0007 | [[Evidence and Trust]], [[Actions and Recovery]] |
| 0008 | [[Coordination and Distribution]], [[Cycle Evaluation]] |
| 0009 | [[Actions and Recovery]], [[Threat Model]] |
| 0010 | [[Ecosystem Dependencies]] |
| 0011 to 0014 | no page yet: read the record |
| 0015 | [[Testing and Reproduction]], [[WASM and Browser Editor]] |
| 0016 | [[Evidence and Trust]], [[Cycle Evaluation]] |
| 0017 | [[Evidence and Trust]], [[Actions and Recovery]] |
| 0001 to 0004 | [[Roadmap]] |
