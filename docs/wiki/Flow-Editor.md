# Flow Editor: edit, validate, sign with the test key, export and simulate a plan in the browser

The editor is a page of the site where a reader edits the reference plan, sees the validator's
report, re-signs it with the public test key, saves it, exports and imports it as JSON, and runs
a fixture scenario against it. It runs the same engine as the command line, compiled to WASM.

> **Landing note.** The editor (`site/static/js/gf-sim.js`, template `site/templates/gf/simulate.html`)
> and its Playwright tests land with PR #2 (`feat/bilingual-site`), which contains PR #1. On the
> site it is the `#editor` section of <https://korczis.github.io/grand-finale/en/simulate/>.

## Status

| Part | Status |
|---|---|
| Field editing, validation report, re-sign with the test key, save, reload, export, import | implemented (PR #2) |
| Simulating the edited plan with a fixture scenario | simulated |
| Drawing the graph, adding or removing nodes and edges in the browser | proposed |
| Signing with a real key in the browser | proposed (no real key handling exists) |

## What it does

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
  saved earlier wins if one exists in `localStorage` under the key `grand-finale.editor.plan/v1`.
- **Edits node fields.** For each node the editor lists the fields that hold a string, a number
  or a list of strings, and lets you change them; a list is typed comma-separated. It does not
  add or remove nodes or edges: edit the exported JSON and import it to change the graph.
- **Validates after every edit.** The report comes from the engine's `validate` operation:
  errors as `code: message` and the authorization state (`valid`, `missing` or
  `invalid: <reason>`).
- **Re-signs.** Any content edit makes the signature stale. **Re-sign** calls the engine's
  `sign_test` operation, which signs with the principal's published test key.
- **Saves and reloads** the plan in `localStorage`; **Reset** returns to the reference plan.
- **Exports** the plan as `<plan id>.plan.json` and **imports** a JSON file. Malformed JSON is
  reported, not loaded.
- **Simulates** the plan with one of the site's fixture scenarios through the engine's `simulate`
  operation. A scenario names its plan id; if your plan's id differs, the editor says so instead
  of running it. An invalid plan is refused by the engine and the reason is shown.

## The engine's browser interface

`crates/gf-wasm` exposes ABI version 1 over a raw C ABI, with no wasm-bindgen:
`gf_alloc(len) -> ptr`, write UTF-8 JSON there, `gf_call(ptr, len) -> u64` returns
`(out_ptr << 32) | out_len`, then `gf_free` both buffers. Requests:

| Request | Answer |
|---|---|
| `{"op": "version"}` | ABI and engine version |
| `{"op": "validate", "plan": {...}}` | the validator's report |
| `{"op": "sign_test", "plan": {...}}` | the plan signed with the principal's test key |
| `{"op": "simulate", "plan": {...}, "scenario": {...}, "until"?: "20d"}` | the simulation result |
| `{"op": "registry"}` | the adapter registry |
| `{"op": "test_public_key", "verifier": "id"}` | a verifier's test public key |

Every answer is `{"ok": true, "result": ...}` or `{"ok": false, "error": "..."}`. The same
dispatch runs natively in tests, so the browser and the command line share one evaluator.

## The palette

The node kinds come from one list, `NODE_KINDS` in `crates/gf-model/src/plan.rs`, which the
editor, the validator and the documentation read:

| Kind | Outcomes | Terminal | What it does |
|---|---|---|---|
| `schedule` | `due` | no | Opens every cycle on the recurrence it declares. |
| `challenge` | `issued`, `unknown` | no | Issues a fresh, cycle-bound challenge on the chosen channels. |
| `window` | `confirmed`, `elapsed`, `unknown` | no | Waits for deliberate confirmation; silence counts only when channel health is verified for the whole window. |
| `branch` | its declared routes, `unknown` | no | A Rhai policy picks one declared route; any failure is unknown. |
| `attestation` | `contact`, `collected`, `unknown` | no | Escalates to registered friends and collects signed attestations. |
| `quorum` | `met`, `unmet`, `unknown` | no | Counts distinct friends attesting no contact against the threshold. |
| `action` | none | yes | A pre-authorized simulated effect behind coordination and a hold. |
| `pause` | none | yes | Stops safely until the principal authorizes a new revision. |
| `complete` | none | yes | Closes the cycle as confirmed or missed. |

## Layout is not authority

Each node may carry `ui: {x, y}` for its position on a canvas. The plan digest excludes `ui`, so
moving a node never invalidates the principal's signature. Everything else does. The editor
shows what the validator inferred (order, required capabilities, implicit pauses); it enforces
nothing. The runtime decides.

## Tests

`tests/e2e/editor.spec.mjs` (PR #2) drives the editor in a real browser: save, reload, edit
(the signature goes stale), re-sign, simulate, list fields, export, import, invalid input, a
plan id that does not match the scenario, and the engine failing to load (HTTP 500).

## Related

[[Plan Schema]] · [[Rhai Policy Cookbook]] · [[Testing and Reproduction]] ·
[Visual plan editor on the site](https://korczis.github.io/grand-finale/en/features/visual-editor/)
