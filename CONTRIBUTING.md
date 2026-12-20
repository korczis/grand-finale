---
title: "Contributing"
description: "How to build, test and propose a change to Grand Finale: the site build, the README signposts, the hooks, the Majordomus task lifecycle, the commit format and the engine's Rust commands."
---

# Contributing to Grand Finale

Thank you for helping. Grand Finale handles material that can hurt people when it goes wrong,
so a contribution is judged first by what it promises, and only then by what it adds. Read the
site for what the project is (English: <https://ifever.dev/en/>, Czech:
<https://ifever.dev/>), then this page for how to change it. The repository's
README tree is rendered at <https://ifever.dev/en/docs/>.

## What is on `main` today, and what is not yet

Every statement below carries its real status (rule
[`project.honest-status`](.ai/repo/rules/project/honest-status.v1.md)):

| Part | Where it is | Status |
|---|---|---|
| The documentation site (Zola, Flowbite 4, Alpine.js, ECharts) | `main` | implemented |
| The README signposts (`scripts/readme-index.mjs`) | `main` | implemented |
| The Git hooks (`.githooks/`) and the Majordomus layer (`.ai/`) | `main` | implemented |
| The engine, simulator, CLI and WASM build (`crates/`, `xtask/`, `fixtures/`) | branch `feat/engine-simulator`, [pull request #1](https://github.com/korczis/grand-finale/pull/1), not merged | simulated |

The README already describes the crates and their commands; until pull request #1 is merged,
those paths do not exist on `main`. Every effect the engine can produce is simulated: real
adapters are registered as inert and refuse to be constructed.

## Prerequisites

- **Node.js 24** or newer (`engines` in [`package.json`](package.json) asks for `>=24.2`).
- **Zola**, exactly the version in [`.zola-version`](.zola-version) (`0.23.6` at the time of
  writing). `scripts/site-build.mjs` stops when the installed version differs.
- **`rsvg-convert`** (librsvg), which the site build uses for the PNG social cards; CI installs
  `librsvg2-bin`.
- **[Majordomus](https://majordomus.dev)**: both Git hooks refuse to run without it.
- **Rust**, only for the engine (pull request #1): rustup reads the pin from
  `rust-toolchain.toml` (1.98.1 with `rustfmt`, `clippy` and the `wasm32-unknown-unknown`
  target); the minimum supported version is 1.90 (`rust-version` in `Cargo.toml`).

Dependencies install from the public registries only. CI refuses a `package-lock.json` entry
that resolves outside `registry.npmjs.org`, and a `Cargo.lock` source
outside crates.io and `github.com/korczis/algoglyph`. If your machine points npm at a mirror,
install with `--registry https://registry.npmjs.org` so the lockfile does not change.

## Build and check the site

The site is built only by `scripts/site-build.mjs`, the same script
[`.github/workflows/pages.yml`](.github/workflows/pages.yml) runs, so the tested build is the
deployed build.

```sh
npm ci                                  # install the pinned site dependencies
npm run site                            # node scripts/site-build.mjs: the build into site/public
npm run site:serve                      # the same inputs through zola serve
```

The build refuses a stale README signpost or a stale illustration before it renders anything,
then lets Zola check internal links as errors and the vendored site-kit gate the output.

The build is portable: after Zola, `scripts/relativize.mjs` makes every link and asset of every
page relative, so one build works at https://ifever.dev/, under korczis.github.io/grand-finale/
or any other host and path. Only what search engines need stays absolute: the canonical and
hreflang links, the meta tags, JSON-LD, the sitemap, `robots.txt` and `llms.txt`. `404.html` is
served at any depth, so it names its files from the root instead. A script reads the site's
address as `new URL(document.body.dataset.base, document.baseURI)`, never as a typed host
(`tests/e2e/portable.spec.mjs` serves the build under another host and path).

## Keep every folder's README current

Every folder carries a `README.md` signpost with Zola front matter and a generated region
(rule
[`project.every-folder-has-a-readme`](.ai/repo/rules/project/every-folder-has-a-readme.v1.md)).
After you add, move or describe a folder or file:

```sh
npm run readme                          # node scripts/readme-index.mjs: refresh every signpost
npm run readme:check                    # node scripts/readme-index.mjs --check: fail when stale
```

Text outside the generated region is yours; the region itself is never edited by hand. A new
folder needs a one-sentence `description` in its front matter; a new script, template, workflow
or config file starts with a comment whose first sentence says what it is for.

The illustrations are generated the same way: `node scripts/illustrations.mjs` writes them and
`node scripts/illustrations.mjs --check` fails when one would change.

## Add a scenario and its story

A scenario page is generated from four files, and `cargo xtask gen` refuses a gap between them:

1. `fixtures/scenarios/<name>.scenario.json`: the events the engine runs.
2. `registry/use_cases.toml`: the page's facts in Czech and English. Each row of `exceptions`
   starts with an id that both languages share.
3. `registry/exceptions.toml`: at least one engine run for every exception. Write the run so that
   it would fail if the sentence were false.
4. `registry/stories.toml`: the story in four lengths, for one made-up, named person. The
   sentence goes on cards, the lead under the title, the paragraph into the story view, and the
   four parts (`stakes`, `setup`, `course`, `limit`) onto a sheet that prints on one A4 page.

A story reads at LIX 40 or less and states only durations that its plan or its run has. The hold
and every "two of three" are compared with the plan itself, a challenge is sent and never said to
have arrived, and an effect is called simulated. It never
says why someone is silent. The sheet's timeline, exceptions and source line are derived.

An audience in `registry/audiences.toml` tells its own story of the same run. Write its `sentence`
and `perex`; the paragraph is its `situation`, and its sheet is composed from the other fields.

## Hooks

Enable the repository's hooks once per clone:

```sh
git config core.hooksPath .githooks
```

- **pre-commit** runs `git diff --cached --check`, `majordomus doctor` and
  `node scripts/readme-index.mjs --check --index`, which judges the staged tree, not your
  working tree.
- **pre-push** runs `majordomus finish --check`.

Never bypass them with `--no-verify`. When a hook refuses a commit, fix the cause and make a new
commit.

## The engine

These are the commands CI runs (`.github/workflows/ci.yml`). A pull request and every deploy wait
for them.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask gen --check                 # generated files are current (cargo xtask gen writes them)
cargo run --quiet --locked -p gf-cli -- check fixtures/scenarios
cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown --locked
cargo +1.90 check --workspace --exclude gf-wasm --all-targets --locked   # the MSRV job
```

`cargo xtask` is an alias defined in `.cargo/config.toml`. The `grand-finale` binary
(crate `gf-cli`) has the subcommands `validate`, `digest`, `sign --test-key`, `simulate`,
`evaluate` and `check`; `cargo run -p gf-cli -- <command>` runs it without installing it.

Rules an engine change keeps, from the README and the project rules:

- The engine is pure: no wall clock, randomness, I/O, or host function in Rhai. Anything that
  needs one belongs in an adapter, and real adapters stay inert.
- The same plan, log and `now` give a byte-identical trace.
- No path reaches an `action` without a `window` that ended `elapsed` and a `quorum` that was
  `met`, and no path takes an `unknown` edge (invariants S1 and R1).
- Fixtures sign with public test keys on purpose; never commit a real key.

## Work under Majordomus

This repository is supervised by [Majordomus](https://majordomus.dev); the rules that bind every
worker, human or agent, live in [`.ai/`](.ai/README.md). The lifecycle is described in
[`.ai/repo/workflows/task-lifecycle.md`](.ai/repo/workflows/task-lifecycle.md):

```sh
majordomus context                                  # what you need to know before starting
majordomus worktree create <branch>                 # new work starts in its own worktree
majordomus start "<task>" --scope <paths>           # one scoped task per checkout
majordomus check                                    # before claiming anything is done
majordomus finish --outcome completed --verify-command "<cmd>"
```

If you do not use Majordomus yourself, you still need it for the hooks; the rules it enforces
are plain Markdown under [`.ai/repo/rules/`](.ai/repo/rules/README.md) and apply to every
change.

## Content rules every change keeps

- **Loss of contact is a workflow state, never a declaration of death.** A missed check-in
  leads to escalation or a pause, never to "the person has died"
  ([`project.silence-is-not-death`](.ai/repo/rules/project/silence-is-not-death.v1.md)).
- **Status is stated, never inflated.** Use exactly one of proposed, illustrated, simulated,
  implemented, operationally verified; no invented testimonials, counts, audits, certifications
  or integrations ([`project.honest-status`](.ai/repo/rules/project/honest-status.v1.md)).
- **Confidentiality is the default.** Public disclosure is never the first or automatic effect,
  and nothing promises that the system cannot be bypassed or coerced, or that it is a legal will
  ([`project.publication-safety`](.ai/repo/rules/project/publication-safety.v1.md)).
- **Czech and English are both complete** for published content
  ([`project.bilingual-parity`](.ai/repo/rules/project/bilingual-parity.v1.md)). The Czech
  quick start and glossary are in `docs/cs/`
  (<https://ifever.dev/en/docs/docs/cs/>).
- **This is a public repository.** Never commit a private host name, an address, a client or a
  person's name, a secret or a real key.

## Commits and pull requests

- Branch from `origin/main` with a prefix: `feat/`, `fix/`, `docs/`, `refactor/`.
- Commit subjects follow Conventional Commits, `type(scope): description`, as the history does
  (for example `docs(ai): ...`, `feat(site): ...`, `fix(readme): ...`).
  `majordomus commit validate` judges a message against the repository's commit policy.
- Stage files by path, one concern per commit, and never amend a commit a hook refused.
- Open a pull request against `main`. The `pages` workflow builds and gates the site on every
  pull request; the engine's `ci` workflow joins it when pull request #1 lands.

## Reporting a vulnerability

Do not open a public issue for a security problem. Read [SECURITY.md](SECURITY.md).

## Licence

By contributing you agree that your contribution is licensed under the [MIT licence](LICENSE).
