---
schema: knowledge/v1
id: orphan-drafts-decision-2026-12-19
kind: knowledge
class: fact
title: "Owner answer of 2026-12-19: the five orphaned drafts are finished and merged, the engine changes included"
description: "The owner's answer, verbatim, to what happens to the drafts #138, #140, #141, #143 and #147 that the session which opened them left on 2026-12-19: bring each up to the trunk, have it reviewed independently and merge it once green, the two engine changes included."
status: verified
epistemics: decided
date: 2026-12-19
tags: [decision, owner, engine, release]
route: project
provenance:
  origin: authored
---

# Owner answer of 2026-12-19: the orphaned drafts

Asked through the question dialog in session 1525d18f-515a-45f3-ac12-a4c67895e127 (process
90751). Question, options and answer are quoted verbatim; the time is UTC.

## Why it was asked

The five drafts were opened between 2026-12-18T22:42Z and 2026-12-19T02:22Z, and the work on
them stopped there: every check green, no review, #141 and #143 behind the trunk with
conflicts. Two of them change the engine, and their descriptions say they land only with the
owner's approval, as every engine change does (see the answer "Ask at milestones" in
[owner-answers-2026-12-18](owner-answers-2026-12-18.md)).

## The question

- When: answered 2026-12-19T12:33Z.
- Question: "Grand Finale: pět osiřelých draftů z 18. 12. čeká na dotažení. Jde o #138 (I0229,
  nečitelný plán řekne, kde přesně), #140 (I0231, starší exporty zůstanou čitelné), #141 (I0221,
  engine: kopie odpovědi, která dorazila příliš brzy, už neumlčí stejnou odpověď doručenou
  včas), #143 (I0232, engine: pojmenuje prohlášení, které přišlo dřív, než se otevřel krok, který
  ho čte) a #147 (všech 22 scénářů v prohlížeči). Všechny mají zelené CI. #141 a #143 mají
  konflikt jen v generovaných stránkách pravidel. Jejich autor u změn enginu podmínil sloučení
  tvým souhlasem. Jak s nimi naložit?"
- Options offered:
  - "Dotáhnout a sloučit vše (Recommended)": "Do každého sloučím main a přegeneruji stránky
    pravidel. 92693 je nezávisle zreviduje, a až bude CI zelené, sloučím v pořadí #138→#140,
    #141→#143, #147 a ověřím produkci. Cena: zhruba 2–3 hodiny fronty CI; změny enginu jdou do
    produkce."
  - "Sloučit jen bez enginu": "Dotáhnu a sloučím #138, #140 a #147. #141 a #143 (engine)
    zůstanou drafty, dokud je neschválíš zvlášť. Cena: opravy enginu I0221 a I0232 dál čekají."
  - "Nechat čekat": "Nic neslučuji a drafty zůstanou, jak jsou. Cena: issues I0221, I0229, I0231
    a I0232 zůstávají otevřené."
- Answer: "Dotáhnout a sloučit vše (Recommended)"

## What follows from it

- Each draft takes the trunk, has its generated pages regenerated, passes its checks again and is
  reviewed by a session that did not write it before it merges.
- They land in their stacking order: #140 carries #138, and #143 carries #141, so each pair
  lands through its upper pull request and GitHub marks the lower one merged with it. #147 lands
  on its own.
- The approval covers these five pull requests only. Any other engine change still needs its own
  answer from the owner.
- An issue is stamped done only when its pull request is on the trunk, production serves it and a
  real-browser check passed on it.
