//! `cargo xtask verify`: the one entry point from real producer runs to a verification report
//! (ADR 0023, I0450). The same code runs on a laptop and in CI.
//!
//! - `verify run [--step <id>[,<id>...]] [--out <dir>]` runs the steps of registry/verification.toml
//!   (all of them by default), keeps each producer's own output under `<dir>/raw/<step>/`, then
//!   collects. It exits 1 when the report is failed or invalid; an incomplete report (a step not
//!   run) exits 0 and says so.
//! - `verify collect [--out <dir>]` builds `<dir>/report.json`, `judgement.json`, `digest` and
//!   `summary.md` from `<dir>/raw/`, without running anything (CI collects the raw output of
//!   several jobs).
//! - `verify validate <report.json>` checks a report and prints its verdict; exit 1 when invalid.
//! - `verify summarize <report.json> [--base <report.json>] [--base-sha <sha>] [--diff <file>]
//!   [--url <report url>] [--out <file>]` writes the Markdown summary, with the change against the
//!   exact base when one is given.
//!
//! `<dir>` defaults to target/verification. Every step records its exit codes, times and producer
//! versions in `raw/<step>/step.json`; a step that did not run has no folder, and its expectations
//! are missing in the report.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use gf_model::canonical;
use gf_verify::collect::{self, Adapter, Context, Expected, Step};
use gf_verify::coverage::Scope;
use gf_verify::model::{
    CiRun, EvidenceKind, Exclusion, Execution, Expectation, Origin, PullRequest, Report, Source,
    SCHEMA,
};
use gf_verify::{compare, judge, markdown, validate};
use serde::{Deserialize, Serialize};

mod bench;

