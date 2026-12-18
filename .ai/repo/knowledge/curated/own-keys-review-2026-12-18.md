---
schema: knowledge/v1
id: own-keys-review-2026-12-18
kind: knowledge
class: fact
title: "Adversarial review of the own-keys page (I0097, 2026-12-18)"
description: "Another session tried to prove the page with browser-made keys wrong on commit fc87074: it found no way for a private key to leave, three untrue sentences, typed numbers and one older engine gap; what was accepted, how it was repaired and which test holds it."
status: verified
epistemics: observed
date: 2026-12-18
tags: [review, keys, shadow-mode, simulation]
route: project
provenance:
  origin: authored
---

# Review of the own-keys page (I0097)

Reviewer: the session that writes the stories (`84767`), asked to prove five claims wrong. It clicked
through the built page of fc87074 in Chromium and edited nothing. The author reproduced the engine
finding on the command line before accepting it.

| Finding | What was wrong | Decision and repair | Held by |
|---|---|---|---|
| 1 | After a valid signature, a forged one for the same friend showed "refused" while the valid one counted | accepted: the page says the earlier signature stands | own-keys.spec "a forged signature is refused" |
| 2 | A pause over contradicting answers was explained as a lack of evidence | accepted: the contradiction has its own text | own-keys.spec "a friend who answers twice" |
| 3 | An error stayed after the next step succeeded, and the failed signature moved the time | accepted: both repaired | own-keys.spec "a browser without Ed25519" |
| 4 | Days, thresholds and the hold were typed in the texts | accepted: `with_plan_numbers` in xtask fills them from the plan and refuses a placeholder nothing fills | the generator |
| 5 | Engine, older than this change: `healthy()` accepts a health report about time that has not passed yet. One report received on day 0 for days 0 to 7, then nothing, gives `window.elapsed_healthy`; honest reports up to day 3 give `window.unknown_observation` and a pause | open: recorded as I0204. A repair changes recorded digests, so the owner decides | not held |

Found by the author before the review arrived: a friend who contradicts themselves was told that the
signature was refused, and a repeated answer showed only a code. Both are repaired in the same commit.

**Claims the reviewer could not break.** A private key cannot leave the page: by reading, both
downloads hold public keys and signatures only, and the engine is given only the text.
`Evidence::statement` agrees with the statements the evaluator verifies: by reading.

**Not tried by the reviewer.** Clicks while a signature is pending; the author tried a double click on
the nodes' agreement and on the stand-down, and a restart during a signature, and the log stayed in
order. A round whose deadline passes is not reachable from the page.
