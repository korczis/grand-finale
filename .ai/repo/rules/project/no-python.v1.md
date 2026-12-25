---
id: project.no-python
version: 1
kind: rule
title: No Python; tools are Rust, rules are Rhai, the browser runs WASM
description: The repository holds no Python file and starts no Python. A tool or a gate is a command of `cargo xtask`, a rule a person reads is Rhai in the engine's sandbox, and what the browser computes is the engine compiled to WASM.
statement: Write no Python. A new tool, generator or gate is Rust in `xtask/`; a rule or a policy is Rhai; a computation in the browser is the WASM engine. Each comes with tests that run its every line, and a protocol property comes with its Lean theorem and its row in `formal/invariants.toml`. Keep `cargo xtask languages` green.
status: active
class: blocking
depends_on: []
tags: [language, rust, rhai, wasm, lean, doctrine]

x-majordomus:
  reviewed_because: the command and its tests refuse a Python file and a line that starts Python; a reviewer judges whether a new script belongs in Rust, Rhai or WASM
---

# Rationale

The owner on 2026-12-25, verbatim: "nenavidim python, chci vsude kde to je mozne rhai/rust/wasm +
full test bench lean coverage, enforced, always" (I hate Python, I want Rhai, Rust and WASM
wherever it is possible, with full test, benchmark and Lean coverage, enforced, always).

The four Python files this repository had judged the tables of `formal/`. They needed an interpreter
of their own in CI, their tests started a new process for every case, and nothing measured which of
their lines ran.

# Required behaviour

1. **No Python file, no Python started.** Refused: `*.py`, `*.pyi`, `*.ipynb`, `pyproject.toml`,
   `requirements.txt`, a line that starts `python` or `pip`, and the action that installs it. A
   sentence may name Python. The records under `.ai/` and `PROGRESS.md` keep the commands that were
   run at the time.
2. **Rust, Rhai or WASM.** JavaScript stays where the page and its browser tests need it: the site's
   build, its components and Playwright.
3. **Tested, measured, proved.** A tool is tested in `cargo test`. A property of the protocol is a
   theorem in `formal/GrandFinale/` and a row in `formal/invariants.toml`, which `cargo xtask gen`
   judges against the code on every run. A general algorithm comes from AlgoGlyph with its benchmark
   and proof (`project.algorithms-live-in-algoglyph`).

# How it is checked

`cargo xtask languages` reads every file git tracks. CI runs it in `ci.yml`, `cargo test -p xtask` runs
it over the repository and over lines it must refuse, and the pre-commit hook refuses it by file name when a commit
adds a Python file.

# Failure behaviour

The command exits 1 and names each file, and each `<file>:<line>` that starts Python.
