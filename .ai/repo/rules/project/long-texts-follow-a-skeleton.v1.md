---
id: project.long-texts-follow-a-skeleton
version: 1
kind: rule
title: "A page family has one skeleton: one layout, one schema of its long text, generated tests"
description: "Pages of one kind that explain something at length share a declared skeleton. It sets the parts of the text, its length, what it must link and the layout; the generator judges every article against it and writes the browser tests from it."
statement: "A page family with long texts is declared in registry/articles/skeletons.toml, and each of its pages has an article in registry/articles/<family>/ (grand-finale.article/v1) in Czech and English that cargo xtask gen accepts: exactly the parts of the skeleton, its lengths, LIX 40 or below, the pages and relations it must link, the same links in both languages, no ten words repeated from another page and no number the page's plans and runs do not have. The template of such a page extends site/templates/gf/skeleton.html and fills in its blocks. Every page an article cites links back. The browser test of each page is generated from the same data."
status: active
class: blocking
depends_on: [project.bilingual-parity@1, project.honest-status@2]
tags: [product, quality, templates]

x-majordomus:
  reviewed_because: "enforced by xtask/src/articles.rs (cargo xtask gen --check), site/front-matter.schema.json and tests/e2e/articles.spec.mjs, generated from articles.contract.json"
---

# Rationale

The pages "who it is for" had no place for a long text and each template laid its page out by
itself. The owner asked for two to three A4 pages on each, an enforced schema, generated tests and
one template, and then for the same on the scenarios, the connectors and the glossary, done
generically. So nothing about a family is written in code.

**Adding a family** is one entry in `registry/articles/skeletons.toml`, one file per page and a
template that extends the layout. The entry names the kinds of page, the parts with the question
each answers, the lengths, and the relations of the page the text must link or may use. A family
is added when all its pages have their text: the generator refuses a page without one, so there is
no list of exceptions.

**How it is held:**

- **Schema.** An unknown key, a missing part, a thin, hard or copied text is refused. So is a link
  that leads nowhere, or a duration, a share or a hold that the plan and its run do not have; that
  judge is the one of the short stories (`xtask/src/stories.rs`). `site/front-matter.schema.json`
  refuses a page written around the generator.
- **Promises.** A text that promises a retry, a fallback way or a warning about a failure is
  refused, because the engine has none of them (`promises` in `xtask/src/stories.rs`). The same
  check reads the connectors' own pages, where 2026-12-18 found about thirty such sentences. Two
  effects in one cycle are another false promise, and no list of phrases catches it: the reviewer
  looks for it.
- **Length is what a reader gets.** The skeleton bounds the article, and the article together with
  the page's own running text. A connector, which already explains itself, needs a shorter article
  than a scenario.
- **Links.** A link names an entity (`[text](rule:node-agreement)`), never an address. The page it
  leads to lists the article under "read in".
- **Layout.** `gf/skeleton.html` places the breadcrumbs, the hero, the body, the article with its
  contents and the links. A template that places them itself is refused.
- **Tests.** The generator writes `tests/e2e/articles.contract.json`; `articles.spec.mjs` makes one
  test of each page in it, before the deploy and on production.

What no gate decides is whether a text is true and worth reading. Every batch is read by somebody
who did not write it, against the plans, the scenarios and the engine.

# Source

The owner, 2026-12-18, session 7e027337-ddf9-4ee4-950f-b0d29373962b, verbatim: "kazda stranka si
zaslouzi nejmin 2-3 A4 Textu + kvalitni prolinkovani [...] enforced schema, enforcuji kvalitu +
generovane testy, + be part of .ai + same template, top notch layout/template for each page in this
namespace, there should be some convention for templates, skeletons / to stejne bude treba pro
https://korczis.github.io/grand-finale/scenare/** konektory, glosar, chtelo by to ge nericky".
