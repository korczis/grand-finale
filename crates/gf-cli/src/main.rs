//! `grand-finale`: validate, sign, simulate and replay plans locally. Every command is offline and
//! has no external effect; simulated effects go to a local outbox.

mod tool;

use gf_engine::adapters::{apply_intents, sync_log, MemoryStore, OutboxSink, Store};
use gf_engine::eval::{evaluate, Trace};
use gf_engine::sim::{first_of, parse_scenario, run, run_until, Scenario};
use gf_model::crypto::test_signing_key;
use gf_model::describe::describe;
use gf_model::safety::scenario::{self, SafetyRun, SafetyScenario};
use gf_model::safety::session::SafetySession;
use gf_model::time::{parse_instant, parse_span};
use gf_model::validate::{authorize, parse_and_validate, Issue};
use gf_model::{LogEntry, Plan};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "grand-finale <command>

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

Exit codes: 0 ok, 1 invalid or expectation failed, 2 usage; those of tool are in its registry.";

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn load_plan(path: &Path) -> Result<Plan, String> {
    let (plan, report) = parse_and_validate(&read(path)?);
    match plan {
        Some(p) if report.ok => Ok(p),
        _ => Err(format!(
            "{}: invalid plan: {}",
            path.display(),
            serde_json::to_string_pretty(&report.errors).unwrap()
        )),
    }
}

/// What a command says of a file that is not a plan: each finding at the place the editor names
/// (I0229), such as `nodes[2]`, or its reason alone when the reason lies in no part.
fn refusal(path: &Path, errors: &[Issue]) -> String {
    let why: Vec<String> = errors
        .iter()
        .map(|e| match e.path.as_str() {
            "" => e.message.clone(),
            place => format!("{place}: {}", e.message),
        })
        .collect();
    format!("{}: {}", path.display(), why.join("; "))
}

/// The plan file a scenario names, next to the scenarios directory.
fn plan_for(scenario_path: &Path, s: &Scenario) -> PathBuf {
    let dir = scenario_path.parent().unwrap_or(Path::new("."));
    dir.join("..")
        .join("plans")
        .join(format!("{}.plan.json", s.plan))
}

fn timeline(trace: &Trace) -> String {
    let mut out = String::new();
    for e in &trace.events {
        let mark = match e.kind.as_str() {
            "accepted" => "+",
            "rejected" | "violation" => "x",
            "ignored" | "late" => "~",
            "intent" => "!",
            "status" => "#",
            _ => " ",
        };
        let cyc = e
            .cycle
            .map(|c| format!("c{c}"))
            .unwrap_or_else(|| "--".into());
        let node = e.node.clone().unwrap_or_default();
        out.push_str(&format!(
            "{} {mark} {cyc:<3} {node:<10} {:<46} {}\n",
            e.at, e.rule, e.detail
        ));
    }
    out
}

fn summary(trace: &Trace) -> String {
    let mut s = format!(
        "plan {} r{} {}\nstatus: {} ({}){}\n",
        trace.plan,
        trace.revision,
        trace.plan_digest,
        trace.status.state,
        trace.status.reason,
        trace
            .status
            .next_deadline
            .as_ref()
            .map(|d| format!(", next deadline {d}"))
            .unwrap_or_default()
    );
    for c in &trace.cycles {
        let path: Vec<String> = c
            .path
            .iter()
            .map(|p| format!("{}:{}", p.node, p.outcome))
            .collect();
        s.push_str(&format!(
            "cycle {} opened {} -> {}  [{}]\n",
            c.cycle,
            c.opened_at,
            c.result,
            path.join(" > ")
        ));
    }
    for i in &trace.intents {
        s.push_str(&format!(
            "intent {} {} c{} at {} -> {} ({})\n",
            i.effect_id,
            i.kind,
            i.cycle,
            i.at,
            i.recipients.join(","),
            i.reason
        ));
    }
    s.push_str(&format!("trace {}\n", trace.trace_digest));
    s
}

