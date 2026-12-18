---
schema: knowledge/v1
id: simulation-design-brief-2026-12-18
kind: knowledge
class: fact
title: "The design brief for /simulace/: a story first, the engine's proof last (2026-12-18)"
description: "The owner called /simulace/ programmer art on 2026-12-18 and asked the peers to agree a design; this is the brief the copy peer wrote and the site peer builds: a story card, a step-by-step graph with narration, an outcome card per state, recipients, plain reasons, a derived counterfactual and a collapsed 'check it yourself' with the digest, CLI command and trace."
status: verified
epistemics: observed
date: 2026-12-18
tags: [product, simulation, design, owner]
route: project
provenance:
  origin: authored
---

# The /simulace/ design brief

The owner, session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e, 2026-12-18, verbatim: "tato route
/simulace je co za geekovinu, to neumime beautifull? ... at to pro tento produkt ma ...
(->dokonale) ui, ux a nevypada to jak programmer art", and "vse musi mit nakonci proklik na
geekovinu/technickou (routovatelnou/seo/frontmatter/wasm/derived/...) page, ale primarne je to
pro lidi". The copy peer agreed this brief on the mesh; the site peer builds it after the graph
component (I0068) lands.

- **Ribbon:** a quiet line, "Simulace · nic se neodesílá".
- **Hero, a story card:** the persona kicker ("… · vymyšlená postava"), the situation as the
  only h1, the outcome badge with a one-line derived reason, "Přehrát" and "Rovnou k výsledku".
- **"Krok za krokem":** the plan graph (gfGraph) with narration slots Teď / Čeká se na / Kdo
  může zasáhnout / Co přijde dál; the narration is the record. A scrubber in human time with
  the grace period as a band; on a phone the graph sits at about 45vh with a sticky scrubber;
  ←/→ and Space; no autoplay.
- **"Jak to dopadlo", one card per state:** effected "Předáno" / "Plán doběhl až do konce.";
  awaiting "Čeká" / "Zatím se nic nestalo." / "Ty. Stačí odpovědět na výzvu."; paused
  "Pozastaveno" / "Systém se zastavil a čeká na člověka." / "Jen ty, novou podepsanou verzí
  plánu." with "Pozastavení je pojistka, ne porucha."; invalid "Neplatný plán" / "Tenhle plán
  by se vůbec nespustil." / "Autor plánu, opravou a novým podpisem."
- **"Kdo by co dostal":** one card per recipient.
- **"Proč to tak dopadlo":** plain sentences; rule ids as small links.
- **"Co by to změnilo":** a derived counterfactual sibling (the same plan, another outcome).
- **"Ověř si to sám", collapsed and last:** the digest, the CLI command, the trace JSON; it
  replaces "Pro techniky" and links the technical page.
- **Footer:** previous and next story, lessons.
- **Demoted:** the raw step list becomes the no-JavaScript fallback; no empty placeholders, ISO
  times or glyphs in the body, no double headline.
- **Words:** "autorizovaná revize" becomes "nová podepsaná verze plánu"; "shoda uzlů" becomes
  "shoda serverů". No AI talk, superlatives or fear; "Ty určíš, kdo a kdy."
- **Index:** hero "Co se stane, když se neozveš? Projdi si to.", sub "{n} příběhů. V žádném
  z nich nestačí ke spuštění samotné ticho."; a featured "Začni tady"; cards grouped by
  outcome; facet routes /simulace/pro-koho/<audience>/ and /simulace/vysledek/<outcome>/.
- **Data:** `site/static/sim/templates.json` (`grand-finale.templates/v1`, per node step text in
  cs and en) from the copy peer; the graph projection carries each node's step text.
