# Benchmarks: how long the engine takes

The editor asks the engine for a verdict on every edit and a connector's form judges every keystroke, so slow code would be felt at once. This page explains how the time is measured, on what, which budget each part has and how to repeat the run. The figures below are a diagnosis of one machine on one day. They are not a claim that the engine is fast.

## What is claimed {#what-is-claimed}

One thing is claimed: a version whose median goes over its budget does not pass the checks. Two benchmarks stand behind it, and the table is read from {{repo:crates/gf-bench/src/lib.rs|the code that measures}}.

{{table:benches}}

The budgets follow from the screen. At 60 frames a second a frame lasts about 16 ms, and what runs on every edit has to fit well inside one. The benchmarks run native code while the browser runs WebAssembly, which is slower, so a budget leaves room for the difference. A run of a scenario answers one click and may take longer.

## Method {#method}

The time of one input is the median of many samples, and a benchmark answers for its slowest input.

1. The input is run once without measuring, so that the first call does not count.
2. The same input is then measured as many times as the table says, one sample after another in one process.
3. The samples are sorted. The report keeps the fastest, the lower quartile, the median, the upper quartile and the slowest.
4. Of all inputs, the one with the slowest median stands for the operation. The budget is compared with that median.

The median is used because a shared machine now and then stops a program for reasons of its own, and one such stop must not decide. The quartiles and the extremes are shown beside it, because the median alone would hide how much the samples differ.

## What is measured {#what-is-measured}

Each benchmark takes its inputs from the repository's own fixtures, and it names none of them.

- **Operations of the engine.** Every operation the engine offers the browser, on every fixture it applies to: {{repo:fixtures/plans|the plans}}, {{repo:fixtures/scenarios|the scenarios}}, {{repo:fixtures/safety|the safety sessions}} and {{repo:fixtures/bindings|the bindings of connectors}}. An operation nobody wrote an input for fails the run ({{repo:crates/gf-wasm/benches/operations.rs|source}}).
- **Rules of the connectors.** The judgement of a configuration, for every built connector and every case its own `config.toml` states ({{repo:crates/gf-connect/benches/rules.rs|source}}).

The operation `evaluate` is the function that decides a cycle; {{chapter:cycle-evaluation|the chapter on cycle evaluation}} describes what it does.

## Figures {#figures}

These figures were measured on the very commit this site was built from. A report of another commit, of changed files or older than {{n:bench_max_age_hours}} h is refused: its figures are not shown, and the page gives the reason. The page also says when there is no report. Neither stops the rest of the site.

<!-- results -->

## Repeating the run {#repeating-the-run}

The run needs the repository, the Rust toolchain it pins and nothing else.

```sh
{{commands:benches}}
```

To get a report as well, name a folder for it: `GF_BENCH_REPORT=target/bench` before the command. With `GF_BENCH_NO_TIME=1` no time is allowed at all and the run has to fail; the checks use this to prove that the budget can be broken.

## Limits {#limits}

The figures say less than they seem to, for five reasons.

- **The machine is shared.** The site is built on a hosted runner that serves others at the same time, and the next build may get another processor. Two builds must not be compared by these figures.
- **It is one run.** The spread is that of samples in one process. It says nothing about how much whole runs differ. A claim about speed would need a controlled machine and repeated runs, and none was made.
- **It is native Rust, not a browser.** The same code compiled to WebAssembly is slower, and by how much depends on the reader's browser and device. Nothing here measures it.
- **Fixtures are small.** They are the plans and logs of the repository. The cost of `evaluate` grows with the length of the log, and no long log is measured.
- **A budget is a ceiling, not a trend.** An operation can become several times slower and still pass.