const MATRIX: &str = "registry/verification.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matrix {
    pub schema: String,
    pub pins: BTreeMap<String, String>,
    pub coverage: CoverageScope,
    pub expect: Vec<Expect>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverageScope {
    pub scope: String,
    pub included: Vec<String>,
    pub excluded: Vec<Excluded>,
    pub branches_because: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excluded {
    pub prefix: String,
    pub because: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub id: String,
    pub kind: String,
    pub producer: String,
    pub mandatory: bool,
    pub step: String,
    pub adapter: String,
    /// What the evidence proves, in each language; the report pages read them.
    #[allow(dead_code)]
    pub en: String,
    #[allow(dead_code)]
    pub cs: String,
}

/// The steps `verify run` knows, in the order it runs them.
pub const STEPS: [&str; 5] = ["rust", "msrv", "scenarios", "lean", "browser"];

fn kind(k: &str) -> Result<EvidenceKind, String> {
    Ok(match k {
        "test" => EvidenceKind::Test,
        "coverage" => EvidenceKind::Coverage,
        "proof" => EvidenceKind::Proof,
        "compile" => EvidenceKind::Compile,
        "scenario" => EvidenceKind::Scenario,
        "benchmark" => EvidenceKind::Benchmark,
        other => return Err(format!("{MATRIX}: unknown kind {other:?}")),
    })
}

/// The matrix, refused when it names an unknown kind, adapter or step, or an id twice.
pub fn matrix(root: &Path) -> Result<(Matrix, Vec<Expected>), String> {
    let text = std::fs::read_to_string(root.join(MATRIX)).map_err(|e| format!("{MATRIX}: {e}"))?;
    let m: Matrix = toml::from_str(&text).map_err(|e| format!("{MATRIX}: {e}"))?;
    if m.schema != "grand-finale.verification-matrix/v1" {
        return Err(format!("{MATRIX}: schema {:?}", m.schema));
    }
    let mut out = Vec::new();
    for e in &m.expect {
        if out.iter().any(|x: &Expected| x.expectation.id == e.id) {
            return Err(format!("{MATRIX}: {} is declared twice", e.id));
        }
        if !STEPS.contains(&e.step.as_str()) {
            return Err(format!(
                "{MATRIX}: {} names an unknown step {:?}",
                e.id, e.step
            ));
        }
        let adapter = Adapter::named(&e.adapter).ok_or_else(|| {
            format!(
                "{MATRIX}: {} names an unknown adapter {:?}",
                e.id, e.adapter
            )
        })?;
        out.push(Expected {
            expectation: Expectation {
                id: e.id.clone(),
                kind: kind(&e.kind)?,
                producer: e.producer.clone(),
                mandatory: e.mandatory,
            },
            step: e.step.clone(),
            adapter,
        });
    }
    Ok((m, out))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// `owner/name` from registry/site.toml's `repo` URL.
fn repository(root: &Path) -> Result<String, String> {
    let text =
        std::fs::read_to_string(root.join("registry/site.toml")).map_err(|e| e.to_string())?;
    let v: toml::Table = toml::from_str(&text).map_err(|e| e.to_string())?;
    v.get("repo")
        .and_then(|r| r.as_str())
        .and_then(|r| r.strip_prefix("https://github.com/"))
        .map(str::to_string)
        .ok_or_else(|| "registry/site.toml: repo is not a GitHub URL".into())
}

/// The commit, and whether (and how) the working tree differs from it. The workspace digest
/// covers the tracked changes and every untracked file that git does not ignore.
pub fn source(root: &Path) -> Result<Source, String> {
    let sha = String::from_utf8_lossy(&git(root, &["rev-parse", "HEAD"])?)
        .trim()
        .to_string();
    let status = git(root, &["status", "--porcelain", "--untracked-files=all"])?;
    let dirty = !status.is_empty();
    let workspace_digest = if dirty {
        let mut bytes = git(root, &["diff", "--binary", "HEAD"])?;
        let untracked = git(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        for name in untracked.split(|b| *b == 0).filter(|n| !n.is_empty()) {
            bytes.extend_from_slice(name);
            bytes.push(0);
            let path = root.join(String::from_utf8_lossy(name).as_ref());
            bytes.extend(std::fs::read(path).unwrap_or_default());
        }
        Some(canonical::sha256_tagged(&bytes))
    } else {
        None
    };
    let reference = std::env::var("GITHUB_REF").ok().or_else(|| {
        git(root, &["symbolic-ref", "-q", "HEAD"])
            .ok()
            .map(|r| String::from_utf8_lossy(&r).trim().to_string())
    });
    Ok(Source {
        repository: repository(root)?,
        sha,
        reference: reference.filter(|r| !r.is_empty()),
        pull_request: pull_request(),
        dirty,
        workspace_digest,
    })
}

/// The pull request of a `pull_request` event, from the event file GitHub writes.
fn pull_request() -> Option<PullRequest> {
    let path = std::env::var("GITHUB_EVENT_PATH").ok()?;
    let event: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let pr = event.get("pull_request")?;
    Some(PullRequest {
        number: pr.get("number")?.as_u64()?,
        head_sha: pr.pointer("/head/sha")?.as_str()?.to_string(),
        base_sha: pr.pointer("/base/sha")?.as_str()?.to_string(),
    })
}

/// A local run, or the GitHub Actions run named by its environment. The trusted publisher reads
/// the run again from GitHub before it trusts any of this.
fn execution(repository: &str, tools: BTreeMap<String, String>, started: i64) -> Execution {
    let env = |k: &str| std::env::var(k).ok();
    let ci = (env("GITHUB_ACTIONS").as_deref() == Some("true")).then(|| {
        let run_id = env("GITHUB_RUN_ID")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let attempt = env("GITHUB_RUN_ATTEMPT")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        CiRun {
            run_id,
            attempt,
            workflow: env("GITHUB_WORKFLOW").unwrap_or_default(),
            job: env("GITHUB_JOB").unwrap_or_default(),
            event: env("GITHUB_EVENT_NAME").unwrap_or_default(),
            url: validate::run_url(repository, run_id, attempt),
        }
    });
    Execution {
        origin: if ci.is_some() {
            Origin::Ci
        } else {
            Origin::Local
        },
        ci,
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        tools,
        started_ms: started,
        ended_ms: now_ms(),
    }
}

/// What a step records about itself in `raw/<step>/step.json`.
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct StepRecord {
    pub step: String,
    /// The checkout the step ran in: producers write absolute paths, and collect makes them
    /// relative to this root, which in CI is another job's folder.
    pub root: String,
    pub exits: BTreeMap<String, i32>,
    pub versions: BTreeMap<String, String>,
    pub started_ms: i64,
    pub ended_ms: i64,
}

/// One command of a step: its label, the program and arguments, the folder and extra variables.
struct Cmd {
    label: &'static str,
    argv: Vec<String>,
    dir: PathBuf,
    env: Vec<(String, String)>,
    /// A file the command's standard output is written to.
    stdout: Option<PathBuf>,
}

/// The parts of a command line, joined.
fn line(parts: &[&[&str]]) -> Vec<String> {
    parts
        .iter()
        .flat_map(|p| p.iter().map(|a| a.to_string()))
        .collect()
}

fn cmd(label: &'static str, dir: &Path, argv: &[&str]) -> Cmd {
    Cmd {
        label,
        argv: argv.iter().map(|a| a.to_string()).collect(),
        dir: dir.to_path_buf(),
        env: vec![],
        stdout: None,
    }
}

fn execute(c: &Cmd) -> Result<i32, String> {
    eprintln!("verify: [{}] {}", c.label, c.argv.join(" "));
    let mut command = Command::new(&c.argv[0]);
    command
        .args(&c.argv[1..])
        .current_dir(&c.dir)
        .envs(c.env.iter().cloned());
    if let Some(path) = &c.stdout {
        let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        command.stdout(Stdio::from(file));
    }
    let status = command
        .status()
        .map_err(|e| format!("{}: {e}", c.argv[0]))?;
    // A signal leaves no code; it is recorded as 128 + 1 so it never reads as success.
    Ok(status.code().unwrap_or(129))
}

/// The first line of a tool's `--version`, minus its name: `cargo-nextest 0.9.154 (...)` gives
/// `0.9.154`.
fn version_of(dir: &Path, argv: &[&str]) -> String {
    let out = Command::new(argv[0])
        .args(&argv[1..])
        .current_dir(dir)
        .output();
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let first = text.lines().next().unwrap_or("").trim();
    first
        .split_whitespace()
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))
        .unwrap_or(first)
        .trim_end_matches(',')
        .to_string()
}

/// `export KEY='value'` lines of `cargo llvm-cov show-env --sh`, as variables.
pub fn shell_exports(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("export ") else {
            continue;
        };
        let Some((key, raw)) = rest.split_once('=') else {
            continue;
        };
        let value = match raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
            Some(quoted) => quoted.replace("'\\''", "'"),
            None => raw.to_string(),
        };
        out.push((key.to_string(), value));
    }
    out
}

