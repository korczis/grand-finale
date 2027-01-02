//! The two tables of `formal/`, judged against the code.
//!
//! - `formal/invariants.toml`: every invariant names a theorem the Lean sources declare, Rust tests
//!   and scenarios that exist, and a status its evidence carries.
//! - `formal/threats.toml`: every threat names rules the engine writes, invariants, tests and
//!   scenarios that exist. `formal/threats.json`, the graph the pages draw, is derived from both.
//! - The Lean sources hold no `sorry`, `admit`, `native_decide` or `axiom`; with `--audit`, Lean
//!   itself says which axioms every theorem rests on.
//!
//! `cargo xtask gen [--check]` judges both tables on every run, because they name code outside
//! `formal/`. `cargo xtask formal [--audit]` judges them alone and lists every finding.

use crate::util::{json_pretty, Out};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::Path;
use toml::{Table, Value};

/// The labels of `project.honest-status`, weakest first.
pub const LABELS: [&str; 7] = [
    "proposed",
    "illustrated",
    "documented",
    "simulated",
    "implemented",
    "integration-tested",
    "operationally verified",
];
/// This release runs only simulated carriers, so no threat is answered by more.
const CEILING: &str = "simulated";
const INVARIANTS: usize = 23;
const ALLOWED_AXIOMS: [&str; 3] = ["propext", "Classical.choice", "Quot.sound"];
const REJECTED: &str = "evidence.rejected.";

const INVARIANT_KEYS: [&str; 16] = [
    "id",
    "title",
    "slug_cs",
    "slug_en",
    "name",
    "lead",
    "plain",
    "assumes",
    "rules",
    "theorem",
    "rust_tests",
    "scenarios",
    "status",
    "gap",
    "scenarios_note",
    "cs",
];
const THREAT_KEYS: [&str; 12] = [
    "id",
    "category",
    "threat",
    "failure",
    "mitigation",
    "rules",
    "invariants",
    "rust_tests",
    "scenarios",
    "status",
    "gap",
    "cs",
];
/// The texts of an invariant a page shows, each with its Czech twin.
const INVARIANT_TWINS: [&str; 4] = ["title", "name", "lead", "plain"];
const TWINS: [&str; 3] = ["threat", "failure", "mitigation"];

/// Everything the two tables are judged against.
pub struct Evidence {
    invariants: Vec<Table>,
    threats: Table,
    /// The Lean sources by path, comments blanked.
    lean: Vec<(String, String)>,
    theorems: BTreeSet<String>,
    rust: String,
    functions: BTreeSet<String>,
    scenarios: BTreeSet<String>,
}

impl Evidence {
    pub fn load(root: &Path) -> Result<Self, String> {
        let read =
            |rel: &str| std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"));
        let mut lean = vec![];
        sources(root, "formal/GrandFinale", ".lean", &mut lean)?;
        let mut rust = vec![];
        sources(root, "crates", ".rs", &mut rust)?;
        let mut scenarios = vec![];
        sources(root, "fixtures/scenarios", ".scenario.json", &mut scenarios)?;
        Self::new(
            &read("formal/invariants.toml")?,
            &read("formal/threats.toml")?,
            lean,
            rust.into_iter().map(|(_, text)| text).collect(),
            scenarios
                .iter()
                .filter_map(|(path, _)| {
                    let name = path.strip_prefix("fixtures/scenarios/")?;
                    name.strip_suffix(".scenario.json").map(str::to_string)
                })
                .collect(),
        )
    }

    fn new(
        invariants: &str,
        threats: &str,
        lean: Vec<(String, String)>,
        rust: Vec<String>,
        scenarios: BTreeSet<String>,
    ) -> Result<Self, String> {
        let table = |name: &str, text: &str| {
            text.parse::<Table>()
                .map_err(|e| format!("formal/{name}.toml: {e}"))
        };
        let lean: Vec<_> = lean
            .into_iter()
            .map(|(path, text)| (path, without_comments(&text)))
            .collect();
        let rust = rust.join("\n");
        Ok(Evidence {
            invariants: rows(&table("invariants", invariants)?, "invariant"),
            threats: table("threats", threats)?,
            theorems: lean.iter().flat_map(|(_, t)| theorems(t)).collect(),
            functions: named_after(&rust, "fn"),
            lean,
            rust,
            scenarios,
        })
    }

    fn invariant(&self, id: &str) -> Option<&Table> {
        self.invariants.iter().find(|r| text(r, "id") == id)
    }

    /// Whether the engine writes this rule: its id, or the code of a refused piece of evidence.
    fn writes(&self, rule: &str) -> bool {
        self.rust.contains(&format!("\"{rule}\""))
            || rule
                .strip_prefix(REJECTED)
                .is_some_and(|code| self.rust.contains(&format!("\"{code}\"")))
    }
}

