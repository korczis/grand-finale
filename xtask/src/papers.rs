//! The technical documents, held to the code and to their sources (rule
//! `project.documents-are-papers`).
//!
//! - A list a document would otherwise copy by hand is written between markers
//!   (`<!-- gf:<name>:begin … -->`): its references, the steps of CI, the scenarios, the decision
//!   records, the milestones, the adapters, the node kinds and the usage of the command line.
//! - A document that argues a design (`papers` of `registry/references.toml`) states its limits and
//!   cites what it rests on; a citation names an entry of the bibliography, in the entry's words.
//! - A name in code type (a file, a rule id, a test, a scenario) exists in the repository, and each
//!   code of the validator is in the document of the plan's format, each operation of the browser
//!   build in the document of its interface.

use crate::util::Out;
use gf_engine::adapters::REGISTRY;
use gf_model::NODE_KINDS;
use gf_wasm::OPERATIONS;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const REFERENCES: &str = "registry/references.toml";
const PLAN_DOC: &str = "docs/wiki/Plan-Schema.md";
const VALIDATOR: &str = "crates/gf-model/src/validate.rs";
const WASM_DOC: &str = "docs/wiki/WASM-and-Browser-Editor.md";
const CLI: &str = "crates/gf-cli/src/main.rs";
const ADRS: &str = ".ai/repo/adrs";
const MILESTONES: &str = ".ai/repo/project/milestones";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bibliography {
    schema: String,
    papers: Vec<String>,
    pub reference: Vec<Reference>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub key: String,
    cite: String,
    pub authors: String,
    pub title: String,
    #[serde(rename = "in")]
    pub venue: String,
    pub year: u16,
    pub url: String,
}

pub fn bibliography(root: &Path) -> Result<Bibliography, String> {
    let text =
        std::fs::read_to_string(root.join(REFERENCES)).map_err(|e| format!("{REFERENCES}: {e}"))?;
    toml::from_str(&text).map_err(|e| format!("{REFERENCES}: {e}"))
}

/// The keys a chapter of the documentation cites, each as `{{ref:<key>}}` (docs.rs writes the
/// number and the list).
pub fn tokens_cited(text: &str) -> impl Iterator<Item = &str> {
    let after = text.split("{{ref:").skip(1);
    after.filter_map(|t| Some(t.split_once("}}")?.0))
}

/// `(text, target)` of every Markdown link of the text.
fn links(text: &str) -> Vec<(&str, &str)> {
    let mut out = vec![];
    for (at, _) in text.match_indices("](") {
        let Some(open) = text[..at].rfind('[') else {
            continue;
        };
        let rest = &text[at + 2..];
        let Some(close) = rest.find(')') else {
            continue;
        };
        out.push((&text[open + 1..at], &rest[..close]));
    }
    out
}

/// The text between backticks, outside fenced blocks.
pub fn names(text: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    for (i, prose) in text.split("```").enumerate() {
        if i % 2 == 0 {
            for line in prose.lines() {
                out.extend(line.split('`').skip(1).step_by(2));
            }
        }
    }
    out
}

/// Whether a name claims to be something of the repository: a file, a dotted id, an identifier of
/// more than one word or a hyphenated id.
fn claims(name: &str) -> bool {
    let word = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let file = name.rsplit_once('.').is_some_and(|(stem, ext)| {
        [
            "rs", "toml", "mjs", "js", "json", "rhai", "lean", "md", "yml", "sh", "html",
        ]
        .contains(&ext)
            && stem
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
    });
    file || (name.contains('.') && name.split('.').all(word))
        || (name.contains('_') && word(name))
        || (name.contains('-') && name.split('-').all(word))
}

/// Everything a name can be found in.
struct Repository {
    paths: Vec<String>,
    code: String,
}