/// The workspace's declared oldest Rust, from Cargo.toml's `rust-version`.
fn rust_version(root: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let v: toml::Table = toml::from_str(&text).map_err(|e| e.to_string())?;
    v.get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("rust-version"))
        .and_then(|r| r.as_str())
        .map(str::to_string)
        .ok_or_else(|| "Cargo.toml: no workspace.package.rust-version".into())
}

fn check_pins(root: &Path, m: &Matrix) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    for (tool, pinned) in &m.pins {
        let sub = tool.strip_prefix("cargo-").unwrap_or(tool);
        let have = version_of(root, &["cargo", sub, "--version"]);
        if &have != pinned {
            return Err(format!(
                "{tool} is {have:?}, the matrix pins {pinned}: cargo install --locked {tool}@{pinned}"
            ));
        }
        found.insert(tool.clone(), have);
    }
    Ok(found)
}

/// Runs one step into `raw/<step>/`, replacing what an earlier run left there.
fn run_step(root: &Path, raw: &Path, step: &str) -> Result<StepRecord, String> {
    let dir = raw.join(step);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let out = |name: &str| dir.join(name).to_string_lossy().to_string();
    let mut record = StepRecord {
        step: step.into(),
        root: root.to_string_lossy().to_string(),
        started_ms: now_ms(),
        ..Default::default()
    };
    // The tests run on every crate, as `cargo test --workspace` did. The MSRV check leaves out
    // gf-wasm, as CI's msrv job always has: it is built for the browser with the pinned toolchain.
    let workspace = ["--workspace", "--locked"];
    let msrv_workspace = ["--workspace", "--exclude", "gf-wasm", "--locked"];
    let mut cmds: Vec<Cmd> = Vec::new();
    match step {
        "rust" => {
            record.versions.insert(
                "nextest".into(),
                version_of(root, &["cargo", "nextest", "--version"]),
            );
            record.versions.insert(
                "llvm-cov".into(),
                version_of(root, &["cargo", "llvm-cov", "--version"]),
            );
            let junit = root.join("target/nextest/ci/junit.xml");
            if junit.exists() {
                std::fs::remove_file(&junit).map_err(|e| format!("{}: {e}", junit.display()))?;
            }
            let shown = Command::new("cargo")
                .args(["llvm-cov", "show-env", "--sh"])
                .current_dir(root)
                .output()
                .map_err(|e| format!("cargo llvm-cov show-env: {e}"))?;
            let mut env = shell_exports(&String::from_utf8_lossy(&shown.stdout));
            // The instrumented binaries go where `cargo llvm-cov report` reads them.
            if let Some((_, dir)) = env
                .iter()
                .find(|(k, _)| k == "CARGO_LLVM_COV_TARGET_DIR")
                .cloned()
            {
                env.push(("CARGO_TARGET_DIR".into(), dir));
            }
            let with_env = |mut c: Cmd| {
                c.env = env.clone();
                c
            };
            // Every command runs with show-env's variables, so the build, the profiles and the
            // report all use the same target directory.
            cmds.push(with_env(cmd(
                "clean",
                root,
                &["cargo", "llvm-cov", "clean", "--workspace"],
            )));
            let mut list = with_env(Cmd {
                label: "list",
                argv: line(&[
                    &["cargo", "nextest", "list"],
                    &workspace,
                    &["--message-format", "json"],
                ]),
                ..cmd("list", root, &["cargo"])
            });
            list.stdout = Some(dir.join("list.json"));
            cmds.push(list);
            cmds.push(with_env(Cmd {
                label: "test",
                argv: line(&[
                    &["cargo", "nextest", "run"],
                    &workspace,
                    &["--profile", "ci", "--no-fail-fast"],
                ]),
                ..cmd("test", root, &["cargo"])
            }));
            cmds.push(with_env(cmd(
                "json",
                root,
                &[
                    "cargo",
                    "llvm-cov",
                    "report",
                    "--json",
                    "--output-path",
                    &out("coverage.json"),
                ],
            )));
            cmds.push(with_env(cmd(
                "lcov",
                root,
                &[
                    "cargo",
                    "llvm-cov",
                    "report",
                    "--lcov",
                    "--output-path",
                    &out("coverage.lcov"),
                ],
            )));
        }
        "msrv" => {
            let msrv = format!("+{}", rust_version(root)?);
            record.versions.insert(
                "cargo".into(),
                version_of(root, &["cargo", &msrv, "--version"]),
            );
            cmds.push(Cmd {
                argv: line(&[
                    &["cargo", &msrv, "check"],
                    &msrv_workspace,
                    &["--all-targets"],
                ]),
                ..cmd("check", root, &["cargo"])
            });
        }
        "scenarios" => {
            record
                .versions
                .insert("gf-cli".into(), env!("CARGO_PKG_VERSION").into());
            let cli = ["cargo", "run", "--quiet", "--locked", "-p", "gf-cli", "--"];
            let (scenarios, safety) = (out("scenarios.json"), out("safety.json"));
            cmds.push(Cmd {
                argv: line(&[&cli, &["check", "fixtures/scenarios", "--json", &scenarios]]),
                ..cmd("scenarios", root, &["cargo"])
            });
            cmds.push(Cmd {
                argv: line(&[
                    &cli,
                    &["safety", "check", "fixtures/safety", "--json", &safety],
                ]),
                ..cmd("safety", root, &["cargo"])
            });
        }
        "lean" => {
            let project = root.join("formal/GrandFinale");
            record.versions.insert(
                "lean".into(),
                version_of(&project, &["lake", "env", "lean", "--version"]),
            );
            cmds.push(cmd("build", &project, &["lake", "build"]));
            cmds.push(cmd(
                "check",
                root,
                &["python3", "formal/check.py", "--json", &out("check.json")],
            ));
        }
        "browser" => {
            if !root.join("site/public/index.html").exists() {
                return Err("the browser step tests the built site: run `node scripts/site-build.mjs` first".into());
            }
            // package.json's own script, the one CI and a developer run.
            let mut test = cmd("test", root, &["npm", "run", "--silent", "test:e2e"]);
            test.env
                .push(("GF_REPORT_JSON".into(), out("playwright.json")));
            cmds.push(test);
        }
        other => {
            return Err(format!(
                "unknown step {other:?}; the steps are {}",
                STEPS.join(", ")
            ))
        }
    }
    for c in &cmds {
        let code = execute(c)?;
        record.exits.insert(c.label.into(), code);
        // A failed build leaves nothing to check; the record keeps which command stopped.
        if code != 0 && matches!(c.label, "clean" | "list" | "build") {
            break;
        }
    }
    if step == "rust" {
        // nextest's store is `target/nextest` of .config/nextest.toml, under the workspace root.
        let junit = root.join("target/nextest/ci/junit.xml");
        if junit.exists() {
            std::fs::copy(&junit, dir.join("junit.xml"))
                .map_err(|e| format!("{}: {e}", junit.display()))?;
        }
    }
    record.ended_ms = now_ms();
    let json = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("step.json"), json + "\n").map_err(|e| e.to_string())?;
    Ok(record)
}

