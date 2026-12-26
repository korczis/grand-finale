# Roadmap: what is planned, where its state is recorded, and what is only designed

The plan is a set of records in the repository: milestones under `.ai/repo/project/milestones/` and
their issues under `.ai/repo/project/issues/`. This page lists the milestones from those records.
It does not repeat how far each one is, because that changes with every issue and a copy would be
wrong the next day.

## Milestones

<!-- gf:milestones:begin: written by cargo xtask gen -->

| Id | Priority | Outcome aimed at |
|---|---|---|
| [M001](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M001.yaml) | p0 | One complete scenario: built, exported, reloaded and simulated identically in the browser and the CLI |
| [M002](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M002.yaml) | p0 | The bilingual content atlas: every seeded case reachable as a story, an application and a simulation |
| [M005](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M005.yaml) | p0 | Shipped and closed: the connector atlas live, the engineers' door, the records and the owner's report |
| [M008](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M008.yaml) | p0 | The presentation doctrine: audience first, switchable views, derived formats, enforced |
| [M009](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M009.yaml) | p0 | Honest claims: every overclaim the 100e21b audit found is fixed before any feature grows on it |
| [M010](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M010.yaml) | p1 | Ghost Mesh: a private handover of an encrypted bundle without an account or our server |
| [M011](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M011.yaml) | p0 | Visual Graph Engine: the plan, its trace and the architecture as derived, laid-out, interactive graphs |
| [M012](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M012.yaml) | p1 | Connectors finished, one theme, readable charts |
| [M013](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M013.yaml) | p1 | Productization: the maintainer path, honest positioning and one real path in shadow mode |
| [M014](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M014.yaml) | p2 | Safety Sessions and geofencing |
| [M015](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M015.yaml) | p0 | The next clean push: safety fixes, everything derived, the parts connected, Pages verified live |
| [M016](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M016.yaml) | p0 | The product atlas: every page inventoried, connected and explorable |
| [M017](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M017.yaml) | p0 | Defensive scenarios: duress, detention, evidence, identity and safe handover, under plan semantics 2 |
| [M020](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M020.yaml) | p1 | Every connector runs through one enforced contract |
| [M022](https://github.com/korczis/grand-finale/blob/main/.ai/repo/project/milestones/M022.yaml) | p1 | Every capability defined once, every surface derived from its verified contract |

<!-- gf:milestones:end -->

## How to read the state

An issue record holds its acceptance criteria, what it depends on and, once finished, `completed_at`
with the evidence: the command that was run, its result and the commit. A record without
`completed_at` is open. In a clone, these print the current state from the records:

```sh
majordomus plan status        # every milestone and issue with its state
majordomus plan next          # what can be started now
majordomus plan validate      # the records are consistent
```

An issue is done only when its change is on `main`, served on production and checked there in a real
browser. Changes in flight are the [open pull requests](https://github.com/korczis/grand-finale/pulls).

## Designed, not built

These are named in decision records as future work: reauthorization rules for riskier plan changes
(ADR 0006), the network agreement protocol, distributed time, witness storage, and key custody and
rotation (ADR 0008), threshold custody of release material (ADR 0009) and a versioned extension
boundary for third-party adapters (ADR 0005). Each inert adapter names what it lacks; see
[[Adapter Authoring]].

## Related

[[Home]] · [[ADR Index]] · [[Coordination and Distribution]]