/// A directory store: log.jsonl (append-only), executed.txt (effect ledger), outbox.jsonl, trace.json.
struct DirStore {
    dir: PathBuf,
    inner: MemoryStore,
}

impl DirStore {
    fn open(dir: &Path) -> Result<DirStore, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut inner = MemoryStore::default();
        if let Ok(t) = std::fs::read_to_string(dir.join("log.jsonl")) {
            for line in t.lines().filter(|l| !l.is_empty()) {
                inner.entries.push(
                    serde_json::from_str::<LogEntry>(line)
                        .map_err(|e| format!("log.jsonl: {e}"))?,
                );
            }
        }
        if let Ok(t) = std::fs::read_to_string(dir.join("executed.txt")) {
            inner.done = t
                .lines()
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect();
        }
        Ok(DirStore {
            dir: dir.into(),
            inner,
        })
    }

    fn save(&self, trace: &Trace, outbox: &OutboxSink) -> Result<(), String> {
        let log: String = self
            .inner
            .entries
            .iter()
            .map(|e| serde_json::to_string(e).unwrap() + "\n")
            .collect();
        std::fs::write(self.dir.join("log.jsonl"), log).map_err(|e| e.to_string())?;
        let done: String = self.inner.done.iter().map(|d| format!("{d}\n")).collect();
        std::fs::write(self.dir.join("executed.txt"), done).map_err(|e| e.to_string())?;
        let mut ob = std::fs::read_to_string(self.dir.join("outbox.jsonl")).unwrap_or_default();
        for i in &outbox.outbox {
            ob.push_str(&serde_json::to_string(i).unwrap());
            ob.push('\n');
        }
        std::fs::write(self.dir.join("outbox.jsonl"), ob).map_err(|e| e.to_string())?;
        std::fs::write(
            self.dir.join("trace.json"),
            serde_json::to_string_pretty(trace).unwrap() + "\n",
        )
        .map_err(|e| e.to_string())
    }
}

fn simulate(args: &[String]) -> Result<ExitCode, String> {
    let path = PathBuf::from(args.first().ok_or("simulate needs a scenario")?);
    let s = parse_scenario(&read(&path)?)?;
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let plan_path = flag("--plan")
        .map(PathBuf::from)
        .unwrap_or_else(|| plan_for(&path, &s));
    let plan = load_plan(&plan_path)?;
    let result = match flag("--until") {
        Some(u) => {
            let first = first_of(&plan).ok_or("plan has no schedule")?;
            run_until(&plan, &s, first + parse_span(&u).map_err(|e| e.0)?)
        }
        None => run(&plan, &s),
    };
    if let Some(dir) = flag("--state") {
        let mut store = DirStore::open(Path::new(&dir))?;
        let added = sync_log(&mut store.inner, &result.log)?;
        let before = store.inner.executed().len();
        let mut sink = OutboxSink::default();
        let executed = apply_intents(&result.trace.intents, &mut sink, &mut store.inner)?;
        store.save(&result.trace, &sink)?;
        eprintln!(
            "state {dir}: {added} new log entr{}, {executed} effect(s) executed now, {before} executed before (each effect id runs once)",
            if added == 1 { "y" } else { "ies" }
        );
    }
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::to_string_pretty(&result).unwrap());
    } else {
        println!("scenario {}: {}\n", s.id, s.title);
        print!("{}", timeline(&result.trace));
        println!();
        print!("{}", summary(&result.trace));
        for u in &result.unmaterialized {
            println!("not materialized: {u}");
        }
        for f in &result.failures {
            println!("EXPECTATION FAILED: {f}");
        }
    }
    Ok(if result.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// The site's words, generated from registry/site.toml: the command line and the editor's preview
/// say the same sentences.
fn words(lang: &str) -> Result<serde_json::Value, String> {
    let text = match lang {
        "cs" => include_str!("../../../site/static/gen/words.cs.json"),
        "en" => include_str!("../../../site/static/gen/words.en.json"),
        other => return Err(format!("--lang takes cs or en, not '{other}'")),
    };
    Ok(serde_json::from_str(text).expect("generated by cargo xtask gen"))
}

fn say(args: &[String]) -> Result<ExitCode, String> {
    let (mut path, mut lang) = (None, "en");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--lang" => lang = it.next().ok_or("--lang needs cs or en")?,
            p => path = Some(p),
        }
    }
    let words = words(lang)?;
    let path = Path::new(path.ok_or("describe needs a plan")?);
    let (plan, report) = parse_and_validate(&read(path)?);
    let plan = plan.ok_or_else(|| refusal(path, &report.errors))?;
    let ui = |k: &str| words[k].as_str().unwrap_or(k).to_string();
    let said = describe(&plan, &report, &ui);
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    if !report.ok {
        println!("{}\n", text(&said["note"]));
    }
    for s in said["sections"].as_array().into_iter().flatten() {
        println!("{}", text(&s["title"]));
        for l in s["lines"].as_array().into_iter().flatten() {
            println!("  - {}", text(&l["text"]));
        }
        println!();
    }
    Ok(ExitCode::from(u8::from(!report.ok)))
}

