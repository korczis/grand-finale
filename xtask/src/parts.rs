//! `cargo xtask connectors --matrix [--check [<older list>]]`: every built connector by its parts,
//! each with the evidence it has: the API document, the MCP tools, the form, the real trial, the
//! example, the page in both languages, the Rhai rules, the tests, the Lean theorem and the
//! benchmark. A connector that is not built has no parts yet; it is named with the issue that builds it.
//!
//! `--check` refuses a part that is missing (rule project.new-code-is-proven) unless
//! `registry/connector-gaps.toml` accepts it under an issue. That list only shrinks: a gap that is
//! closed must leave it, and against an older copy of the list a new entry is refused. The page of
//! all connectors shows the same matrix.

use super::*;
use crate::rule_proofs;
use crate::table::{Cell, Kind as Column, Table};

const GAPS: &str = "registry/connector-gaps.toml";
const SOURCES: &str = "https://github.com/korczis/grand-finale/blob/main/";
/// What runs the cases of every connector, and what measures its rules.
const CASES: (&str, &str) = (
    "crates/gf-connect/tests/modules.rs",
    "fn every_case_of_every_module_is_judged_as_it_says()",
);
const BENCH: (&str, &str) = ("crates/gf-connect/benches/rules.rs", "for m in MODULES");
const BENCH_RUN: (&str, &str) = (
    ".github/workflows/ci.yml",
    "cargo bench -p gf-connect --bench rules",
);

/// The parts, in column order; `site.ui.part_<key>` names a column.
pub const PARTS: [&str; 10] = [
    "tests", "proof", "bench", "rules", "form", "trial", "example", "docs", "api", "mcp",
];

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Gaps {
    #[serde(default)]
    gap: Vec<Gap>,
}

/// One part several connectors lack, and the issue that adds it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Gap {
    part: String,
    issue: String,
    connectors: Vec<String>,
}

/// What shows that a part is there: how many things do, and where the first is. A place under
/// the site is relative, a source is whole.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    pub count: usize,
    pub at: String,
}

/// A built connector and its parts, in the order of [`PARTS`].
pub struct Row {
    pub id: String,
    pub parts: Vec<Option<Evidence>>,
}

/// The sources the evidence is read from, once for all connectors.
struct Sources {
    root: std::path::PathBuf,
    lean: String,
    cases: bool,
    bench: bool,
}

impl Sources {
    fn read(root: &Path) -> Self {
        let text = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        let has = |(rel, what): (&str, &str)| text(rel).contains(what);
        Sources {
            root: root.to_path_buf(),
            lean: text(rule_proofs::LEAN),
            cases: has(CASES),
            bench: has(BENCH) && has(BENCH_RUN),
        }
    }

    fn file(&self, rel: String) -> Option<Evidence> {
        self.root.join(&rel).is_file().then(|| Evidence {
            count: 1,
            at: format!("{SOURCES}{rel}"),
        })
    }
}

fn evidence(
    reg: &Registry,
    s: &Sources,
    c: &Connector,
    lang: &str,
    part: &str,
) -> Option<Evidence> {
    let config = reg.modules.configs.get(&c.id)?;
    let folder = format!("{}/{}", crate::modules::DIR, c.id);
    let some = |count: usize, at: String| (count > 0).then_some(Evidence { count, at });
    let source = |count: usize, rel: &str| some(count, format!("{SOURCES}{rel}"));
    match part {
        "api" => some(
            reg.tools.documents("connector"),
            format!("api/v1/{lang}/connectors/{}.json", c.id),
        ),
        "mcp" => {
            let about = |op: &String| op == "connector" || op == "binding_check";
            let tools = reg.tools.capabilities.iter();
            let tools = tools.filter(|t| t.engine.iter().any(about)).count();
            source(tools, "registry/capabilities/connectors.toml")
        }
        "form" => some(1, format!("{}#configure", c.path(lang))),
        "trial" => some(
            usize::from(connectors::tried(&c.id)),
            format!("{}#trial", c.path(lang)),
        )
        // None, where the page says why a browser cannot: the matrix shows it as 0.
        .or_else(|| {
            c.get(lang).untried.as_ref().map(|_| Evidence {
                count: 0,
                at: format!("{}#trial", c.path(lang)),
            })
        }),
        "example" => s.file(format!(
            "fixtures/bindings/{}.{}.binding.json",
            connectors::EXAMPLE_PLAN,
            c.id
        )),
        "docs" => {
            let told = |l: &&str| !c.get(l).what.is_empty() && !c.get(l).configure.is_empty();
            some(LANGS.iter().filter(|l| told(l)).count(), c.path(lang))
                .filter(|e| e.count == LANGS.len())
        }
        "rules" => s.file(format!("{folder}/rules.rhai")),
        "tests" => source(
            config.cases.len() * usize::from(s.cases),
            &format!("{folder}/config.toml"),
        ),
        "proof" => {
            let theorem = format!("theorem {} ", rule_proofs::theorem(&c.id));
            source(usize::from(s.lean.contains(&theorem)), rule_proofs::LEAN)
        }
        _ => source(usize::from(s.bench), BENCH.0),
    }
}

