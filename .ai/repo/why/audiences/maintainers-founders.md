---
schema: audience/v1
id: maintainers-founders
kind: audience
title: "Founders, maintainers and administrators"
summary: "People whose absence would stall a company, a production service or an open-source project others rely on."
status: draft
weight: 20
tags: [atlas]
---

People whose absence would stall a company, a production service or an open-source project others rely on.

The first audience of ADR 0013. On the site it is the audience `maintainers-founders` of
`registry/audiences.toml` (cs `/pro-koho/spravci-a-zakladatele/`, en
`/en/for/maintainers-and-founders/`); its template `maintainer-founder` in
`registry/templates.toml` gives the persona and a plain text for every node of the fixture plan
`fixtures/plans/maintainer-founder.plan.json`, which the scenario `maintainer-handover` replays.
Everything there is simulated: nothing is sent, and no repository, registry or deploy right moves.
