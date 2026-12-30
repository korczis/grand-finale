---
schema: knowledge/v1
id: owner-answers-2026-12-30
kind: knowledge
class: fact
title: "Owner answers of 2026-12-30: a quorum of models takes the open work to production, and the principal may revoke their own key"
description: "The owner's definition of a quorum, what its four rounds agreed for the open pull requests, and the decision that a principal may revoke their own key (ADR 0019)."
status: verified
epistemics: decided
date: 2026-12-30
tags: [decision, owner, release, safety]
route: project
provenance:
  origin: authored
---

# Owner answers of 2026-12-30

Session 32742779-0e14-4568-a129-7f546a182dcf. Times are UTC.

## The order: a quorum takes the open work to production

- The owner, in the chat: "pust quorum a dostahnente to spolecne do produkce, quorum znamena, ze se
  spolecne radi vice ai/llms/ais/noes/peeers oponujici s tak dlouho nez dojdou ke konsensu a pak si
  rozdeli praci"
- Members: Codex (OpenAI), DeepSeek (no repository access) and two Claude reviewers; a third Claude
  chaired, wrote and merged. Gemini was asked and had no quota left. Four rounds, then every member
  answered "consensus".
- Agreed:
  - Order: #207 (#170, #176, #177, #178, #190), #209 (#150, #148), #208 (#191, #156), then #147 with
    #136 and #130, then #149 with #152, then #161 in two parts, and #166 with what #157 does better.
  - A model other than the author reviews each change before it merges.
  - Before a merge, the last good deploy can still be served again: its artifact has at least 8 hours left.
  - #166 merges only when missing evidence can no longer be published as a success. The page of each
    test stays.
  - Under duress only a simulated release, a simulated notify and the duress safety notice may pass;
    every other effect, future ones too, is refused by default (#161).

## The principal's own key may be revoked (ADR 0019 decision 7, #161)

- When: answered at about 20:39Z, through the question dialog.
- Question: "Obranné scénáře (PR #161, grand-finale): smí člověk zneplatnit svůj vlastní podpisový
  klíč, třeba když mu zabaví telefon? Dřívější revize kódu to chtěla zakázat, autor #161 to naopak
  povolil. Po zneplatnění klíč nepodepíše už nic a plán se zastaví, může odejít jen soukromé oznámení
  o ztrátě kontaktu. Cesta zpět zatím neexistuje."
- Answer: "Povolit (Recommended)"
- The option named its cost: whoever holds the phone and the key can stop the plan for good, and the
  recovery key (I0424) is only planned.
- Not chosen: allow it only after I0424; forbid it as the review's B2 asked.
- Consequence: the deviation from B2 stands as ADR 0019 on the branch of #161 writes it.

## The second and third order: develop, link, document, and nothing hardcoded

- The owner, in the chat: "rozin kazdou page, link academic paper quality, prolinkuj to / do horniho
  menu pridej odkaz na embedee swqgger ui with derived surfaces ve stejnym sryle, dstejn tak tam
  pridej link na docs, benches, prfoofs"; then: "MANADATORY: NIC VV TETO APP NESMI BYT
  MOCK/STUB/HARDCODED] mcp, wrwb,c,swager musi byt presitupny z ui/ux/webmpc.mcp/cli <- vse musi byt
  infered derived dynamic generic enforced covered with 100 % tests, bechmarks, linked, templated,
  ui, ux, <--- disucss with quorum"
- Agreed by Codex and DeepSeek in two rounds:
  - One generated navigation group for the API, the documentation, the benchmarks and the proofs.
  - Swagger UI on the API page, loaded by a click, under the present content security policy, with
    reads only.
  - The site becomes the canonical place of the technical documentation, each chapter in Czech and
    English; the wiki links to it.
  - A benchmark figure from a shared machine is labelled diagnostic, never a claim of speed.
  - One page for each invariant. Proven in the model and exercised in the code are two facts.
  - A claim names its evidence in the data. There is no quota of links or words.

## One connector delivers for real, once its safeguards exist (I0523)

- When: answered at about 20:55Z, through the question dialog.
- Question: "„Nic nesmí být mock“ a skutečné doručování: Grand Finale dnes opravdu vyhodnotí plán, ale
  nikomu nic neodešle. Omylem odeslané dokumenty nejde vzít zpět. Jak daleko má jít?"
- Answer: "Jeden konektor (Recommended)"
- The option as it was shown: "Ostrý webhook na adresu, kterou ovládáš, jen při vlastním provozu, nikdy
  z veřejného webu. Cena: nejdřív musí vzniknout pojistky (trvalá fronta, souhlas příjemce, nouzové
  vypnutí, zkušební provoz), takže nebude hned."
- Not chosen: "Neodesílat nic"; "Všechny konektory".

## The planned connectors stand apart from the built ones (I0522)

- When: in the same dialog.
- Question: "Na webu je 60 konektorů, ale 50 z nich má stav „navržený“ nebo „popsaný“. Co s nimi, když
  nic nemá být jen na oko?"
- Answer: "Oddělit od hotových (Recommended)"
- The option as it was shown: "Hlavní nabídka ukáže jen to, co jde opravdu vyzkoušet, ostatní budou
  zvlášť jako plán. Adresy zustanou funkční. Cena: nabídka bude na pohled menší."
- Not chosen: "Nechat a označit"; "Postavit všechny".

## Every page is written as an expert text, the pages for lay readers too

- When: answered at about 21:30Z, through the question dialog.
- Question: "„Každá stránka v kvalitě odborného textu“: platí to i pro stránky pro běžné lidi na
  ifever.dev (scénáře, konektory, pro koho to je)? Tvoje dřívější pravidlo říká, že mají zůstat
  srozumitelné, ne akademické."
- Answer: "Odborně úplně všude"
- The option named its cost: hundreds of pages rewritten in two languages, and a site harder to read for
  the people it serves.
- Not chosen: plain language with evidence, which was recommended.
- Consequence: it replaces the exception for product pages in point F of the quorum and in point 5 of
  the rule project.documents-are-papers. The stream that writes the documents changes the rule.