/// Every file under `dir` with this ending, sorted by path, without build output.
pub fn sources(
    root: &Path,
    dir: &str,
    ending: &str,
    out: &mut Vec<(String, String)>,
) -> Result<(), String> {
    let mut names: Vec<(String, bool)> = std::fs::read_dir(root.join(dir))
        .map_err(|e| format!("{dir}: {e}"))?
        .flatten()
        .map(|e| {
            let path = format!("{dir}/{}", e.file_name().to_string_lossy());
            (path, e.path().is_dir())
        })
        .collect();
    names.sort();
    for (path, is_dir) in names {
        if is_dir {
            if !path.ends_with("/target") && !path.ends_with("/.lake") {
                sources(root, &path, ending, out)?;
            }
        } else if path.ends_with(ending) {
            let text =
                std::fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
            out.push((path, text));
        }
    }
    Ok(())
}

/// Lean code with its comments blanked, every line kept in its place.
fn without_comments(lean: &str) -> String {
    let mut out = String::with_capacity(lean.len());
    let mut rest = lean;
    let mut depth = 0usize;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("/-") {
            depth += 1;
            rest = &rest[2..];
        } else if depth > 0 && rest.starts_with("-/") {
            depth -= 1;
            rest = &rest[2..];
        } else if depth == 0 && rest.starts_with("--") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
        } else {
            if depth == 0 || c == '\n' {
                out.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '\''))
        .filter(|w| !w.is_empty())
}

/// The words that follow `keyword`: what a source declares with it.
fn named_after(source: &str, keyword: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for line in source.lines() {
        let mut after = false;
        for word in words(line) {
            if after {
                found.insert(word.to_string());
            }
            after = word == keyword;
        }
    }
    found
}

/// The theorems a source declares: `theorem` opens the line.
fn theorems(lean: &str) -> Vec<String> {
    lean.lines()
        .filter_map(|line| line.trim_start().strip_prefix("theorem "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(|name| name.trim_end_matches(':').to_string())
        .collect()
}

fn rows(table: &Table, key: &str) -> Vec<Table> {
    let rows = table.get(key).and_then(Value::as_array);
    rows.into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .cloned()
        .collect()
}

/// A text of a row; empty when it is missing or is not a text.
fn text<'a>(row: &'a Table, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// A list of texts of a row; `None` when it is missing or holds something else.
fn list<'a>(row: &'a Table, key: &str) -> Option<Vec<&'a str>> {
    row.get(key)?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect()
}

fn czech(row: &Table) -> Table {
    let cs = row.get("cs").and_then(Value::as_table);
    cs.cloned().unwrap_or_default()
}

fn rank(status: &str) -> Option<usize> {
    LABELS.iter().position(|l| *l == status)
}

/// Whether a status says that something of it really runs.
fn runs(status: &str) -> bool {
    rank(status) > rank("documented")
}

/// The findings of one row, each led by the row's id.
struct Findings<'a> {
    id: String,
    all: &'a mut Vec<String>,
}

impl Findings<'_> {
    fn add(&mut self, what: impl std::fmt::Display) {
        self.all.push(format!("{}: {what}", self.id));
    }

    fn unknown_keys(&mut self, row: &Table, known: &[&str], prefix: &str) {
        let mut unknown: Vec<_> = row
            .keys()
            .filter(|k| !known.contains(&k.as_str()))
            .collect();
        unknown.sort();
        for key in unknown {
            self.add(format!("unknown key {prefix}{key}"));
        }
    }

    fn missing(&mut self, row: &Table, keys: &[&str]) {
        for key in keys {
            if text(row, key).is_empty() {
                self.add(format!("missing {key}"));
            }
        }
    }

    /// Every text a page shows has its Czech twin, and no twin stands alone.
    fn twins(&mut self, row: &Table, keys: &[&str]) {
        let cs = czech(row);
        for key in keys {
            if text(&cs, key).is_empty() {
                self.add(format!("missing cs.{key}, the Czech twin of {key}"));
            }
        }
        if text(&cs, "gap").is_empty() != text(row, "gap").is_empty() {
            self.add("cs.gap must exist exactly when gap does");
        }
        self.unknown_keys(&cs, &[keys, &["gap", "assumes"]].concat(), "cs.");
    }

    fn evidence(&mut self, e: &Evidence, tests: &[&str], scenarios: &[&str]) {
        for t in tests.iter().filter(|t| !e.functions.contains(**t)) {
            self.add(format!("Rust test {t} is not a fn in crates/"));
        }
        for s in scenarios.iter().filter(|s| !e.scenarios.contains(**s)) {
            self.add(format!(
                "scenario fixtures/scenarios/{s}.scenario.json not found"
            ));
        }
    }
}

fn numbered(rows: &[Table], what: &str, name: impl Fn(usize) -> String, out: &mut Vec<String>) {
    let ids: Vec<_> = rows.iter().map(|r| text(r, "id").to_string()).collect();
    let want: Vec<_> = (1..=rows.len()).map(name).collect();
    if ids != want {
        out.push(format!("{what} ids {ids:?} are not {want:?}"));
    }
}

