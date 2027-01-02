//! The verification page, /overeni/ and /en/verification/ (ADR 0023, I0450): every producer the
//! matrix `registry/verification.toml` expects, and every check a rule or an invariant names.
//!
//! The site is built and tested before its own verification is complete, so each result is a cell
//! with a key that says "not collected yet". `cargo xtask verify publish` (publish.rs) fills those
//! cells from the report of the same commit once it passed, and changes nothing else. A rule page
//! links to its check's row and states no outcome itself.

use super::rule_examples::locate;
use super::{
    crumb_home, list_page, load, route, Ctx, Kind, Page, Registry, TableCell as Cell, LANGS,
};
use crate::formal::sources;
use crate::table::{Kind as Column, Table};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MATRIX: &str = "registry/verification.toml";

#[derive(Deserialize)]
struct Matrix {
    expect: Vec<Expect>,
}

#[derive(Deserialize)]
struct Expect {
    id: String,
    kind: String,
    en: String,
    cs: String,
}

/// The cells of the head of the page, each one text.
pub const HEAD: [&str; 4] = ["verdict", "commit", "date", "digest"];

/// A check's key and the id of its row: `crates/gf-engine/tests/semantics.rs::a_b` gives
/// `gf-engine-semantics-a-b`. Two checks with one key are refused.
pub fn key(check: &str) -> String {
    let path = check
        .trim_start_matches("crates/")
        .trim_start_matches("fixtures/")
        .replace(".scenario.json", "")
        .replace("/tests/", "/")
        .replace("/src/", "/")
        .replace(".rs::", "/");
    let word = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    path.to_lowercase().chars().map(word).collect()
}

/// Where cargo-nextest reports a Rust check: the start of its suite's name, whether that is the whole
/// name, the module its file stands for, and the test. A module of a crate without a library belongs to
/// its program. Another layout of files is refused.
pub fn place<'a>(root: &Path, check: &'a str) -> Result<(String, bool, String, &'a str), String> {
    let library = |p: &str| root.join(format!("crates/{p}/src/lib.rs")).exists();
    let (file, name) = check.split_once("::").unwrap_or((check, ""));
    let parts: Vec<&str> = file.trim_end_matches(".rs").split('/').collect();
    Ok(match parts.as_slice() {
        ["crates", package, "tests", test] => {
            (format!("{package}::{test}"), true, String::new(), name)
        }
        ["crates", package, "src", "main"] => {
            (format!("{package}::bin/"), false, String::new(), name)
        }
        ["crates", package, "src", "lib"] => (package.to_string(), true, String::new(), name),
        ["crates", package, "src", module @ .., "mod"]
        | ["crates", package, "src", module @ ..]
            if module.first() != Some(&"bin") =>
        {
            let whole = library(package);
            let suite = if whole {
                package.to_string()
            } else {
                format!("{package}::bin/")
            };
            (suite, whole, module.join("::"), name)
        }
        _ => return Err(format!("{check}: no suite is known for this file")),
    })
}

/// A check, and the rules and invariants that rest on it, each by its place in its registry.
type Checks = BTreeMap<String, BTreeSet<(Kind, usize)>>;

