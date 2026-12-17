# Roadmap: the milestones and issues on record, their dependencies, and what is open

This roadmap is read from the plan records on `main`: milestones `M001` and `M002` and issues
`I0001` to `I0011` under `.ai/repo/project/`. It carries no dates, because the records carry
none. The records hold no delivery state either; none is marked done, so every item below is
open. The record is the source: if this page and a record differ, the record wins.

## Milestones

| Id | Priority | Outcome | Issues |
|---|---|---|---|
| [M001](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M001.yaml) | p0 | A person builds one scenario in the editor, exports it, loads it again and simulates it with the same trace digest in the browser (gf-wasm) and the command line (gf-cli); every effect is simulated. | I0011 |
| [M002](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M002.yaml) | p0 | Seven categories and their twenty-two cases each have a use-case page, an application, an illustrated story and a simulation or labelled walkthrough, in Czech and English, generated and validated; both definition-of-done journeys work on production. | I0001 to I0010 |

M001 is the owner's first milestone, kept unchanged in the product vision. Its acceptance
criteria: the editor exports a plan that validates against `grand-finale.plan/v1`; reloading
the export yields the same plan digest; the browser simulation and `grand-finale simulate` give
the same trace digest for the same plan, log and now; no effect can leave the simulation. Both
milestones require as evidence the served commit on <https://korczis.github.io/grand-finale/>
and a real-browser check of it.

## Issues

| Id | Milestone | Priority | Title | Depends on |
|---|---|---|---|---|
| [I0011](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0011.yaml) | M001 | p0 | Round-trip one scenario through the editor, the browser simulation and the CLI | none |
| [I0001](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0001.yaml) | M002 | p1 | Define the typed atlas registry and its relations | none |
| [I0002](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0002.yaml) | M002 | p1 | Generate localized routes for both languages and test the real URLs | I0001 |
| [I0003](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0003.yaml) | M002 | p1 | Write the seven categories and twenty-two use cases in Czech and English | I0001 |
| [I0004](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0004.yaml) | M002 | p1 | Write one application and one illustrated story per case | I0003 |
| [I0005](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0005.yaml) | M002 | p1 | Draw a distinct illustration per category and story, generated and seeded | I0001 |
| [I0006](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0006.yaml) | M002 | p1 | Derive navigation, related content and backlinks from the graph | I0002 |
| [I0007](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0007.yaml) | M002 | p1 | Drive every case with the engine, or label its walkthrough | I0004 |
| [I0008](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0008.yaml) | M002 | p1 | Per-page SEO in both languages | I0002 |
| [I0009](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0009.yaml) | M002 | p1 | Run the atlas validator in generation and in the Pages workflow | I0001 |
| [I0010](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/issues/I0010.yaml) | M002 | p1 | Prove that a new case needs only a record | I0006, I0009 |

```mermaid
flowchart LR
  subgraph M001
    I0011
  end
  subgraph M002
    I0001 --> I0002
    I0001 --> I0003
    I0001 --> I0005
    I0001 --> I0009
    I0003 --> I0004
    I0004 --> I0007
    I0002 --> I0006
    I0002 --> I0008
    I0006 --> I0010
    I0009 --> I0010
  end
```

An arrow points from an issue to the one that depends on it.

## Work in flight

| Change | Delivers toward | State |
|---|---|---|
| PR #1 `feat/engine-simulator`: deterministic engine, simulator, CLI, WASM build, Rust CI | M001 (the engine both sides run) | open pull request |
| PR #2 `feat/bilingual-site`: bilingual site derived from the registry and the engine, the editor, browser tests | M001 (editor, browser simulation), M002 (registry, routes) | open pull request; contains PR #1 |

Neither has landed on `main`; the landing order is PR #1, then PR #2. An issue is done only when
its change is on `main`, served on production and checked in a real browser there.

## Designed, not yet on the plan

These are named in decision records as future work and have no issue yet: reauthorization rules
for riskier plan changes (ADR 0002), the network agreement protocol, distributed time, witness
storage, and key custody and rotation (ADR 0004), threshold custody of release material
(ADR 0005), a versioned extension boundary for adapters (ADR 0001), modules as folders
(`.ai` ADR 0001), a generated JSON Schema for the plan, and real carriers (each inert adapter
names what it lacks; see [[Adapter Authoring]]).

## Related

[[Home]] · [[ADR Index]] · [[Distributed Deployment Design]]