/// No proof is skipped and no axiom is added.
fn judge_sources(e: &Evidence, out: &mut Vec<String>) {
    for (path, code) in &e.lean {
        for (n, line) in code.lines().enumerate() {
            for word in words(line).filter(|w| ["sorry", "admit", "native_decide"].contains(w)) {
                out.push(format!("{path}:{}: forbidden `{word}`", n + 1));
            }
            let opening = line
                .trim_start()
                .trim_start_matches("private ")
                .trim_start();
            if opening.starts_with("axiom ") {
                out.push(format!("{path}:{}: forbidden `axiom`", n + 1));
            }
        }
    }
}

fn judge_invariants(e: &Evidence, out: &mut Vec<String>) {
    numbered(&e.invariants, "invariant", |n| format!("INV-{n:03}"), out);
    if e.invariants.len() != INVARIANTS {
        let n = e.invariants.len();
        out.push(format!("invariants.toml holds {n} rows, not {INVARIANTS}"));
    }
    for row in &e.invariants {
        let mut f = Findings {
            id: text(row, "id").to_string(),
            all: out,
        };
        f.unknown_keys(row, &INVARIANT_KEYS, "");
        f.missing(row, &["theorem", "status", "slug_cs", "slug_en"]);
        f.missing(row, &INVARIANT_TWINS);
        f.twins(row, &INVARIANT_TWINS);
        let twins = czech(row);
        match (list(row, "assumes"), list(&twins, "assumes")) {
            (Some(en), Some(cs)) if en.len() == cs.len() => {}
            _ => f.add("assumes and cs.assumes must be lists of the same length"),
        }
        if list(row, "rules").is_none_or(|r| r.is_empty()) {
            f.add("rules must name at least one rule of registry/rules.toml");
        }
        let theorem = text(row, "theorem");
        if !theorem
            .strip_prefix("GrandFinale.")
            .is_some_and(|name| e.theorems.contains(name))
        {
            f.add(format!(
                "theorem {theorem} is not declared in formal/GrandFinale"
            ));
        }
        let (Some(tests), Some(scenarios)) = (list(row, "rust_tests"), list(row, "scenarios"))
        else {
            f.add("rust_tests and scenarios must be lists");
            continue;
        };
        f.evidence(e, &tests, &scenarios);
        let gap = !text(row, "gap").is_empty();
        if tests.is_empty() && !gap {
            f.add("no Rust test and no gap");
        }
        if scenarios.is_empty() && !gap && text(row, "scenarios_note").is_empty() {
            f.add("no scenario and neither gap nor scenarios_note");
        }
        let status = text(row, "status");
        if rank(status).is_none() {
            f.add(format!("status '{status}' is not one of {LABELS:?}"));
        } else if status == "operationally verified" {
            f.add("a proof never shows `operationally verified`");
        } else if gap && runs(status) {
            f.add(format!(
                "a row with a gap claims '{status}', above `documented`"
            ));
        }
    }
}

fn judge_threats(e: &Evidence, out: &mut Vec<String>) {
    let none = Table::new();
    let categories = e.threats.get("categories").and_then(Value::as_table);
    let categories = categories.unwrap_or(&none);
    let threats = rows(&e.threats, "threat");
    numbered(&threats, "threat", |n| format!("T{n:02}"), out);
    for (id, category) in categories {
        let labelled = category
            .as_table()
            .is_some_and(|c| !text(c, "label").is_empty() && !text(&czech(c), "label").is_empty());
        if !labelled {
            out.push(format!("category {id}: needs label and cs.label"));
        }
        if !threats.iter().any(|t| text(t, "category") == id) {
            out.push(format!("category {id} has no threat"));
        }
    }
    for row in &threats {
        let mut f = Findings {
            id: text(row, "id").to_string(),
            all: out,
        };
        f.unknown_keys(row, &THREAT_KEYS, "");
        f.missing(
            row,
            &["category", "threat", "failure", "mitigation", "status"],
        );
        f.twins(row, &TWINS);
        let mut listed = |key: &str| {
            list(row, key).unwrap_or_else(|| {
                f.add(format!("{key} must be a list"));
                vec![]
            })
        };
        let rules = listed("rules");
        let invariants = listed("invariants");
        let tests = listed("rust_tests");
        let scenarios = listed("scenarios");
        let category = text(row, "category");
        if !categories.contains_key(category) {
            f.add(format!("category '{category}' is not in [categories]"));
        }
        for id in invariants.iter().filter(|id| e.invariant(id).is_none()) {
            f.add(format!("invariant {id} is not in invariants.toml"));
        }
        f.evidence(e, &tests, &scenarios);
        for rule in rules.iter().filter(|r| !e.writes(r)) {
            f.add(format!("rule {rule} occurs in crates/ as no string"));
        }
        let (status, gap) = (text(row, "status"), !text(row, "gap").is_empty());
        if rank(status).is_none() {
            f.add(format!("status '{status}' is not an honest-status label"));
            continue;
        }
        if rank(status) > rank(CEILING) {
            f.add(format!(
                "'{status}' is above '{CEILING}'; this release runs only simulated carriers"
            ));
        }
        if runs(status) {
            if tests.is_empty() && scenarios.is_empty() {
                f.add(format!("'{status}' with no Rust test and no scenario"));
            }
            if gap {
                f.add(format!(
                    "a row with a gap claims '{status}', above `documented`"
                ));
            }
        } else if !gap {
            f.add(format!("'{status}' without a gap saying what is missing"));
        }
        // A control that is not built must not look operational.
        if status == "proposed" && !(tests.is_empty() && scenarios.is_empty() && rules.is_empty()) {
            f.add("a proposed control names tests, scenarios or rules");
        }
    }
}

