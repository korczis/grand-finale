---
schema: knowledge/v1
id: quorum-landings-2027-01-02
kind: knowledge
class: fact
title: "What became of the pull requests the quorum ordered on 2026-12-30"
description: "The agreed order of the open pull requests, and for each of the twelve the pull request that brought it to main, or why it is still open."
status: verified
epistemics: observed
date: 2027-01-02
tags: [release, quorum]
route: project
provenance:
  origin: authored
---

# What became of the pull requests the quorum ordered

The order agreed on 2026-12-30 is in [owner-answers-2026-12-30](owner-answers-2026-12-30.md): the train
#207, then #209 (with #150 and #148), #208 (with #191 and #156), #147 with #136 and #130, #149 with #152,
#161 in two parts, and #166 with what #157 does better. Read from GitHub and from `origin/main` at 5d1f0359
on 2027-01-02. "Merged" means that the branch's head is an ancestor of main.

| Pull request | Landed through | How |
|---|---|---|
| #209, #150 | [#218](https://github.com/korczis/grand-finale/pull/218), 0954099b | Merged. The production check failed on four faults of the tests, fixed in #219 |
| #130, #136, #147 | [#220](https://github.com/korczis/grand-finale/pull/220), 34d661fc | Redone on the trunk of the day, not merged; #220 lists what was dropped and why. Closed |
| #157 | [#221](https://github.com/korczis/grand-finale/pull/221), 7c5d53e0 | Merged. Its contract was kept, because a matrix declared beforehand decides its verdict |
| #149, #152 | [#222](https://github.com/korczis/grand-finale/pull/222), 466a2d36 | Merged, on the trunk's one table. GitHub shows #152 closed because its base was another branch |
| #160, #166 | [#224](https://github.com/korczis/grand-finale/pull/224), 5d1f0359 | The result of each check on its page and on its rule was written anew on #221's contract. No page per run, test or file and no history (ADR 0023, points 8 and 9). Not merged, still open on GitHub |
| #155 | [#221](https://github.com/korczis/grand-finale/pull/221) | Replaced: it gave the same contract name to another structure. Not merged, still open on GitHub |
| #161 | [#227](https://github.com/korczis/grand-finale/pull/227), 4e7125f5, its engine and proofs only | Redone on the trunk after a review of its own, not merged. The pages follow; until then #161 stays open |

Two things went another way than agreed. #208 reached main as [#215](https://github.com/korczis/grand-finale/pull/215)
before #218, and #157's contract won over #166's.

The plan issues I0443 to I0446 and I0448 exist only on the branches of #155, #160 and #166 and never
reached main. I0450 carries what was kept of them:

- **Done there:** a report of another commit is refused (I0443), only a passed report
  fills the page, and tests plant the others (I0445), and a rule's page leads to its test's result (I0446).
- **Given up:** a page per test and per covered file (I0443), links from them to the tested line
  (I0444), a part on every scenario's page (I0446), and a history with trends (I0448). The list of runs
  on GitHub, which the page links to, takes the place of the history.
