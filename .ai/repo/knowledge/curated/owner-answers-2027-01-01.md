---
schema: knowledge/v1
id: owner-answers-2027-01-01
kind: knowledge
class: fact
title: "Owner answers of 2027-01-01: #211 merges with its open point recorded, main is protected, #161 lands last"
description: "Four answers from the question dialogs of 2027-01-01, and where each is written down on GitHub."
status: verified
epistemics: decided
date: 2027-01-01
tags: [decision, owner, release, safety]
route: project
provenance:
  origin: authored
---

# Owner answers of 2027-01-01

Session 224304ea-40c4-4d1e-846a-a62380253970, through the question dialog. The quoted words are those
kept in I0535 and in the comment on #161; the full text of the questions was not kept here.

| Decision | Answer | Where it is written | What became of it |
|---|---|---|---|
| Push the 15 commits of #208, #209 and `feature/quorum-docs-and-benchmarks` that stood only on one disk | "Pushnout (Recommended)" | [I0535](../../project/issues/I0535.yaml), merged with [#213](https://github.com/korczis/grand-finale/pull/213) | #208 and #209 are on main |
| Merge #211 although nobody had walked Swagger UI with a screen reader | "Sloučit, bod evidovat (Recommended)" | I0535, whose subject is the open point; the point is also under "Open" in [#211](https://github.com/korczis/grand-finale/pull/211) | Merged as e64ff9ea; the walk is still to be done |
| Protect `main` | "Zapnout (Recommended)" | I0535; the setting itself is the branch protection of `main` | On: `rust`, `every-line`, `site` and `proofs` are required, administrators included; a force push and a deletion are refused (read from GitHub's API on 2027-01-02) |
| When #161 lands | "after a review of its own" | [the comment on #161](https://github.com/korczis/grand-finale/pull/161#issuecomment-8280038891) | It lands last, as two reviewed pull requests: the engine with its Lean proofs, then the pages. The engine's part is on main (#227, 4e7125f5), the pages are still to come |

The answer on #161 is quoted from the English comment; the other three are the options as chosen.
