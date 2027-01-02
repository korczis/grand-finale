//! `cargo xtask verify`: the one way from real producer runs to a verification report (ADR 0023,
//! I0450). The same code runs on a laptop and in CI.
//!
//! - `verify run [--step <id>[,<id>...]] [--out <dir>]` runs the steps of
//!   registry/verification.toml and keeps each producer's own output under `<dir>/raw/<step>/`. It
//!   fails when a command of a step fails. Without `--step` it runs them all, then collects.
//! - `verify collect [--out <dir>]` builds `<dir>/report.json`, `judgement.json`, `digest` and
//!   `summary.md` from `<dir>/raw/`, without running anything (CI collects what several jobs left).
//!   It fails unless the report passed: a failed one and an incomplete one alike.
//! - `verify validate <report.json>` checks a report and prints its verdict; it fails for an
//!   invalid one.
//!
//! `<dir>` defaults to target/verification. Every step records its commit, exit codes, times and
//! producer versions in `raw/<step>/step.json`. A step that did not run has no folder, and its
//! expectations are missing in the report; one that ran on another commit is refused.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use gf_model::canonical;
use gf_verify::collect::{self, Adapter, Context, Expected, Step};
use gf_verify::coverage::Scope;
use gf_verify::model::{
    CiRun, Completeness, EvidenceKind, Exclusion, Execution, Expectation, Origin, PullRequest,
    Report, Source, SCHEMA,
};
use gf_verify::{judge, limits, markdown, validate};
use serde::{Deserialize, Serialize};

const MATRIX: &str = "registry/verification.toml";
const USAGE: &str = "usage: cargo xtask verify run [--step <id>,...] [--out <dir>] | collect [--out <dir>] | validate <report.json> | publish <site dir> [--out <dir>]";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Matrix {
    schema: String,
    pins: BTreeMap<String, String>,
    coverage: CoverageScope,
    expect: Vec<Expect>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CoverageScope {
    scope: String,
    included: Vec<String>,
    excluded: Vec<Exclusion>,
    branches_because: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    id: String,
    kind: EvidenceKind,
    producer: String,
    mandatory: bool,
    step: String,
    adapter: String,
    /// What the evidence proves, in each language.
    en: String,
    cs: String,
}

/// The steps `verify run` knows, in the order it runs them.
const STEPS: [&str; 6] = ["rust", "doctests", "msrv", "scenarios", "lean", "browser"];

/// The matrix, refused when it names an unknown adapter or step, an id twice, or no words.
fn matrix(text: &str) -> Result<(Matrix, Vec<Expected>), String> {
    let m: Matrix = toml::from_str(text).map_err(|e| format!("{MATRIX}: {e}"))?;
    if m.schema != "grand-finale.verification-matrix/v1" {
        return Err(format!("{MATRIX}: schema {:?}", m.schema));
    }
    let mut out: Vec<Expected> = Vec::new();
    for e in &m.expect {
        let wrong = |what: String| Err(format!("{MATRIX}: {} {what}", e.id));
        if out.iter().any(|x| x.expectation.id == e.id) {
            return wrong("is declared twice".into());
        }
        if !STEPS.contains(&e.step.as_str()) {
            return wrong(format!("names an unknown step {:?}", e.step));
        }
        if e.en.is_empty() || e.cs.is_empty() {
            return wrong("does not say what it proves in both languages".into());
        }
        let Some(adapter) = Adapter::named(&e.adapter) else {
            return wrong(format!("names an unknown adapter {:?}", e.adapter));
        };
        out.push(Expected {
            expectation: Expectation {
                id: e.id.clone(),
                kind: e.kind,
                producer: e.producer.clone(),
                mandatory: e.mandatory,
            },
            step: e.step.clone(),
            adapter,
        });
    }
    Ok((m, out))
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as i64)
}

/// One command of a step: its label, the program and arguments, the folder and extra variables.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cmd {
    label: &'static str,
    argv: Vec<String>,
    dir: PathBuf,
    env: Vec<(String, String)>,
    /// A file the command's standard output is written to.
    stdout: Option<PathBuf>,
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

/// What this tool asks of the machine, so that a test can answer for it.
trait Host {
    /// Runs a command to its end and gives its exit code.
    fn run(&self, c: &Cmd) -> Result<i32, String>;
    /// What a command writes to its standard output; an error when it fails.
    fn say(&self, dir: &Path, argv: &[&str]) -> Result<Vec<u8>, String>;
    /// A variable of the environment.
    fn env(&self, name: &str) -> Option<String>;
}

struct Machine;

impl Host for Machine {
    fn run(&self, c: &Cmd) -> Result<i32, String> {
        eprintln!("verify: [{}] {}", c.label, c.argv.join(" "));
        let mut command = Command::new(&c.argv[0]);
        command
            .args(&c.argv[1..])
            .current_dir(&c.dir)
            .envs(c.env.iter().cloned());
        if let Some(path) = &c.stdout {
            let file =
                std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
            command.stdout(Stdio::from(file));
        }
        let status = command
            .status()
            .map_err(|e| format!("{}: {e}", c.argv[0]))?;
        // A signal leaves no code; it is recorded as 128 + 1 so it never reads as success.
        Ok(status.code().unwrap_or(129))
    }

