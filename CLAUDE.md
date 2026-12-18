# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

`README.md` is the map of this repository (what Grand Finale is, the crates, the invariants every
change keeps, the commands) and is imported here so it is always loaded:

@README.md

Working notes that README.md does not carry:

- The engine (`gf-model`, `gf-engine`) is pure: no wall clock, randomness, I/O or host function
  in Rhai. A change that needs one belongs in an adapter, and real adapters stay inert.
- After adding, moving or describing a folder or file, run `node scripts/readme-index.mjs`; the
  pre-commit hook (`.githooks`, `git config core.hooksPath .githooks`) refuses stale signposts
  in the staged tree. Rule: `.ai/repo/rules/project/every-folder-has-a-readme.v1.md`.
- Visuals follow `.ai/repo/rules/project/visual-stack.v1.md`: Flowbite 4 tokens, Alpine,
  ECharts/D3/Cytoscape/p5/three.js self-hosted and loaded on use through one component layer.
- Type follows `.ai/repo/rules/project/typography-is-derived.v1.md`: typography.js derives every
  `text-*` size and the prose rhythm from `registry/typography.json` (`node scripts/typography.mjs`);
  never type a font size.
- The site is built only by `node scripts/site-build.mjs` (Node 24, Zola from `.zola-version`),
  exactly as `.github/workflows/pages.yml` builds it.

<!-- majordomus:begin c2dbede709a8 f2d9a1017395dba3 -->
# CLAUDE.md

Claude Code bootstrap. The repository's provider-neutral AI context lives under
[`.ai/`](.ai/); nothing specific to Claude is needed here.

Read `README.md`, then [`.ai/README.md`](.ai/README.md), and follow its
discovery protocol: the effective rules under `.ai/repo/rules/` with their
dependencies, the workflows and knowledge the task needs, and never `.ai/local/`.

Before working under a path, run `majordomus context resolve <path>` (or read the
`README.md` chain from `.ai/` down to that directory): each document adds to its
ancestors and the nearest one does not replace them. A provider's own nested-file
loading is an optimisation; the Majordomus resolution is what applies.

This repository is supervised by Majordomus. Run `majordomus context` before working;
the task lifecycle is `.ai/repo/workflows/task-lifecycle.md`; the default profile is
`implementation`. `AGENTS.md` carries the same bootstrap for every
other worker, and a rule that exists in one of these files and not in `.ai/` is a bug.

Linked git worktrees of this repository live at `<repository>-wt/<branch>` — the primary
checkout's sibling named with `-wt`, then the branch name with its hierarchy kept — derived
from git and never chosen or registered; the primary checkout hosts the trunk. Before
implementing, run `majordomus worktree` to see which branch and worktree you are in and
whether that is where the branch belongs; start new work with `majordomus worktree create
<branch>` and continue in the path it prints; bring a misplaced worktree home with
`majordomus worktree migrate` rather than continuing where you are. `majordomus worktree
guard` refuses a feature branch committed elsewhere wherever the pre-commit hook asks it;
the policy's `enforcement` says whether it does, and `majordomus doctor` proves the wiring.
<!-- majordomus:end -->
