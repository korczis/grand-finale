# ADR Index: the architecture and product decisions, where they live, and their status

Every decision of Grand Finale, product and engine alike, is one record under
`.ai/repo/adrs/`, numbered once and allocated by `majordomus adr next`. This page links each one
by its repository path and does not copy it: the record is the source. Engine decisions 0005 to
0010 were numbered 0001 to 0006 under `docs/adr/` until 2026-12-18.
The reader's version: [Architecture overview](https://ifever.dev/en/architecture/) in Mechanisms and principles.

## Decisions

<!-- gf:adrs:begin: written by cargo xtask gen -->

| ADR | Decision | Record state |
|---|---|---|
| [0001](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0001-a-module-is-a-folder-markdown-lean-rhai-wiring-front-end-and.md) | A module is a folder: Markdown, Lean, Rhai, wiring, front end and meta, discovered by convention | proposed |
| [0002](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0002-grand-finale-is-a-safeguard-for-when-a-person-cannot-act-not.md) | Grand Finale is a safeguard for when a person cannot act, not a dead man's switch | proposed |
| [0003](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0003-the-content-atlas-is-a-typed-bilingual-registry-projected-in.md) | The content atlas is a typed bilingual registry projected into Zola | proposed |
| [0004](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0004-the-public-site-sells-the-product-to-the-customer-the-techno.md) | The public site sells the product to the customer; the technology lives behind the engineers' door | proposed |
| [0005](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0005-rhai-policies-no-native-libraries.md) | Rhai for changeable policy, no native dynamic libraries | accepted |
| [0006](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0006-plan-model-and-authorization.md) | One plan model, canonical digest and authorized revisions | accepted |
| [0007](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0007-evidence-and-confirmation.md) | Evidence binding, deliberate confirmation and the stand-down | accepted |
| [0008](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0008-unknown-state-and-coordination.md) | Unknown is not silence; coordination rounds and partitions | accepted |
| [0009](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0009-threshold-custody.md) | Threshold custody of release material | proposed |
| [0010](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0010-majordomus-prismatic-algoglyph.md) | Ecosystem integration: AlgoGlyph, Majordomus, Prismatic | accepted |
| [0011](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0011-ghost-mesh-no-central-authority.md) | Ghost Mesh: Grand Finale without a server or a central authority | proposed |
| [0012](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0012-graph-island-svelte-flow-and-elk.md) | Node graphs are Cytoscape.js laid out by ELK, projected from the plan, in the existing component layer | accepted |
| [0013](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0013-productization-maintainers-first-shadow-mode.md) | Productization: maintainers and founders first, one real path in shadow mode, open core | proposed |
| [0014](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0014-owner-design-principles-mapped.md) | The owner's succession design principles, mapped onto the invariants | proposed |
| [0015](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0015-safety-sessions-and-geofencing.md) | Safety Sessions and geofencing: time-bounded monitoring that never reads silence or a lost fix as an incident | proposed |
| [0016](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0016-a-health-report-vouches-only-for-the-past.md) | A health report vouches only for the time before it was received | accepted |
| [0017](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0017-a-late-outage-report-withdraws-the-silence.md) | A late report of an outage withdraws the silence it disproves | accepted |
| [0018](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0018-one-contract-for-every-connector.md) | Every connector runs through one versioned contract, one registry and one guard | accepted |
| [0019](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0019-defensive-scenarios-semantics-v2.md) | Defensive scenarios: plan semantics 2 with duress replies, pinned content, guarded stand-downs, revocation and delivery states | proposed |
| [0020](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0020-a-response-proves-itself-with-the-persons-own-key.md) | A response proves itself with a key the person already uses | proposed |
| [0022](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0022-a-pilot-is-asked-for-on-github.md) | A future customer's next step is a pilot asked for on GitHub, and the site still collects nothing | accepted |
| [0023](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0023-verification-is-reported-from-real-runs.md) | Verification is reported from real runs, judged against a declared matrix | accepted |
| [0024](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0024-an-outside-document-is-never-evidence.md) | An outside document is never evidence | accepted |
| [0025](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0025-one-capability-registry.md) | One capability registry, composed by module, every surface derived from it | proposed |
| [0026](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0026-a-connector-is-a-folder.md) | A connector is a folder: its text, settings, rules and form come from one place | accepted |
| [0027](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0027-a-connector-is-tried-in-the-readers-browser.md) | A connector is tried for real in the reader's browser, or its page says why it cannot be | accepted |
| [0028](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0028-one-implementation-behind-every-interface.md) | A tool has one implementation, and an interface that cannot run it does not offer it | proposed |

<!-- gf:adrs:end -->

"Record state" is the record's own field. It says whether the decision was accepted, not whether it is
built: a proposed record may describe code that runs, and an accepted one a design. What is built is
on [[Home]] and in each page's status table.

## The rules the decisions serve

Every project rule is a file under
[`.ai/repo/rules/project/`](https://github.com/korczis/grand-finale/tree/main/.ai/repo/rules/project)
and binds every change. Those most of these decisions serve are `silence-is-not-death`,
`honest-status`, `publication-safety` and `one-engine-for-simulation`. The site
explains the engine's own rules at <https://ifever.dev/en/rules/>.

## Which page covers which decision

| Decision | Pages |
|---|---|
| 0005 | [[Rhai Policy Sandbox]], [[Adapter Authoring]] |
| 0006 | [[Plan Schema]], [[WASM and Browser Editor]] |
| 0007 | [[Evidence and Trust]], [[Actions and Recovery]] |
| 0008 | [[Coordination and Distribution]], [[Cycle Evaluation]] |
| 0009 | [[Actions and Recovery]], [[Threat Model]] |
| 0010 | [[Ecosystem Dependencies]] |
| 0016 | [[Evidence and Trust]], [[Cycle Evaluation]] |
| 0017 | [[Evidence and Trust]], [[Actions and Recovery]] |
| 0012 | [[WASM and Browser Editor]] |
| 0015 | [[Plan Schema]] (S1a), [[Actions and Recovery]] |
| 0018, 0024, 0026, 0027 | [[Adapter Authoring]] |
| 0020 | [[Plan Schema]], [[Evidence and Trust]] |
| 0025 | [[API and Tools]] |