/// The steps found under a raw folder, the producer versions they reported, and the earliest start.
struct Found {
    steps: BTreeMap<String, Step>,
    /// The checkout each step ran in.
    roots: BTreeMap<String, String>,
    tools: BTreeMap<String, String>,
    started: i64,
}

/// Reads every step folder under `raw`.
fn read_steps(raw: &Path) -> Result<Found, String> {
    let mut steps = BTreeMap::new();
    let mut roots = BTreeMap::new();
    let mut tools = BTreeMap::new();
    let mut started = i64::MAX;
    let Ok(entries) = std::fs::read_dir(raw) else {
        return Ok(Found {
            steps,
            roots: BTreeMap::new(),
            tools,
            started: now_ms(),
        });
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(text) = std::fs::read_to_string(dir.join("step.json")) else {
            continue;
        };
        let record: StepRecord =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", dir.display()))?;
        started = started.min(record.started_ms);
        let mut files = BTreeMap::new();
        for f in std::fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let name = f.file_name().to_string_lossy().to_string();
            if name != "step.json" && f.path().is_file() {
                files.insert(name, std::fs::read(f.path()).map_err(|e| e.to_string())?);
            }
        }
        roots.insert(record.step.clone(), record.root.clone());
        for (k, v) in &record.versions {
            tools.insert(k.clone(), v.clone());
        }
        steps.insert(
            record.step.clone(),
            Step {
                exits: record.exits,
                versions: record.versions,
                files,
            },
        );
    }
    let started = if started == i64::MAX {
        now_ms()
    } else {
        started
    };
    Ok(Found {
        steps,
        roots,
        tools,
        started,
    })
}

