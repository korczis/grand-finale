# Build and Verify: toolchain, the CI commands, the grand-finale CLI and a first simulated run

This page takes you from a clone to a simulated scenario and its trace. Everything runs offline on
your machine. **No command here has an external effect:** simulated effects are written to a
local outbox, and every signature uses the published test keys.

> There are no release binaries; you build from source.
> The reader's version: [Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/) in Mechanisms and principles.

## Status

| Step | Status |
|---|---|
| Build, test and run the command line | implemented |
| The scenarios you run | simulated |
| Real carriers | proposed (registered inert) |

## 1. Get the source

```sh
git clone https://github.com/korczis/grand-finale.git
cd grand-finale
```

The toolchain is pinned in `rust-toolchain.toml` (Rust 1.98.1 with the `wasm32-unknown-unknown`
target; minimum supported Rust 1.90). `rustup` reads the pin, so CI, the WASM build and your
checks use the same compiler.

## 2. Build and test

These are the main commands of CI; every step it runs is listed in [[Testing and Reproduction]]:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask gen --check                              # generated fixtures are current
cargo run --quiet --locked -p gf-cli -- check fixtures/scenarios
cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown --locked
```

`cargo test` without `--workspace` builds the default members of `Cargo.toml` and skips the WASM crate.

## 3. The command line

The binary is `grand-finale` (crate `gf-cli`). Its usage text, from `crates/gf-cli/src/main.rs`:

<!-- gf:usage:begin: written by cargo xtask gen -->

```text
grand-finale <command>

  validate <plan.json>                    validate; print the report (exit 1 when invalid)
  describe <plan.json> [--lang cs|en]     say in plain sentences what the plan will do (exit 1 when
                                          it is invalid)
  digest <plan.json>                      print the plan digest (GF-CJ1, SHA-256)
  sign --test-key <plan.json> [--write]   authorize with the published TEST key of the principal
  simulate <scenario.json> [--plan <plan.json>] [--until <span>] [--json] [--state <dir>]
                                          run a scenario through the evaluator; --state persists
                                          the log, trace and outbox and resumes from them
  evaluate <plan.json> <log.jsonl> <now>  evaluate a log at a virtual instant (JSON trace)
  check [<scenarios-dir>] [--json <file>] run every scenario and check its expectation; --json
                                          also writes the result as grand-finale.scenario-check/v1
  safety simulate <scenario.json> [--session <session.json>] [--json]
                                          replay a safety session (a ride, a walk home): what was
                                          observed, who would be told what, and the trace digest
  safety check [<safety-dir>] [--json <file>]
                                          replay every case of every session and check it
  connectors list                         every connector of the catalog and where it stands in
                                          the connector contract (JSON)
  connectors describe <id-or-alias>       one connector's descriptor and state (JSON)
  connectors check <plan.json> <binding.json>
                                          whether a binding fits its connector and this plan
                                          revision (JSON; exit 1 when it does not)
  tool list [--lang cs|en]                every public tool, and whether it can be called here (JSON)
  tool describe <name> [--lang cs|en]     one tool: its arguments, its answer and its example (JSON)
  tool call <name> --input <json|-> [--site <folder>]
                                          call it as the site and the MCP server do; the answer is
                                          JSON, a refusal is one line of JSON with its code on
                                          standard error, with the exit code the registry declares

Exit codes: 0 ok, 1 invalid or expectation failed, 2 usage; those of tool are in its registry.
```

<!-- gf:usage:end -->

Use `cargo run -q -p gf-cli -- <command>` or build once and call `target/debug/grand-finale`.

## 4. Validate the reference plan

```sh
cargo run -q -p gf-cli -- validate fixtures/plans/journalist.plan.json
cargo run -q -p gf-cli -- digest fixtures/plans/journalist.plan.json
```

To read the plan instead of checking it, ask for it in plain sentences. They are the same
sentences the editor shows above its Simulate button, written by the same function:

```sh
cargo run -q -p gf-cli -- describe fixtures/plans/journalist.plan.json --lang en
```

`validate` prints the report described in [[Plan Schema]]: `ok`, the `digest`, the
`authorization` state, `errors`, `warnings` and what the validator `inferred`. The fixture is
signed with the principal's test key, so its `authorization.digest` field holds the digest that
`digest` prints; if you edit any field other than a node's `ui`, the authorization becomes
invalid and the runtime pauses (`plan.unauthorized`).

## 5. Run a scenario

```sh
cargo run -q -p gf-cli -- simulate fixtures/scenarios/silent-release.scenario.json
```

A scenario (`grand-finale.scenario/v1`) names its plan; the command loads
`fixtures/plans/<plan>.plan.json` next to the scenarios folder unless you pass `--plan`. The
simulator plays the principal, the friends, the channel monitors and the coordinator nodes,
answering only what the engine published.

The human-readable output is a timeline, one line per trace event, followed by a summary
(status, one line per cycle with its path, one line per intent, and the trace digest). The mark
after each timestamp is set in `main.rs`:

| Mark | Event kind |
|---|---|
| `+` | accepted |
| `x` | rejected or violation |
| `~` | ignored or late |
| `!` | intent (a simulated effect) |
| `#` | status |

`silent-release` expects, per its own `expect` block, the state `effected`, one cycle with the
result `effected`, one `simulated_release` intent and the rule ids `window.elapsed_healthy`,
`quorum.met`, `coordination.agreed` and `effect.simulated_release`. If the run does not meet
its expectation, the command prints `EXPECTATION FAILED` lines and exits 1.

Add `--json` for the full result: the scenario id, the evidence `log`, the `trace`, the events
that were never materialized and the expectation failures.

## 6. Keep state between runs

```sh
cargo run -q -p gf-cli -- simulate fixtures/scenarios/silent-release.scenario.json --state /tmp/gf-demo
```

`--state <dir>` keeps `log.jsonl` (the append-only evidence log), `executed.txt` (the effect
ledger), `outbox.jsonl` (simulated effects) and `trace.json`. A second run appends only new log
entries and executes each effect id at most once; a log that is not an extension of the stored
one is refused. See [[Actions and Recovery]].

## 7. Try the other scenarios

`check` runs every fixture scenario and compares it with its expectation:

```sh
cargo run -q -p gf-cli -- check fixtures/scenarios
```

The fixtures and what each proves are listed in [[Testing and Reproduction]]. Their plans are in
`fixtures/plans/`. Two of them, `journalist` and `journalist-cautious`, are the same graph under a
different policy (`cautious-policy` runs the stricter one).

## 8. The same engine in WASM

`cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown` builds
`target/wasm32-unknown-unknown/wasm/gf_wasm.wasm`, the module the site loads for its simulations
and the editor. Its interface is on [[WASM and Browser Editor]]; the site's copy runs
at <https://ifever.dev/en/simulate/>.

## Next

- [[Cycle Evaluation]] for what the trace's rule ids mean.
- [[Plan Schema]] to write your own plan.
- [[Testing and Reproduction]] for every gate and fixture.