/// Every check a rule or an invariant names, `<file>::<fn>` or a scenario file, with the links of
/// what it stands behind.
fn checks(reg: &Registry, root: &Path) -> Result<Checks, String> {
    let mut rust = vec![];
    sources(root, "crates", ".rs", &mut rust)?;
    let mut out = Checks::new();
    for (n, r) in reg.rules.iter().enumerate() {
        let runs = r.tests.iter().filter(|t| t.ends_with(".scenario.json"));
        if let Some((file, name)) = r.test.as_ref().and_then(|t| t.split_once("::")) {
            let text = rust.iter().find(|(f, _)| f == file).map_or("", |(_, t)| t);
            let n = text.matches(&format!("fn {name}(")).count();
            if n != 1 {
                return Err(format!(
                    "{}: {file} holds {n} functions {name}, not one",
                    r.id
                ));
            }
        }
        for check in r.test.iter().chain(runs) {
            out.entry(check.clone())
                .or_default()
                .insert((Kind::Rule, n));
        }
    }
    for (n, i) in reg.proofs.iter().enumerate() {
        let mut named = vec![];
        for t in i.rust_tests() {
            // A helper or an ignored test runs in no report, and a name in two files names neither:
            // both are refused here, in the pull request, not by the report on main.
            let declares = format!("fn {t}(");
            let at: Vec<&String> = rust
                .iter()
                .filter(|(_, text)| locate(text, t, true).is_some())
                .flat_map(|(file, text)| text.matches(&declares).map(move |_| file))
                .collect();
            let [file] = at[..] else {
                let n = at.len();
                return Err(format!("{}: {t} names {n} running tests, not one", i.id()));
            };
            named.push(format!("{file}::{t}"));
        }
        let runs = i
            .scenarios()
            .iter()
            .map(|s| format!("fixtures/scenarios/{s}.scenario.json"));
        for check in named.into_iter().chain(runs) {
            out.entry(check).or_default().insert((Kind::Proof, n));
        }
    }
    for check in out.keys().filter(|c| c.contains("::")) {
        place(root, check)?;
    }
    let keys: BTreeSet<String> = out.keys().map(|c| key(c)).collect();
    if keys.len() != out.len() {
        return Err("two checks a page names share one key".into());
    }
    Ok(out)
}

/// Every check the page has a row for, as the registries name it.
pub fn named(root: &Path) -> Result<Vec<String>, String> {
    Ok(checks(&Registry::load(root)?, root)?.into_keys().collect())
}