/// Builds and writes the report of what `<out>/raw/` holds. Returns the report and its verdict.
/// The coverage scope the matrix declares, rooted at `root`.
fn scope(root: &Path, m: &Matrix) -> Scope {
    Scope {
        name: m.coverage.scope.clone(),
        root: root.to_string_lossy().to_string(),
        included: m.coverage.included.clone(),
        excluded: m
            .coverage
            .excluded
            .iter()
            .map(|e| Exclusion {
                prefix: e.prefix.clone(),
                because: e.because.clone(),
            })
            .collect(),
        branches_because: m.coverage.branches_because.clone(),
    }
}

pub fn collect_into(root: &Path, out: &Path) -> Result<(Report, judge::Judgement), String> {
    let (m, expected) = matrix(root)?;
    let Found {
        steps,
        roots,
        tools,
        started,
    } = read_steps(&out.join("raw"))?;
    let source = source(root)?;
    let ctx = Context {
        root: root.to_string_lossy().to_string(),
        coverage: scope(root, &m),
    };
    // Each producer's paths are made relative to the checkout its step ran in.
    let runs = expected
        .iter()
        .map(|e| {
            let mut ctx = ctx.clone();
            if let Some(r) = roots.get(&e.step) {
                ctx.root = r.clone();
                ctx.coverage.root = r.clone();
            }
            collect::run(e, steps.get(&e.step), &ctx)
        })
        .collect();
    let report = Report {
        schema: SCHEMA.into(),
        execution: execution(&source.repository, tools, started),
        source,
        expected: expected.iter().map(|e| e.expectation.clone()).collect(),
        runs,
    };
    let problems = validate::validate(&report);
    if !problems.is_empty() {
        return Err(format!(
            "the collected report is not valid:\n  {}",
            problems.join("\n  ")
        ));
    }
    let digest = validate::digest(&report)?;
    let judgement = judge::judge(&report);
    let write = |name: &str, text: String| {
        std::fs::write(out.join(name), text).map_err(|e| format!("{name}: {e}"))
    };
    write("report.json", crate::util::json_pretty(&report))?;
    write("judgement.json", crate::util::json_pretty(&judgement))?;
    write("digest", format!("{digest}\n"))?;
    write(
        "summary.md",
        markdown::summary(&report, &judgement, &digest, None, None),
    )?;
    Ok((report, judgement))
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// A report read as untrusted data: bounded in size before it is parsed.
fn read_report(path: &str) -> Result<Report, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() > gf_verify::limits::INPUT_BYTES {
        return Err(format!(
            "{path}: larger than {} bytes",
            gf_verify::limits::INPUT_BYTES
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

fn print_verdict(j: &judge::Judgement, out: &Path) {
    let word = match j.completeness {
        gf_verify::model::Completeness::Passed => "passed",
        gf_verify::model::Completeness::Failed => "FAILED",
        gf_verify::model::Completeness::Incomplete => "incomplete (not a pass)",
    };
    println!(
        "verify: {word}; {} missing, {} incomplete, {} failed, {} broken, {} flaky, {} not run",
        j.missing.len(),
        j.incomplete.len(),
        j.failed.len(),
        j.broken.len(),
        j.flaky.len(),
        j.not_run.len()
    );
    for id in j
        .missing
        .iter()
        .chain(j.incomplete.iter().map(|(id, _)| id))
    {
        println!("  missing or incomplete: {id}");
    }
    for id in j.failed.iter().chain(&j.broken) {
        println!("  failed: {id}");
    }
    println!("verify: report in {}", out.display());
}

/// `key=value` lines for `$GITHUB_OUTPUT`. Every value is a number, a validated commit or a fixed
/// text, so none can carry a newline into the file.
fn outputs(t: &validate::Trusted, j: &judge::Judgement) -> String {
    let (conclusion, title) = judge::check_run(j.completeness);
    format!(
        "pull_request={}\ntested_sha={}\nbase_sha={}\nconclusion={conclusion}\ntitle={title}\n",
        t.pull_request.map(|n| n.to_string()).unwrap_or_default(),
        t.tested_sha,
        t.base_sha.clone().unwrap_or_default(),
    )
}

/// GitHub keeps a comment to 65 536 characters; a longer summary is cut at a line, and says so.
pub const COMMENT_BYTES: usize = 60_000;

fn bounded_comment(text: String) -> String {
    if text.len() <= COMMENT_BYTES {
        return text;
    }
    let mut cut = COMMENT_BYTES;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let end = text[..cut].rfind('\n').map_or(cut, |i| i + 1);
    format!(
        "{}\n_The summary is cut at {COMMENT_BYTES} bytes; the whole report is the run's verification-report artifact._\n",
        &text[..end]
    )
}

/// `cargo xtask verify ...`; the exit code is 1 for a failed or invalid report.
pub fn main(root: &Path, args: &[String]) -> Result<bool, String> {
    let out = flag(args, "--out").map_or_else(|| root.join("target/verification"), PathBuf::from);
    match args.first().map(String::as_str) {
        Some("run") => {
            let (m, _) = matrix(root)?;
            let chosen: Vec<String> = match flag(args, "--step") {
                Some(list) => list.split(',').map(str::to_string).collect(),
                None => STEPS.iter().map(|s| s.to_string()).collect(),
            };
            // The pinned cargo tools are the Rust step's producers; other steps need none.
            if chosen.iter().any(|s| s == "rust") {
                let tools = check_pins(root, &m)?;
                eprintln!("verify: pinned tools {tools:?}");
            }
            std::fs::create_dir_all(out.join("raw")).map_err(|e| e.to_string())?;
            let mut failed_commands = Vec::new();
            for step in &chosen {
                let record = run_step(root, &out.join("raw"), step)?;
                for (label, code) in record.exits.iter().filter(|(_, c)| **c != 0) {
                    failed_commands.push(format!("{step}/{label} exited {code}"));
                }
            }
            let (_, j) = collect_into(root, &out)?;
            print_verdict(&j, &out);
            // A gate never gets weaker than the commands it runs: any command that failed fails
            // the run, whatever the report could read.
            for f in &failed_commands {
                println!("  command failed: {f}");
            }
            Ok(failed_commands.is_empty()
                && j.completeness != gf_verify::model::Completeness::Failed)
        }
        Some("collect") => {
            let (_, j) = collect_into(root, &out)?;
            print_verdict(&j, &out);
            Ok(j.completeness != gf_verify::model::Completeness::Failed)
        }
        Some("validate") => {
            let path = args.get(1).ok_or("verify validate <report.json>")?;
            let report = read_report(path)?;
            let problems = validate::validate(&report);
            for p in &problems {
                println!("invalid: {p}");
            }
            if problems.is_empty() {
                println!("valid; digest {}", validate::digest(&report)?);
                print_verdict(&judge::judge(&report), Path::new(path));
            }
            Ok(problems.is_empty())
        }
        Some("trust") => {
            // The publisher's check of a report from an untrusted run: it prints the GitHub outputs
            // the publisher acts on, or refuses with every problem named.
            let path = args.get(1).ok_or("verify trust <report.json> --repository <owner/name> --run-id <id> --head-sha <sha>")?;
            let report = read_report(path)?;
            let repository = flag(args, "--repository").ok_or("--repository is required")?;
            let run_id = flag(args, "--run-id")
                .and_then(|v| v.parse().ok())
                .ok_or("--run-id <number> is required")?;
            let head = flag(args, "--head-sha").ok_or("--head-sha is required")?;
            let t = validate::trusted(&report, repository, run_id, head)
                .map_err(|p| format!("{path} is not trusted:\n  {}", p.join("\n  ")))?;
            print!("{}", outputs(&t, &judge::judge(&report)));
            Ok(true)
        }
        Some("bench") => {
            let n = flag(args, "--iterations").map_or(Ok(20), str::parse::<u32>)
                .map_err(|e| format!("--iterations: {e}"))?
                .max(1);
            let b = bench::measure(root, &out, n, 50_000)?;
            std::fs::write(out.join("bench.json"), crate::util::json_pretty(&b))
                .map_err(|e| format!("bench.json: {e}"))?;
            print!("{}", bench::table(&b));
            Ok(true)
        }
        Some("summarize") => {
            let path = args.get(1).ok_or("verify summarize <report.json>")?;
            let report = read_report(path)?;
            let problems = validate::validate(&report);
            if !problems.is_empty() {
                return Err(format!("{path} is not valid:\n  {}", problems.join("\n  ")));
            }
            let base = flag(args, "--base").map(read_report).transpose()?;
            let comparison = match (flag(args, "--base-sha"), flag(args, "--diff")) {
                (Some(sha), Some(diff)) => {
                    let text = std::fs::read_to_string(diff).map_err(|e| format!("{diff}: {e}"))?;
                    let changes = compare::changed_lines(&text).map_err(|e| e.to_string())?;
                    let c = compare::compare(base.as_ref(), &report, sha);
                    let cov = report.runs.iter().find_map(|r| r.coverage.as_ref());
                    let empty = gf_verify::model::Coverage {
                        scope: String::new(),
                        included: vec![],
                        excluded: vec![],
                        lines: gf_verify::model::Measurement::Measured { covered: 0, total: 0 },
                        functions: gf_verify::model::Measurement::Measured { covered: 0, total: 0 },
                        regions: gf_verify::model::Measurement::Measured { covered: 0, total: 0 },
                        branches: gf_verify::model::Measurement::NotMeasured { because: "no coverage run".into() },
                        files: vec![],
                    };
                    let patch = compare::patch(cov.unwrap_or(&empty), &changes);
                    Some((c, patch))
                }
                (None, None) => None,
                _ => return Err("--base-sha and --diff go together".into()),
            };
            let j = judge::judge(&report);
            let digest = validate::digest(&report)?;
            let text = bounded_comment(markdown::summary(
                &report,
                &j,
                &digest,
                comparison.as_ref().map(|(c, p)| (c, p)),
                flag(args, "--url"),
            ));
            match flag(args, "--out") {
                Some(file) => std::fs::write(file, text).map_err(|e| format!("{file}: {e}"))?,
                None => print!("{text}"),
            }
            Ok(true)
        }
        _ => Err("usage: cargo xtask verify run [--step <id>,...] [--out <dir>] | collect [--out <dir>] | validate <report.json> | summarize <report.json> [--base <report.json> --base-sha <sha> --diff <file>] [--url <url>] [--out <file>] | bench [--iterations <n>] [--out <dir>]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_matrix_names_known_steps_kinds_and_adapters() {
        let root = crate::root();
        let (m, expected) = matrix(&root).unwrap();
        assert_eq!(m.expect.len(), expected.len());
        assert!(m.pins.contains_key("cargo-nextest") && m.pins.contains_key("cargo-llvm-cov"));
        for e in &m.expect {
            assert!(
                !e.cs.is_empty() && !e.en.is_empty(),
                "{} needs both texts",
                e.id
            );
        }
        assert!(kind("guess").is_err());
    }

    #[test]
    fn show_env_exports_are_read_with_their_quotes() {
        let text = "export A='x y'\nexport B=1\nexport C='it'\\''s'\nnot a line\nexport D\n";
        assert_eq!(
            shell_exports(text),
            [
                ("A".into(), "x y".into()),
                ("B".into(), "1".into()),
                ("C".into(), "it's".into())
            ]
        );
    }

    #[test]
    fn a_long_comment_is_cut_at_a_line_and_says_so() {
        assert_eq!(bounded_comment("short\n".into()), "short\n");
        let long = "ab\n".repeat(COMMENT_BYTES);
        let cut = bounded_comment(long);
        assert!(cut.len() < COMMENT_BYTES + 200);
        assert!(cut.ends_with("verification-report artifact._\n"));
        assert!(cut.contains("ab\n\n_The summary is cut"));
        // A multi-byte character at the bound is never split.
        let wide = "\u{17e}".repeat(COMMENT_BYTES);
        assert!(bounded_comment(wide).starts_with('\u{17e}'));
    }

    #[test]
    fn the_outputs_carry_no_newline_from_the_report() {
        let t = validate::Trusted {
            pull_request: Some(3),
            tested_sha: "a".repeat(40),
            base_sha: Some("b".repeat(40)),
        };
        let j = judge::Judgement {
            completeness: gf_verify::model::Completeness::Incomplete,
            missing: vec![],
            incomplete: vec![],
            failed: vec![],
            broken: vec![],
            flaky: vec![],
            not_run: vec![],
            open_proofs: vec![],
            unexpected: vec![],
            optional_missing: vec![],
            outcomes: BTreeMap::new(),
        };
        let out = outputs(&t, &j);
        assert_eq!(out.lines().count(), 5);
        assert!(out.starts_with("pull_request=3\ntested_sha=aaaa"));
        let push = validate::Trusted {
            pull_request: None,
            base_sha: None,
            ..t
        };
        assert!(outputs(&push, &j).contains("pull_request=\n"));
        assert!(out.contains("conclusion=action_required\n"));
    }

    #[test]
    fn the_declared_rust_version_and_repository_are_read() {
        let root = crate::root();
        assert_eq!(rust_version(&root).unwrap(), "1.90");
        assert_eq!(repository(&root).unwrap(), "korczis/grand-finale");
    }
}