/// Every built connector with its parts, in the order of the catalog.
pub fn rows(root: &Path, reg: &Registry, lang: &str) -> Vec<Row> {
    let s = Sources::read(root);
    let built = reg.connectors.iter();
    built
        .filter(|c| reg.modules.configs.contains_key(&c.id))
        .map(|c| Row {
            id: c.id.clone(),
            parts: PARTS.map(|p| evidence(reg, &s, c, lang, p)).to_vec(),
        })
        .collect()
}

/// The matrix as the one table of the site: a count leads to what it counts.
pub fn table(reg: &Registry, lang: &str, rows: &[Row]) -> Value {
    let word = |k: &str| reg.ui(lang, k);
    let mut t = Table::new("parts", word("parts")).column(
        "connector",
        word("parts_connector"),
        Column::Link,
    );
    for p in PARTS {
        t = t.column(p, word(&format!("part_{p}")), Column::Number);
    }
    for (r, c) in rows.iter().filter_map(|r| {
        let c = reg.connectors.iter().find(|c| c.id == r.id)?;
        Some((r, c))
    }) {
        let mut cells = vec![Cell::link(c.get(lang).name.clone(), c.path(lang))];
        cells.extend(r.parts.iter().zip(PARTS).map(|(e, p)| {
            let count = e.as_ref().map_or(0, |e| e.count);
            Cell::number(count, e.as_ref().map(|e| e.at.clone())).data("connector-part", p)
        }));
        t.row(cells, Some(("parts-row", c.id.clone())));
    }
    t.json()
}

/// What is wrong with the matrix: a part missing and not accepted, an entry of the list that is
/// closed, unknown or given twice, and one the older list does not have.
fn judge(
    rows: &[Row],
    list: &Gaps,
    older: Option<&Gaps>,
    issue: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut out = Vec::new();
    let accepts = |l: &Gaps, part: &str, id: &str| {
        let of = l.gap.iter().filter(|g| g.part == part);
        of.flat_map(|g| &g.connectors).filter(|c| *c == id).count()
    };
    for r in rows {
        for (e, part) in r.parts.iter().zip(PARTS) {
            match (e, accepts(list, part, &r.id)) {
                (None, 0) => out.push(format!("{} has no {part}", r.id)),
                (Some(_), 1..) => out.push(format!(
                    "{GAPS}: {} has its {part} by now; take it off the list",
                    r.id
                )),
                (_, 2..) => out.push(format!("{GAPS}: {}'s {part} is listed twice", r.id)),
                _ => {}
            }
        }
    }
    for g in &list.gap {
        if !PARTS.contains(&g.part.as_str()) {
            out.push(format!("{GAPS}: no part {}", g.part));
        }
        if !issue(&g.issue) {
            out.push(format!("{GAPS}: no issue {}", g.issue));
        }
        for id in &g.connectors {
            if !rows.iter().any(|r| r.id == *id) {
                out.push(format!("{GAPS}: no built connector {id}"));
            }
            if older.is_some_and(|o| accepts(o, &g.part, id) == 0) {
                out.push(format!(
                    "{GAPS}: {id}'s {} is new; the list only shrinks",
                    g.part
                ));
            }
        }
    }
    out
}

