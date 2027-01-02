---
schema: adr/v1
id: adr-0028
kind: adr
title: "A tool has one implementation, and an interface that cannot run it does not offer it"
status: proposed
date: 2026-12-30
tags:
  - tools
  - engine
  - cli
provenance:
  origin: authored
---

# 28. A tool has one implementation, and an interface that cannot run it does not offer it

- **Status:** proposed. It becomes accepted when I0520 lands. It completes ADR 0025, which made the
  declaration one and left the implementation open, and changes its list of operations.
- **Date:** 2026-12-30
- **Scope:** `registry/capabilities.toml`, `registry/capabilities/`, `crates/gf-wasm/src/tool.rs`,
  `crates/gf-cli/src/tool.rs`, `site/static/js/gf-tools.js`, `scripts/mcp-server.mjs`.

## Context

The owner on 2026-12-30: nothing in the application may be a mock, a stub or typed by hand, and
MCP, WebMCP, the API and the command line must all reach the tools. Codex, DeepSeek and two Claude
reviewers argued the design until none objected.

ADR 0025 declared every tool once and ran it on three surfaces through one JavaScript executor. The
command line could not run that executor. A command written beside it would have been a second
implementation of the same tool: the same name, and nothing that makes the answers equal.

Two parts of a call were written in JavaScript although the engine is Rust: the check of the
arguments, and the shape of `validate_plan`'s answer.

## Decision

1. **One implementation.** A tool's answer is computed by one piece of code. The command line calls
   `gf_wasm::call`, the entry point the browser and the MCP server use, and has no logic of its own.
   Since I0521 no answer is put together in JavaScript.
2. **`answer`.** A capability may name the engine operation whose answer is its answer. It then has
   no handler (CAP020, CAP023). Any other tool has one in `crates/gf-tools`. Where the operation is the
   answer, the request is the caller's own, so one the engine cannot read ends as `refused`; a request
   a handler wrote ends as `defect`.
3. **The arguments are checked once, in Rust**, in `tool_answer`, for every surface. The check covers
   the part of JSON Schema the registry can write. A keyword it does not know is a defect, never a
   check left out. ADR 0025 rejected "our own partial JSON Schema interpreter" for results, and that
   stands: results are still checked by validators Ajv compiles. For arguments such a check already
   existed in JavaScript; this decision moves it and adds no second one, and Ajv judges the same
   arguments in the tests (`scripts/parity.test.mjs`, `scripts/tools.test.mjs`).
4. **The ways to fail are declared**: a code, its meaning and the command line's exit code
   (`[[error]]` in `registry/capabilities.toml`). The engine holds the list of codes, and the
   generator refuses another (CAP025). An answer that says no, such as an invalid plan, is an answer
   and exits with 0. Every surface gives the same code: the exception's `code` in WebMCP, `_meta` or
   `error.data` in MCP, the JSON line on standard error on the command line.
5. **What a tool may ask is pinned apart from the registry**: in the engine's table (`OPERATIONS`,
   with a test that lists the public ones) and in the API gate (`TOOL_OPERATIONS` in
   `scripts/api-gate.mjs`). `plan_report` takes the place of `validate` in both: no tool asks for
   the whole report any more.
   Tests put the name of every operation the engine keeps to itself to all four surfaces, as a tool
   and as an argument.
6. **Parity is shown by generated cases.** Valid, boundary and malformed arguments come from the
   schemas, a tool a surface does not offer from the exposure. Answers are compared in canonical
   form. Agreement is not correctness, so expected results are written or computed without the
   engine, and planted faults must be caught.

7. **Surfaces are derived, and a gap is a debt** (I0538, 2027-01-01). This replaces the declared
   `exposure` of ADR 0025 decision 5. A tool is offered on every built surface. One it is not on is
   owed to an open issue (`owed.cli = "I0521"`), and the generator refuses a debt to an issue that is
   closed or is not in the plan (CAP027). A surface nobody built names its issue once (`planned`).
   Every engine operation is offered to tools or says why not, from a closed set: it signs, serves
   the executors, is a step of a trial or is within another operation. "Not yet" is no such reason,
   so a new operation that answers a caller's question cannot be built without its tool. An
   operation that writes with the site's words says so in the same table (`words`), and every
   surface reads them for it. Before this the gate saw only the tools that
   were declared, so an operation with no tool at all was nobody's finding.

## A tool that needs published files

Eight tools read the site's files. The engine has no access to files or to a network, and it gets
none: no host function, no import. Built by I0521 (2027-01-01), agreed by GPT-6 and a second Claude:

- Every surface asks one operation, `tool_answer`, with the tool's name, its arguments and the files
  read so far. The answer is the result, the files the tool still needs, or an error by its code. The
  surface reads them, each inside the allowed paths, and asks again, at most twice: an entry is read
  after its list says it is there. A third request is a defect.
- The engine carries the registry it was built with (`crates/gf-wasm/src/tools.json`), so a served
  `tools.json` can neither loosen a schema nor bind an operation. `tool_answer` is not offered to
  tools, and an operation a tool asks for must be offered to tools and declared by that tool.
- The handlers are a crate of their own, `crates/gf-tools`, that depends on no other crate of the
  workspace: a handler cannot reach a key. `crates/gf-cli/src/tool.rs` and `gf-tools.js` keep no list
  of operations, since they name only `tool_answer`.
- The Rust handlers were compared with the JavaScript ones before those were deleted: 1,564 calls of
  all eight tools in both languages over one built site, and 3,576 more by a second reviewer, with
  one difference kept (a query that starts with the control character U+0085). The wasm module grew
  from 3,763,734 to 3,947,492 bytes.
- The command line reads a built site given by its folder and refuses one whose registry has another
  fingerprint. The fingerprint covers the tools, not the site's texts.

The handlers written in JavaScript are deleted, and with them the generator's reader of their
exports and imports (CAP022, CAP024).

## Consequences

- The first call of any tool loads the engine, the catalogue's tools included, because the engine
  checks the arguments. Nothing is loaded before the first call.
- The command line carries the compiled registry (`crates/gf-cli/src/tools.en.json` and its Czech
  twin, written by `cargo xtask gen`), so `tool describe` works without the site.
- The command line does not repeat the check of results against the output schema. The engine is the
  same code, and the parity test compares its answers with checked ones.
- The matrix of tools and surfaces is generated (`site/static/gen/capability-matrix.json` and the
  wiki page API and Tools).

## Alternatives rejected

- **A JavaScript runtime in the command line.** It would run the same handlers, and add an engine to
  a program whose promise is that it can be read.
- **Commands written by hand beside the tools.** That is what this decision removes.
- **Offering every tool on the command line at once, with adapters.** An adapter that rebuilds an
  answer is a second implementation.

## Limits

WebMCP is tested with an injected tool manager, not in a browser that has WebMCP. The local HTTP
host does not exist (I0482).