/// The file `--json <file>` names, and the first argument that is neither the flag nor its value.
fn json_and_dir<'a>(args: &'a [String], default: &'a str) -> (Option<&'a Path>, &'a Path) {
    let at = args.iter().position(|a| a == "--json");
    let json = at.and_then(|i| args.get(i + 1)).map(Path::new);
    let dir = args
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && at.is_none_or(|j| *i != j + 1))
        .map_or(default, |(_, a)| a.as_str());
    (json, Path::new(dir))
}

/// Writes what a check found as `grand-finale.scenario-check/v1`: one row per case, with the
/// file it was read from and what failed. crates/gf-verify reads it into the verification report.
fn write_check(path: Option<&Path>, set: &str, rows: &[serde_json::Value]) -> Result<(), String> {
    let Some(path) = path else { return Ok(()) };
    let doc = serde_json::json!({ "schema": "grand-finale.scenario-check/v1", "set": set, "cases": rows });
    std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap() + "\n")
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn check(dir: &Path, json: Option<&Path>) -> Result<ExitCode, String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".scenario.json"))
        .collect();
    entries.sort();
    let mut failed = 0;
    let mut rows = Vec::new();
    println!(
        "{:<28} {:<10} {:<8} trace digest",
        "scenario", "state", "intents"
    );
    for p in &entries {
        let s = parse_scenario(&read(p)?)?;
        let plan = load_plan(&plan_for(p, &s))?;
        let r = run(&plan, &s);
        let ok = r.failures.is_empty() && s.expect.is_some();
        if !ok {
            failed += 1;
        }
        println!(
            "{:<28} {:<10} {:<8} {} {}",
            s.id,
            r.trace.status.state,
            r.trace.intents.len(),
            &r.trace.trace_digest[7..23],
            if ok { "ok" } else { "FAILED" }
        );
        for f in &r.failures {
            println!("    {f}");
        }
        if s.expect.is_none() {
            println!("    no expectation declared");
        }
        let mut failures = r.failures.clone();
        if s.expect.is_none() {
            failures.push("no expectation declared".into());
        }
        rows.push(serde_json::json!({ "id": s.id, "file": p.to_string_lossy(), "ok": ok, "failures": failures }));
    }
    write_check(json, "scenarios", &rows)?;
    println!("{} scenario(s), {failed} failed", entries.len());
    Ok(if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// The session of a case that names none: `<case's folder>.session.json`, beside that folder.
fn session_for(case: &Path) -> Result<PathBuf, String> {
    let folder = case.parent().filter(|p| p.file_name().is_some());
    let folder = folder.ok_or("give the session with --session <session.json>")?;
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    Ok(folder.with_file_name(format!("{name}.session.json")))
}

/// A safety case, the session it replays and the run.
fn safety_case(
    path: &Path,
    session: Option<&String>,
) -> Result<(SafetySession, SafetyScenario, SafetyRun), String> {
    let parse = |p: &Path, e: serde_json::Error| format!("{}: {e}", p.display());
    let case: SafetyScenario = serde_json::from_str(&read(path)?).map_err(|e| parse(path, e))?;
    let of = match session {
        Some(p) => PathBuf::from(p),
        None => session_for(path)?,
    };
    let session: SafetySession = serde_json::from_str(&read(&of)?).map_err(|e| parse(&of, e))?;
    let run = scenario::simulate(&session, &case)
        .map_err(|p| format!("{}: {}: {}", path.display(), p.code, p.message))?;
    Ok((session, case, run))
}

fn failed(failures: usize) -> ExitCode {
    ExitCode::from(u8::from(failures > 0))
}

fn safety_simulate(args: &[String]) -> Result<ExitCode, String> {
    let (mut path, mut session, mut json) = (None, None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--session" => session = Some(it.next().ok_or("--session needs a file")?),
            "--json" => json = true,
            p => path = Some(p),
        }
    }
    let path = Path::new(path.ok_or("safety simulate needs a scenario")?);
    let (session, case, run) = safety_case(path, session)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&run).unwrap());
        return Ok(failed(run.failures.len()));
    }
    println!("session {} {}", session.id, session.digest());
    println!("case {}: {}\n{}\n", case.id, case.title, case.summary);
    for e in &run.trace.events {
        let code = e.code.as_deref().unwrap_or_default();
        println!("{}", format!("{} {:<28} {code}", e.at, e.rule).trim_end());
    }
    for a in &run.trace.alerts {
        println!("\nto {} at {}", a.recipient, a.raised_at);
        println!("  {}", a.render().replace('\n', "\n  "));
    }
    println!("\nphase: {}", phase(&run));
    println!("trace {}", run.trace_digest);
    for f in &run.failures {
        println!("EXPECTATION FAILED: {f}");
    }
    Ok(failed(run.failures.len()))
}