    fn say(&self, dir: &Path, argv: &[&str]) -> Result<Vec<u8>, String> {
        let out = Command::new(argv[0])
            .args(&argv[1..])
            .current_dir(dir)
            .output();
        let out = out.map_err(|e| format!("{}: {e}", argv[0]))?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("{}: {why}", argv.join(" ")));
        }
        Ok(out.stdout)
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }
}

fn said(host: &dyn Host, dir: &Path, argv: &[&str]) -> Result<String, String> {
    let out = host.say(dir, argv)?;
    Ok(String::from_utf8_lossy(&out).trim().to_string())
}

/// A text of a TOML file, by its keys.
fn text_of(path: &Path, keys: &[&str]) -> Result<String, String> {
    let table: toml::Table = read(path)?
        .parse()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut at = Some(&toml::Value::Table(table)).cloned();
    for key in keys {
        at = at.and_then(|v| v.get(key).cloned());
    }
    at.and_then(|v| v.as_str().map(str::to_string))
        .ok_or_else(|| format!("{}: no {}", path.display(), keys.join(".")))
}

/// `owner/name` from registry/site.toml's `repo` URL.
fn repository(root: &Path) -> Result<String, String> {
    let url = text_of(&root.join("registry/site.toml"), &["repo"])?;
    url.strip_prefix("https://github.com/")
        .map(str::to_string)
        .ok_or_else(|| "registry/site.toml: repo is not a GitHub URL".into())
}

/// The commit, and how the working tree differs from it, when it does: the digest covers the
/// tracked changes and every untracked file that git does not ignore.
fn tested(root: &Path, host: &dyn Host) -> Result<(String, Option<String>), String> {
    let git = |args: &[&str]| host.say(root, &[&["git"], args].concat());
    let sha = said(host, root, &["git", "rev-parse", "HEAD"])?;
    if git(&["status", "--porcelain", "--untracked-files=all"])?.is_empty() {
        return Ok((sha, None));
    }
    let mut bytes = git(&["diff", "--binary", "HEAD"])?;
    let untracked = git(&["ls-files", "--others", "--exclude-standard", "-z"])?;
    for name in untracked.split(|b| *b == 0).filter(|n| !n.is_empty()) {
        bytes.extend_from_slice(name);
        bytes.push(0);
        let path = root.join(String::from_utf8_lossy(name).as_ref());
        bytes.extend(std::fs::read(path).unwrap_or_default());
    }
    Ok((sha, Some(canonical::sha256_tagged(&bytes))))
}

/// What the report is about: the commit, and the changed tree of this checkout or of any step.
fn source(
    root: &Path,
    host: &dyn Host,
    sha: String,
    changed: Option<String>,
) -> Result<Source, String> {
    // A detached checkout is on no branch: then only CI names the reference.
    let branch = || said(host, root, &["git", "symbolic-ref", "-q", "HEAD"]).ok();
    Ok(Source {
        repository: repository(root)?,
        sha,
        reference: host.env("GITHUB_REF").or_else(branch),
        pull_request: pull_request(host),
        dirty: changed.is_some(),
        workspace_digest: changed,
    })
}

/// The pull request of a `pull_request` event, from the event file GitHub writes.
fn pull_request(host: &dyn Host) -> Option<PullRequest> {
    let event = std::fs::read(host.env("GITHUB_EVENT_PATH")?).ok()?;
    let event: serde_json::Value = serde_json::from_slice(&event).ok()?;
    let pr = event.get("pull_request")?;
    Some(PullRequest {
        number: pr.get("number")?.as_u64()?,
        head_sha: pr.pointer("/head/sha")?.as_str()?.to_string(),
        base_sha: pr.pointer("/base/sha")?.as_str()?.to_string(),
    })
}

/// A local run, or the GitHub Actions run named by its environment.
fn execution(repository: &str, found: &Found, host: &dyn Host) -> Execution {
    let number = |k: &str| host.env(k).and_then(|v| v.parse().ok());
    let word = |k: &str| host.env(k).unwrap_or_default();
    let ci = host.env("GITHUB_ACTIONS").map(|_| {
        let run_id = number("GITHUB_RUN_ID").unwrap_or(0);
        let attempt = number("GITHUB_RUN_ATTEMPT").unwrap_or(1) as u32;
        CiRun {
            run_id,
            attempt,
            workflow: word("GITHUB_WORKFLOW"),
            job: word("GITHUB_JOB"),
            event: word("GITHUB_EVENT_NAME"),
            url: validate::run_url(repository, run_id, attempt),
        }
    });
    let ended_ms = now_ms();
    Execution {
        origin: ci.as_ref().map_or(Origin::Local, |_| Origin::Ci),
        ci,
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        tools: found.tools.clone(),
        started_ms: found.started.unwrap_or(ended_ms).min(ended_ms),
        ended_ms,
    }
}

/// What a step records about itself in `raw/<step>/step.json`.
#[derive(Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StepRecord {
    step: String,
    /// The commit the step ran on.
    sha: String,
    /// How the tree differed from that commit; absent when it did not.
    workspace_digest: Option<String>,
    /// The checkout the step ran in: producers write absolute paths, and collect makes them
    /// relative to this root, which in CI is another job's folder.
    root: String,
    exits: BTreeMap<String, i32>,
    versions: BTreeMap<String, String>,
    started_ms: i64,
    ended_ms: i64,
}

