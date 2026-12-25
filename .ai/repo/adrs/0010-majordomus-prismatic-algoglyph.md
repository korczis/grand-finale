---
schema: adr/v1
id: adr-0010
kind: adr
title: "Ecosystem integration: AlgoGlyph, Majordomus, Prismatic"
status: accepted
date: 2026-12-17
tags:
  - engine
provenance:
  origin: authored
---

# 10. Ecosystem integration: AlgoGlyph, Majordomus, Prismatic

- **Status:** accepted
- **Date:** 2026-12-17

## Context

The project was asked to reuse the owner's ecosystem where the code and licence allow it, and to state the integration
exactly as it is.

## Decision

| Component | Source, revision, licence | How it is used | State |
|---|---|---|---|
| AlgoGlyph `algoglyph-kernels` (`workflow`) | github.com/korczis/algoglyph, `76dbcb7d2f41cf48f1e7d1614899edbb5fc7d5a4`, MIT | git dependency; `topo_order` checks acyclicity and gives the node order; `INPUT_NODE` (`input`) is a reserved node id | implemented |
| AlgoGlyph `algoglyph-kernels` (`workflow::search`) | the same dependency and revision | Dijkstra's algorithm finds the least time from a due check-in to each action: `inferred.soonest`, one sentence with its route in the editor and in `grand-finale describe` (I0225) | implemented |
| AlgoGlyph `algoglyph-kernels` (`path-labels`, `dominators`) | the same dependency and revision | invariant S1 reads the routes to each action counted by their outcomes; `reference_not_passed` asks whether every route passes a step (`gf_model::passes`, I0228) | implemented |
| AlgoGlyph `algoglyph-kernels` (`one-euro`, `geo`) | the same dependency and revision | Safety Sessions: smoothed fixes and the signed margin to a geofence (I0128, I0228) | implemented |
| AlgoGlyph `algoglyph-kernels` (`segments`) | the same dependency, package `ccw-intersection` | a polygon whose rings touch or cross, themselves or each other, is the problem `fence_ring_crosses` (I0502) | implemented |
| AlgoGlyph `algoglyph-kernels` (`civil`, `cover`) | the same dependency and revision | the calendar of strict UTC instants; the online cover of a window by health reports (I0228) | implemented |
| AlgoGlyph's MCP server (`algoglyph_graph_dijkstra`) | github.com/korczis/algoglyph, capability `algoglyph.graph.dijkstra` v1, MIT | optional, on the client's side: `validate_plan` gives the question as `second_opinion` (I0227) | implemented |
| AlgoGlyph's MCP server (`algoglyph_dag-path-labels`) | the same server, capability `algoglyph.dag-path-labels` v1, MIT | optional, on the client's side: `validate_plan` gives the routes invariant S1 is decided on as `routes.second_opinion` (I0499) | implemented |
| AlgoGlyph's server as a module (`algoglyph-lab`) | the same repository and revision, MIT | optional, in the reader's browser: answers both questions on the API page, built and served by this site (I0501) | implemented |
| AlgoGlyph WASM pattern | same repository | raw C ABI (`gf_alloc`, `gf_free`, `gf_call`) without wasm-bindgen | implemented (pattern, no code copied) |
| Majordomus | github.com/korczis/prismatic-majordomus, MIT | supervises the repository: `.ai/` layer, rules, task lifecycle, hooks, decision records | implemented (development process) |
| Majordomus as a consumer of Grand Finale traces | — | Grand Finale's trace and evidence log as an evidence source for Majordomus | design |
| Prismatic | no public reusable contract for this domain found | none; no "powered by Prismatic" claim | open issue |

## How AlgoGlyph is integrated further (2026-12-18)

The owner asked for AlgoGlyph in several ways: optional, over various channels, as a tech demo,
sustainable, and widened if it proves itself. Every use passes these five conditions:

1. **It answers a question a reader asks.** A kernel with no decision behind it is not added.
2. **One pinned revision.** Every use compiles from the revision above. Nothing is loaded from
   AlgoGlyph at run time, so the site works when AlgoGlyph does not; a link explains the algorithm.
3. **Compared with something that is not the kernel.** The bound is compared with a walk over every
   route and with every effect of every recorded run and of random evidence.
4. **It proposes, the engine decides.** A kernel's result is derived, stays outside the plan's
   digest and releases nothing.
5. **It can be taken out.** One module per use (`gf_model::soonest`), behind the project's own types.

**Enforced.** The public ecosystem page shows every use as a part with its source file, and the test
`every_use_of_algoglyph_is_a_part_of_its_page` compares it with the files that import the kernels.

The second use is a second opinion (I0227): `validate_plan`, the public tool, hands over the plan's
graph as a ready question for AlgoGlyph's MCP tool `algoglyph_graph_dijkstra`. A client that has both
servers connected asks there and compares. We call nothing, and an answer recorded from that server
keeps the form tested.

The third is the same for invariant S1 (I0499): the plan's routes as a question for
`algoglyph_dag-path-labels`, with the labels each effect allows. The engine writes the labels and the
allowed sets from the function that decides S1, so the question cannot drift from the decision. Two
answers of the real server are recorded: a safe plan and one with a shortcut around the silence.

**Algorithms live there (I0228).** The owner decided the same day that a general algorithm is never
implemented here: a missing one is added to AlgoGlyph, whole, and used from there (rule
`project.algorithms-live-in-algoglyph`). The safety geometry moved first: `gf_model::safety` keeps the
contract's types and reads the kernel `geo`, and the results are the same to the last bit. The two
walks over a plan's graph in the validator ask the Dijkstra kernel.

**Moved there (I0228, 2026-12-23).** The owner's order is that no general algorithm is written here
(rule `project.algorithms-live-in-algoglyph`). The last two in the validator, the count of routes by
outcome and the walk around a step, became the packages `dag-path-labels` and `dominator-tree`. A
count of routes now stops at 2^53 - 1 instead of overflowing; no recorded trace changed.

**Judged there (I0485).** The pages workflow hands Grand Finale's answers on every fixture to the
packages' own oracles at the pinned revision and refuses a disagreement. Where no report names an
answer (the calendar, coverage, smoothing, the geometry, whether a step leads to another), the
engine is asked questions made from the fixture and its trace is read (I0500), so no use is left
unjudged.

**Asked in the page (I0501, 2026-12-24).** A question in JSON helps a client that has AlgoGlyph's
server connected, and nobody else. The site therefore builds that server (`algoglyph-lab`) from the
pinned sources and serves the module itself. Under a checked plan on the API page a reader may have
both questions answered in the browser. The module (about 1.6 MB compressed) loads only then, and
the plan is sent nowhere. The engine marks the edges and says which marks an effect allows;
AlgoGlyph's Rhai package, a second implementation, counts the routes again. So it can find a miscount
or a loop, not a wrong mark or a wrong rule. The least time comes from the engine's own graph and the
kernel it uses, so that row shows only that the figure arrived whole. The page says both, and a claim
that was not compared is never shown as agreement. The engine's result stands either way. To take it out, remove
`scripts/algoglyph-lab.mjs`, `gf-second-opinion.js` and the block in `gf/api.html`.

Two uses were
refused: a Bayesian belief that a person is gone, because silence is unknown and never a
probability (`project.silence-is-not-death`), and a kernel for graph layout, which ELK does.

## Consequences

- The lockfile names only crates.io and the pinned AlgoGlyph revision. CI refuses any other source.
- A runtime integration with Majordomus gets its own ADR once a versioned contract exists on both sides.
