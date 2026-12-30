---
id: project.documents-are-papers
version: 2
kind: rule
title: Every document and every page is current, argued, bounded and sourced
description: The wiki, the documentation, the READMEs, the security policy and every page of the site, the product pages included, say what is claimed and on what ground, state their limits and cite what they rest on, in words a reader who is no specialist follows.
statement: Write every technical document and every page of the site like a paper, and keep it easy to read. Say what is claimed and why, separate what is proven, tested, simulated and proposed, give the limits in a section of their own, and cite the source of every idea that is not this project's from `registry/references.toml`. Generate a list that exists elsewhere. Keep `cargo xtask gen --check` green.
status: active
class: blocking
depends_on: ["project.honest-status@2", "project.every-folder-has-a-readme@1"]
tags: [documentation, quality, doctrine]

x-majordomus:
  reviewed_because: the gate refuses a name the repository does not have, an unknown or unused source, a missing Limits section and a stale list; whether a sentence is true, and whether a cited work says what the text takes from it, a reviewer judges. On the product pages only the readability and the links are judged by a gate so far; the parts version 2 adds there come family by family (I0532)
---

# Rationale

The owner on 2026-12-26, verbatim: "vsechny dokumenty, markdowns musi byt upd to date, and academic
paper quality" (all documents, all Markdown, must be up to date and of academic paper quality).

Measured that day: 22 pages of the wiki had no list of sources. The page on testing said "all fifteen
scenarios" of 22 and left out steps of CI. The page on the plan's format did not name 14 codes of
the validator. The security policy said that the engine was not on `main`. No gate saw any of it.

Version 1 left the product pages out: they were to be accurate, not academic. Asked through the question
dialog on 2026-12-30: "„Každá stránka v kvalitě odborného textu“: platí to i pro stránky pro běžné lidi na
ifever.dev (scénáře, konektory, pro koho to je)? Tvoje dřívější pravidlo říká, že mají zůstat
srozumitelné, ne akademické." (Does "every page in the quality of an academic text" hold for the pages
for ordinary people too? Your earlier rule says that they stay understandable, not academic.) The owner
answered, verbatim: "Odborně úplně všude" (academic quality absolutely everywhere).

# Required behaviour

1. **Current.** A file, rule id, test or scenario in code type exists. A list that can be derived
   stands between `gf:<name>:begin` and `gf:<name>:end` and is written by `cargo xtask gen`.
2. **Argued.** The first paragraphs say what is claimed and on what ground.
3. **Bounded.** A document listed in `papers` has a section `## Limits` with what its claims do not cover.
   A chapter of the documentation ends with the section `{#limits}`.
4. **Sourced.** A citation is `[<cite>](#ref-<key>)`, in a chapter `{{ref:<key>}}`. An entry of the bibliography is read back from
   Crossref or the publisher before it is added; a source nobody opened is not cited.
5. **In both languages.** A chapter (`docs/chapters/<id>.cs.md` and `<id>.en.md`, listed in
   `registry/documentation.toml`) is published only with both, each with the same sections, tokens and
   names in code type. The wiki page it took over is its generated summary and keeps its anchors.
6. **Product pages too.** Each page of the site opens with an abstract, says what is claimed and on what
   ground (a rule, a proof, a test, a run of the simulator or a source), states its limits, lists its
   sources and links the pages it draws on. A page with nothing to cite from outside says what in this
   repository it rests on; no source is added for show.
7. **Academic is not hard to read.** Argued and sourced is the measure, not long sentences or foreign
   words. The skeletons of `project.long-texts-follow-a-skeleton` keep their readability gate, LIX 40 or
   below, in both languages.

# How it is checked

`xtask/src/papers.rs`, run by `cargo xtask gen [--check]` in the job `rust` of `ci.yml`. Its tests
plant each defect: an unknown source, a source in other words, no source, no limits, a missing file,
a missing rule id, an open region, an unused entry and an undocumented code.

`xtask/src/docs.rs` judges the chapters in the same command. Its tests plant a chapter that lacks one
language, a file no chapter has, sections, tokens or names that differ, and a lost wiki anchor.

The product pages are held by `xtask/src/articles.rs` for their parts, links and readability. No gate
judges their abstract, ground, limits and sources yet. I0532 adds those parts to the skeletons, one family
at a time: a skeleton that names a part refuses every page of the family without it.

# Failure behaviour

The command exits 1 and names the document with what is wrong in it.
