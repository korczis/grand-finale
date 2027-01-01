---
schema: adr/v1
id: adr-0025
kind: adr
title: "One capability registry, composed by module, every surface derived from it"
status: proposed
date: 2026-12-19
tags:
  - api
  - tools
  - engine
provenance:
  origin: authored
---

# 25. One capability registry, composed by module, every surface derived from it

- **Status:** proposed. It becomes accepted when I0480 lands. It answers section 4 of the owner's
  derived-tooling mandate of 2026-12-19 (milestone M022).
- **Date:** 2026-12-19
- **Scope:** `registry/tools.toml`, `registry/capabilities.toml` and `registry/capabilities/`,
  `xtask/src/api.rs`, `crates/gf-wasm/src/lib.rs`, `site/static/js/gf-tools.js` and
  `site/static/js/capabilities/`, `scripts/mcp-server.mjs`, `site/static/js/gf-webmcp.js`,
  `site/static/js/gf-console.js`, `site/templates/gf/api.html`.

## Context

Grand Finale offers six public tools: `list_entities`, `get_entity`, `search_site`,
`validate_plan`, `simulate_scenario` and `explain_run`. They run on three surfaces through one
executor: the API page's console, WebMCP in the browser and the stdio MCP server. The engine
(`gf-model`, `gf-engine`) is one Rust implementation. The browser runs it as WebAssembly through
`gf-wasm`'s raw ABI, and the command line runs it natively through `gf-cli`. No domain decision
is written twice. The binding sites are what is duplicated.