impl Repository {
    fn load(root: &Path) -> Result<Self, String> {
        let out = std::process::Command::new("git")
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ])
            .current_dir(root)
            .output()
            .map_err(|e| format!("git ls-files: {e}"))?;
        let list = String::from_utf8_lossy(&out.stdout).into_owned();
        let paths: Vec<String> = list
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(Into::into)
            .collect();
        let source = |p: &&String| {
            let kind = p.rsplit('.').next().unwrap_or_default();
            [
                "rs", "toml", "mjs", "js", "json", "rhai", "lean", "html", "yml", "yaml", "sh",
            ]
            .contains(&kind)
                && !p.starts_with("site/content/")
                && !p.starts_with("site/static/data/")
                && !p.contains("/vendor/")
        };
        let read = |p: &String| std::fs::read_to_string(root.join(p)).unwrap_or_default();
        let code = paths
            .iter()
            .filter(source)
            .map(read)
            .collect::<Vec<_>>()
            .join("\n");
        Ok(Repository { paths, code })
    }

    /// Whether the name is a path, or is written in the code. The engine puts some ids together
    /// (`evidence.rejected.` and a reason), so of a dotted id its last part may stand alone, quoted.
    fn has(&self, name: &str) -> bool {
        let last = name.rsplit('.').next().unwrap_or(name);
        self.code.contains(name)
            || self.paths.iter().any(|p| p.contains(name))
            || (name.matches('.').count() > 1 && self.code.contains(&format!("\"{last}\"")))
    }
}

/// Puts `body` between the markers of a region, when the document has it.
fn region(text: &str, name: &str, body: &str) -> Result<String, String> {
    let begin = format!("<!-- gf:{name}:begin");
    let end = format!("<!-- gf:{name}:end -->");
    let Some(at) = text.find(&begin) else {
        return Ok(text.to_string());
    };
    let from = text[at..].find("-->").map(|i| at + i + 3);
    let to = text.find(&end);
    match (from, to) {
        (Some(from), Some(to)) if from <= to => Ok(format!(
            "{}\n\n{}\n\n{}",
            &text[..from],
            body.trim(),
            &text[to..]
        )),
        _ => Err(format!("the region gf:{name} has no end")),
    }
}

/// The steps of every job of `ci.yml`, in order.
fn ci(yaml: &str) -> String {
    let mut out = vec!["| Job | Step |".to_string(), "|---|---|".to_string()];
    let mut job = "";
    for line in yaml.lines().skip_while(|l| *l != "jobs:") {
        let name = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
        if let Some(name) = name.filter(|n| !n.starts_with([' ', '#'])) {
            job = name;
        } else if let Some(step) = line.trim().strip_prefix("- name: ") {
            out.push(format!("| `{job}` | {} |", step.replace('|', "\\|")));
        }
    }
    out.join("\n")
}

/// Every scenario with the state its file expects, by state and id.
fn scenarios(root: &Path) -> Result<String, String> {
    let dir = root.join("fixtures/scenarios");
    let mut rows = BTreeSet::new();
    for f in std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let name = f.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".scenario.json") {
            let text = std::fs::read_to_string(f.path()).map_err(|e| format!("{name}: {e}"))?;
            let s: Value = serde_json::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            let said = |v: &Value| v.as_str().unwrap_or_default().replace('|', "\\|");
            let (state, title) = (said(&s["expect"]["state"]), said(&s["title"]));
            rows.insert(format!("| {state} | `{id}` | {title} |"));
        }
    }
    let n = rows.len();
    let rows: Vec<String> = rows.into_iter().collect();
    Ok(format!(
        "{n} scenarios.\n\n| Expected state | Scenario | What happens |\n|---|---|---|\n{}",
        rows.join("\n")
    ))
}

/// The value of a top-level `key: value` line of a record, without its quotes.
fn field<'a>(record: &'a str, key: &str) -> &'a str {
    record
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .unwrap_or_default()
        .trim()
        .trim_matches('"')
}

/// One row per record of a folder: its number, linked to it, then the fields asked for.
fn records(root: &Path, dir: &str, ext: &str, fields: &[&str]) -> Result<Vec<String>, String> {
    let mut rows = BTreeSet::new();
    for f in std::fs::read_dir(root.join(dir))
        .map_err(|e| format!("{dir}: {e}"))?
        .flatten()
    {
        let name = f.file_name().to_string_lossy().into_owned();
        let id = name.split(['-', '.']).next().unwrap_or_default();
        if !name.ends_with(ext) || !id.ends_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let text = std::fs::read_to_string(f.path()).map_err(|e| format!("{dir}/{name}: {e}"))?;
        let mut row =
            format!("| [{id}](https://github.com/korczis/grand-finale/blob/main/{dir}/{name}) |");
        for key in fields {
            let said = field(&text, key);
            if said.is_empty() {
                return Err(format!("{dir}/{name}: no {key}"));
            }
            row += &format!(" {} |", said.replace('|', "\\|"));
        }
        rows.insert(row);
    }
    Ok(rows.into_iter().collect())
}