/// The version in the first line of a tool's `--version`: `cargo-nextest 0.9.154 (...)` gives
/// `0.9.154`.
fn version(line: &str) -> String {
    let first = line.lines().next().unwrap_or_default();
    let number = |w: &&str| w.starts_with(|c: char| c.is_ascii_digit());
    let found = first.split_whitespace().find(number).unwrap_or(first);
    found.trim_end_matches(',').to_string()
}

/// `export KEY='value'` lines of `cargo llvm-cov show-env --sh`, as variables.
fn shell_exports(text: &str) -> Vec<(String, String)> {
    let assigned = text.lines().filter_map(|l| l.strip_prefix("export "));
    assigned
        .filter_map(|a| a.split_once('='))
        .map(|(key, raw)| {
            let quoted = raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\''));
            let value = quoted.map_or(raw.to_string(), |q| q.replace("'\\''", "'"));
            (key.to_string(), value)
        })
        .collect()
}

/// The pinned cargo tools are the ones installed.
fn check_pins(root: &Path, m: &Matrix, host: &dyn Host) -> Result<(), String> {
    for (tool, pinned) in &m.pins {
        let sub = tool.strip_prefix("cargo-").unwrap_or(tool);
        let have = said(host, root, &["cargo", sub, "--version"]).unwrap_or_default();
        if &version(&have) != pinned {
            return Err(format!(
                "{tool} is {:?}, the matrix pins {pinned}: cargo install --locked {tool}@{pinned}",
                version(&have)
            ));
        }
    }
    Ok(())
}

/// Each producer of a step with the version it reported.
type Versions = Vec<(&'static str, String)>;

/// nextest's store is `target/nextest` of .config/nextest.toml, under the workspace root.
const JUNIT: &str = "target/nextest/ci/junit.xml";

/// What a step runs, writing into `dir`, and the producers whose versions it records.
fn commands(
    root: &Path,
    dir: &Path,
    step: &str,
    host: &dyn Host,
) -> Result<(Vec<Cmd>, Versions), String> {
    let out = |name: &str| dir.join(name).to_string_lossy().to_string();
    let ask = |at: &Path, argv: &[&str]| said(host, at, argv).map(|v| version(&v));
    Ok(match step {
        "rust" => {
            let shown = said(host, root, &["cargo", "llvm-cov", "show-env", "--sh"])?;
            let mut env = shell_exports(&shown);
            // The instrumented binaries go where `cargo llvm-cov report` reads them.
            let target = env.iter().find(|(k, _)| k == "CARGO_LLVM_COV_TARGET_DIR");
            if let Some((_, target)) = target.cloned() {
                env.push(("CARGO_TARGET_DIR".into(), target));
            }
            let nextest = ["cargo", "nextest"];
            let all = ["--workspace", "--locked", "--profile", "ci"];
            let list = [&nextest[..], &["list"], &all, &["--message-format", "json"]].concat();
            let report = ["cargo", "llvm-cov", "report"];
            let (json, lcov) = (out("coverage.json"), out("coverage.lcov"));
            let mut cmds = vec![
                cmd(
                    "clean",
                    root,
                    &["cargo", "llvm-cov", "clean", "--workspace"],
                ),
                Cmd {
                    stdout: Some(dir.join("list.json")),
                    ..cmd("list", root, &list)
                },
                cmd("test", root, &[&nextest[..], &["run"], &all].concat()),
                cmd(
                    "json",
                    root,
                    &[&report[..], &["--json", "--output-path", &json]].concat(),
                ),
                cmd(
                    "lcov",
                    root,
                    &[&report[..], &["--lcov", "--output-path", &lcov]].concat(),
                ),
            ];
            // Every command has show-env's variables, so the build, the profiles and the report
            // use one target directory.
            cmds.iter_mut().for_each(|c| c.env = env.clone());
            let versions = vec![
                ("nextest", ask(root, &["cargo", "nextest", "--version"])?),
                ("llvm-cov", ask(root, &["cargo", "llvm-cov", "--version"])?),
            ];
            (cmds, versions)
        }
        // nextest runs no doctest, and gf-connect's say what code outside it cannot build.
        "doctests" => {
            let test = ["cargo", "test", "--workspace", "--doc", "--locked"];
            let have = ask(root, &["cargo", "--version"])?;
            (vec![cmd("check", root, &test)], vec![("cargo", have)])
        }
        "msrv" => {
            let oldest = text_of(
                &root.join("Cargo.toml"),
                &["workspace", "package", "rust-version"],
            )?;
            let plus = format!("+{oldest}");
            // Without gf-wasm, which is built for the browser with the pinned toolchain.
            let check = [
                "cargo",
                &plus,
                "check",
                "--workspace",
                "--exclude",
                "gf-wasm",
                "--all-targets",
                "--locked",
            ];
            let have = ask(root, &["cargo", &plus, "--version"])?;
            (vec![cmd("check", root, &check)], vec![("cargo", have)])
        }
        "scenarios" => {
            let cli = ["cargo", "run", "--quiet", "--locked", "-p", "gf-cli", "--"];
            let (scenarios, safety) = (out("scenarios.json"), out("safety.json"));
            let of_plans = ["check", "fixtures/scenarios", "--json", &scenarios];
            let of_sessions = ["safety", "check", "fixtures/safety", "--json", &safety];
            let cmds = vec![
                cmd("scenarios", root, &[&cli[..], &of_plans].concat()),
                cmd("safety", root, &[&cli[..], &of_sessions].concat()),
            ];
            (cmds, vec![("gf-cli", env!("CARGO_PKG_VERSION").into())])
        }
        "lean" => {
            let project = root.join("formal/GrandFinale");
            let check = [
                "cargo",
                "xtask",
                "formal",
                "--audit",
                "--json",
                &out("check.json"),
            ];
            let cmds = vec![
                cmd("build", &project, &["lake", "build"]),
                cmd("check", root, &check),
            ];
            let have = ask(&project, &["lake", "env", "lean", "--version"])?;
            (cmds, vec![("lean", have)])
        }
        "browser" => {
            let sha = said(host, root, &["git", "rev-parse", "HEAD"])?;
            let built = read(&root.join("site/public/revision.txt")).unwrap_or_default();
            if built.trim() != sha {
                return Err(format!(
                    "the browser step tests the site built from {sha}: run `node scripts/site-build.mjs` first"
                ));
            }
            // package.json's own script, the one CI and a developer run.
            let mut test = cmd("test", root, &["npm", "run", "--silent", "test:e2e"]);
            test.env = vec![("GF_REPORT_JSON".into(), out("playwright.json"))];
            (vec![test], vec![])
        }
        other => {
            let known = STEPS.join(", ");
            return Err(format!("unknown step {other:?}; the steps are {known}"));
        }
    })
}

/// Runs one step into `raw/<step>/`, replacing what an earlier run left there.
fn run_step(root: &Path, raw: &Path, step: &str, host: &dyn Host) -> Result<StepRecord, String> {
    let dir = raw.join(step);
    let failed = |e: std::io::Error| format!("{}: {e}", dir.display());
    let started_ms = now_ms();
    // What the step needs is known before an earlier result is removed.
    let (cmds, versions) = commands(root, &dir, step, host)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(failed)?;
    }
    std::fs::create_dir_all(&dir).map_err(failed)?;
    let junit = root.join(JUNIT);
    let has_junit = step == "rust";
    if has_junit && junit.exists() {
        // An older result must not be read as this run's.
        std::fs::remove_file(&junit).map_err(failed)?;
    }
    let (sha, workspace_digest) = tested(root, host)?;
    let mut record = StepRecord {
        step: step.into(),
        sha,
        workspace_digest,
        root: root.to_string_lossy().to_string(),
        versions: versions.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        started_ms,
        ..Default::default()
    };
    for c in &cmds {
        let code = host.run(c)?;
        record.exits.insert(c.label.into(), code);
        // A failed build leaves nothing to check; the record keeps which command stopped.
        if code != 0 && matches!(c.label, "clean" | "list" | "build") {
            break;
        }
    }
    if has_junit && junit.exists() {
        std::fs::copy(&junit, dir.join("junit.xml")).map_err(failed)?;
    }
    record.ended_ms = now_ms();
    write(&dir.join("step.json"), &crate::util::json_pretty(&record))?;
    Ok(record)
}