Each fact of a capability today has the owner, consumers and checks listed below, measured at
`a130c3b0` with I0471 (#162) on top:

| Fact | Owner today | Generated consumers | Check | Duplication left |
|---|---|---|---|---|
| A tool's name, texts, example, parameters | `registry/tools.toml` `[[tool]]` | `api/v1/<lang>/tools.json` and the API page's `ex.tools` (`xtask/src/api.rs` `tools`, `input`) | `api.rs` `check`: duplicates, name syntax, refused words, parameter types, required parameters in the example | none |
| A parameter's allowed values | the site's own data (`fill`: kinds, langs, scenarios) | the input schema's `enum` | `scripts/tools.test.mjs`, `tests/e2e/api.spec.mjs` | none |
| A result's shape | `output` in `registry/tools.toml`, normative JSON Schema 2020-12 | `outputSchema` in tools.json, compiled to `site/static/js/gen/tool-outputs.mjs` (I0471) | `tool-outputs.mjs --check`, Ajv in `tools.test.mjs`, the runtime check in `toolbox.call` | none |
| The implementation of a tool | `HANDLERS` in `site/static/js/gf-tools.js`, keyed by name | none | `toolbox()` refuses a registry whose names differ from the handlers' | **the name is written twice**, and every new tool edits the shared executor |
| The engine operations a tool may ask for | `ENGINE_OPS` typed in `xtask/src/api.rs`, and `engine` per tool | `engine` in tools.json, read by `toolbox.call`'s `ask` | `api.rs` `check` | **typed in the generator**: a new read-only operation edits the generator |
| The engine's operations themselves | the `match op` of `call` in `crates/gf-wasm/src/lib.rs` | none | `gf-wasm` tests per operation | **no table**: nothing ties an operation's name to its class (reads, simulates, or signs with a test key) |
| The command line's commands | the hand-written parser of `crates/gf-cli/src/main.rs` | none | `gf-cli` tests | **no mapping** to the tools: `validate`, `describe`, `simulate` and `evaluate` overlap the engine's operations by name only |
| Transport protocol targets | each transport: `MODERN` and `LEGACY` in `scripts/mcp-server.mjs`, `window.toolManager` (draft of 2026-12-16) in `gf-webmcp.js`, OpenAPI 3.1.1 in `api.rs` | the protocols' own fields | `scripts/mcp-server.test.mjs`, `api.spec.mjs` with a fake `toolManager` | none; a transport owns its protocol |
| What a transport shows of a tool | `described()` in `mcp-server.mjs`, `registerTool` in `gf-webmcp.js`, `api.html` | none | the same tests | none; each picks its fields explicitly, so fields added to tools.json do not leak |

The plan's own field types are already derived from Rust: `gf-model`'s `schema` feature derives
`schemars::JsonSchema` for the plan and evidence types, and `xtask` reads them.

## Decision

1. **Where the contract lives.** A capability is declared in a module, one file per module under
   `registry/capabilities/`. The modules are composed by the list in `registry/capabilities.toml`.
   A declaration holds its facts: a namespaced id (`gf.<module>.<name>`) and an integer contract
   version, the alias on each surface (the MCP and WebMCP tool name stays the public name, such as
   `validate_plan`), a behaviour (query or simulation, no effect, deterministic, the cancellation
   it really supports), the exposure (the surfaces it is offered on; absent means not offered), the
   binding, the arguments, the normative output schema, the texts in both languages and the
   example. `registry/tools.toml` keeps the API page's words and the kinds. `xtask` compiles the
   modules into one registry, refuses any conflict, and writes `tools.json` per language plus a
   language-neutral `api/v1/capabilities.json`.
2. **Derived and declared.**
   - Rust owns field types (the plan's, through `schemars`) and the engine's operations: `gf-wasm`
     gets one table of operations, each with its class (`read`, `simulate`, `test_sign`, `sign`).
     The same table drives its dispatch and is read by the generator. `ENGINE_OPS` disappears
     from the generator, and the set it held does not grow: whether a public tool may ask for an
     operation is a decision the table records per operation (`offer`), never inferred from the
     class or the name. When this was decided exactly `validate` and `simulate` were offered to
     tools. I0511 (2026-12-26) adds the three that read the connector contract, `connectors`,
     `connector` and `binding_check`: they answer from the compiled registry, and they hold, resolve
     and return no secret. ADR 0028 (2026-12-30) puts `plan_report`, the report as the tool gives it,
     in the place of `validate`. An operation that signs with a test key is never offered. The compiler refuses a binding to
     any other operation (CAP005).
   - That set is pinned twice more, on purpose: in the API gate (`TOOL_OPERATIONS` in
     `scripts/api-gate.mjs`) and in the executor (`TOOL_OPERATIONS` in `gf-tools.js`). The gate
     must not take what it allows from the data it judges, and the executor must not believe a
     served `tools.json` about what reaches the engine. A widening is therefore a change a
     reviewer sees in the table, the gate, the executor and this record, and `tools.test.mjs`
     fails until all four agree. This is the one duplication this decision keeps, and this is
     its reason (review of #167, 2026-12-19).
   - The declaration owns exposure, aliases, texts, examples and the output contract. These are
     choices, and no sample value can define them.
   - Counts, links, the form's fields and the fingerprint are computed and never written down.
3. **Migration without breaking a consumer.**
   - `tools.json` keeps every field its readers use (`name`, `title`, `description`,
     `inputSchema`, `outputSchema`, `annotations`, `engine`, `example`). It gains `id`,
     `version`, `module`, `behavior`, `exposure` and the registry's `fingerprint`.
   - The handlers leave `gf-tools.js` for one file per module (`site/static/js/capabilities/`). A
     generated module imports them, and `gf-tools.js` imports only that module.
   - `validate_plan` moves first through every surface. The other five follow.
4. **One engine, no governance code in the browser.** The engine stays `gf-model` and `gf-engine`,
   behind `gf-wasm` and `gf-cli`. Catalogue reads stay ordinary handlers over the published JSON.
   Majordomus's capability layer (`apps/majordomus-cli` at `25668f22`) and AlgoGlyph's runtime
   descriptors (`crates/algoglyph-runtime` at `0887038f`) are studied as patterns, and no source
   is copied. Majordomus's layer is part of a command line program and is not a library for a
   browser. Any later copy records its source commit, paths and licence.
5. **Exposure and compatibility targets.** A surface is one of `console`, `webmcp`, `mcp`, `http`
   or `cli`. Each transport keeps its own pinned protocol, and none infers exposure from an
   annotation: `readOnlyHint` describes, and the binding's class enforces. Published operations
   are exactly declared exposure ∩ written handlers ∩ allowed class ∩ the transport's profile.
   The compiler checks the first three, and each transport's test checks the fourth.
6. **Versions and fingerprints.**
   - The registry's fingerprint is the SHA-256 of the compiled language-neutral registry in
     GF-CJ1, through `gf_model::canonical`. Plan and trace digests are untouched.
   - A capability's version rises with any change a caller can notice. I0481 compares the compiled
     registry with the last published one and refuses a breaking change that kept its version.
   - Capabilities do not change plan semantics, so a running cycle's plan and policy pins are not
     affected.
7. **What is dynamic now.**
   - Supported: discovery generated by a build, and availability decided in the running process.
     A tool bound to the engine is unavailable while the engine has not loaded, and WebMCP is
     offered only where the browser has it.
   - Not supported: loading a module, a Rhai package or a new registry into a running page or
     server. That needs a rebuild and a restart, and nothing here claims hot reload.

## Alternatives rejected

- **One file for every capability.** Every addition would edit the same shared file, which is
  the coupling this decision removes.
- **Rewrite the catalogue reads in Rust.** They carry no domain decision, and the mandate asks to
  keep them as data-provider handlers.
- **A macro or a new DSL to declare capabilities.** No repetition shows yet that only a macro
  could remove. Ordinary TOML and Rust types stay inspectable.
- **Our own partial JSON Schema interpreter.** I0471 compiles Ajv's standalone validators from
  the same schemas instead, which the mandate prefers, and a schema Ajv refuses fails the build.
- **A Streamable HTTP MCP server.** I0482's local HTTP host is an execution API, not an MCP
  transport. The two are separate bindings and are not labelled as each other.

## Consequences

- A new capability is a module file, its handler file, its texts, fixtures, assertions and one
  line of `registry/capabilities.toml`. I0483 proves this with a gate over the change's paths.
- `scripts/tool-outputs.mjs` (I0471) reads the compiled registry instead of `registry/tools.toml`.
- Every refusal of the compiler has a stable code, its source file, the capability and a repair
  hint, and each code has a planted-defect test.
- A handler file imports nothing in any form (an `import`, a re-export `from` another file, a
  dynamic `import(` or `require(`): the compiler refuses each such statement (CAP022), so the
  executor's ctx stays the only door to the site's data and the engine. Every form of export counts
  as one, and an export in a form the compiler cannot read is refused as a name nothing declares,
  so no export hides a handler (CAP020). The compiler reads a handler file as a lexer reads the
  language (comments, strings, template literals and regular expressions apart, a statement over
  any comment or line break), and the executor compares the module's real exports with the
  registry again when it starts (gf-tools.js `toolbox`), where no way of writing a file escapes.
- These checks read text, and they are no sandbox: a handler runs with every right of its page or
  process. Every page loads the simulator (`base.html`), which exposes the engine as
  `window.gfEngine` for "Try it with your own keys", the replay of recorded sessions and the
  browser tests, and that engine answers every operation, `sign_test` and `evaluate` included. A
  handler could reach it through a global (`window`, `globalThis`, `new Function(...)`) and skip
  `ask`, and neither the compiler nor `tools.test.mjs` would refuse it. Review of each handler
  file is the control that holds: a handler names nothing but its arguments and `ctx` (review of
  #167, N2, 2026-12-19).
- The API gate compares every fact of each tool in every language with the compiled registry
  (id, version, module, behaviour, exposure, engine, input schema without its words, output
  schema, untrusted-content hint), not only its fingerprint. It refuses a tool or a capability
  listed twice, so that none escapes behind the first, and an alias on a surface that calls the
  capability by its name or does not offer it. It names a list of the wrong shape instead of
  stopping. `tools.json` carries no alias, because its surfaces call a capability by its name and
  its schema admits no other field.