/// `a`, `b` or the word for none.
fn quoted(names: &[&str]) -> String {
    if names.is_empty() {
        return "none".into();
    }
    let names: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
    names.join(", ")
}

fn adapters() -> String {
    let rows = REGISTRY.iter().map(|a| {
        let provides = quoted(a.provides);
        format!(
            "| `{}` | {} | {} | {provides} | {} |",
            a.id, a.kind, a.status, a.summary
        )
    });
    table(
        "| Id | Kind | `status` field | Provides | Summary |\n|---|---|---|---|---|",
        rows,
    )
}

fn node_kinds() -> String {
    let rows = NODE_KINDS.iter().map(|n| {
        let own = if n.kind == "branch" {
            "its declared routes, "
        } else {
            ""
        };
        let (outcomes, last) = (quoted(n.outcomes), if n.terminal { "yes" } else { "no" });
        format!(
            "| `{}` | {own}{outcomes} | {last} | {} |",
            n.kind, n.summary
        )
    });
    table(
        "| Kind | Outcomes | Terminal | What it does |\n|---|---|---|---|",
        rows,
    )
}

fn table(head: &str, rows: impl IntoIterator<Item = String>) -> String {
    let rows: Vec<String> = rows.into_iter().collect();
    format!("{head}\n{}", rows.join("\n"))
}

/// The usage text of the command line, as it prints it.
fn usage(source: &str) -> Result<String, String> {
    source
        .split_once("const USAGE: &str = \"")
        .and_then(|(_, rest)| rest.split_once("\";"))
        .map(|(text, _)| format!("```text\n{text}\n```"))
        .ok_or_else(|| format!("{CLI}: no USAGE"))
}

/// The entries a document cites, in the order of the bibliography, as its References section.
fn cited(text: &str, b: &Bibliography, probs: &mut Vec<String>) -> Vec<String> {
    let mut keys = BTreeSet::new();
    for (said, target) in links(text) {
        let Some(key) = target.strip_prefix("#ref-") else {
            continue;
        };
        match b.reference.iter().find(|r| r.key == key) {
            None => probs.push(format!("cites '{key}', which {REFERENCES} does not have")),
            Some(r) if r.cite != said => {
                probs.push(format!(
                    "cites '{key}' as '{said}'; the bibliography says '{}'",
                    r.cite
                ));
            }
            Some(_) => {}
        }
        keys.insert(key.to_string());
    }
    for key in tokens_cited(text) {
        if !b.reference.iter().any(|r| r.key == key) {
            probs.push(format!("cites '{key}', which {REFERENCES} does not have"));
        }
        keys.insert(key.to_string());
    }
    keys.into_iter().collect()
}

fn entry(r: &Reference) -> String {
    format!(
        "- <a id=\"ref-{}\"></a>**{}.** {}. *{}*. {}, {}. <{}>",
        r.key, r.cite, r.authors, r.title, r.venue, r.year, r.url
    )
}

/// The documents judged: the wiki's pages, the documentation's chapters, the proofs', the crates' and
/// the repository's README.
fn is_document(p: &str) -> bool {
    p.ends_with(".md")
        && (p.starts_with("docs/wiki/") && !p.ends_with("/_Sidebar.md")
            || is_chapter(p)
            || p.starts_with("formal/")
            || p.starts_with("crates/") && p.ends_with("/README.md")
            || p == "README.md"
            || p == "SECURITY.md"
            || p == "xtask/README.md")
}

/// A chapter's sources are listed by its page, and its headings carry their ids.
fn is_chapter(p: &str) -> bool {
    p.starts_with("docs/chapters/") && !p.ends_with("/README.md")
}

fn validator_codes(source: &str) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    // An issue is made by `issue(code, …)`, or its code and message are returned as a pair.
    for call in ["issue(", "ome(("] {
        for (at, _) in source.match_indices(call) {
            let rest = source[at + call.len()..].trim_start();
            if let Some(code) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                out.insert(code);
            }
        }
    }
    out
}

