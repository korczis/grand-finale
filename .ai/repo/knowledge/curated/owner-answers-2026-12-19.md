---
schema: knowledge/v1
id: owner-answers-2026-12-19
kind: knowledge
class: fact
title: "Owner answers of 2026-12-19: the fifth train lands, AlgoGlyph's three pull requests land when green, idle build outputs go"
description: "The owner's answers, verbatim, to merging train #139, to merging AlgoGlyph #147, #148 and #149 once green so the pin can move, and to freeing disk for cargo; with what was done and the defect the disk sweep had."
status: verified
epistemics: decided
date: 2026-12-19
tags: [decision, owner, algoglyph, release, disk]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-19

Asked through the question dialog in session 521bf66f-5c27-4774-8037-bb8396acdf6f. Questions
and answers are quoted verbatim; times are UTC.

## The fifth train (#139)

- When: 2026-12-19T00:47Z.
- Question: "Grand Finale: mám teď sloučit pull request #139 do hlavní větve a nasadit ho na
  veřejný web? Obsahuje nejkratší čas do účinku spočítaný AlgoGlyphem, druhý názor přes MCP,
  llms-full.txt, čtyři odpovědi o právu se zdroji a veřejnou výzvu design partnerům s
  formuláři. Všechny kontroly jsou zelené, prošlo i 2 226 testů v prohlížeči."
- Answer: "Sloučit a nasadit (Recommended)"
- Done: merged as 76ee7226 once its head d1961c06 was green again after the trunk merge, in
  the landing order agreed with the sessions holding #138 and #140.

## AlgoGlyph #147, #148 and #149, then the pin (I0228)

- When: 2026-12-19T00:47Z.
- Question: "AlgoGlyph: smím sloučit své pull requesty #147 (oprava kontroly v prohlížeči),
  #148 (topological-sort a One Euro) a #149 (geofence), každý až budou všechny jeho kontroly
  zelené? Sloučení je zároveň nasadí na web AlgoGlyphu. Grand Finale na ně pak přepne
  připnutou verzi."
- Answer: "Ano, po zelené (Recommended)"
- Consequence: each lands in the order 147, 148, 149 only when every check on its exact head
  is green; this repository's AlgoGlyph pin then moves to the revision on AlgoGlyph's main
  (rule `project.algorithms-live-in-algoglyph`), which is what I0228 needs.

## Disk for cargo

- When: 2026-12-19T02:00Z and 02:13Z. The machine had 18 GiB free, under the 36 GiB floor
  for starting cargo, and the AlgoGlyph dominator-tree package needed its Rust-derived files.
- Questions and answers: recorded verbatim in the workspace's curated note
  `~/dev/.ai/repo/knowledge/curated/disk-reclaim.md` ("Owner approval of 2026-12-19"), with
  the answers "Delete idle outputs (Recommended)" and "Both (Recommended)".
- Defect: the 24-hour age filter used `find -newermt '-24 hours'`, which this machine's
  `bfs` refuses; its error was hidden, so active worktrees' build outputs and live sessions'
  scratchpads were deleted too. No source or history was touched, every reachable session
  was told, and the note now says how to write and prove an age filter.