/// The steps found under a raw folder, the producer versions they reported, and the earliest start.
#[derive(Default)]
struct Found {
    steps: BTreeMap<String, Step>,
    /// The checkout each step ran in.
    roots: BTreeMap<String, String>,
    tools: BTreeMap<String, String>,
    started: Option<i64>,
    /// The changed tree a step ran on.
    changed: Option<String>,
}

/// Reads every step folder under `raw`; a step that ran on another commit is refused.
fn read_steps(raw: &Path, sha: &str) -> Result<Found, String> {
    let mut found = Found::default();
    for step in STEPS {
        let dir = raw.join(step);
        let record = dir.join("step.json");
        if !record.exists() {
            continue;
        }
        let record: StepRecord = serde_json::from_str(&read(&record)?)
            .map_err(|e| format!("{}: {e}", record.display()))?;
        if record.step != step {
            return Err(format!("raw/{step} holds the step {:?}", record.step));
        }
        if record.sha != sha {
            return Err(format!(
                "step {step} ran on {}, not on {sha}: run it again",
                record.sha
            ));
        }
        let unread = |e: std::io::Error| format!("{}: {e}", dir.display());
        let mut files = BTreeMap::new();
        for f in std::fs::read_dir(&dir).map_err(unread)?.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if name != "step.json" && f.path().is_file() {
                files.insert(name, std::fs::read(f.path()).map_err(unread)?);
            }
        }
        let first = found.started.unwrap_or(record.started_ms);
        found.started = Some(first.min(record.started_ms));
        found.changed = found.changed.or(record.workspace_digest);
        found.roots.insert(step.into(), record.root);
        found.tools.extend(record.versions.clone());
        let step_read = Step {
            exits: record.exits,
            versions: record.versions,
            files,
        };
        found.steps.insert(step.into(), step_read);
    }
    Ok(found)
}

