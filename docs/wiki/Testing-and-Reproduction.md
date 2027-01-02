# Testing and Reproduction: the gates, the fixtures, and how to reproduce any trace

The engine is built to be checked by anyone: the same plan, log and `now` give a byte-identical
trace and trace digest on any machine, in the command line and in the browser. This page lists
what is tested, where, and how to reproduce a result yourself. Every scenario is simulated.

Three kinds of evidence are kept apart. A scenario shows one case. A property test looks for a
counterexample among random ones, after [Claessen and Hughes, 2000](#ref-claessen-2000). A theorem in Lean 4 ([de Moura and Ullrich, 2021](#ref-moura-2021)) holds for every plan
and log of the model, and says nothing about the Rust code by itself. The model has
its own limits: it is older than the safety notices, and does not cover them
([`formal/README.md`](https://github.com/korczis/grand-finale/blob/main/formal/README.md)).

> The reader's version: [Rust, Rhai and WASM](https://ifever.dev/en/architecture/rust-rhai-wasm/) in Mechanisms and principles.

## Status

| Gate | Status |
|---|---|
| Rust tests, property tests, fixture expectations, WASM build, MSRV | implemented |
| Browser tests on the built site, WASM against CLI digests | implemented |
| Wiki drift check (`scripts/wiki-sync.sh --check`) | implemented |

## Continuous integration

On `main` the Pages workflow (`.github/workflows/pages.yml`) calls the Rust gates (`ci.yml`) and the
proofs (`lean.yml`) and deploys only when both and the site job passed, so a commit with a red test
or proof never reaches production. `scripts/deploy-gates.test.mjs` refuses a deploy that skips one, and an action
named by a tag instead of a commit.

Every day `.github/workflows/daily.yml` compares the commit production serves with the trunk
(`scripts/production-current.mjs`: a merged commit may wait 24 hours), asks the former addresses, opens
three pages in a browser to find a script we do not ship, and checks `Cargo.lock` and
`package-lock.json` against the published advisories. A failure opens an issue, which a person closes. GitHub stops the
schedule of a public repository after 60 days without activity; `gh workflow enable daily.yml` starts it
again.

### The way back from a bad deploy

The production check (`verify`) runs after the deploy, so a fault it finds is already live. The site of
every run on `main` is kept for 14 days, and running the `deploy` job of the last good run again serves
that site without a new build:

```sh
gh run list --workflow pages.yml --branch main --status success   # the last good run
run=<its id>
# its site must still be there: site-published-<attempt>, expired false
gh api "repos/korczis/grand-finale/actions/runs/$run/artifacts" --jq '.artifacts[] | [.name, .expired, .expires_at]'
job=$(gh run view "$run" --json jobs --jq '.jobs[] | select(.name == "deploy").databaseId') &&
  sha=$(gh run view "$run" --json headSha --jq .headSha) && [ -n "$job" ] && [ -n "$sha" ] &&
  gh run rerun --job "$job" && sleep 10 &&
  gh run watch "$run" --exit-status &&                            # deploy, then verify on production
  served=$(curl -fsS "https://ifever.dev/revision.txt?t=$(date +%s)") && [ "$served" = "$sha" ] && echo "back on $sha"
```

It is back only when the last line is printed. A site whose artifact has expired is built again by
`gh run rerun "$run"`, which takes as long as a deploy. GitHub runs a run again for 30 days at most; after
that the way back is a commit that reverts the fault.

`main` still holds the fault, and the next merge would serve it again, so its revert or repair follows at
once.

The steps of `.github/workflows/ci.yml`, in order:

<!-- gf:ci:begin: written by cargo xtask gen from .github/workflows/ci.yml -->

| Job | Step |
|---|---|
| `rust` | Toolchain (rust-toolchain.toml) |
| `rust` | Lockfile resolves only public sources |
| `rust` | No evidence of an earlier run |
| `rust` | fmt |
| `rust` | clippy |
| `rust` | test |
| `rust` | Generated files are current (cargo xtask gen --check) |
| `rust` | Every connector has its tests, benchmark, theorem and the other parts |
| `rust` | Every connector has its benchmark (cargo xtask bench --smoke) |
| `rust` | Keep the raw benchmark results |
| `rust` | Every fixture scenario meets its expectation, and the examples in the code hold |
| `rust` | Keep what the producers wrote, for the verification report |
| `rust` | The README's terminal shows what its commands print (scripts/terminal-record.mjs) |
| `rust` | Every theorem, test, rule and scenario that formal/ names exists |
| `rust` | No Python (rule project.no-python) |
| `rust` | wasm build (the browser engine) |
| `rust` | The connector contract builds for the browser too (ADR 0018) |
| `connectors` | Toolchain (rust-toolchain.toml) with llvm-tools |
| `connectors` | cargo-llvm-cov |
| `connectors` | 100 % of gf-connect |
| `connectors` | The rules of every connector answer within their budget |
| `connectors` | Every operation of the engine answers within its budget |
| `connectors` | A call of a tool on the command line answers within its budget |
| `connectors` | A benchmark over its budget is refused |
| `every-line` | Toolchain (rust-toolchain.toml) with llvm-tools |
| `every-line` | cargo-llvm-cov |
| `every-line` | cargo-nextest (pinned in registry/verification.toml) |
| `every-line` | Test and measure the workspace |
| `every-line` | Every line ran |
| `every-line` | Keep what the producers wrote, for the verification report |
| `msrv` | Toolchain (rust-toolchain.toml), for cargo xtask |
| `msrv` | Rust 1.90 (rust-version in Cargo.toml) |
| `msrv` | check |
| `msrv` | Keep what the producers wrote, for the verification report |

<!-- gf:ci:end -->

## The fixture scenarios

Each scenario (`fixtures/scenarios/*.scenario.json`, `grand-finale.scenario/v1`) plays one
situation and states its expectation: the final state, the result of each cycle, exact intent
counts, and rule ids that must or must not appear.

<!-- gf:scenarios:begin: written by cargo xtask gen from fixtures/scenarios -->

61 scenarios.

| Expected state | Scenario | What happens |
|---|---|---|
| awaiting | `cancel-during-hold` | Stand-down during the hold |
| awaiting | `defense-account-takeover` | Two channels confirm: the cycle closes |
| awaiting | `defense-blackmail` | A signed duress reply and the friends' quorum hand the limited bundle to the lawyer |
| awaiting | `defense-cut-off-refused` | An outage, a forged reply, then the principal's own reply: no notice |
| awaiting | `defense-duress-reply-refused` | A duress reply with the wrong nonce is refused, and the check-in confirms |
| awaiting | `defense-duress-reply` | An ordinary check-in after a duress reply does not erase the notice |
| awaiting | `defense-forced-disable` | A coerced stand-down does not stop the independent verification |
| awaiting | `defense-safe-departure` | A checkpoint answered in time closes the cycle |
| awaiting | `defense-seized-phone-refused` | A revocation signed by another key is refused |
| awaiting | `defense-threatened-witness` | The witness's duress reply hands the signed statement to the lawyer |
| awaiting | `early-stand-down` | A stand-down sent early and again during the hold |
| awaiting | `friend-confirms-contact` | A friend confirms contact |
| awaiting | `friends-disagree` | Friends disagree |
| awaiting | `late-confirmation` | A late confirmation stands the cycle down |
| awaiting | `malformed-and-duplicates` | Malformed input and duplicates |
| awaiting | `timely-confirmation` | Timely deliberate confirmation |
| awaiting | `trusted-person-reaches` | A trusted person gets in touch |
| effected | `cancel-after-effect` | A stand-down after the effect is recorded, not rewritten |
| effected | `defense-compromised-contact` | A revoked friend is excluded and the two others make the quorum |
| effected | `defense-custodian-pressure` | A revoked custodian is excluded and the two others agree |
| effected | `defense-detention` | Verified silence and two friends hand the instructions to the lawyer |
| effected | `defense-evidence-destruction` | Verified silence releases the pinned archive after a 72-hour hold |
| effected | `defense-forged-reassurance` | Forged reassurances are refused and verified silence tells the flatmate |
| effected | `defense-intimate-image-blackmail` | A signed request for help tells the specialist counsel |
| effected | `defense-journalist-under-pressure` | Verified silence releases the text, and its delivery is acknowledged |
| effected | `defense-risky-meeting` | A missed return from a risky meeting tells the companion |
| effected | `defense-safe-departure-missed` | A missed checkpoint tells the two helpers |
| effected | `defense-seized-phone` | A revoked key cannot reassure; verified silence tells the sister |
| effected | `defense-stalking` | A signed escalation tells the safe contact |
| effected | `defense-temporary-delegation` | Verified silence hands the bounded instructions to the colleague |
| effected | `defense-whistleblower` | Revocation-checked evidence releases the bundle to the counsel |
| effected | `evening-walk-missed` | A missed check-in on an evening walk raises one safety notice |
| effected | `family-archive-handover` | A family archive reaches the brother after verified silence |
| effected | `maintainer-handover` | A handover runbook reaches the named successor after verified silence |
| effected | `partition-recovery` | Divided network, then recovery |
| effected | `ride-without-a-return` | A ride without a return |
| effected | `silent-release` | Verified silence leads to a simulated release |
| paused | `automated-activity` | Activity is not confirmation |
| paused | `cautious-policy` | Same silence, cautious policy |
| paused | `channel-outage` | Channel outage: unknown, not silence |
| paused | `conflicting-attestations` | Conflicting attestations |
| paused | `defense-account-takeover-refused` | One taken-over account is not enough |
| paused | `defense-blackmail-refused` | A duress reply signed with another key is refused |
| paused | `defense-compromised-contact-refused` | Two revoked friends leave too few to vouch |
| paused | `defense-custodian-pressure-refused` | Two revoked custodians: the one left cannot vouch alone |
| paused | `defense-cut-off` | Cut off for the whole window: unknown, the plan pauses and tells nobody |
| paused | `defense-detention-refused` | Forged attestations do not make a quorum |
| paused | `defense-evidence-destruction-refused` | A forged reply and no attestations pause the plan |
| paused | `defense-forced-disable-refused` | A duress reply on a channel the challenge did not use is refused |
| paused | `defense-forged-reassurance-refused` | Forged replies without health data pause the plan |
| paused | `defense-intimate-image-blackmail-refused` | A request for help from another key is refused |
| paused | `defense-journalist-under-pressure-refused` | Two channels down: no verified silence |
| paused | `defense-risky-meeting-refused` | An incomplete health report is not silence |
| paused | `defense-safe-departure-refused` | An expired checkpoint reply during an outage pauses |
| paused | `defense-stalking-refused` | An escalation for another cycle is refused |
| paused | `defense-temporary-delegation-refused` | Unreachable nodes: no agreement, no delegation |
| paused | `defense-threatened-witness-refused` | A duress reply for another cycle is refused |
| paused | `defense-whistleblower-refused` | Without revocation data the evidence is unverified |
| paused | `forged-and-replayed` | Forged and replayed responses |
| paused | `forged-attestations` | Forged attestations |
| paused | `no-agreement` | Coordinators never reach agreement |

<!-- gf:scenarios:end -->

## The Rust tests

The tests the other pages rest on, a selection from `crates/gf-engine/tests/semantics.rs`. The whole
list is `cargo test --workspace -- --list`.

| Test | Checks |
|---|---|
| `every_fixture_scenario_meets_its_expectation` | every scenario in `fixtures/scenarios/` |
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

`crates/gf-engine/tests/defense.rs` holds semantics 2 (ADR 0019): the duress reply and its track, the
corroborated stand-down and revocation. Three of its tests are properties over random logs:
`no_log_gives_an_effect_off_its_path`, `no_log_shows_the_principal_what_a_reply_was` and
`no_answered_track_shows_in_the_principals_view`.

The defensive scenarios (`fixtures/scenarios/defense-*.scenario.json`) play that semantics from the plan to the
page: each has a main run and a refused one, and `xtask/src/defense.rs` refuses a page whose refused run ended
in an effect. `tests/e2e/defense.spec.mjs` opens every such page and replays its refused run in the editor.

`crates/gf-engine/tests/semantics_1.rs` holds semantics 1 still: one digest over the traces of 200 random
runs, computed by the same file on the trunk before semantics 2.

Unit tests sit next to the code in `gf-model` (canonical JSON, signatures, time) and
`gf-engine` (policy sandbox, adapters).

## Every line of Rust is run by a test

CI measures the whole workspace and judges every line of code in it, old and new
(rule `project.new-code-is-proven`). The same on your machine:

```sh
cargo xtask verify run --step rust
cargo xtask covered target/verification/raw/rust/coverage.lcov
```

Measure without optimisation. With a `[profile.dev]` above `opt-level = 0` in your own cargo
configuration the compiler inlines small functions into the tests and their lines read as unrun; put
`CARGO_PROFILE_DEV_OPT_LEVEL=0` before the first command.

A line no test ran is named by its file and number. A line of closing brackets, and one that only
stops the program because nothing may reach it (`unreachable!`, `panic!`), asks for no test. That a
line ran says that a test reached it, not that the test would notice every mistake in it. One that cannot be run in a test is listed in
`xtask/coverage-exempt.toml` with its reason, and leaves the list when it runs.

## Every line of the scripts is run by a test

The scripts in `scripts/` build and check the site. Their tests are judged by the same gate, after a
build of the site and with AlgoGlyph checked out at the revision `Cargo.toml` pins:

```sh
node scripts/site-build.mjs
ALGOGLYPH_DIR=<checkout> npm run test:scripts
```

Without `ALGOGLYPH_DIR` the tests against the real oracles are skipped and the gate names the lines
they would have run. One file is exempt: `scripts/site-build.mjs` is the build itself, which CI runs whole.

## Every operation of the engine has a benchmark

`cargo bench -p gf-wasm --bench operations` measures every operation the engine offers the browser
(`OPERATIONS` in `crates/gf-wasm/src/lib.rs`) on every fixture it applies to: the plans, the
scenarios, the safety sessions and the connector bindings. The median of 31 runs may take 4 ms for an
operation that reads or signs and 60 ms for one that runs a scenario. An operation nobody wrote a
request for fails the run. The figures are of the native build on the machine that ran them; the
WASM build is slower.

## A call for help: tests and a proof

`crates/gf-engine/tests/class_a.rs` and `class_boundary.rs` raise signed, forged and unrouted SOS
calls. `formal/GrandFinale/GrandFinale/Sos.lean` proves over a model of the window and of the path that
such a call raises a notice and nothing else (INV-017).

## The routes of a plan: tests and a proof

Before a plan runs, the validator refuses one with a route to an effect that does not leave a window
on `elapsed` and a quorum on `met` (invariant S1). `Static.lean` proves that its verdict is exact: it
accepts a plan when, and only when, the evaluator would allow the effect after every route there is
(INV-018). `crates/gf-model/tests/passes.rs` ties the proof to the code. On random graphs the kernel's
answer equals that of walking every route, and each of the 16 combinations of outcomes is judged as
in the proof.

## A page for every invariant

Each row of `formal/invariants.toml` has a page in both languages
([Proofs](https://ifever.dev/en/proofs/)), written by `xtask/src/proofs.rs`. The page keeps two facts
apart. "Proven in the model" gives the theorem, its place in the Lean source and what it assumes.
"Exercised in the code" gives the Rust tests and the scenarios. A recorded gap follows them at once,
and the index lists the invariants with a gap as a group of their own. The plain wording, the
assumptions and the rules an invariant stands behind are typed in its row and reviewed by a person:
no check compares a sentence with the theorem.

`cargo xtask gen --check` refuses a row without its texts in both languages, so no invariant can lack
its page. It also refuses a theorem, a test or a rule that the repository does not have.
`proofs.spec.mjs` reads the rows again and compares them with the built pages, and it follows the links
from an invariant to its rules and scenarios and back.

## Connector rules: tests, a benchmark and a proof

`crates/gf-connect/tests/modules.rs` runs every case each connector's `config.toml` states.
`cargo bench -p gf-connect --bench rules` measures the same cases and fails when one takes over 2 ms.
`formal/GrandFinale/GrandFinale/Modules.lean` proves that a rule can only refuse (INV-016).

A connector's rules are a sum of the shared checks of `modules/connectors/shared/rules.rhai`.
`Rules.lean` models each check by hand and proves exactly when it finds nothing. From the sum
`cargo xtask gen` writes `Connectors.lean`: for every built connector a theorem that says exactly
which configurations its rules accept, and each case of its `config.toml` decided by the same model.
The proof is about that model, not about the Rhai interpreter. Three things tie the two together: the
sum is read from the Rhai source, both must give every case the same answer, and
`crates/gf-connect/tests/shared_rules.rs` runs each shared check in the sandbox on 512 random
configurations and requires the answer its theorem states.

## Every connector by its parts

`cargo xtask connectors --matrix` lists each built connector with the evidence of ten parts: the API
document, the MCP tools, the form, the real trial, the example, the page in both languages, the Rhai
rules, the tests, the Lean theorem and the benchmark. A trial counted as 0 is a reason given on the page, not a
trial. With `--check` it refuses a part that is
missing. `registry/connector-gaps.toml` names the accepted gaps with their issue; CI compares it with
the list of the commit a change starts from, so it only shrinks. The page of all connectors shows the same matrix.

## The browser tests

`tests/e2e/` runs Playwright against the built site, in both languages:

- `simulation.spec.mjs`: every simulation page replays its fixture through the WASM build and
  must reach the trace digest the native engine computed when the site was built, and, when
  `GF_CLI` names the `grand-finale` binary, the digest the command line computes now. A failed
  engine load and a digest mismatch are shown, not hidden.
- `connector-trial.spec.mjs`: every trial of a connector, at phone and desktop width. A true answer is
  accepted; a changed or cut one and the answer to another trial are refused; nothing of a trial
  reaches an address, a request or the storage. A built connector without a trial shows its reason.
  No mail, SMS or messenger application is opened by a test.
- `editor.spec.mjs`: the editor (see [[WASM and Browser Editor]]).
- `journey.spec.mjs`, `reader.spec.mjs`, `routes.spec.mjs`: reader paths, phone width,
  keyboard, no-JavaScript reading, every sitemap page, reciprocal language alternates, the 404.
- `proofs.spec.mjs`: the page of every invariant against its row (see above)
  and its drawing: readable at 390 and 1280 px, with no name wider than its card.
- `top-links.spec.mjs`: the reference links of the top bar in both languages, from 390 to 1536 px, on
  both sides of each breakpoint and in a wide font: nothing wraps, is cut or overlaps, and each
  target is at least 44 px.
- `coverage.mjs`: a gate that every executable line of every script under `site/static/js` ran. The
  scripts are found by git; the generated output checks are not judged there, with the reason.
- `scripts/near-limit.mjs`: after the suite, a warning that names every test that used more than two
  thirds of its own time limit, so it is split before a slower runner fails it. It fails nothing.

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
for a secret only by its name, and sends nothing. No connector is operational: only emulators have
answered them. One that a host refuses as well, because its binding would have to be signed first
([ADR 0018](https://github.com/korczis/grand-finale/blob/main/.ai/repo/adrs/0018-one-contract-for-every-connector.md)),
says so in the verdict: only the simulator runs it.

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

## Limits

- **Full line coverage is not correctness.** It shows that a line ran, not that its result was
  checked.
- **A property test samples.** That it found no counterexample is not a proof that none exists.
- **The model and the code are linked by tests, not by a proof.** `formal/invariants.toml` names
  them and records each gap.
- **Everything runs on synthetic data.** No result here is about a real provider, network or person.

## References

<!-- gf:references:begin: written by cargo xtask gen from registry/references.toml -->

- <a id="ref-claessen-2000"></a>**Claessen and Hughes, 2000.** K. Claessen, J. Hughes. *QuickCheck: a lightweight tool for random testing of Haskell programs*. Proceedings of the fifth ACM SIGPLAN International Conference on Functional Programming, 268-279, 2000. <https://doi.org/10.1145/351240.351266>
- <a id="ref-moura-2021"></a>**de Moura and Ullrich, 2021.** L. de Moura, S. Ullrich. *The Lean 4 theorem prover and programming language*. Automated Deduction (CADE 28), Lecture Notes in Computer Science, 625-635, 2021. <https://doi.org/10.1007/978-3-030-79876-5_37>

<!-- gf:references:end -->

## Related

[[Build and Verify]] · [[Evidence and Trust]] · [[Actions and Recovery]] ·
[Simulations](https://ifever.dev/en/simulate/)
