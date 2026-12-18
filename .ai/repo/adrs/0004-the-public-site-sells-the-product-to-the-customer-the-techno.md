---
schema: adr/v1
id: adr-0004
kind: adr
title: The public site sells the product to the customer; the technology lives behind the engineers' door
status: proposed
date: 2026-12-17
tags:
  - site
  - product
provenance:
  origin: authored
---

# 4. The public site sells the product to the customer; the technology lives behind the engineers' door

## Context

Grand Finale's Pages site began as the repository rendered page by page: a README tree under
`/en/docs/`, crate tables, a terminal session, source links in the navbar. On 2026-12-17 the owner
gave three orders in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e, verbatim:

- "na gh pages se vyser na technologii, to je spis produkt a vysvetleni + osveta, ser na source
  code + repo, vysvetluj mechanismy, logiku, principy, prodkut"
- "predstav si, ze jsi zakaznik a toto je presne ta page, ktera te chytla, tak to uzpusob / ale
  prodej to tak, ze to technik pochopi a dostane se ke vsemu tech, ale to neni to co vydela penize"
- "resp. technicke veci presunte do wiki a a tech pages"

The same day the owner's Czech site mandate fixed the routes (Czech at `/`, English at `/en/`)
and the home copy ("Když se neozveš, co se má stát?").

## Decision

The public site is written for the customer the page has to win. It explains the situation, the
decisions a person makes in advance, what happens, and why it can be trusted (mechanisms, logic,
principles). It is also public education about why silence is not death.

The technology stays reachable behind one door and is never the pitch:

- The shell's sidebar lists the product sections from `nav_order`. The sections named in
  `engineers_keys` (registry/site.toml) form a separate "For engineers" block at the bottom.
- The footer's "For engineers" column links those sections, the source on GitHub, the wiki and
  the architecture decisions.
- The README tree is not published on the site. The wiki, generated from the same tree, is its
  rendered home, beside the technical pages under the architecture section.
- A technology name appears in product copy only where it explains a property ("the same engine
  runs in your browser"), never as a feature.

## Alternatives rejected

- **Keep the README tree on the site under /en/docs/.** It doubled the wiki (the owner's
  one-surface rule) and put source code in front of a customer.
- **Drop every technical page.** The owner wants an engineer to reach "everything tech"; the
  mechanisms are also what make the product trustworthy.

## Consequences

- 41 README-tree pages leave the site (170 pages become 129). Their templates, the repository
  map and its ECharts loader go with them.
- `scripts/readme-index.mjs` still checks the signposts on every commit and still feeds the wiki.
- Registry copy that talks crates, Cargo or file paths is rewritten as mechanisms (lane of the
  registry owner). The architecture section becomes the engineers' door.
- The rule project.honest-status (v2, seven labels) applies to every claim on either side of
  the door.