/// Every finding in the sources and the two tables.
pub fn judge(e: &Evidence) -> Vec<String> {
    let mut out = vec![];
    judge_sources(e, &mut out);
    judge_invariants(e, &mut out);
    judge_threats(e, &mut out);
    out
}

#[derive(Serialize)]
struct Graph<'a> {
    schema: &'a str,
    generated_by: &'a str,
    categories: Vec<Category<'a>>,
    /// Threats per status; only the statuses in use.
    statuses: serde_json::Map<String, serde_json::Value>,
    threats: Vec<Threat<'a>>,
}

#[derive(Serialize)]
struct Category<'a> {
    id: &'a str,
    label: &'a str,
    cs: Label,
    threats: Vec<&'a str>,
}

#[derive(Serialize)]
struct Label {
    label: String,
}

#[derive(Serialize)]
struct Threat<'a> {
    id: &'a str,
    category: &'a str,
    threat: &'a str,
    failure: &'a str,
    mitigation: &'a str,
    cs: ThreatTwin,
    rules: Vec<&'a str>,
    invariants: Vec<Invariant<'a>>,
    rust_tests: Vec<&'a str>,
    scenarios: Vec<&'a str>,
    status: &'a str,
    operational: bool,
    gap: Option<&'a str>,
}

#[derive(Serialize)]
struct ThreatTwin {
    threat: String,
    failure: String,
    mitigation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    gap: Option<String>,
}

#[derive(Serialize)]
struct Invariant<'a> {
    id: &'a str,
    title: &'a str,
    cs: InvariantTwin,
    theorem: &'a str,
    status: &'a str,
    gap: Option<&'a str>,
}

#[derive(Serialize)]
struct InvariantTwin {
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    gap: Option<String>,
}

fn twin(row: &Table, key: &str) -> String {
    text(&czech(row), key).to_string()
}

fn gap(row: &Table) -> Option<&str> {
    Some(text(row, "gap")).filter(|g| !g.is_empty())
}

fn twin_gap(row: &Table) -> Option<String> {
    Some(twin(row, "gap")).filter(|g| !g.is_empty())
}

/// `formal/threats.json`: threat, failure, mitigation, invariant, test and status, joined. Every
/// count and flag is derived here. The evidence has passed [`judge`].
fn derive(e: &Evidence) -> String {
    let rows = rows(&e.threats, "threat");
    let threats: Vec<Threat> = rows
        .iter()
        .map(|r| Threat {
            id: text(r, "id"),
            category: text(r, "category"),
            threat: text(r, "threat"),
            failure: text(r, "failure"),
            mitigation: text(r, "mitigation"),
            cs: ThreatTwin {
                threat: twin(r, "threat"),
                failure: twin(r, "failure"),
                mitigation: twin(r, "mitigation"),
                gap: twin_gap(r),
            },
            rules: list(r, "rules").unwrap_or_default(),
            invariants: list(r, "invariants")
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| e.invariant(id))
                .map(|i| Invariant {
                    id: text(i, "id"),
                    title: text(i, "title"),
                    cs: InvariantTwin {
                        title: twin(i, "title"),
                        gap: twin_gap(i),
                    },
                    theorem: text(i, "theorem"),
                    status: text(i, "status"),
                    gap: gap(i),
                })
                .collect(),
            rust_tests: list(r, "rust_tests").unwrap_or_default(),
            scenarios: list(r, "scenarios").unwrap_or_default(),
            status: text(r, "status"),
            operational: runs(text(r, "status")),
            gap: gap(r),
        })
        .collect();
    let mut statuses = serde_json::Map::new();
    for label in LABELS {
        let n = threats.iter().filter(|t| t.status == label).count();
        if n > 0 {
            statuses.insert(label.to_string(), n.into());
        }
    }
    // In the order the threats come in; a parsed table keeps no order of its own.
    let mut categories: Vec<(&String, &Table)> = e
        .threats
        .get("categories")
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
        .filter_map(|(id, c)| Some((id, c.as_table()?)))
        .collect();
    categories.sort_by_key(|(id, _)| threats.iter().position(|t| t.category == id.as_str()));
    json_pretty(&Graph {
        schema: "grand-finale.threats/v1",
        generated_by: "cargo xtask gen from formal/threats.toml and formal/invariants.toml",
        categories: categories
            .into_iter()
            .map(|(id, c)| Category {
                id,
                label: text(c, "label"),
                cs: Label {
                    label: twin(c, "label"),
                },
                threats: threats
                    .iter()
                    .filter(|t| t.category == id)
                    .map(|t| t.id)
                    .collect(),
            })
            .collect(),
        statuses,
        threats,
    })
}