/// Builds and writes the report of what `<out>/raw/` holds.
fn collect_into(root: &Path, out: &Path, host: &dyn Host) -> Result<judge::Judgement, String> {
    let (m, expected) = matrix(&read(&root.join(MATRIX))?)?;
    let (sha, here) = tested(root, host)?;
    let found = read_steps(&out.join("raw"), &sha)?;
    // A step that ran on a changed tree did not test the commit, wherever it is collected.
    let source = source(root, host, sha, here.or_else(|| found.changed.clone()))?;
    // Each producer's paths are made relative to the checkout its step ran in.
    let run = |e: &Expected| {
        let root = found.roots.get(&e.step).cloned().unwrap_or_default();
        let coverage = Scope {
            name: m.coverage.scope.clone(),
            root: root.clone(),
            included: m.coverage.included.clone(),
            excluded: m.coverage.excluded.clone(),
            branches_because: m.coverage.branches_because.clone(),
        };
        collect::run(e, found.steps.get(&e.step), &Context { root, coverage })
    };
    let report = Report {
        schema: SCHEMA.into(),
        execution: execution(&source.repository, &found, host),
        source,
        expected: expected.iter().map(|e| e.expectation.clone()).collect(),
        runs: expected.iter().map(run).collect(),
    };
    let digest = valid(&report)?;
    let judgement = judge::judge(&report);
    let summary = markdown::summary(&report, &judgement, &digest);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    write(&out.join("report.json"), &crate::util::json_pretty(&report))?;
    write(
        &out.join("judgement.json"),
        &crate::util::json_pretty(&judgement),
    )?;
    write(&out.join("digest"), &format!("{digest}\n"))?;
    write(&out.join("summary.md"), &summary)?;
    Ok(judgement)
}

/// The digest of a report that holds together, or everything that does not.
fn valid(report: &Report) -> Result<String, String> {
    let problems = validate::validate(report);
    if problems.is_empty() {
        return validate::digest(report);
    }
    Err(format!(
        "the report is not valid:\n  {}",
        problems.join("\n  ")
    ))
}

/// A report read as untrusted data: bounded in size before it is parsed.
fn read_report(path: &Path) -> Result<Report, String> {
    let at = path.display();
    let size = std::fs::metadata(path).map_err(|e| format!("{at}: {e}"))?;
    if size.len() > limits::INPUT_BYTES as u64 {
        return Err(format!("{at}: larger than {} bytes", limits::INPUT_BYTES));
    }
    serde_json::from_str(&read(path)?).map_err(|e| format!("{at}: {e}"))
}

/// The verdict in words, with every id it rests on.
fn verdict(j: &judge::Judgement) -> String {
    let word = match j.completeness {
        Completeness::Passed => "passed",
        Completeness::Failed => "FAILED",
        Completeness::Incomplete => "incomplete, which is not a pass",
    };
    let mut lines = vec![format!("verify: {word}")];
    let partial = j.incomplete.iter().map(|(id, _)| id);
    lines.extend(j.missing.iter().map(|id| format!("  missing: {id}")));
    lines.extend(partial.map(|id| format!("  incomplete: {id}")));
    lines.extend(j.not_run.iter().map(|id| format!("  never ran: {id}")));
    lines.extend(j.broken.iter().map(|id| format!("  broken: {id}")));
    lines.extend(j.failed.iter().map(|id| format!("  failed: {id}")));
    lines.extend(
        j.flaky
            .iter()
            .map(|id| format!("  passed on a retry: {id}")),
    );
    lines.join("\n")
}

/// Collects, and succeeds only when the report passed.
fn collected(root: &Path, out: &Path, host: &dyn Host) -> Result<String, String> {
    let j = collect_into(root, out, host)?;
    let said = format!("{}\nverify: report in {}", verdict(&j), out.display());
    if j.completeness == Completeness::Passed {
        Ok(said)
    } else {
        Err(said)
    }
}

/// `cargo xtask verify ...`
pub fn main(root: &Path, args: &[String]) -> Result<String, String> {
    with(root, args, &Machine)
}