/// The matrix in words: a line per connector, then the ones not built with their issues.
fn told(rows: &[Row], list: &Gaps) -> String {
    let mut s = String::new();
    for r in rows {
        s += &format!("{}\n", r.id);
        for (e, part) in r.parts.iter().zip(PARTS) {
            let of = |g: &&Gap| g.part == part && g.connectors.contains(&r.id);
            let said = match e {
                Some(e) => format!("{} {}", e.count, e.at.trim_start_matches(SOURCES)),
                None => list
                    .gap
                    .iter()
                    .find(of)
                    .map_or("missing".into(), |g| format!("missing, {}", g.issue)),
            };
            s += &format!("  {part:<8} {said}\n");
        }
    }
    for c in gf_connect::registry::ALL {
        if let gf_connect::registry::Connector::Pending { issue, .. } = c {
            s += &format!("not built: {} ({issue})\n", c.descriptor().id);
        }
    }
    s
}

fn list(path: &Path) -> Result<Gaps, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The command: the matrix, or with `--check` its verdict.
pub fn run(root: &Path, args: &[String]) -> Result<String, String> {
    let (check, older) = match args {
        [m] if m == "--matrix" => (false, None),
        [m, c] if m == "--matrix" && c == "--check" => (true, None),
        [m, c, old] if m == "--matrix" && c == "--check" => (true, Some(list(Path::new(old))?)),
        _ => return Err("usage: cargo xtask connectors --matrix [--check [<older list>]]".into()),
    };
    let reg = Registry::load(root)?;
    let rows = rows(root, &reg, "en");
    let gaps = list(&root.join(GAPS))?;
    if !check {
        return Ok(told(&rows, &gaps));
    }
    let issue = |id: &str| {
        root.join(format!(".ai/repo/project/issues/{id}.yaml"))
            .is_file()
    };
    let wrong = judge(&rows, &gaps, older.as_ref(), issue);
    if !wrong.is_empty() {
        return Err(format!(
            "{} finding(s) (rule project.new-code-is-proven):\n  {}",
            wrong.len(),
            wrong.join("\n  ")
        ));
    }
    let open: usize = gaps.gap.iter().map(|g| g.connectors.len()).sum();
    Ok(format!(
        "connectors: {} built, {} parts each; {open} accepted gap(s){}",
        rows.len(),
        PARTS.len(),
        if older.is_some() { ", none new" } else { "" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|a| a.to_string()).collect()
    }

    fn row(id: &str, missing: &[&str]) -> Row {
        let there = |p: &str| {
            (!missing.contains(&p)).then(|| Evidence {
                count: 1,
                at: "here".into(),
            })
        };
        Row {
            id: id.into(),
            parts: PARTS.map(there).to_vec(),
        }
    }

    fn gap(part: &str, issue: &str, ids: &[&str]) -> Gaps {
        Gaps {
            gap: vec![Gap {
                part: part.into(),
                issue: issue.into(),
                connectors: args(ids),
            }],
        }
    }

    #[test]
    fn the_repository_has_every_part_or_an_accepted_gap_and_the_list_did_not_grow() {
        let root = Path::new(REPO);
        let said = run(root, &args(&["--matrix", "--check"])).unwrap();
        assert!(said.contains(" 10 parts each"), "{said}");
        let own = root.join(GAPS).to_string_lossy().into_owned();
        let said = run(root, &args(&["--matrix", "--check", &own])).unwrap();
        assert!(said.ends_with(", none new"), "{said}");
        let all = run(root, &args(&["--matrix"])).unwrap();
        for part in [
            "email-check-in\n  tests    3 modules/connectors/email-check-in/config.toml\n",
            "  api      1 api/v1/en/connectors/email-check-in.json\n",
            "  trial    0 en/connectors/detection/generic-event-webhook/#trial\n",
            "\nnot built: ",
        ] {
            assert!(all.contains(part), "{part} is not in\n{all}");
        }
        for wrong in [&[][..], &["--matrix", "--dance"], &["--check"]] {
            assert!(run(root, &args(wrong)).unwrap_err().starts_with("usage"));
        }
        let e = run(root, &args(&["--matrix", "--check", "no-such.toml"])).unwrap_err();
        assert!(e.starts_with("no-such.toml: "), "{e}");
    }

    #[test]
    fn a_missing_part_is_refused_unless_an_issue_accepts_it() {
        let known = |i: &str| i == "I0001";
        let one = [row("a", &["proof"])];
        assert_eq!(
            judge(&one, &Gaps::default(), None, known),
            ["a has no proof"]
        );
        let listed = gap("proof", "I0001", &["a"]);
        assert!(judge(&one, &listed, None, known).is_empty());
        assert!(judge(&one, &listed, Some(&listed), known).is_empty());
        assert_eq!(
            judge(&one, &listed, Some(&Gaps::default()), known),
            [format!("{GAPS}: a's proof is new; the list only shrinks")]
        );
        let closed = judge(&[row("a", &[])], &listed, None, known);
        assert!(closed[0].contains("a has its proof by now"), "{closed:?}");
        let twice = judge(&one, &gap("proof", "I0001", &["a", "a"]), None, known);
        assert!(twice[0].contains("listed twice"), "{twice:?}");
        let odd = judge(&[], &gap("moon", "I9", &["b"]), None, known).join("\n");
        for said in ["no part moon", "no issue I9", "no built connector b"] {
            assert!(odd.contains(said), "{odd}");
        }
        assert!(told(&one, &Gaps::default()).contains("  proof    missing\n"));
    }

    /// Each defect, planted in a copy of the repository, takes its part away and is refused.
    #[test]
    fn a_connector_without_its_theorem_its_cases_or_its_benchmark_is_refused() {
        let planted = |dir: &str, file: &str, from: &str, to: &str| {
            let root = crate::util::broken(&format!("parts-{}", file.replace('/', "-")), dir);
            let path = root.join(file);
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(from), "{file} without {from}");
            std::fs::write(&path, text.replace(from, to)).unwrap();
            let said = run(&root, &args(&["--matrix", "--check"])).unwrap_err();
            std::fs::remove_dir_all(&root).unwrap();
            said
        };
        let theorem = "theorem email_check_in_accepts ";
        let said = planted("formal", rule_proofs::LEAN, theorem, "theorem moon ");
        assert!(said.contains("email-check-in has no proof"), "{said}");
        assert!(said.starts_with("1 finding(s)"), "{said}");
        let said = planted("crates", CASES.0, CASES.1, "fn moon()");
        assert!(said.contains("email-check-in has no tests"), "{said}");
        let said = planted("crates", BENCH.0, BENCH.1, "for m in []");
        assert!(said.contains("email-check-in has no bench"), "{said}");
        let said = planted(".github", BENCH_RUN.0, BENCH_RUN.1, "true");
        assert!(said.contains("email-check-in has no bench"), "{said}");
        // The list is empty by now, so an entry is planted: its part is there and its issue is not.
        let listed = "[[gap]]\npart = \"trial\"\nissue = \"I9999\"\nconnectors = [\"email-check-in\"]\n# The parts";
        let said = planted("registry", GAPS, "# The parts", listed);
        for want in ["email-check-in has its trial by now", "no issue I9999"] {
            assert!(said.contains(want), "{said}");
        }
    }

    #[test]
    fn the_table_counts_the_evidence_and_leads_to_it() {
        let root = Path::new(REPO);
        let reg = Registry::load(root).unwrap();
        for lang in LANGS {
            let rows = rows(root, &reg, lang);
            let t = table(&reg, lang, &rows);
            assert_eq!(t["rows"].as_array().unwrap().len(), rows.len());
            assert_eq!(t["columns"].as_array().unwrap().len(), PARTS.len() + 1);
            assert!(!t.to_string().contains("[[missing"), "{lang}");
            assert!(t
                .to_string()
                .contains(&format!("api/v1/{lang}/connectors/")));
        }
    }
}