/// Judges both tables and writes `formal/threats.json`; with `out.check`, records its drift.
pub fn run(root: &Path, out: &mut Out) -> Result<(), String> {
    let e = Evidence::load(root)?;
    let found = judge(&e);
    if !found.is_empty() {
        return Err(format!("formal/:\n  {}", found.join("\n  ")));
    }
    out.write(root, "formal/threats.json", &derive(&e))
}

/// What Lean's own audit printed, judged: its summary line, or what is wrong with it.
fn judge_audit(passed: bool, printed: &str) -> Result<String, String> {
    let summary = printed.lines().find(|l| l.contains("AUDIT OK"));
    let Some(summary) = summary.filter(|_| passed) else {
        return Err(format!("the axiom audit failed:\n{printed}"));
    };
    let mut judged = 0;
    // Lean breaks a long list of axioms over several lines.
    let flat = printed.split_whitespace().collect::<Vec<_>>().join(" ");
    for list in flat.split("depends on axioms: [").skip(1) {
        judged += 1;
        for axiom in list.split(']').next().unwrap_or_default().split(',') {
            let axiom = axiom.trim();
            if !axiom.is_empty() && !ALLOWED_AXIOMS.contains(&axiom) {
                return Err(format!("a theorem rests on the axiom {axiom}"));
            }
        }
    }
    judged += flat.matches("does not depend on any axioms").count();
    if judged == 0 {
        return Err("the axiom audit named no theorem".into());
    }
    Ok(summary.trim().to_string())
}

/// What the check found, as `grand-finale.formal-check/v1`: whether the audit ran, every error, and
/// of each invariant its theorem, whether the sources declare it, its status and its gap.
/// crates/gf-verify reads it into the verification report.
fn checked(e: &Evidence, audit: Option<&Result<String, String>>) -> serde_json::Value {
    let mut errors = judge(e);
    errors.extend(audit.and_then(|a| a.as_ref().err().cloned()));
    let gap = |r: &Table| Some(text(r, "gap").to_string()).filter(|g| !g.is_empty());
    let row = |r: &Table| {
        let theorem = text(r, "theorem");
        let name = theorem.rsplit('.').next().unwrap_or_default();
        serde_json::json!({
            "id": text(r, "id"), "theorem": theorem, "declared": e.theorems.contains(name),
            "status": text(r, "status"), "gap": gap(r),
        })
    };
    serde_json::json!({
        "schema": "grand-finale.formal-check/v1",
        "audit": if audit.is_some() { "ran" } else { "skipped" },
        "ok": errors.is_empty(),
        "errors": errors,
        "invariants": e.invariants.iter().map(row).collect::<Vec<_>>(),
    })
}

