---
id: project.public-data-has-an-api
version: 1
kind: rule
title: "Every published entry is also data, and every public tool is one record that only reads"
description: "Each entry the site publishes has a JSON document under /api/v1/ in both languages, projected from the same record as its page; the browser console, WebMCP and the stdio MCP server offer the same tools from registry/tools.toml; no tool releases, signs, sends or exports a key."
statement: "Every entry of every family of pages the site publishes has one JSON document per language under /api/v1/, projected from the record its page is rendered from: the same title, description and facts, the address of the page, the address of its twin and links that resolve. The kinds are derived from the pages: a new family joins by having ids and a page that lists it, and a page family without entries is named in registry/tools.toml with its reason. Every document is valid against a published schema and described by an OpenAPI 3.1 file. The tools are declared once in registry/tools.toml, with an input schema, an output schema and the engine operations each may ask for; the console on the API page, WebMCP and the stdio MCP server all run the same code over that record. A tool reads published files and may ask the engine to validate or simulate, nothing else: no tool releases, executes, signs, sends, reaches a network service, reads a key or writes a file, and nothing private or local appears in any answer. WebMCP is offered only where the browser has it, and its code loads only there."
status: active
class: blocking
depends_on:
  - project.content-is-a-typed-graph@1
  - project.bilingual-parity@1
  - project.honest-status@2
tags: [product, api, mcp, webmcp, site, security]

x-majordomus:
  reviewed_because: "enforced by xtask/src/api.rs (an unplaced page family, a tool named for an effect or a secret, an engine operation other than validate or simulate and an example that does not fit are refused by cargo xtask gen), by scripts/api-gate.mjs in the site build and by the tests named below; Majordomus runs no validator for it, so a reviewer judges whether a new tool only reads"
---

# Rationale

I0065 asks for an MCP server and I0080 for an interface that a reader's browser and an assistant
can use. Three hand-written surfaces would disagree with each other and with the pages. One
record and one implementation cannot. ADR 0011 keeps every connection to the outside inert, so the
tools explain, check and simulate, and stop there.

# What each thing owes

| Thing | Owes | Where it comes from |
|---|---|---|
| A published entry | one document per language, listed in its kind's index and in the language's index | the `Page` its page is rendered from (`xtask/src/api.rs`) |
| A term, a scenario | the same; their page is a part of another page | the glossary page and the simulation run |
| A kind | a schema and a place in OpenAPI | inferred from its documents |
| A tool | a record with both schemas, an example, texts in both languages, its engine operations | `registry/tools.toml` |
| A page of an entry | a visible link and an `alternate` link to its document | `site/templates/base.html`, `site/templates/partials/footer.html` |

# Enforcement

- `cargo xtask gen` and `cargo xtask api`: the refusals named above, with unit tests in
  `xtask/src/api.rs`.
- `scripts/api-gate.mjs`, a step of `scripts/site-build.mjs`: refuses an entry without its
  document, a document that says something else than its page, a link nothing answers, a document
  outside its schema, a file OpenAPI does not describe, a tool without a schema or with an effect,
  a tool whose facts are not its capability's in the compiled registry (the input without its
  words, the output, the untrusted-content hint, the engine operations, the exposure, the module
  and the behaviour), a tool or capability listed twice, an alias where it may not stand, a list of
  the wrong shape, and a local path, a network address or a mail address in any document. Each
  refusal has a planted defect in `scripts/api-gate.test.mjs`.
- `scripts/tools.test.mjs` and `scripts/mcp-server.test.mjs`, also run by the site build: every
  example, every entry and every scenario in both languages; the command line and the WebAssembly
  engine give the same trace digest; the MCP server answers under a permission model that lets it
  only read.
- `tests/e2e/api.spec.mjs`: the console, with and without WebMCP, in a real browser.
- `tests/e2e/tool-results.spec.mjs`: every tool of `tools.json`, run with its example in both
  languages at 390 and 1280 px, says something a person can read under its result, and no example
  is refused. The view (`site/static/js/gf-answer.js`) follows the output schema, never a tool's
  name; `cargo xtask gen` refuses a field or an allowed value of an output schema that has no words
  in `[names]` and `[values]` of `registry/tools.toml`, or no reason to stay hidden.
- `cargo test -p xtask answers`: what the engine writes into an answer (rule ids, outcomes, refusal
  codes, its English reasons) has words in both languages in `registry/answers.toml` or in the words
  the site already has. The ids are read from the engine's types and sources, so a new one without
  words is refused, and so is a word for an id that is gone. The answer and its digests stay the
  engine's own; only the page translates.