/// The page in both languages, and the link to its row on every rule page.
pub fn pages(ctx: &mut Ctx, pages: &mut Vec<Page>) {
    let reg: &Registry = ctx.reg;
    let read = load::<Matrix>(ctx.root, MATRIX).and_then(|m| Ok((m, checks(reg, ctx.root)?)));
    let (matrix, checks) = match read {
        Ok(both) => both,
        Err(e) => return ctx.problem(e),
    };
    for p in pages.iter_mut().filter(|p| p.kind == Kind::Rule) {
        let id = p.extra.get("id").and_then(|v| v.as_str());
        let rule = reg.rules.iter().find(|r| Some(r.id.as_str()) == id);
        if let Some(test) = rule.and_then(|r| r.test.as_ref()) {
            let to = route(Kind::Verification, &p.lang, None);
            p.extra.insert(
                "result_path".into(),
                json!(format!("{to}#checks-{}", key(test))),
            );
        }
    }
    for lang in LANGS {
        let ui = |k: &str| reg.ui(lang, &format!("check_{k}"));
        let empty = ui("pending");
        let mut made = Table::new("producers", ui("producers"))
            .column("name", ui("producer"), Column::Text)
            .column("kind", ui("kind"), Column::Badge)
            .column("proves", ui("proves"), Column::Text)
            .column("result", ui("result"), Column::Text);
        for e in &matrix.expect {
            let proves = if lang == "cs" { &e.cs } else { &e.en };
            made.row(
                vec![
                    Cell::text(ui(&format!("name_{}", e.id))),
                    Cell::text(ui(&format!("kind_{}", e.kind))),
                    Cell::text(proves),
                    Cell::filled(&empty, format!("producer:{}", e.id)),
                ],
                Some(("producer", e.id.clone())),
            );
        }
        let mut named = Table::new("checks", ui("checks"))
            .anchored()
            .column("check", ui("check"), Column::Link)
            .column("behind", ui("behind"), Column::Text)
            .column("result", ui("result"), Column::Text);
        for (check, behind) in &checks {
            let (file, name) = check.split_once("::").unwrap_or((check, ""));
            let words: Vec<String> = behind
                .iter()
                .map(|(kind, n)| match kind {
                    Kind::Rule => {
                        super::slug(lang, &reg.rules[*n].cs.title, &reg.rules[*n].en.title)
                            .to_string()
                    }
                    _ => reg.proofs[*n].name(lang).to_string(),
                })
                .collect();
            let stem = file.rsplit('/').next().unwrap_or(file);
            let shown = if name.is_empty() {
                stem.trim_end_matches(".scenario.json").to_string()
            } else {
                name.to_string()
            };
            named.row(
                vec![
                    Cell::link(shown, ctx.gh(file)),
                    Cell::text(words.join("; ")),
                    Cell::filled(&empty, format!("check:{}", key(check))),
                ],
                Some(("check", key(check))),
            );
        }
        let mut page = list_page(
            reg,
            lang,
            Kind::Verification,
            "verification",
            vec![],
            crumb_home(reg, lang),
        );
        page.template = "gf/verification.html";
        page.extra.insert("kind".into(), json!("verification"));
        page.extra.insert("pending".into(), json!(empty));
        page.extra.insert("head".into(), json!(HEAD));
        page.extra.insert("producers".into(), made.json());
        page.extra.insert("checks".into(), named.json());
        let tested = reg.rules.iter().filter(|r| r.test.is_some());
        let rules: Vec<_> = tested.map(|r| ctx.link_rule(&r.id, lang)).collect();
        page.extra.insert("rules".into(), json!(rules));
        pages.push(page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    #[test]
    fn a_rule_whose_test_is_not_one_function_is_refused_and_no_page_is_built() {
        let mut reg = Registry::load(&root()).unwrap();
        reg.rules[0].test = Some("crates/a/src/b-c.rs::t".into());
        let mut ctx = Ctx {
            reg: &reg,
            root: &root(),
            sims: BTreeMap::new(),
            problems: vec![],
            paths: BTreeMap::new(),
        };
        let mut all = vec![];
        pages(&mut ctx, &mut all);
        assert!(all.is_empty());
        let said = ctx.problems.join("\n");
        assert!(
            said.contains("crates/a/src/b-c.rs holds 0 functions t, not one"),
            "{said}"
        );
    }

    #[test]
    fn a_test_is_placed_by_its_file_and_an_unknown_layout_is_refused() {
        let at = |c| {
            place(&root(), c)
                .map(|(suite, whole, module, name)| format!("{suite} {whole} {module} {name}"))
        };
        for (check, placed) in [
            ("crates/gf-model/tests/t.rs::x", "gf-model::t true  x"),
            ("crates/gf-cli/src/main.rs::x", "gf-cli::bin/ false  x"),
            ("crates/gf-cli/src/tool.rs::x", "gf-cli::bin/ false tool x"),
            ("crates/gf-model/src/lib.rs::x", "gf-model true  x"),
            ("crates/gf-model/src/b/mod.rs::x", "gf-model true b x"),
            ("crates/gf-model/src/b/c.rs::x", "gf-model true b::c x"),
        ] {
            assert_eq!(at(check).unwrap(), placed);
        }
        for odd in [
            "xtask/src/a.rs::x",
            "crates/a/tests/d/t.rs::x",
            "crates/a/src/bin/t.rs::x",
        ] {
            assert!(at(odd).unwrap_err().contains("no suite is known"));
        }
    }

    #[test]
    fn two_checks_with_one_key_are_refused() {
        let mut reg = Registry::load(&root()).unwrap();
        let both = ["fixtures/x-y.scenario.json", "fixtures/x_y.scenario.json"];
        reg.rules[0].tests = both.map(String::from).to_vec();
        let said = checks(&reg, &root()).unwrap_err();
        assert!(said.contains("share one key"), "{said}");
    }

    #[test]
    fn an_invariant_names_a_test_that_runs() {
        let mut reg = Registry::load(&root()).unwrap();
        // A function of the engine, and no test.
        reg.proofs[0].set_rust_tests(vec!["evaluate".into()]);
        let said = checks(&reg, &root()).unwrap_err();
        assert!(said.contains("evaluate names 0 running tests"), "{said}");
    }

    #[test]
    fn a_key_is_a_plain_word_made_from_the_file_and_the_name() {
        let rust = key("crates/gf-engine/tests/semantics.rs::a_b");
        assert_eq!(rust, "gf-engine-semantics-a-b");
        assert_eq!(key("fixtures/scenarios/x-y.scenario.json"), "scenarios-x-y");
    }
}
