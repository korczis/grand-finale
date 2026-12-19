---
id: project.every-folder-has-a-readme
version: 1
kind: rule
title: Every folder has a README.md signpost with Zola front matter, generated and kept current
description: Each folder git sees carries a README.md whose YAML front matter (title, description, optional weight) Zola reads and whose generated region lists its subfolders and files with summaries derived from the sources; scripts/readme-index.mjs writes it, its --check refuses a missing, stale or undescribed one, and the same tree is the site and the wiki.
statement: Every change that adds, moves or removes a folder or a file, or edits a header comment, runs node scripts/readme-index.mjs and commits the README.md files it rewrites in the same change; a new folder gets a one-sentence description in its front matter unless its sources (a crate's Cargo.toml, a src/ root's //! doc) give one, which then always wins; text outside the generated region is the author's and is never overwritten.
status: active
class: blocking
depends_on: []
tags: [docs, derived, site, wiki]

x-majordomus:
  reviewed_because: the decision is the repository's own gate (node scripts/readme-index.mjs --check), wired as `readme-index-on-commit` in policy.yaml enforcement on the pre-commit hook and run first by scripts/site-build.mjs in the Pages workflow; no validator of the Majordomus doctrine dispatches it
---

# Rationale

The owner's order of 2026-12-17, verbatim: "uloz si do .ai/ ze kazda slozka musi mit README.md,
ktere musi byt rozcestnik pro slozky a vzdy automaticky udrzovane, zola friendly, with
frontmatter" (record in .ai that every folder must have a README.md that is a signpost to its
folders, always maintained automatically, Zola-friendly, with front matter). A signpost written by
hand is wrong the week after; one derived from git and from the files' own descriptions cannot
drift, because the gate refuses the commit that would let it.

# Required behaviour

1. **The folder set is derived from git**: every folder holding a tracked or untracked,
   non-ignored file. Nothing is listed by hand.
2. **Front matter is the Zola contract**: YAML between `---` lines with `title`, `description`
   and an optional integer `weight`, the keys Zola's section front matter reads. Anything else a
   folder needs is prose below it.
3. **One generated region per README**, between `<!-- readme-index:begin ... -->` and
   `<!-- readme-index:end -->`: a breadcrumb, a table of subfolders with their descriptions and
   a table of files with their first header sentence. The author writes outside the region.
4. **Descriptions are derived where the sources say it**: a crate folder from its
   `Cargo.toml` `description`, a Rust source folder from the `//!` doc of `lib.rs`, `main.rs`,
   `mod.rs` or its only `.rs` file. Elsewhere the author writes one sentence once; an empty
   description is a finding.
5. **Files describe themselves**: a new script, template, workflow, config or data file starts
   with a comment (or a JSON `description`) whose first sentence says what it is for.
6. **Exemptions are declared, with a reason, in `EXEMPT` of `scripts/readme-index.mjs`** and
   printed in every index: today only `.ai/`, whose README files are Majordomus `context/v1`
   contracts validated by `majordomus doctor`.
7. **`.github/` carries no README.md file** (`NO_README` in the script): GitHub would show
   `.github/README.md` as the repository README in place of the root one, and takes every Markdown
   file of `.github/ISSUE_TEMPLATE/` for an issue template. Such a folder keeps its
   row, its site page and its wiki page; --check refuses the file if it appears.
8. **Served folders keep their README out of the output**: `site/config.toml` sets
   `ignored_static = ["**/README.md"]`.
9. **One tree, three surfaces**: `--site` renders the READMEs as the Zola site (one section per
   folder), `--wiki` as the GitHub wiki, `--json` as the index the site's repository map draws.

# Enforcement

- `node scripts/readme-index.mjs --check` exits 1 on a missing, stale or undescribed README.md.
- Pre-commit: `.githooks/pre-commit` runs it (`readme-index-on-commit` in `policy.yaml`
  `enforcement`; `git config core.hooksPath .githooks`).
- CI: `scripts/site-build.mjs` runs it before anything else in the Pages workflow, so a stale
  tree never deploys.