/// `cargo xtask formal [--audit] [--json <path>]`: judges `formal/` alone. The audit runs `lake`.
/// With `json` what it found is written there, a failure included.
pub fn report(root: &Path, lake: Option<&str>, json: Option<&Path>) -> Result<String, String> {
    let audit = lake.map(|lake| audited(root, lake));
    if let Some(path) = json {
        let found = checked(&Evidence::load(root)?, audit.as_ref());
        std::fs::write(path, json_pretty(&found))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    run(root, &mut Out::new(true))?;
    let mut said = format!(
        "formal: {INVARIANTS} invariants and every threat are backed by the code; \
         no sorry, admit, native_decide or axiom"
    );
    if let Some(audit) = audit {
        said = format!("{said}\n{}", audit?);
    }
    Ok(said)
}

/// Runs `Audit.lean` with `lake` and judges what it prints.
fn audited(root: &Path, lake: &str) -> Result<String, String> {
    let lean = std::process::Command::new(lake)
        .args(["env", "lean", "Audit.lean"])
        .current_dir(root.join("formal/GrandFinale"))
        .output()
        .map_err(|e| format!("{lake}: {e} (install elan, then run `lake build` first)"))?;
    let printed = [lean.stdout, lean.stderr].concat();
    judge_audit(lean.status.success(), &String::from_utf8_lossy(&printed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const INV: &str = include_str!("../../formal/invariants.toml");
    const THREATS: &str = include_str!("../../formal/threats.toml");

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    /// The pages of the proofs about a duress reply say that every effect is simulated, and the page
    /// of INV-022 that some published plans ask for revocation data.
    #[test]
    fn what_the_duress_proofs_say_of_the_published_plans_is_true() {
        let inv: toml::Value = toml::from_str(INV).unwrap();
        let all = inv["invariant"].as_array().unwrap();
        let says = |id: &str, en: &str, cs: &str| {
            let of = all.iter().find(|i| i["id"].as_str() == Some(id)).unwrap();
            for (text, words) in [(of, en), (&of["cs"], cs)] {
                assert!(text["plain"].as_str().unwrap().contains(words), "{id}");
            }
        };
        for id in ["INV-020", "INV-021", "INV-023"] {
            let (en, cs) = ("only simulated", "jen simulovaný");
            says(id, en, cs);
        }
        let (en, cs) = ("Some of the published plans", "některé zveřejněné plány");
        says("INV-022", en, cs);
        let plans = std::fs::read_dir(root().join("fixtures/plans")).unwrap();
        let asking = plans.filter(|file| {
            let text = std::fs::read_to_string(file.as_ref().unwrap().path()).unwrap();
            text.contains("\"revocation\": \"required\"")
        });
        assert!(asking.count() > 1);
    }

    /// The repository's evidence with the two tables replaced and one Lean source added.
    fn with(invariants: &str, threats: &str, lean: &str) -> Evidence {
        let mut real = Evidence::load(&root()).unwrap();
        let clean = std::mem::take(&mut real.lean);
        let added = ("Added.lean".to_string(), lean.to_string());
        Evidence::new(
            invariants,
            threats,
            clean.into_iter().chain([added]).collect(),
            vec![real.rust],
            real.scenarios,
        )
        .unwrap()
    }

    fn edited(text: &str, old: &str, new: &str) -> String {
        assert!(text.contains(old), "the table no longer holds {old:?}");
        text.replacen(old, new, 1)
    }

    fn refused(e: &Evidence, fragment: &str) {
        let found = judge(e);
        assert!(
            found.iter().any(|f| f.contains(fragment)),
            "{fragment:?} is not among {found:#?}"
        );
    }

    #[test]
    fn the_repository_passes_and_its_graph_is_current() {
        let e = Evidence::load(&root()).unwrap();
        assert_eq!(judge(&e), Vec::<String>::new());
        let committed = std::fs::read_to_string(root().join("formal/threats.json")).unwrap();
        assert_eq!(derive(&e), committed);
        assert!(report(&root(), None, None)
            .unwrap()
            .starts_with("formal: 23"));
    }

    #[test]
    fn every_defect_of_an_invariant_is_refused() {
        let first = "cs.title = \"Žádný účinek bez povolení (běhový invariant R1)\"\n";
        for (old, new, fragment) in [
            (
                "status = \"simulated\"",
                "status = \"operationally verified\"",
                "never shows `operationally verified`",
            ),
            (
                "status = \"documented\"",
                "status = \"simulated\"",
                "a row with a gap claims 'simulated'",
            ),
            (
                "status = \"simulated\"",
                "status = \"verified\"",
                "is not one of",
            ),
            (first, "", "INV-001: missing cs.title"),
            (
                first,
                "cs.title = \"x\"\ncs.gap = \"x\"\n",
                "INV-001: cs.gap must exist exactly when gap does",
            ),
            (
                first,
                "cs.title = \"x\"\ncs.note = \"x\"\n",
                "INV-001: unknown key cs.note",
            ),
            (
                first,
                "cs.title = \"x\"\nnote = \"x\"\n",
                "INV-001: unknown key note",
            ),
            (
                "inv014_wellformed_state_preserved",
                "inv014_absent",
                "inv014_absent is not declared",
            ),
            (
                "\"store_is_append_only\"",
                "\"store_is_append_onl\"",
                "Rust test store_is_append_onl is not a fn",
            ),
            (
                "\"cancel-during-hold\"",
                "\"cancel-during-hol\"",
                "cancel-during-hol.scenario.json not found",
            ),
            ("id = \"INV-015\"", "id = \"INV-016\"", "invariant ids"),
            ("title = \"Identity", "title = \"\" #", "missing title"),
            (
                "lead = \"A handover",
                "lead = \"\" #",
                "INV-001: missing lead",
            ),
            ("cs.lead = ", "# ", "INV-001: missing cs.lead"),
            ("slug_en = ", "# ", "INV-001: missing slug_en"),
            (
                "cs.assumes = []",
                "cs.assumes = [\"x\"]",
                "assumes and cs.assumes must be lists of the same length",
            ),
            (
                "rules = [\"safe-path-to-action\", \"node-agreement\", \"hold-and-stand-down\"]",
                "rules = []",
                "INV-001: rules must name at least one rule",
            ),
            (
                "rust_tests = []",
                "rust_tests = 1",
                "rust_tests and scenarios must be lists",
            ),
        ] {
            refused(&with(&edited(INV, old, new), THREATS, ""), fragment);
        }
    }

    #[test]
    fn an_invariant_without_evidence_says_what_is_missing() {
        let start = INV.find("id = \"INV-015\"").unwrap();
        let (head, row) = INV.split_at(start);
        let row: String = row
            .lines()
            .filter(|l| !l.starts_with("gap") && !l.starts_with("cs.gap"))
            .map(|l| format!("{l}\n"))
            .collect();
        let e = with(&format!("{head}{row}"), THREATS, "");
        refused(&e, "INV-015: no Rust test and no gap");
        refused(&e, "INV-015: no scenario and neither gap");
        let short = head.trim_end().strip_suffix("[[invariant]]").unwrap();
        refused(&with(short, THREATS, ""), "holds 14 rows, not 23");
    }

    #[test]
    fn a_skipped_proof_and_an_added_axiom_are_refused_by_line() {
        let e = with(
            INV,
            THREATS,
            "/- a\n/- nested -/ sorry -/\ntheorem bad1 : False := by sorry\nprivate axiom bad2 : False\n",
        );
        refused(&e, "Added.lean:3: forbidden `sorry`");
        refused(&e, "Added.lean:4: forbidden `axiom`");
        assert_eq!(judge(&e).len(), 2, "a comment may name them");
        let fine = with(INV, THREATS, "-- no sorry here\n/- nor admit -/\n#check 1");
        assert_eq!(judge(&fine), Vec::<String>::new());
        assert_eq!(without_comments("a -- b"), "a ");
    }

    #[test]
    fn every_defect_of_a_threat_is_refused() {
        let gap = THREATS
            .lines()
            .find(|l| l.starts_with("gap = \"Nothing proves or runs"))
            .unwrap();
        for (old, new, fragment) in [
            ("id = \"T02\"", "id = \"T22\"", "threat ids"),
            (
                "id = \"T01\"",
                "id = \"T01\"\nseverity = \"high\"",
                "T01: unknown key severity",
            ),
            (
                "category = \"forgery\"",
                "category = \"spoofing\"",
                "category 'spoofing' is not in [categories]",
            ),
            (
                "category = \"metadata-leakage\"\nthreat",
                "category = \"malicious-coordinator\"\nthreat",
                "category metadata-leakage has no threat",
            ),
            (
                "invariants = [\"INV-005\"]",
                "invariants = [\"INV-099\"]",
                "invariant INV-099 is not in invariants.toml",
            ),
            (
                "\"sign_and_verify_with_test_keys\", \"code_is",
                "\"no_such_test\", \"code_is",
                "Rust test no_such_test is not a fn",
            ),
            (
                "scenarios = [\"forged-attestations\"]",
                "scenarios = [\"no-such-scenario\"]",
                "no-such-scenario.scenario.json not found",
            ),
            (
                "scenarios = [\"forged-attestations\"]",
                "scenarios = \"forged-attestations\"",
                "scenarios must be a list",
            ),
            (
                "rules = [\"plan.unauthorized\"]",
                "rules = [\"plan.invented\"]",
                "rule plan.invented occurs in crates/ as no string",
            ),
            (
                "\"evidence.rejected.wrong_nonce\"]",
                "\"evidence.rejected.no_such_code\"]",
                "rule evidence.rejected.no_such_code",
            ),
            (
                "status = \"simulated\"",
                "status = \"deployed\"",
                "status 'deployed' is not an honest-status label",
            ),
            (
                "status = \"simulated\"",
                "status = \"implemented\"",
                "'implemented' is above 'simulated'",
            ),
            (
                "rust_tests = [\"unauthorized_or_stale_revisions_pause\", \"layout_does_not_change_the_digest_but_content_does\"]",
                "rust_tests = []",
                "T03: 'simulated' with no Rust test and no scenario",
            ),
            (
                "status = \"documented\"\ngap = \"Nothing proves",
                "status = \"simulated\"\ngap = \"Nothing proves",
                "a row with a gap claims 'simulated'",
            ),
            (gap, "", "T07: 'documented' without a gap"),
            (
                "cs.threat = \"Padělaná odpověď: cizí klíč, uhodnutý kód nebo špatná nonce\"\n",
                "",
                "T01: missing cs.threat, the Czech twin of threat",
            ),
            (
                "cs.mitigation = \"Přísné ověření",
                "cs.gap = \"nic\"\ncs.mitigation = \"Přísné ověření",
                "T01: cs.gap must exist exactly when gap does",
            ),
            (
                "cs.mitigation = \"Přísné ověření",
                "cs.note = \"x\"\ncs.mitigation = \"Přísné ověření",
                "T01: unknown key cs.note",
            ),
            (
                "cs.label = \"Padělání\"\n",
                "",
                "category forgery: needs label and cs.label",
            ),
            (
                "invariants = [\"INV-010\"]\nrust_tests = []",
                "invariants = [\"INV-010\"]\nrust_tests = [\"sign_and_verify_with_test_keys\"]",
                "T23: a proposed control names tests, scenarios or rules",
            ),
        ] {
            refused(&with(INV, &edited(THREATS, old, new), ""), fragment);
        }
    }

    #[test]
    fn the_graph_joins_both_tables_and_carries_the_czech_twins() {
        let e = Evidence::load(&root()).unwrap();
        let graph: serde_json::Value = serde_json::from_str(&derive(&e)).unwrap();
        let threats = graph["threats"].as_array().unwrap();
        let per_category = graph["categories"].as_array().unwrap().iter();
        let placed: usize = per_category
            .map(|c| c["threats"].as_array().unwrap().len())
            .sum();
        assert_eq!(placed, threats.len());
        let statuses = graph["statuses"].as_object().unwrap().values();
        let counted: u64 = statuses.map(|n| n.as_u64().unwrap()).sum();
        assert_eq!(counted as usize, threats.len());
        let t07 = threats.iter().find(|t| t["id"] == "T07").unwrap();
        assert_eq!(t07["invariants"][0]["id"], "INV-008");
        assert!(t07["invariants"][0]["gap"].is_string());
        assert_eq!(t07["operational"], false);
        assert_eq!(threats[0]["operational"], true);
        for t in threats {
            assert_eq!(t["cs"].get("gap").is_some(), t["gap"].is_string());
            for i in t["invariants"].as_array().unwrap() {
                assert!(!i["cs"]["title"].as_str().unwrap().is_empty());
                assert_eq!(i["cs"].get("gap").is_some(), i["gap"].is_string());
            }
        }
    }

    #[test]
    fn the_audit_accepts_only_the_three_axioms() {
        let ok = "'a' depends on axioms: [propext,\n Classical.choice]\n'b' does not depend on any axioms\nAUDIT OK theorems=2";
        assert_eq!(judge_audit(true, ok).unwrap(), "AUDIT OK theorems=2");
        assert!(judge_audit(false, ok).unwrap_err().contains("failed"));
        assert!(judge_audit(true, "unknown module").is_err());
        let extra = ok.replace("propext", "Lean.ofReduceBool");
        assert!(judge_audit(true, &extra)
            .unwrap_err()
            .contains("the axiom Lean.ofReduceBool"));
        let silent = judge_audit(true, "AUDIT OK theorems=0").unwrap_err();
        assert!(silent.contains("named no theorem"));
    }

    #[test]
    fn a_defect_in_the_files_stops_the_generator_and_drift_is_recorded() {
        let dir = std::env::temp_dir().join(format!("gf-formal-{}", std::process::id()));
        let put = |rel: &str, text: &str| {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        assert!(Evidence::load(&dir).is_err(), "there is nothing to read");
        put("formal/invariants.toml", INV);
        put("formal/threats.toml", THREATS);
        put("formal/GrandFinale/A.lean", "");
        put("formal/GrandFinale/.lake/B.lean", "sorry");
        put("crates/a/src/lib.rs", "");
        put("crates/target/b.rs", "fn store_is_append_only() {}");
        put("fixtures/scenarios/a.scenario.json", "{}");
        let why = run(&dir, &mut Out::new(false)).unwrap_err();
        assert!(why.contains("Rust test store_is_append_only is not a fn"));
        assert!(!why.contains("forbidden"), "build output is not read");
        put("formal/threats.toml", "= broken");
        let why = run(&dir, &mut Out::new(false)).unwrap_err();
        assert!(why.starts_with("formal/threats.toml:"), "{why}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_was_found_is_written_for_the_verification_report() {
        let sound: Result<String, String> = Ok("AUDIT OK".into());
        let clean = checked(&with(INV, THREATS, ""), Some(&sound));
        assert_eq!(
            (&clean["ok"], &clean["audit"]),
            (&true.into(), &"ran".into())
        );
        let rows = clean["invariants"].as_array().unwrap();
        assert_eq!(rows.len(), INVARIANTS);
        assert!(rows.iter().all(|r| r["declared"] == true));
        assert!(
            rows.iter().any(|r| r["gap"].is_null()) && rows.iter().any(|r| r["gap"].is_string())
        );
        let unsound = Err("a theorem rests on the axiom x".to_string());
        let found = checked(&with(INV, THREATS, "sorry"), Some(&unsound));
        assert_eq!(found["ok"], false);
        assert_eq!(found["errors"].as_array().unwrap().len(), 2);
        let path = std::env::temp_dir().join(format!("gf-formal-json-{}", std::process::id()));
        report(&root(), None, Some(&path)).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("\"audit\": \"skipped\""), "{written}");
        std::fs::remove_file(&path).unwrap();
        assert!(report(&root(), None, Some(Path::new("/no/such/folder"))).is_err());
    }

    /// The audit runs in lean.yml; here a program of the test's own answers in its place.
    #[test]
    fn the_audit_is_what_lean_prints_and_a_machine_without_it_is_told() {
        use std::os::unix::fs::PermissionsExt;
        let lake = std::env::temp_dir().join(format!("gf-lake-{}", std::process::id()));
        let answer = |said: &str| {
            std::fs::write(&lake, format!("#!/bin/sh\nprintf '{said}'\n")).unwrap();
            std::fs::set_permissions(&lake, std::fs::Permissions::from_mode(0o755)).unwrap();
            report(&root(), lake.to_str(), None)
        };
        let sound = "%s\\n' \"'a' does not depend on any axioms\" 'AUDIT OK theorems=1";
        assert!(answer(sound).unwrap().ends_with("\nAUDIT OK theorems=1"));
        assert!(answer("").is_err());
        std::fs::remove_file(&lake).unwrap();
        let e = report(&root(), Some("no-such-lake"), None).unwrap_err();
        assert!(
            e.starts_with("no-such-lake: ") && e.contains("install elan"),
            "{e}"
        );
    }
}