/// Writes the regions of every document and refuses what the documents claim falsely.
pub fn run(root: &Path, out: &mut Out) -> Result<(), String> {
    let read = |p: &str| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));
    let b = bibliography(root)?;
    let repo = Repository::load(root)?;
    let mut probs = vec![];
    if b.schema != "grand-finale.references/v1" {
        probs.push(format!("{REFERENCES}: schema is '{}'", b.schema));
    }
    let lists: BTreeMap<&str, String> = [
        ("ci", ci(&read(".github/workflows/ci.yml")?)),
        ("scenarios", scenarios(root)?),
        (
            "adrs",
            table(
                "| ADR | Decision | Record state |\n|---|---|---|",
                records(root, ADRS, ".md", &["title", "status"])?,
            ),
        ),
        (
            "milestones",
            table(
                "| Id | Priority | Outcome aimed at |\n|---|---|---|",
                records(root, MILESTONES, ".yaml", &["priority", "title"])?,
            ),
        ),
        ("adapters", adapters()),
        ("node-kinds", node_kinds()),
        ("usage", usage(&read(CLI)?)?),
    ]
    .into();
    let mut used = BTreeSet::new();
    let mut found = BTreeSet::new();
    for p in repo.paths.iter().filter(|p| is_document(p)) {
        let mut text = read(p)?;
        let mut here = vec![];
        let keys = cited(&text, &b, &mut here);
        let entries: Vec<String> = b
            .reference
            .iter()
            .filter(|r| keys.contains(&r.key))
            .map(entry)
            .collect();
        if !keys.is_empty() && !is_chapter(p) && !text.contains("<!-- gf:references:begin") {
            here.push("cites sources and has no gf:references region".into());
        }
        if b.papers.contains(p) {
            found.insert(p.clone());
            if keys.is_empty() {
                here.push("argues a design and cites nothing".into());
            }
            let limits = |l: &str| l == "## Limits" || is_chapter(p) && l.ends_with(" {#limits}");
            if !text.lines().any(limits) {
                here.push("has no section '## Limits'".into());
            }
        }
        used.extend(keys);
        let regions = [("references", entries.join("\n"))];
        for (name, body) in regions
            .iter()
            .map(|(n, b)| (*n, b))
            .chain(lists.iter().map(|(n, b)| (*n, b)))
        {
            text = region(&text, name, body).map_err(|e| format!("{p}: {e}"))?;
        }
        for name in names(&text) {
            if claims(name) && !repo.has(name) {
                here.push(format!(
                    "names `{name}`, which the repository does not have"
                ));
            }
        }
        if p == PLAN_DOC {
            let source = read(VALIDATOR)?;
            for code in validator_codes(&source) {
                if !text.contains(&format!("`{code}`")) {
                    here.push(format!("the validator's code `{code}` is not in it"));
                }
            }
        }
        if p == WASM_DOC {
            for op in OPERATIONS {
                if !text.contains(&format!("\"op\": \"{}\"", op.name)) {
                    here.push(format!("the operation `{}` is not in it", op.name));
                }
            }
        }
        probs.extend(here.into_iter().map(|h| format!("{p}: {h}")));
        out.write(root, p, &text)?;
    }
    for p in b.papers.iter().filter(|p| !found.contains(*p)) {
        probs.push(format!("{REFERENCES}: the document {p} does not exist"));
    }
    for r in b.reference.iter().filter(|r| !used.contains(&r.key)) {
        probs.push(format!("{REFERENCES}: nothing cites '{}'", r.key));
    }
    if probs.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "documents (rule project.documents-are-papers):\n  {}",
            probs.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const CI: &str = "name: ci\njobs:\n  rust:\n    steps:\n      - name: fmt | all\n  # a note:\n  msrv:\n      - name: check\n";
    const PAPER: &str = "# P\n\nAs [Kahn, 1962](#ref-kahn) shows, `crates/a.rs` and `rule.x.why`.\n\n```sh\n`not_a_name`\n```\n\n## Limits\n\nNone.\n\n<!-- gf:references:begin: x -->\n<!-- gf:references:end -->\n<!-- gf:ci:begin -->\nold\n<!-- gf:ci:end -->\n<!-- gf:scenarios:begin -->\n<!-- gf:scenarios:end -->\n";
    const BOOKS: &str = "schema = \"grand-finale.references/v1\"\npapers = [\"docs/wiki/P.md\"]\n[[reference]]\nkey = \"kahn\"\ncite = \"Kahn, 1962\"\nauthors = \"A. B. Kahn\"\ntitle = \"Sorting\"\nin = \"CACM\"\nyear = 1962\nurl = \"https://example.org/k\"\n";

    /// A repository of its own, removed when the test ends.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("gf-papers-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let git = std::process::Command::new("git")
                .args(["init", "-q"])
                .current_dir(&root)
                .status();
            assert!(git.unwrap().success());
            let t = Tree(root);
            t.put(".github/workflows/ci.yml", CI);
            t.put(REFERENCES, BOOKS);
            t.put("crates/a.rs", "const W: &str = \"why\";");
            t.put(
                VALIDATOR,
                "issue(\"bad_id\", p); issue(\n \"cycle\", p); issue(code)",
            );
            t.put(
                "fixtures/scenarios/b.scenario.json",
                r#"{"title":"B | b","expect":{"state":"paused"}}"#,
            );
            t.put("fixtures/scenarios/README.md", "");
            t.put(CLI, "const USAGE: &str = \"gf <command>\";");
            t.put(
                &format!("{ADRS}/0001-a.md"),
                "---\ntitle: \"A | b\"\nstatus: proposed\n---\n",
            );
            t.put(&format!("{ADRS}/README.md"), "");
            t.put(
                &format!("{MILESTONES}/M001.yaml"),
                "id: M001\ntitle: One\npriority: p0\n",
            );
            t.put("docs/wiki/P.md", PAPER);
            t
        }

        fn put(&self, p: &str, text: &str) {
            let path = self.0.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }

        fn run(&self) -> Result<String, String> {
            run(&self.0, &mut Out::new(false))?;
            Ok(std::fs::read_to_string(self.0.join("docs/wiki/P.md")).unwrap())
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_document_gets_its_lists_and_references_and_stays_as_written() {
        let t = Tree::new("ok");
        let text = t.run().unwrap();
        assert!(text.contains("- <a id=\"ref-kahn\"></a>**Kahn, 1962.** A. B. Kahn. *Sorting*."));
        assert!(
            text.contains("| `rust` | fmt \\| all |\n| `msrv` | check |"),
            "{text}"
        );
        assert!(!text.contains("old"));
        assert!(text.contains("1 scenarios.") && text.contains("| paused | `b` | B \\| b |"));
        assert_eq!(t.run().unwrap(), text, "a second run changes nothing");
    }

    #[test]
    fn a_false_claim_is_refused_with_its_document() {
        let refused = |name: &str, from: &str, to: &str, why: &str| {
            let t = Tree::new(name);
            t.put("docs/wiki/P.md", &PAPER.replace(from, to));
            let e = t.run().unwrap_err();
            assert!(
                e.contains("docs/wiki/P.md") && e.contains(why),
                "{name}: {e}"
            );
        };
        refused(
            "key",
            "#ref-kahn",
            "#ref-nobody",
            "which registry/references.toml does not have",
        );
        refused(
            "words",
            "[Kahn, 1962]",
            "[Kahn, 1926]",
            "the bibliography says 'Kahn, 1962'",
        );
        refused("bare", "[Kahn, 1962](#ref-kahn)", "Kahn", "cites nothing");
        refused(
            "limits",
            "## Limits",
            "## Bounds",
            "has no section '## Limits'",
        );
        refused(
            "file",
            "crates/a.rs",
            "crates/gone.rs",
            "names `crates/gone.rs`",
        );
        refused("rule", "rule.x.why", "rule.x.gone", "names `rule.x.gone`");
        refused(
            "end",
            "<!-- gf:ci:end -->",
            "",
            "the region gf:ci has no end",
        );
        refused(
            "region",
            "gf:references:begin",
            "gf:other:begin",
            "has no gf:references region",
        );
    }

    #[test]
    fn what_the_code_and_the_records_hold_is_written_not_typed() {
        let t = Tree::new("lists");
        t.put(
            "crates/gf-engine/src/adapters.rs",
            include_str!("../../crates/gf-engine/src/adapters.rs"),
        );
        let marks = |n: &str| format!("<!-- gf:{n}:begin -->\n<!-- gf:{n}:end -->\n");
        let lists = ["adrs", "milestones", "adapters", "node-kinds", "usage"].map(marks);
        t.put("docs/wiki/P.md", &format!("{PAPER}{}", lists.concat()));
        let text = t.run().unwrap();
        let main = "https://github.com/korczis/grand-finale/blob/main";
        for line in [
            format!("| [0001]({main}/{ADRS}/0001-a.md) | A \\| b | proposed |"),
            format!("| [M001]({main}/{MILESTONES}/M001.yaml) | p0 | One |"),
            "```text\ngf <command>\n```".into(),
        ] {
            assert!(text.contains(&line), "{line}: {text}");
        }
        for a in REGISTRY {
            assert!(text.contains(&format!("| `{}` | {} |", a.id, a.kind)));
        }
        assert!(text.contains("| `branch` | its declared routes, `unknown` | no |"));
        assert!(text.contains("| `pause` | none | yes |"));

        t.put(&format!("{ADRS}/0002-b.md"), "title: B\n");
        assert!(t.run().unwrap_err().contains("0002-b.md: no status"));
        t.put(CLI, "fn main() {}");
        std::fs::remove_file(t.0.join(ADRS).join("0002-b.md")).unwrap();
        assert!(t.run().unwrap_err().contains("no USAGE"));
        std::fs::remove_dir_all(t.0.join(MILESTONES)).unwrap();
        assert!(t.run().unwrap_err().starts_with(MILESTONES));
    }

    #[test]
    fn an_operation_or_a_returned_code_a_document_leaves_out_is_refused() {
        let t = Tree::new("ops");
        t.put(WASM_DOC, "`{\"op\": \"version\"}`");
        t.put(VALIDATOR, "x.then_some((\n  \"unsafe_path\", why))");
        t.put(PLAN_DOC, "None.");
        let e = t.run().unwrap_err();
        assert!(e.contains("the operation `validate` is not in it"), "{e}");
        assert!(!e.contains("`version`"), "{e}");
        assert!(e.contains("the validator's code `unsafe_path`"), "{e}");
    }

    #[test]
    fn the_bibliography_and_the_format_are_whole() {
        let t = Tree::new("books");
        let more = BOOKS
            .replace("/v1", "/v0")
            .replace("P.md\"", "P.md\", \"docs/gone.md\"");
        t.put(
            REFERENCES,
            &format!(
                "{more}{}",
                BOOKS[BOOKS.find("[[").unwrap()..].replace("kahn", "unread")
            ),
        );
        t.put(PLAN_DOC, "Codes: `bad_id`.");
        let e = t.run().unwrap_err();
        for why in [
            "schema is 'grand-finale.references/v0'",
            "docs/gone.md does not exist",
            "nothing cites 'unread'",
            "code `cycle` is not in it",
        ] {
            assert!(e.contains(why), "{why}: {e}");
        }
        assert!(!e.contains("`bad_id`"));
        t.put(REFERENCES, "schema = 1");
        assert!(t.run().unwrap_err().starts_with(REFERENCES));
        t.put(REFERENCES, BOOKS);
        t.put("fixtures/scenarios/b.scenario.json", "{");
        assert!(t.run().unwrap_err().starts_with("b.scenario.json"));
        std::fs::remove_dir_all(t.0.join("fixtures")).unwrap();
        assert!(t.run().unwrap_err().contains("fixtures/scenarios"));
        std::fs::remove_file(t.0.join(REFERENCES)).unwrap();
        assert!(t.run().unwrap_err().starts_with(REFERENCES));
        assert!(Repository::load(&t.0.join("nowhere")).is_err());
    }

    #[test]
    fn a_chapter_cites_by_token_and_its_limits_carry_an_id() {
        let t = Tree::new("chapter");
        t.put(
            REFERENCES,
            &BOOKS.replace("docs/wiki/P.md", "docs/chapters/p.cs.md"),
        );
        t.put("docs/wiki/P.md", "Summary.");
        let chapter = "# P\n\nJak ukázal {{ref:kahn}}.\n\n## Meze {#limits}\n\nŽádné.\n";
        t.put("docs/chapters/p.cs.md", chapter);
        t.put("docs/chapters/README.md", "`gone_name` is not judged.");
        t.run().unwrap();
        t.put("docs/chapters/p.cs.md", &chapter.replace("kahn", "nobody"));
        let e = t.run().unwrap_err();
        assert!(e.contains("p.cs.md: cites 'nobody'"), "{e}");
        assert!(e.contains("nothing cites 'kahn'"), "{e}");
        t.put("docs/chapters/p.cs.md", &chapter.replace("{#limits}", ""));
        assert!(t.run().unwrap_err().contains("has no section"));
    }

    #[test]
    fn a_name_claims_a_file_an_id_or_an_identifier_and_nothing_else() {
        for yes in [
            "a/b.rs",
            "window.confirmed",
            "bad_id",
            "silent-release",
            "tools.json",
        ] {
            assert!(claims(yes), "{yes}");
        }
        for no in [
            "plan",
            "<id>.json",
            "cargo test",
            "7d",
            "Trace",
            "{from,to}",
            "a..b",
        ] {
            assert!(!claims(no), "{no}");
        }
        assert_eq!(links("](x) [a](b"), []);
    }
}
