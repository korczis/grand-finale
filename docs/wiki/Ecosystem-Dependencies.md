# Ecosystem Dependencies: AlgoGlyph in the build, Majordomus in the development process, Prismatic not used

Grand Finale reuses parts of its owner's ecosystem where the code and licence allow, and states
each integration exactly as it is. This page follows
[ADR 0010](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0010-majordomus-prismatic-algoglyph.md)
The reader's version:
[Majordomus, Prismatic and AlgoGlyph](https://ifever.dev/en/architecture/majordomus-prismatic-algoglyph/)
in Mechanisms and principles.

## Status

| Component | How it is used | Status |
|---|---|---|
| AlgoGlyph `algoglyph-kernels` (`workflow`) | git dependency: `topo_order` checks acyclicity and gives the node order; `input` is a reserved node id | implemented |
| AlgoGlyph `algoglyph-kernels` (`workflow::search`) | Dijkstra's algorithm finds the least time from a due check-in to each effect (`inferred.soonest`) | implemented |
| AlgoGlyph `algoglyph-kernels` (`path-labels`, `dominators`) | the routes to each action counted by their outcomes (invariant S1), and the steps no route goes around | implemented |
| AlgoGlyph `algoglyph-kernels` (`one-euro`, `geo`) | Safety Sessions: smoothed fixes and the signed margin to a geofence | implemented |
| AlgoGlyph `algoglyph-kernels` (`segments`) | refuses a safety area whose outline touches or crosses itself or another ring | implemented |
| AlgoGlyph `algoglyph-kernels` (`civil`, `cover`) | the calendar of strict UTC instants, and the cover of a window by health reports | implemented |
| AlgoGlyph `algoglyph-lab` | its MCP server as a WebAssembly module, built from the pinned sources by `scripts/algoglyph-lab.mjs`; on the API page a reader may have a plan's safety and least time checked by it in the browser | implemented |
| AlgoGlyph WASM pattern | raw C ABI (`gf_alloc`, `gf_free`, `gf_call`) without wasm-bindgen; the pattern, no code copied | implemented |
| Majordomus | supervises the repository: `.ai/` layer, rules, task lifecycle, hooks, decision records | implemented (development process, on `main`) |
| Majordomus as a consumer of Grand Finale traces | the trace and evidence log as an evidence source for Majordomus | proposed |
| Prismatic | none: no public reusable contract for this domain was found; no "powered by Prismatic" claim | proposed (open issue) |

## AlgoGlyph

[AlgoGlyph](https://github.com/korczis/algoglyph) (MIT) is pinned at revision
`76dbcb7d2f41cf48f1e7d1614899edbb5fc7d5a4` in the workspace `Cargo.toml` with one feature
for each kernel it uses. The validator binds every plan edge as a port binding and asks
`workflow::planner::topo_order` for Kahn's order: a plan that is not acyclic is the error `cycle`,
and the order becomes `inferred.order`. Over the same edges, weighted by the least time each outcome
takes, `workflow::search` finds the soonest an effect can happen (`gf_model::soonest`): a lower bound
that tests compare with a walk over every route and with every recorded effect. The public tool `validate_plan`
also returns the question itself (`second_opinion`), so a client with AlgoGlyph's MCP server connected
can have the bound found again by another implementation. It hands over invariant S1 the same way (`routes`):
the plan's routes as a question for `algoglyph_dag-path-labels`, and for each effect the labels a route to it
may have. An unsafe plan gets its question too, so a refusal can be checked as well. No general algorithm is written in this repository (rule `project.algorithms-live-in-algoglyph`): a missing one
is added to AlgoGlyph first, with its Lean proof, reference cases, contract, tests and texts, and
a test refuses a package that lacks a part at the pinned revision. Every use is judged on every build by its
package's own oracle (`scripts/algoglyph-conformance.mjs`): where no report names the answer, the engine is
asked, for example, to replay health reports with a gap or a jittery walk past a geofence, and its trace is
compared with what the oracle says. A use nobody judges fails the tests. The CI refuses a `Cargo.lock` that names a
source other than crates.io and this AlgoGlyph repository.

### The algorithms in use

Each has a lesson in AlgoGlyph: what to look for, and exercises that open its code with one deliberate
mistake for an independent check to name. The
[ecosystem page](https://ifever.dev/en/architecture/majordomus-prismatic-algoglyph/#learn) shows the
lessons in Czech and English, and [algorithms.json](https://ifever.dev/algorithms.json) carries them as
data. Each lesson also runs there: a button computes the package's reference case in the reader's own
browser with the module built from the pinned sources, compares the answer and measures the time. What
runs is the teaching script, not the compiled kernel the engine uses. This table and the lessons are derived from the pinned revision, and the build refuses stale ones.

<!-- algorithms:begin (scripts/algoglyph-lessons.mjs) -->
| Algorithm | What it does here | To try | Reference cases | Judged properties |
|---|---|---|---|---|
| [Topological sort](https://korczis.github.io/algoglyph/#/p/topological-sort) | The order of steps and the check for cycles | [exercises: 4](https://korczis.github.io/algoglyph/#/ide/topological-sort) | 10 | 5 |
| [Dijkstra's algorithm](https://korczis.github.io/algoglyph/#/p/dijkstra) | The least time to an effect; Does one step lead to another?; A second opinion over MCP | [exercises: 4](https://korczis.github.io/algoglyph/#/ide/dijkstra) | 8 | 4 |
| [Paths of a DAG, counted by the labels they pass](https://korczis.github.io/algoglyph/#/p/dag-path-labels) | What every route to an effect passes; A second opinion on the routes' safety | [exercises: 4](https://korczis.github.io/algoglyph/#/ide/dag-path-labels) | 9 | 7 |
| [Dominator tree (Lengauer–Tarjan)](https://korczis.github.io/algoglyph/#/p/dominator-tree) | The step no route goes around | [exercises: 4](https://korczis.github.io/algoglyph/#/ide/dominator-tree) | 8 | 6 |
| [The One Euro filter](https://korczis.github.io/algoglyph/#/p/one-euro-filter) | Smoothing of positions | [exercises: 3](https://korczis.github.io/algoglyph/#/ide/one-euro-filter) | 16 | 4 |
| [Signed margin to a geofence](https://korczis.github.io/algoglyph/#/p/geofence-margin) | The distance between two places; Inside, outside or unknown; Where the geometry holds | [exercises: 4](https://korczis.github.io/algoglyph/#/ide/geofence-margin) | 16 | 5 |
| [Orientation and segment intersection](https://korczis.github.io/algoglyph/#/p/ccw-intersection) | An outline that does not cross itself | [exercises: 3](https://korczis.github.io/algoglyph/#/ide/ccw-intersection) | 20 | 3 |
| [Days from a civil date and back](https://korczis.github.io/algoglyph/#/p/civil-days) | Calendar of instants | [exercises: 3](https://korczis.github.io/algoglyph/#/ide/civil-days) | 15 | 5 |
| [Does a union of intervals cover a window](https://korczis.github.io/algoglyph/#/p/interval-cover) | Coverage of a window by health reports | [exercises: 3](https://korczis.github.io/algoglyph/#/ide/interval-cover) | 18 | 5 |
<!-- algorithms:end -->

## Majordomus

[Majordomus](https://majordomus.dev) (source `github.com/korczis/prismatic-majordomus`, MIT)
supervises how this repository is developed. It is not part of the product at runtime.

- The provider-neutral AI layer lives in `.ai/`: project rules (such as
  `project.silence-is-not-death`, `project.honest-status`, `project.publication-safety`), the
  vendored Majordomus and fleet rules, ADRs, knowledge, the `why` catalogue of areas, audiences
  and moments, and the plan (milestones and issues, see [[Roadmap]]).
- `CLAUDE.md`, `AGENTS.md` and `GEMINI.md` are projections of that layer.
- Hooks (`.githooks`, wired by `policy.yaml` enforcement): pre-commit runs `majordomus doctor`
  and the README signpost check on the staged tree, refuses Python, and judges tool outputs, front
  matter, typography and containers when such files are staged; pre-push runs `majordomus finish --check`.

```sh
majordomus context                           # what a worker needs before starting
majordomus start "<task>" --scope <paths>    # one scoped task per checkout
majordomus check                             # consistent with policy, scope and state?
majordomus finish --outcome completed --verify-command "<cmd>"
```

**As a consumer (proposed).** Grand Finale's trace (`grand-finale.trace/v1`) and evidence log
(`grand-finale.evidence/v1`) are versioned, canonical and digest-addressed, which makes them
candidates for an evidence source Majordomus could read. A runtime integration gets its own ADR
once a versioned contract exists on both sides.

## Prismatic

No public, reusable Prismatic contract for this domain was found, so nothing is used and no page
claims an integration. This stays an open issue in ADR 0010.

## The `.ai` decisions that shape the ecosystem's role

Three decision records say what the project is to its neighbours: modules as folders discovered by
convention (0001), the positioning as a safeguard rather than a dead man's switch (0002), and the
content atlas as a typed bilingual registry (0003). All records are in the [[ADR Index]].

## Related

[[ADR Index]] · [[Testing and Reproduction]] ·
[Mechanisms and principles](https://ifever.dev/en/architecture/)
