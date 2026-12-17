# Grand Finale wiki: decisions that still hold when you cannot act

Grand Finale is a self-hostable, simulation-first system for actions a person authorized in
advance, run when that person can no longer be reached. The person, called the **principal**,
declares a **plan**: how often they confirm that they are reachable, who is asked when they fall
silent, how much signed evidence an action needs, and what a simulated release would do. A pure,
deterministic engine evaluates the plan against an append-only log of signed evidence and writes
a trace of what it *would* do.

**Loss of contact is a workflow condition, never a declaration of death.** A person may be
missing, detained, in hospital, isolated, under pressure or simply out of reach. A missed
check-in moves a plan to escalation; it never proves anything about the person
([`project.silence-is-not-death`](https://github.com/korczis/grand-finale/blob/main/.ai/repo/rules/project/silence-is-not-death.v1.md)).

> [!IMPORTANT]
> **Every effect is simulated.** Every channel carrier is `simulated`, every document is
> synthetic, and every real adapter is registered as inert: it declares what it would need and
> refuses to be constructed. Nothing in this project sends a message, publishes, releases a
> credential or transfers a repository.

## Where things stand

The wiki uses the five status labels of
[`project.honest-status`](https://github.com/korczis/grand-finale/blob/main/.ai/repo/rules/project/honest-status.v1.md)
and no other wording for status.

| Label | Means |
|---|---|
| proposed | Designed in words, nothing built. |
| illustrated | A walkthrough or picture, not driven by the engine. |
| simulated | Driven by gf-engine on synthetic data; no real effect possible. |
| implemented | Real code paths exist and are tested; not yet run in production. |
| operationally verified | Run in production and checked by evidence. |

| Capability | Status | Where |
|---|---|---|
| Plan model, validator, static invariant S1 | implemented | PR #1 (`gf-model`) |
| Deterministic evaluator, runtime invariant R1 | implemented | PR #1 (`gf-engine`) |
| Sandboxed Rhai policies | implemented | PR #1 (`gf-engine/src/policy.rs`) |
| Check-ins, escalation, friends' quorum, node agreement, hold | simulated | PR #1 fixtures |
| Release and notification effects | simulated | outbox only |
| `grand-finale` command line | implemented | PR #1 (`gf-cli`) |
| Engine in the browser (WASM) and the plan editor | implemented | PR #2 (site) |
| Real carriers (e-mail, SMS, Git, social, chain) | proposed | registered inert |
| Self-hosted independent nodes | proposed | [[Distributed Deployment Design]] |
| Threshold custody of release material | proposed | ADR 0005 |

Nothing is operationally verified.

> **Landing note.** The engine (crates, fixtures, CLI) lands with PR #1 (`feat/engine-simulator`);
> the bilingual site, the editor and the ADRs under `docs/adr/` land with PR #2
> (`feat/bilingual-site`). Until they merge, links to those files on `main` answer 404.

## Read by what you need

| You want to | Start with |
|---|---|
| Run the simulator from source | [[Quick Start]] |
| Learn the words the engine uses | [[Concepts and Glossary]] |
| Build or edit a plan | [[Flow Editor]], [[Plan Schema]] |
| Write a policy | [[Rhai Policy Cookbook]] |
| Know what counts as evidence | [[Evidence and Trust]] |
| Understand cycles, windows and escalation | [[Scheduling and Escalation]] |
| Understand the release path and recovery | [[Release and Recovery]] |
| Judge the risks | [[Threat Model and Privacy]] |
| Plan independent nodes | [[Distributed Deployment Design]] |
| Add an adapter | [[Adapter Authoring]] |
| See how the ecosystem is used | [[Majordomus Prismatic Integration]] |
| Reproduce a result or a test | [[Testing and Reproduction]] |
| Read the decisions | [[ADR Index]] |
| See what comes next | [[Roadmap]] |

## One cycle at a glance

```mermaid
flowchart LR
  S[schedule: due] --> C[challenge: issued]
  C --> W{window}
  W -- confirmed --> OK[complete: confirmed]
  W -- elapsed, verified silence --> B{branch: Rhai policy}
  W -- unknown --> P[pause]
  B -- escalate --> F{attestation: friends}
  B -- recheck --> M[complete: missed]
  F -- contact --> OK
  F -- collected --> Q{quorum}
  Q -- met --> A[action: rounds, hold, simulated effect]
  Q -- unmet / unknown --> P
```

This is the reference plan `fixtures/plans/journalist.plan.json` (PR #1), reduced to its main
edges. Every `unknown` outcome leads to a pause; no path reaches the action without a verified
`elapsed` window and a `met` quorum.

## Elsewhere

- Site (Czech): <https://korczis.github.io/grand-finale/>
- Site (English): <https://korczis.github.io/grand-finale/en/>; the repository map at
  <https://korczis.github.io/grand-finale/en/docs/>
- Source: <https://github.com/korczis/grand-finale>

## About this wiki

The pages are written in the repository under `docs/wiki/` and published with
`scripts/wiki-sync.sh`, which shows a diff of every page it would change and refuses to
overwrite an edit made here unless the operator applies the diff they saw. Edit the repository,
not the wiki. Diagrams are Mermaid, rendered by GitHub; they are static because a wiki runs no
script. The interactive simulations are on the site.