/// The session's phase as the contract spells it.
fn phase(run: &SafetyRun) -> String {
    let v = serde_json::to_value(run.trace.phase).unwrap();
    v.as_str().unwrap_or_default().to_string()
}

fn safety_check(dir: &Path, json: Option<&Path>) -> Result<ExitCode, String> {
    let mut cases = Vec::new();
    for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let folder = e.map_err(|e| e.to_string())?.path();
        let Ok(files) = std::fs::read_dir(&folder) else {
            continue;
        };
        cases.extend(
            files
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.to_string_lossy().ends_with(".scenario.json")),
        );
    }
    cases.sort();
    if cases.is_empty() {
        return Err(format!("{}: no safety cases", dir.display()));
    }
    let mut bad = 0;
    let mut rows = Vec::new();
    println!(
        "{:<52} {:<10} {:<6} trace digest",
        "case", "phase", "alerts"
    );
    for p in &cases {
        let (session, case, run) = safety_case(p, None)?;
        let ok = run.failures.is_empty();
        bad += usize::from(!ok);
        println!(
            "{:<52} {:<10} {:<6} {} {}",
            format!("{}/{}", session.id, case.id),
            phase(&run),
            run.trace.alerts.len(),
            &run.trace_digest[7..23],
            if ok { "ok" } else { "FAILED" }
        );
        for f in &run.failures {
            println!("    {f}");
        }
        let id = format!("{}/{}", session.id, case.id);
        rows.push(serde_json::json!({ "id": id, "file": p.to_string_lossy(), "ok": ok, "failures": run.failures }));
    }
    write_check(json, "safety", &rows)?;
    println!("{} case(s), {bad} failed", cases.len());
    Ok(failed(bad))
}