fn with(root: &Path, args: &[String], host: &dyn Host) -> Result<String, String> {
    let flag = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1)
    };
    let out = flag("--out").map_or_else(|| root.join("target/verification"), PathBuf::from);
    match args.first().map(String::as_str) {
        Some("run") => {
            let chosen: Option<Vec<&str>> = flag("--step").map(|s| s.split(',').collect());
            let steps = chosen.clone().unwrap_or(STEPS.to_vec());
            let (m, _) = matrix(&read(&root.join(MATRIX))?)?;
            // The pinned cargo tools are the Rust step's producers; other steps need none.
            if steps.contains(&"rust") {
                check_pins(root, &m, host)?;
            }
            let mut failed = Vec::new();
            for step in &steps {
                let record = run_step(root, &out.join("raw"), step, host)?;
                let bad = record.exits.iter().filter(|(_, code)| **code != 0);
                failed.extend(bad.map(|(label, code)| format!("{step}/{label} exited {code}")));
            }
            // A gate is never weaker than the commands it runs: any one that failed fails it,
            // whatever the report could read.
            let report = match chosen {
                Some(_) => Ok(format!("verify: ran {}", steps.join(", "))),
                None => collected(root, &out, host),
            };
            if failed.is_empty() {
                return report;
            }
            let said = report.unwrap_or_else(|e| e);
            Err(format!("{said}\n  {}", failed.join("\n  ")))
        }
        Some("collect") => collected(root, &out, host),
        Some("validate") => {
            let report = read_report(Path::new(args.get(1).ok_or(USAGE)?))?;
            let digest = valid(&report)?;
            Ok(format!(
                "{}\nverify: valid, digest {digest}",
                verdict(&judge::judge(&report))
            ))
        }
        Some("publish") => {
            let site = root.join(args.get(1).filter(|a| !a.starts_with("--")).ok_or(USAGE)?);
            let report = read_report(&out.join("report.json"))?;
            let digest = valid(&report)?;
            crate::publish::publish(root, &site, &report, &judge::judge(&report), &digest)
        }
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const MATRIX_OF_THREE: &str = r#"
schema = "grand-finale.verification-matrix/v1"
[pins]
cargo-nextest = "0.9.154"
[coverage]
scope = "s"
included = []
excluded = [{ prefix = "gen/", because = "generated" }]
branches_because = "stable rustc"
[[expect]]
id = "msrv"
kind = "compile"
producer = "cargo"
mandatory = true
step = "msrv"
adapter = "exit-status"
en = "e"
cs = "c"
[[expect]]
id = "scenarios"
kind = "scenario"
producer = "gf-cli"
mandatory = true
step = "scenarios"
adapter = "scenario-check"
en = "e"
cs = "c"
[[expect]]
id = "proofs"
kind = "proof"
producer = "lean"
mandatory = true
step = "lean"
adapter = "formal-check"
en = "e"
cs = "c"
"#;

    /// A machine whose producers answer at once: what they exit with and what git says are the
    /// test's.
    struct Fake {
        exits: BTreeMap<&'static str, i32>,
        env: BTreeMap<&'static str, String>,
        sha: RefCell<&'static str>,
        status: &'static str,
        nextest: &'static str,
        ran: RefCell<Vec<String>>,
    }

    fn fake() -> Fake {
        Fake {
            exits: BTreeMap::new(),
            env: BTreeMap::new(),
            sha: RefCell::new(SHA),
            status: "",
            nextest: "cargo-nextest 0.9.154 (abc 2026-01-01)",
            ran: RefCell::default(),
        }
    }

    impl Host for Fake {
        fn run(&self, c: &Cmd) -> Result<i32, String> {
            self.ran.borrow_mut().push(c.label.to_string());
            let code = self.exits.get(c.label).copied().unwrap_or(0);
            let cases = |file: &str| {
                let ok = code == 0;
                let failures: &[&str] = if ok { &[] } else { &["state: expected x"] };
                serde_json::json!({
                    "schema": "grand-finale.scenario-check/v1",
                    "set": c.label,
                    "cases": [{"id": c.label, "file": file, "ok": ok, "failures": failures}],
                })
            };
            let wrote = match c.label {
                "scenarios" => Some(cases("fixtures/scenarios/a.scenario.json")),
                "safety" => Some(cases("fixtures/safety/a/b.json")),
                "check" if c.argv.contains(&"formal".into()) => Some(serde_json::json!({
                    "schema": "grand-finale.formal-check/v1", "audit": "ran", "ok": true,
                    "errors": [], "invariants": [{"id": "INV-001", "theorem": "GrandFinale.a",
                    "declared": true, "status": "simulated", "gap": null}],
                })),
                _ => None,
            };
            if let Some(json) = wrote {
                std::fs::write(c.argv.last().unwrap(), json.to_string()).unwrap();
            }
            if c.label == "test" && c.argv[0] == "cargo" {
                let junit = c.dir.join(JUNIT);
                assert!(
                    !junit.exists(),
                    "an older result is gone before the tests run"
                );
                std::fs::create_dir_all(junit.parent().unwrap()).unwrap();
                std::fs::write(junit, "<testsuites/>").unwrap();
            }
            Ok(code)
        }

        fn say(&self, _: &Path, argv: &[&str]) -> Result<Vec<u8>, String> {
            let line = argv.join(" ");
            let said = match line.as_str() {
                "git rev-parse HEAD" => *self.sha.borrow(),
                "git status --porcelain --untracked-files=all" => self.status,
                "git diff --binary HEAD" => "a change",
                "git ls-files --others --exclude-standard -z" => "new.txt\0gone.txt\0",
                "git symbolic-ref -q HEAD" => return Err("detached".into()),
                "cargo nextest --version" => self.nextest,
                "cargo llvm-cov show-env --sh" => {
                    "export CARGO_LLVM_COV_TARGET_DIR='/t'\nexport A=1"
                }
                _ => "tool 1.2.3, built",
            };
            Ok(said.as_bytes().to_vec())
        }

        fn env(&self, name: &str) -> Option<String> {
            self.env.get(name).cloned()
        }
    }

    /// A small repository of the test's own.
    fn repo(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("gf-verify-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        put(MATRIX, MATRIX_OF_THREE);
        put("registry/site.toml", "repo = \"https://github.com/o/n\"");
        put("Cargo.toml", "[workspace.package]\nrust-version = \"1.90\"");
        put("site/public/revision.txt", SHA);
        put("new.txt", "untracked");
        put(JUNIT, "an older run");
        root
    }

    fn ask(root: &Path, host: &Fake, line: &str) -> Result<String, String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        with(root, &args, host)
    }

    fn report(root: &Path) -> Report {
        read_report(&root.join("target/verification/report.json")).unwrap()
    }

    #[test]
    fn a_whole_run_passes_and_its_report_is_read_again() {
        let root = repo("whole");
        let host = fake();
        let said = ask(&root, &host, "run").unwrap();
        assert!(said.starts_with("verify: passed\n"), "{said}");
        let ran = host.ran.borrow().join(" ");
        assert_eq!(
            ran,
            "clean list test json lcov check check scenarios safety build check test"
        );
        let out = root.join("target/verification");
        assert_eq!(
            read(&out.join("raw/rust/junit.xml")).unwrap(),
            "<testsuites/>"
        );
        let r = report(&root);
        assert_eq!((r.source.sha.as_str(), r.runs.len()), (SHA, 3));
        assert_eq!(r.execution.origin, Origin::Local);
        assert_eq!(r.execution.tools["nextest"], "0.9.154");
        assert!(read(&out.join("summary.md")).unwrap().contains("Passed"));
        let path = out.join("report.json");
        let said = ask(&root, &host, &format!("validate {}", path.display())).unwrap();
        let digest = read(&out.join("digest")).unwrap();
        assert!(said.ends_with(digest.trim()), "{said}");
        // A second run replaces what the first one left.
        write(&out.join("raw/msrv/old"), "").unwrap();
        assert_eq!(
            ask(&root, &host, "run --step msrv").unwrap(),
            "verify: ran msrv"
        );
        assert!(!out.join("raw/msrv/old").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn nothing_less_than_a_passed_report_succeeds() {
        let root = repo("less");
        let mut host = fake();
        let out = root.join("elsewhere");
        let collect = format!("collect --out {}", out.display());
        let none = ask(&root, &host, &collect).unwrap_err();
        assert!(none.starts_with("verify: incomplete, which is not a pass"));
        assert!(none.contains("missing: msrv") && none.contains("missing: proofs"));
        // A step alone succeeds by its commands; the report still waits for the others.
        ask(
            &root,
            &host,
            &format!("run --step scenarios --out {}", out.display()),
        )
        .unwrap();
        let some = ask(&root, &host, &collect).unwrap_err();
        assert!(!some.contains("missing: scenarios") && some.contains("missing: msrv"));
        host.exits = BTreeMap::from([("safety", 1), ("build", 1)]);
        let failed = ask(&root, &host, "run").unwrap_err();
        assert!(failed.starts_with("verify: FAILED"), "{failed}");
        assert!(failed.contains("lean/build exited 1") && failed.contains("scenarios/safety"));
        assert!(failed.contains("  broken: proofs") && failed.contains("  failed: "));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_step_of_another_commit_or_with_a_broken_record_is_refused() {
        let root = repo("stale");
        let host = fake();
        ask(&root, &host, "run --step msrv").unwrap();
        *host.sha.borrow_mut() = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let stale = ask(&root, &host, "collect").unwrap_err();
        assert!(stale.contains("step msrv ran on aaaa") && stale.ends_with("run it again"));
        write(&root.join("target/verification/raw/msrv/step.json"), "{}").unwrap();
        let broken = ask(&root, &host, "collect").unwrap_err();
        assert!(broken.contains("step.json: missing field"), "{broken}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_changed_tree_and_a_ci_run_are_named_in_the_report() {
        let root = repo("ci");
        let mut host = fake();
        host.status = " M a";
        let event = root.join("event.json");
        let pr = serde_json::json!({"pull_request": {"number": 7,
            "head": {"sha": "b".repeat(40)}, "base": {"sha": "c".repeat(40)}}});
        write(&event, &pr.to_string()).unwrap();
        host.env = BTreeMap::from([
            ("GITHUB_ACTIONS", "true".into()),
            ("GITHUB_RUN_ID", "12".into()),
            ("GITHUB_EVENT_PATH", event.display().to_string()),
            ("GITHUB_REF", "refs/pull/7/merge".into()),
        ]);
        ask(&root, &host, "collect").unwrap_err();
        let r = report(&root);
        assert!(r.source.dirty && r.source.workspace_digest.is_some());
        // A step that ran on a changed tree keeps saying so after the tree was cleaned.
        ask(&root, &host, "run --step msrv").unwrap();
        host.status = "";
        ask(&root, &host, "collect").unwrap_err();
        assert!(report(&root).source.dirty);
        assert_eq!(r.source.reference.as_deref(), Some("refs/pull/7/merge"));
        assert_eq!(r.source.pull_request.unwrap().number, 7);
        let ci = r.execution.ci.unwrap();
        assert_eq!((ci.run_id, ci.attempt), (12, 1));
        // A report that does not hold together is never written over a good one.
        host.env.insert("GITHUB_RUN_ID", "0".into());
        // One step's record never stands for another's.
        let raw = root.join("target/verification/raw");
        let own = read(&raw.join("msrv/step.json")).unwrap();
        let other = own.replace("\"step\": \"msrv\"", "\"step\": \"lean\"");
        write(&raw.join("msrv/step.json"), &other).unwrap();
        let misfiled = ask(&root, &host, "collect").unwrap_err();
        assert_eq!(misfiled, "raw/msrv holds the step \"lean\"");
        write(&raw.join("msrv/step.json"), &own).unwrap();
        let invalid = ask(&root, &host, "collect").unwrap_err();
        assert!(invalid.starts_with("the report is not valid:"), "{invalid}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_a_step_needs_is_asked_before_anything_is_removed() {
        let root = repo("needs");
        let mut host = fake();
        write(&root.join("site/public/revision.txt"), "an older commit").unwrap();
        let unbuilt = ask(&root, &host, "run --step browser").unwrap_err();
        assert!(unbuilt.contains("site-build.mjs"));
        let unknown = ask(&root, &host, "run --step guess").unwrap_err();
        assert!(unknown.contains("the steps are rust, doctests, msrv"));
        host.nextest = "cargo-nextest 0.1.0";
        let pin = ask(&root, &host, "run --step rust").unwrap_err();
        assert!(pin.contains("is \"0.1.0\"") && pin.ends_with("cargo-nextest@0.9.154"));
        assert!(host.ran.borrow().is_empty());
        for wrong in ["", "guess", "validate"] {
            assert_eq!(ask(&root, &host, wrong).unwrap_err(), USAGE);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_report_from_outside_is_bounded_and_read_strictly() {
        let root = repo("outside");
        let path = root.join("report.json");
        assert!(read_report(&path).unwrap_err().contains("report.json: "));
        write(&path, "{\"schema\": 1}").unwrap();
        assert!(read_report(&path).unwrap_err().contains("report.json: "));
        let big = std::fs::File::create(&path).unwrap();
        big.set_len(limits::INPUT_BYTES as u64 + 1).unwrap();
        assert!(read_report(&path).unwrap_err().contains("larger than"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_matrix_that_says_something_unknown_is_refused() {
        let real = read(&crate::root().join(MATRIX)).unwrap();
        let (m, expected) = matrix(&real).unwrap();
        // What a passed report holds at the least: taking one out is a decision made here.
        let mandatory = expected
            .iter()
            .map(|e| &e.expectation)
            .filter(|e| e.mandatory);
        assert_eq!(
            mandatory.map(|e| e.id.as_str()).collect::<Vec<_>>(),
            [
                "rust-tests",
                "rust-coverage",
                "doctests",
                "msrv",
                "scenarios",
                "proofs",
                "browser"
            ]
        );
        assert_eq!(m.expect.len(), expected.len());
        assert!(m.pins.contains_key("cargo-nextest") && m.pins.contains_key("cargo-llvm-cov"));
        for (from, to, why) in [
            ("matrix/v1", "matrix/v2", "schema"),
            (
                "id = \"scenarios\"",
                "id = \"msrv\"",
                "msrv is declared twice",
            ),
            ("step = \"lean\"", "step = \"x\"", "an unknown step \"x\""),
            ("cs = \"c\"", "cs = \"\"", "in both languages"),
            ("\"exit-status\"", "\"x\"", "an unknown adapter \"x\""),
            ("kind = \"proof\"", "kind = \"x\"", "unknown variant"),
        ] {
            let e = matrix(&MATRIX_OF_THREE.replacen(from, to, 1))
                .err()
                .unwrap();
            assert!(e.contains(why), "{why:?} not in {e}");
        }
    }

    #[test]
    fn the_machine_runs_a_command_and_tells_what_it_said() {
        let root = repo("machine");
        let out = root.join("said");
        let mut c = cmd("x", &root, &["sh", "-c", "echo $GF; exit 3"]);
        c.env = vec![("GF".into(), "told".into())];
        c.stdout = Some(out.clone());
        assert_eq!(Machine.run(&c), Ok(3));
        assert_eq!(read(&out).unwrap(), "told\n");
        c.stdout = Some(root.join("no/folder"));
        assert!(Machine.run(&c).unwrap_err().contains("no/folder"));
        let killed = cmd("x", &root, &["sh", "-c", "kill -9 $$"]);
        assert_eq!(Machine.run(&killed), Ok(129));
        assert!(Machine.run(&cmd("x", &root, &["no-such-tool"])).is_err());
        assert_eq!(said(&Machine, &root, &["echo", "a"]).unwrap(), "a");
        let why = said(&Machine, &root, &["sh", "-c", "echo no >&2; exit 1"]).unwrap_err();
        assert!(why.ends_with(": no"), "{why}");
        assert!(said(&Machine, &root, &["no-such-tool"]).is_err());
        assert!(Machine.env("PATH").is_some() && Machine.env("GF_NOT_SET").is_none());
        assert_eq!(main(&root, &[]).unwrap_err(), USAGE);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn small_texts_are_read_as_their_tools_write_them() {
        let text = "export A='x y'\nexport B=1\nexport C='it'\\''s'\nnot a line\nexport D\n";
        let pairs = [("A", "x y"), ("B", "1"), ("C", "it's")];
        assert_eq!(
            shell_exports(text),
            pairs.map(|(k, v)| (k.to_string(), v.to_string()))
        );
        assert_eq!(version("Lean (version 4.5.0, x86)"), "4.5.0");
        assert_eq!(version("unnumbered"), "unnumbered");
        let root = repo("texts");
        assert_eq!(repository(&root).unwrap(), "o/n");
        let site = root.join("registry/site.toml");
        write(&site, "repo = \"https://example.org/o/n\"").unwrap();
        assert!(repository(&root).unwrap_err().contains("not a GitHub URL"));
        write(&site, "repo = 1").unwrap();
        assert!(repository(&root).unwrap_err().ends_with("no repo"));
        write(&site, "= broken").unwrap();
        assert!(repository(&root).unwrap_err().contains("site.toml: "));
        assert!(write(&root.join("no/folder"), "").is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
