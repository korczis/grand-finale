---
id: project.algorithms-live-in-algoglyph
version: 1
kind: rule
title: A general algorithm lives in AlgoGlyph, whole, and is used from there
description: Grand Finale implements no general algorithm of its own; it compiles AlgoGlyph's kernels at one pinned revision, and each algorithm in use is there a package with code, a Lean proof, reference cases, a contract, tests and a text in Czech and English.
statement: A change that needs a general algorithm (a graph search, an ordering, a filter, geometry, numerics) takes it from AlgoGlyph; one that is missing there is added there first, whole, and never written here. What stays here is the protocol, which decides what a result means. Each use is a part of the ecosystem page with its source file and the id of its package, and a package that lacks a part at the pinned revision is refused.
status: active
class: blocking
depends_on: []
tags: [engine, algorithms, algoglyph, doctrine]

x-majordomus:
  reviewed_because: the tests named below refuse a use that is not shown and a package that is not whole; a reviewer judges whether new code is a general algorithm or part of the protocol
---

# Rationale

The owner on 2026-12-18, verbatim: "vse co vola, musi byt full implementation, splnovat vsechny
params, mit lean, docs, tests, markdown / pokud nejaky algoritmuj chybi, tak jej neimplmenetuj
zde, ale v algoglyph / preseung algoritmizaci tam" (everything that is called must be a full
implementation, honour all its parameters, have Lean, docs, tests and Markdown; if an algorithm is
missing, do not implement it here but in AlgoGlyph; move the algorithms there).

An algorithm kept in two projects is proved and tested in neither. In AlgoGlyph it has one
implementation, a proof, a page where a reader can run it and one place to repair it.

# Required behaviour

1. **Taken, not written.** A kernel is compiled from the one pinned revision, with only the feature
   it needs. Nothing is loaded from AlgoGlyph at run time. AlgoGlyph's whole server, built from the
   same revision and served by this site, may compare a result when a reader asks (I0501); it
   decides nothing.
2. **Added there first.** A missing algorithm, parameter or proof is a change in AlgoGlyph. The pin
   moves here only to a revision that is on its main branch.
3. **The protocol stays here.** What counts as evidence, when silence counts, which route is safe and
   what a margin means for a session are decisions of this project, not algorithms.
4. **A move changes no result.** Code that moves gives the same bits; the recorded traces and their
   digests prove it. A change of a result is a change of its own.
5. **Shown and taught.** Each use is a part of the ecosystem page (`registry/architecture.toml`,
   `algorithm`), with a link to the algorithm's page. The page also shows its lesson: what to look for
   and exercises that open ready to run, in both languages. The lessons are derived from the pinned
   packages (`site/static/algorithms.json`), so a new use or a new pin without them fails (I0510). A
   lesson also runs: a button computes the package's reference case in the reader's browser, compares
   it and measures the time there, so the page never carries a measured figure that can grow old.
6. **Judged by its own oracle.** Each use's answers on the fixtures are judged by the package's
   oracle (`src/contract/<id>.mjs`) at the pinned revision, so the same code is checked by the method
   AlgoGlyph proves, not by a copy of it. A new use comes with its adapter: a use without one, or
   one that judged nothing, fails the tests. Where no report names the answer, the engine is asked
   questions made from the fixture and its trace is read (`scripts/algoglyph-probes.mjs`, I0500).

# How it is checked

`cargo test -p xtask` runs two tests of `xtask/src/site.rs`:
- `every_use_of_algoglyph_is_a_part_of_its_page` compares the page with the files that import kernels;
- `every_algorithm_in_use_is_a_whole_package_of_algoglyph` opens the revision cargo compiled and names
  each part a package lacks: `README.md`, `algorithm.rhai`, `algorithm.lean`, `cases.json`,
  `contract.json`, `tests/`, `i18n/cs.md` and `i18n/en.md`.

`scripts/algoglyph-conformance.mjs` (I0485) writes one row per (node with an `algorithm`, fixture):
`agrees`, `disagrees`, `not_run` with its reason, or `not_applicable`. The pages workflow checks
out AlgoGlyph at the pin and runs `npm run test:algoglyph-conformance`, which runs every line of the
step and fails when an answer disagrees or when an answer corrupted on purpose is not refused; the
rows are uploaded as the `algoglyph-conformance` artifact (schema
`grand-finale.algorithm-conformance/v1`).

`scripts/algoglyph-lessons.mjs --check` (I0510) derives the lessons again from the same checkout and
refuses them, or the wiki's table of the algorithms, when they differ; `npm run test:algoglyph-lessons` runs it in the pages workflow. A package
without a goal, an exercise, its Czech text, a reference case or a judged property is refused by name.
`cargo test -p xtask` holds the file to the pinned revision and to the algorithms in use.

`scripts/gf-lesson.test.mjs` runs every reference case through the module the site ships, after each
build, and the browser test presses every button.