/// The connector contract, read only: the same JSON the browser's `connectors`, `connector` and
/// `binding_check` operations give (`gf_connect::surface`).
fn connectors(args: &[String]) -> Result<ExitCode, String> {
    let print = |v: serde_json::Value| println!("{}", serde_json::to_string_pretty(&v).unwrap());
    match args.first().map(String::as_str) {
        Some("list") => print(gf_connect::surface::list()),
        Some("describe") => print(
            gf_connect::surface::describe(args.get(1).ok_or("describe needs a connector")?)
                .map_err(|e| e.to_string())?,
        ),
        Some("check") => {
            let plan = load_plan(Path::new(args.get(1).ok_or("check needs a plan")?))?;
            let binding: gf_connect::binding::Binding = serde_json::from_str(&read(Path::new(
                args.get(2).ok_or("check needs a binding")?,
            ))?)
            .map_err(|e| format!("binding: {e}"))?;
            let verdict = gf_connect::surface::check_binding(&plan, &binding);
            let ok = verdict["ok"] == true;
            print(verdict);
            return Ok(if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            });
        }
        _ => return Err("connectors list | describe <id> | check <plan> <binding>".into()),
    }
    Ok(ExitCode::SUCCESS)
}

fn main_inner(args: Vec<String>) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("validate") => {
            let (_, report) = parse_and_validate(&read(Path::new(
                args.get(1).ok_or("validate needs a plan")?,
            ))?);
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            Ok(if report.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Some("describe") => say(&args[1..]),
        Some("digest") => {
            let path = Path::new(args.get(1).ok_or("digest needs a plan")?);
            let (_, report) = parse_and_validate(&read(path)?);
            // Only a file that is not a plan has no digest, and its one finding says why.
            let digest = report.digest.as_ref();
            println!("{}", digest.ok_or_else(|| refusal(path, &report.errors))?);
            Ok(ExitCode::SUCCESS)
        }
        Some("sign") => {
            if !args.iter().any(|a| a == "--test-key") {
                return Err(
                    "only --test-key signing exists in this release (published, test-only keys)"
                        .into(),
                );
            }
            let path = args
                .iter()
                .skip(1)
                .find(|a| !a.starts_with("--"))
                .ok_or("sign needs a plan")?;
            let text = read(Path::new(path))?;
            let plan: Plan = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let key = test_signing_key(&plan.principal.verifier);
            let signed = authorize(plan, &key);
            let out = serde_json::to_string_pretty(&signed).unwrap() + "\n";
            if args.iter().any(|a| a == "--write") {
                std::fs::write(path, out).map_err(|e| e.to_string())?;
                eprintln!(
                    "signed {path} with the TEST key of {}",
                    signed.principal.verifier
                );
            } else {
                print!("{out}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("simulate") => simulate(&args[1..]),
        Some("evaluate") => {
            let plan = load_plan(Path::new(args.get(1).ok_or("evaluate needs a plan")?))?;
            let log: Vec<LogEntry> = read(Path::new(args.get(2).ok_or("evaluate needs a log")?))?
                .lines()
                .filter(|l| !l.is_empty())
                .map(|l| serde_json::from_str(l).map_err(|e| format!("log: {e}")))
                .collect::<Result<_, _>>()?;
            let now =
                parse_instant(args.get(3).ok_or("evaluate needs an instant")?).map_err(|e| e.0)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&evaluate(&plan, &log, now)).unwrap()
            );
            Ok(ExitCode::SUCCESS)
        }
        Some("safety") if args.get(1).is_some_and(|a| a == "simulate") => {
            safety_simulate(&args[2..])
        }
        Some("safety") if args.get(1).is_some_and(|a| a == "check") => {
            let (json, dir) = json_and_dir(&args[2..], "fixtures/safety");
            safety_check(dir, json)
        }
        Some("connectors") => connectors(&args[1..]),
        Some("tool") => tool::run(&args[1..]),
        Some("check") => {
            let (json, dir) = json_and_dir(&args[1..], "fixtures/scenarios");
            check(dir, json)
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(ExitCode::from(2))
        }
    }
}

fn main() -> ExitCode {
    match main_inner(std::env::args().skip(1).collect()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("grand-finale: {e}");
            ExitCode::from(1)
        }
    }
}
