# Testing and Reproduction: the gates, the fixtures, and how to reproduce any trace

The engine is built to be checked by anyone: the same plan, log and `now` give a byte-identical
trace and trace digest on any machine, in the command line and in the browser. This page lists
what is tested, where, and how to reproduce a result yourself. Every scenario is simulated.

> The reader's version: [Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/) in Mechanisms and principles.

## Status

| Gate | Status |
|---|---|
| Rust tests, property tests, fixture expectations, WASM build, MSRV | implemented |
| Browser tests on the built site, WASM against CLI digests | implemented |
| Wiki drift check (`scripts/wiki-sync.sh --check`) | implemented (this wiki's source branch) |

## Continuous integration

On `main` the Pages workflow (`.github/workflows/pages.yml`) calls the Rust gates (`ci.yml`) and the
proofs (`lean.yml`) and deploys only when both and the site job passed, so a commit with a red test
or proof never reaches production. `scripts/deploy-gates.test.mjs` refuses a deploy that skips one.

`.github/workflows/ci.yml`, job `rust`, in this order:

1. `Cargo.lock` names only crates.io and the pinned AlgoGlyph repository.
2. `cargo fmt --all --check`
3. `cargo clippy --workspace --all-targets --locked -- -D warnings`
4. `cargo test --workspace --locked`
5. `cargo xtask gen --check`: the generated fixture plans are current.
6. `cargo run --quiet --locked -p gf-cli -- check fixtures/scenarios`: every scenario meets its
   expectation.
7. `cargo build -p gf-wasm --profile wasm --target wasm32-unknown-unknown --locked`

Job `msrv`: `cargo +1.90 check --workspace --exclude gf-wasm --all-targets --locked`.

## The fixture scenarios

Each scenario (`fixtures/scenarios/*.scenario.json`, `grand-finale.scenario/v1`) plays one
situation and states its expectation: the final state, the result of each cycle, exact intent
counts, and rule ids that must or must not appear.

| Scenario | Expected state | What it proves |
|---|---|---|
| `timely-confirmation` | awaiting | A signed Git response, then an SMS code: nothing escalates. |
| `friend-confirms-contact` | awaiting | After verified silence, a friend's contact closes the cycle. |
| `late-confirmation` | awaiting | A late valid reply during escalation stands the cycle down. |
| `malformed-and-duplicates` | awaiting | Garbage is never interpreted; duplicates count once. |
| `cancel-during-hold` | awaiting | A stand-down during the hold wins; nothing is released. |
| `early-stand-down` | awaiting | A copy sent before its cycle does not swallow the stand-down that arrives in time. |
| `automated-activity` | paused | Commits, posts and a link fetch confirm nothing. |
| `channel-outage` | paused | An outage is `unknown`, not silence. |
| `conflicting-attestations` | paused | A friend who changes their answer abstains; the quorum is indeterminate. |
| `forged-and-replayed` | paused | Replayed, wrong-key, guessed-code and wrong-nonce replies are rejected. |
| `forged-attestations` | paused | Attestations for another revision, with a wrong key or by a stranger do not count. |
| `no-agreement` | paused | One acknowledgment is not node agreement; the action pauses. |
| `cautious-policy` | paused | A different Rhai policy changes behaviour without recompiling. |
| `silent-release` | effected | The full path ends in the simulated release. |
| `partition-recovery` | effected | A stale view fails round 0; round 1 agrees after the partition heals. |
| `evening-walk-missed` | effected | A missed check-in on a class A plan raises one safety notice: no quorum, no document. |
| `cancel-after-effect` | effected | A forged stand-down is rejected; the genuine one after the effect is recorded late. |

## The Rust tests

`crates/gf-engine/tests/semantics.rs`:

| Test | Checks |
|---|---|
| `every_fixture_scenario_meets_its_expectation` | all fifteen scenarios |
| `evaluation_is_deterministic_and_replays_from_the_log` | same inputs, same trace digest |
| `event_order_in_the_input_does_not_change_decisions` | order independence |
| `restart_replays_the_log_and_runs_each_effect_once` | recovery and idempotency |
| `unauthorized_or_stale_revisions_pause` | authorization |
| `static_invariant_s1_refuses_unsafe_graphs` | S1 |
| `runtime_invariant_r1_holds_even_if_validation_is_bypassed` | R1 |
| `policies_only_propose_and_the_host_enforces_bounds` | the policy host |
| `two_policies_change_behavior_without_recompiling` | policies as data |
| `cancellation_versus_decision_ordering` | stand-down timing, ties |
| `export_and_reimport_keep_semantics` | a plan survives a round trip |
| `unknown_fields_and_bad_inputs_are_refused` | `deny_unknown_fields` and bad input |
| `non_monotonic_and_misnumbered_entries_are_refused` | ingestion rules |
| `no_release_without_the_full_path` (property) | random noise never releases |
| `past_decisions_are_stable_as_time_advances` (property) | decisions do not change as `now` moves |
| `spans_in_fixtures_parse` | fixture spans |

Unit tests sit next to the code in `gf-model` (canonical JSON, signatures, time) and
`gf-engine` (policy sandbox, adapters).

## Connector rules: tests, a benchmark and a proof

`crates/gf-connect/tests/modules.rs` runs every case each connector's `config.toml` states.
`cargo bench -p gf-connect --bench rules` measures the same cases and fails when one takes over 2 ms.
`formal/GrandFinale/GrandFinale/Modules.lean` proves that a rule can only refuse (INV-016). A new
connector joins all three by having a folder.

## The browser tests

`tests/e2e/` runs Playwright against the built site, in both languages:

- `simulation.spec.mjs`: every simulation page replays its fixture through the WASM build and
  must reach the trace digest the native engine computed when the site was built, and, when
  `GF_CLI` names the `grand-finale` binary, the digest the command line computes now. A failed
  engine load and a digest mismatch are shown, not hidden.
- `editor.spec.mjs`: the editor (see [[WASM and Browser Editor]]).
- `journey.spec.mjs`, `reader.spec.mjs`, `routes.spec.mjs`: reader paths, phone width,
  keyboard, no-JavaScript reading, every sitemap page, reciprocal language alternates, the 404.
- `coverage.mjs`: a gate that every executable line of the site's own scripts ran.

## Reproduce a trace

1. Take the plan, the evidence log and the instant `now` the trace was computed for (every trace
   records it in its `now` field).
2. Run `grand-finale evaluate <plan.json> <log.jsonl> <now>`; `now` is an instant such as
   `2027-01-16T09:00:00Z`.
3. Compare `trace_digest`. Equal digests mean identical decisions; there is no tolerance and no
   randomness to account for.

A simulation result from `grand-finale simulate --json` carries its `log` and its `trace`, so
the log can be written out one JSON entry per line and replayed with `evaluate`. Test keys are
derived from verifier ids, and Ed25519 signatures are deterministic, so regenerating the fixtures
(`cargo xtask gen`) writes identical bytes.

## Inspect the connector contract

Every connector of the catalog goes through one contract
([ADR 0018](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0018-one-contract-for-every-connector.md)).
The command line reads it, and nothing it does sends, resolves a secret or writes a journal.

```sh
grand-finale connectors list
grand-finale connectors describe potvrzeni-e-mailem
grand-finale connectors check fixtures/plans/journalist.plan.json \
  fixtures/bindings/journalist.signed-webhook.binding.json
```

- `list` prints every connector with its state: built and verified against the provider's
  emulator, or pending with the issue that builds it and what that issue waits for.
- `describe` takes an id or an alias and prints the whole descriptor: its capabilities, limits,
  settings (and which are secret), the proof it reads, its idempotency window, and whether it
  publishes to everyone.
- `check` judges a `grand-finale.binding/v1` document the way the gateway would before any call,
  and exits 1 when the binding does not fit its connector or this plan revision. `problems` lists
  every reason with its code and the field it is about; `error` is the first of them.
- The browser's `connectors`, `connector` and `binding_check` operations give the same JSON; both
  come from `gf_connect::surface`.

## Prepare a connector's configuration

Each connector is one folder under `modules/connectors/`
([ADR 0026](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0026-a-connector-is-a-folder.md)):
its text, its settings (`config.toml`), its Rhai rules (`rules.rhai`) and a generated README. The page of
every built connector has a form made from those settings. It checks what you fill in with
`binding_check` in your browser and gives you the finished `grand-finale.binding/v1` file. It asks
for a secret only by its name, and sends nothing.

```sh
cargo test -p gf-connect --test modules   # every case in every folder, and every refusal
cargo xtask gen                           # the code, the pages and the READMEs from the folders
```

## Replay a safety session

A safety session is a ride or a walk home with an end, regular check-ins, agreed contacts and a
synthetic position. Its recorded cases are in
[`fixtures/safety/`](https://github.com/korczis/grand-finale/tree/main/fixtures/safety).

```sh
grand-finale safety simulate fixtures/safety/motorcycle-ride/route-deviation.scenario.json
grand-finale safety check
```

- `simulate` prints each step the engine recorded, who would be told what, the phase the session
  ended in and the digest of the trace. `--json` prints the result the browser's
  `safety_simulate` gives for the same files. Every alert is simulated; nothing is sent.
- The ride's cases answer three questions first. `route-deviation` leaves the agreed route: the
  contacts are told. In `position-unavailable` the phone reports but does not know where it is: the
  state is unknown and nobody is told. In `missed-check-in` the rider is home but does not end the
  ride: he is reminded, and five minutes later the contacts are told.
- The [rider's page](https://ifever.dev/en/for/motorcycle-riders/#session) shows
  the same cases minute by minute. Its button replays the chosen one with the engine in your browser
  and compares the digest with the recorded one.
- `--session <session.json>` takes another session file. One that was changed after it was signed
  stays a draft and raises nothing, and the command exits with 1.
- `check` replays every case of every session and exits with 1 when one does not end as it says.

## Reproduce a scenario in the browser

Open a simulation at <https://ifever.dev/en/simulate/>. The page
runs the fixture through the WASM engine in your browser and shows whether its trace digest
matches the one computed by the native engine at build time.

## The wiki itself

The wiki's source is `docs/wiki/` in the repository. `scripts/wiki-sync.sh --check` exits
non-zero when a page there differs from the live wiki, so it can gate drift; without flags it
shows the diff of every page it would change, and `--apply <plan digest>` publishes exactly the
diff that was shown. See [[Home]].

## Related

[[Build and Verify]] · [[Evidence and Trust]] · [[Actions and Recovery]] ·
[Simulations](https://ifever.dev/en/simulate/)

## Every changed line is run by a test

CI measures the whole workspace and judges the lines a change adds or modifies
(rule `project.new-code-is-proven`). The same on your machine:

```sh
cargo llvm-cov --workspace --locked --lcov --output-path target/changed.lcov
cargo xtask covered target/changed.lcov origin/main
```

A line no test ran is named by its file and number. One that cannot be run in a test is listed in
`xtask/coverage-exempt.toml` with its reason, and leaves the list when it runs.
