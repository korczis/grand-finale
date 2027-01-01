# WASM and Browser Editor: the gf_call ABI, the editor component that drives it, and their tests

`crates/gf-wasm` compiles the engine to WebAssembly behind one JSON entry point, so the browser
runs the same validator, simulator and evaluator as the CLI. The site's plan editor is a thin
component over it: it edits node fields, validates, re-signs with the test key, saves, exports,
imports and simulates. All decisions come from the module.

WebAssembly gives the module a memory of its own and no way out but the functions its host hands it
([Haas et al., 2017](#ref-haas-2017)). This module is handed none, so the page can ask it questions and it can ask for nothing.

> **Source.** `crates/gf-wasm`; the editor is `site/static/js/gf-sim.js` with the template
> `site/templates/gf/simulate.html`. On the site it is the `#editor` section of
> <https://ifever.dev/en/simulate/>. The reader's version of the engine boundary:
> [Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/)
> in Mechanisms and principles.

## Status

| Part | Status |
|---|---|
| `gf_call` ABI v1 with every operation below | implemented |
| Field editing, validation report, re-sign with the test key, save, reload, export, import | implemented |
| Simulating the edited plan with a fixture scenario | simulated |
| Drawing the graph, adding and removing steps and connections, undo and redo | implemented |
| Running one path with Ed25519 keys the browser makes (`/simulate/own-keys/`) | implemented (I0097); the release stays simulated |
| Signing an edited plan with a key its owner keeps | proposed |

## The gf-wasm interface

`crates/gf-wasm` exposes ABI version 1 over a raw C ABI, with no wasm-bindgen:
`gf_alloc(len) -> ptr`, write UTF-8 JSON there, `gf_call(ptr, len) -> u64` returns
`(out_ptr << 32) | out_len`, then `gf_free` both buffers. Requests:

| Request | Answer |
|---|---|
| `{"op": "version"}` | ABI and engine version |
| `{"op": "validate", "plan": {...}}` | the validator's report |
| `{"op": "plan_report", "plan": {...}}` | the same report as the tool `validate_plan` gives it, with the questions AlgoGlyph's server can check |
| `{"op": "tool_answer", "name": "search_site", "lang": "en", "args": {...}, "files"?: {...}}` | one call of a public tool: its `result`, the published files it `need`s first, or its `error` with a code |
| `{"op": "sign_test", "plan": {...}}` | the plan signed with the principal's test key |
| `{"op": "simulate", "plan": {...}, "scenario": {...}, "until"?: "20d"}` | the simulation result |
| `{"op": "project", "plan": {...}, "words": {...}}` | the plan as the graph the editor draws, `grand-finale.graph/v1` |
| `{"op": "describe", "plan": {...}, "words": {...}}` | the plan in plain sentences, `grand-finale.plan-in-words/v1` |
| `{"op": "safety_simulate", "session": {...}, "scenario": {...}}` | one case of a safety session replayed: `trace`, `trace_digest`, `moments`, `failures`, the same JSON as `grand-finale safety simulate --json` |
| `{"op": "evaluate", "plan": {...}, "log": [...], "now": "..."}` | the trace of a plan over an evidence log, as `grand-finale evaluate` gives it |
| `{"op": "statement", "plan": {...}, "evidence"?: {...}}` | who signs this evidence (or, without it, the plan) and the exact text to sign |
| `{"op": "safety_validate", "session": {...}}` | whether a safety session is valid: `ok`, `digest`, `problems` |
| `{"op": "safety_sign_test", "session": {...}, "by": "id"}` | the session approved by `by` with its public test key |
| `{"op": "geo_sign_test", "observation": {...}}` | a position observation signed with its observer's test key, for synthetic tracks |
| `{"op": "geo_evaluate", "session": {...}, "entries": [...], "now": "..."}` | the trace of a session's geofences over those observations |
| `{"op": "geo_to_geojson", "geofences": [...]}` | the geofences as a GeoJSON FeatureCollection |
| `{"op": "geo_from_geojson", "geojson": {...}}` | `geofences` read from GeoJSON, with `problems` |
| `{"op": "registry"}` | the node kinds, the adapter registry and the limits of a policy |
| `{"op": "connectors"}` | every connector and where it stands in the connector contract, as `grand-finale connectors list` prints it |
| `{"op": "connector", "id": "id-or-alias"}` | one connector's descriptor and state, as `grand-finale connectors describe` prints it |
| `{"op": "binding_check", "plan": {...}, "binding": {...}}` | whether a binding fits its connector and this plan revision, with every reason why not (`problems`), as `grand-finale connectors check` judges it |
| `{"op": "trial_open", "id", "plan", "channel", "random", "public_key"?, "now"}` | a trial of a connector in the reader's browser ([ADR 0027](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0027-a-connector-is-tried-in-the-readers-browser.md)): the trial's own plan, its challenge's code and expiry, and the checks a browser skips; with a `public_key`, the plan with that key as the person's, for its owner to authorize and answer, or for an attestation the first friend's, with the `reply` they sign |
| `{"op": "trial_judge", "id", "plan", "channel", "answer", "now"}` | the verdict on the pasted answer, read by the connector's own code: `confirmed`, `late` or `refused`, with the rule |
| `{"op": "notice_open", "id", "plan", "message", "random", "now"}` | the same for a connector that sends: the plan runs to its action over synthetic evidence, and the connector words the message (`text`, and `subject` for mail) |
| `{"op": "file_open", "id", "plan", "random", "now"}` | the same for a connector that publishes: the file it would hand over (`name`, `media`, `body`) and its SHA-256 `digest` |
| `{"op": "notice_judge", "sent", "answer"}` | whether that message came back whole: `confirmed` or `refused`, with the rule; quoting and line breaks do not count |
| `{"op": "test_public_key", "verifier": "id"}` | a verifier's test public key |

`words` are the site's strings for one language (`site/static/gen/words.<lang>.json`, generated from
`registry/site.toml`); a missing one is an error that names its key.

Every answer is `{"ok": true, "result": ...}` or `{"ok": false, "error": "..."}`. The same
dispatch runs natively in tests, so the browser and the command line share one evaluator.

The build is `cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown --locked`.
The `wasm` profile sets every key explicitly (`opt-level = "s"`, LTO, one codegen unit,
`panic = "abort"`, stripped), so a machine-wide release profile cannot change what the browser
loads. The engine version the module reports is the workspace version.

## The plan in plain sentences

Above its Simulate button the editor says what the plan will do: when the challenge comes, what
counts as an answer, who can step in and when, what an outage does, and what may be handed over.
`gf_model::describe` composes each sentence from the typed plan and its connections, never from a
template's text, so an edit changes the sentence it is about and the page marks it. Each sentence
links to its step. A plan with mistakes is described as it stands, under a note that it cannot run
and without the promise that uncertainty never leads to a handover; a plan the engine cannot read
has no description. `grand-finale describe <plan.json> --lang cs|en` prints the same sentences, and
`tests/e2e/words.spec.mjs` compares the two on every template, before and after an edit.

## Keys made in the browser

The page `/simulate/own-keys/` (component `gfKeys` in `site/static/js/gf-keys.js`) runs the
maintainer's plan with one Ed25519 key pair per verifier, made by WebCrypto:

1. The component asks `statement` what is to be signed and by whom, and signs that text.
2. It appends the signed evidence to a log and calls `evaluate`, which verifies every signature
   and decides. The component itself decides nothing: what it offers next is read from the trace.
3. The plan and the log can be downloaded; `grand-finale evaluate` reaches the same trace digest.

The private keys are created as not extractable, no operation takes or returns one, and they go
with the page. The virtual time and the health of the channels are given inputs, marked so on the
page. Nothing is sent, and the release is simulated.

## The editor component

The editor is the Alpine component `gfEditor` in `site/static/js/gf-sim.js`. It holds the
plan as JSON and calls the module above for every decision.

```mermaid
flowchart LR
  L[load reference plan<br/>or saved copy] --> E[edit a field]
  E --> V[validate in WASM]
  V -- signature stale --> S[re-sign with test key]
  S --> V
  V --> X[export JSON]
  I[import JSON] --> V
  V --> R[simulate a fixture scenario]
```

- **Loads on use.** The engine (`gf_wasm.wasm`) is fetched only when the editor scrolls into view.
  A failed load is reported in the editor's status line and retried on the next action.
- **Starts from the reference plan.** The site serves the `journalist` fixture plan; a copy you
  saved earlier wins if one exists in `localStorage` under the key `grand-finale.editor.plan/v1`, and
  a `?template=<scenario>` in the address wins over both.
- **Edits node fields.** For each node the editor lists the fields that hold a string, a number
  or a list of strings, and lets you change them; a list is typed comma-separated. A field that
  names another step (a window's `challenge`, a quorum's `attestation`) is a choice of steps.
- **Adds and removes steps.** A new step is a copy of one the plan has, with its settings and the
  steps after it. A removed step takes its connections along. **Undo** and **Redo** bring back
  the exact revision, with its digest and its signature.
- **Draws connections in the graph.** A line from an outcome's dot to a step, or the outcome's
  button at the chosen step and then the step it leads to, sends `gf:wire`; `connect()` changes the
  plan and the validator judges it. Which steps may follow is the editor's one rule
  (`followers()`), and the graph dims the rest. A refusal the connection brought, such as
  `unsafe_path`, is marked at that connection as well as at the effect. Moving or zooming the
  drawing changes nothing in the plan, so the signature stays.
- **Validates after every edit.** The report comes from the engine's `validate` operation:
  errors as `code: message` and the authorization state (`valid`, `missing` or
  `invalid: <reason>`).
- **Re-signs.** Any content edit makes the signature stale. **Re-sign** calls the engine's
  `sign_test` operation, which signs with the principal's published test key.
- **Saves and reloads** the plan in `localStorage`; **Reset** returns to the reference plan.
- **Exports** the plan as `<plan id>.plan.json` and **imports** a JSON file. Malformed JSON is
  reported, not loaded.
- **Simulates** the plan with one of the site's fixture scenarios through the engine's `simulate`
  operation. A scenario names its plan id, and the editor offers only scenarios written for the id of
  your plan; when there is none, **Simulate** is disabled. An invalid plan is refused by the engine and the reason is shown.

## The palette

The node kinds come from one list, `NODE_KINDS` in `crates/gf-model/src/plan.rs`, which the
editor, the validator and the documentation read:

<!-- gf:node-kinds:begin: written by cargo xtask gen -->

| Kind | Outcomes | Terminal | What it does |
|---|---|---|---|
| `schedule` | `due` | no | Opens every cycle on the recurrence it declares. |
| `challenge` | `issued`, `unknown` | no | Issues a fresh, cycle-bound challenge on the chosen channels. |
| `window` | `confirmed`, `elapsed`, `unknown`, `sos` | no | Waits for deliberate confirmation; silence counts only when channel health is verified for the whole window. |
| `branch` | its declared routes, `unknown` | no | A Rhai policy picks one declared route; any failure is unknown. |
| `attestation` | `contact`, `collected`, `unknown` | no | Escalates to registered friends and collects signed attestations. |
| `quorum` | `met`, `unmet`, `unknown` | no | Counts distinct friends attesting no contact against the threshold. |
| `action` | none | yes | A pre-authorized simulated effect behind coordination and a hold. |
| `pause` | none | yes | Stops safely until the principal authorizes a new revision. |
| `complete` | none | yes | Closes the cycle as confirmed or missed. |

<!-- gf:node-kinds:end -->

## Layout is not authority

Each node may carry `ui: {x, y}` for its position on a canvas. The plan digest excludes `ui`, so
moving a node never invalidates the principal's signature. Everything else does. The editor
shows the validator's errors and warnings and the state of the authorization; it enforces nothing,
and the rest of `inferred` stays in the report. The runtime decides.

## Tests

`tests/e2e/editor.spec.mjs` drives the editor in a real browser: save, reload, edit
(the signature goes stale), re-sign, simulate, list fields, export, import, invalid input
and the engine failing to load (HTTP 500).

## Limits

- **The page around the module is trusted.** A script injected into the page could show another
  result than the module gave. The site's Content-Security-Policy narrows this and does not end it.
- **The test key proves nothing about its user.** Anyone can derive it.
- **A saved plan lives in one browser**, unencrypted, until its data are cleared.
- **Equal digests show equal engines**, not a correct one: the browser and the command line are built
  from the same source, so they share its mistakes.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-haas-2017"></a>**Haas et al., 2017.** A. Haas, A. Rossberg, D. L. Schuff, B. L. Titzer, M. Holman, D. Gohman, L. Wagner, A. Zakai, J. F. Bastien. *Bringing the web up to speed with WebAssembly*. Proceedings of the 38th ACM SIGPLAN Conference on Programming Language Design and Implementation, 185-200, 2017. <https://doi.org/10.1145/3062341.3062363>

<!-- gf:references:end -->

## Related

[[Plan Schema]] · [[Rhai Policy Sandbox]] · [[Testing and Reproduction]] ·
[Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/)
