//! The proofs: one page per invariant of `formal/invariants.toml`, and their index.
//!
//! A page keeps two facts apart: what Lean proved over the model, and what the engine's own tests
//! and scenarios run. A recorded gap stands beside them, never in a footnote. Nothing is typed for
//! a page: the statement, its assumptions, tests, scenarios, rules and gap are the invariant's
//! record, the theorem is read from the Lean source and a test's place from the Rust source. The
//! rules and scenarios a page names name it back.

use super::connectors::CardWriter;
use super::{
    crumb_home, crumb_section, list_page, load, nav, other, route, slug, social, status_label, Ctx,
    Kind, Page, Registry, Texts, LANGS,
};
use crate::formal::sources;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

const FILE: &str = "formal/invariants.toml";
const LEAN: &str = "formal/GrandFinale";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    invariant: Vec<Invariant>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invariant {
    pub id: String,
    pub slug_cs: String,
    pub slug_en: String,
    title: String,
    name: String,
    lead: String,
    plain: String,
    assumes: Vec<String>,
    rules: Vec<String>,
    theorem: String,
    rust_tests: Vec<String>,
    scenarios: Vec<String>,
    /// Why no scenario runs it: a note for whoever keeps the record, in English only.
    #[serde(default, rename = "scenarios_note")]
    _note: String,
    status: String,
    #[serde(default)]
    gap: String,
    cs: Czech,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Czech {
    title: String,
    name: String,
    lead: String,
    plain: String,
    assumes: Vec<String>,
    #[serde(default)]
    gap: String,
}

/// Where a declaration stands: its file, its line, and what it declares.
struct Place {
    file: String,
    line: usize,
    text: String,
}

/// Whether the engine runs what the theorem says: wholly, in part (a gap is recorded), or not.
fn exercised(i: &Invariant) -> &'static str {
    match (i.rust_tests.is_empty(), i.gap.is_empty()) {
        (true, _) => "no",
        (false, false) => "part",
        (false, true) => "yes",
    }
}

impl Invariant {
    /// The id as an address and a file name carry it.
    fn key(&self) -> String {
        self.id.to_lowercase()
    }

    fn path(&self, lang: &str) -> String {
        path(lang, &self.slug_cs, &self.slug_en)
    }

    fn pick<'a>(&'a self, lang: &str, cs: &'a str, en: &'a str) -> &'a str {
        slug(lang, cs, en)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    #[cfg(test)]
    pub fn set_rust_tests(&mut self, tests: Vec<String>) {
        self.rust_tests = tests;
    }

    pub fn rust_tests(&self) -> &[String] {
        &self.rust_tests
    }

    pub fn scenarios(&self) -> &[String] {
        &self.scenarios
    }

    pub fn name(&self, lang: &str) -> &str {
        self.pick(lang, &self.cs.name, &self.name)
    }

    fn lead(&self, lang: &str) -> &str {
        self.pick(lang, &self.cs.lead, &self.lead)
    }

    fn link(&self, reg: &Registry, lang: &str) -> Value {
        json!({"id": self.key(), "title": self.name(lang), "description": self.lead(lang),
               "path": self.path(lang), "status": self.status,
               "status_label": status_label(reg, lang, &self.status)})
    }
}

pub fn path(lang: &str, cs: &str, en: &str) -> String {
    route(Kind::Proof, lang, Some(slug(lang, cs, en)))
}

pub fn read(root: &Path) -> Result<Vec<Invariant>, String> {
    Ok(load::<File>(root, FILE)?.invariant)
}

/// The statement of a theorem: from its keyword to the `:=` that opens the proof.
fn theorem(lean: &[(String, String)], name: &str) -> Option<Place> {
    let short = name.strip_prefix("GrandFinale.")?;
    let opens = |l: &str| {
        let rest = l
            .strip_prefix("theorem ")
            .and_then(|r| r.strip_prefix(short));
        rest.is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    };
    lean.iter().find_map(|(file, text)| {
        let lines: Vec<&str> = text.lines().collect();
        let at = lines.iter().position(|l| opens(l))?;
        let ends = |l: &&str| l.ends_with(":=") || l.ends_with(":= by");
        let end = at + lines[at..].iter().position(ends)?;
        let said = lines[at..=end].join("\n");
        let said = said
            .trim_end_matches(" by")
            .trim_end_matches(":=")
            .trim_end();
        Some(Place {
            file: file.clone(),
            line: at + 1,
            text: said.to_string(),
        })
    })
}

/// The first function of this name in the Rust sources.
fn function(rust: &[(String, String)], name: &str) -> Option<Place> {
    let declares = format!("fn {name}(");
    rust.iter().find_map(|(file, text)| {
        let at = text.lines().position(|l| l.contains(&declares))?;
        Some(Place {
            file: file.clone(),
            line: at + 1,
            text: name.to_string(),
        })
    })
}

/// The pages, and the links back from every rule and scenario they name.
pub fn pages(ctx: &mut Ctx, pages: &mut Vec<Page>) {
    let reg: &Registry = ctx.reg;
    let (mut lean, mut rust) = (vec![], vec![]);
    for (dir, ending, out) in [(LEAN, ".lean", &mut lean), ("crates", ".rs", &mut rust)] {
        if let Err(e) = sources(ctx.root, dir, ending, out) {
            ctx.problem(e);
        }
    }
    let mut back: BTreeMap<(&str, &str), Vec<&Invariant>> = BTreeMap::new();
    for i in &reg.proofs {
        for r in &i.rules {
            if ctx.rule(r).is_none() {
                ctx.problem(format!(
                    "{FILE}: {}: no rule '{r}' in registry/rules.toml",
                    i.id
                ));
                return;
            }
            back.entry(("rule", r.as_str())).or_default().push(i);
        }
        for u in reg
            .use_cases
            .iter()
            .filter(|u| i.scenarios.contains(&u.scenario))
        {
            back.entry(("use_case", u.id.as_str())).or_default().push(i);
        }
    }
    for p in pages.iter_mut() {
        let word = |k: &str| p.extra.get(k).and_then(Value::as_str).unwrap_or_default();
        let Some(all) = back.get(&(word("kind"), word("id"))) else {
            continue;
        };
        let links: Vec<Value> = all.iter().map(|i| i.link(reg, &p.lang)).collect();
        p.extra.insert("proofs".into(), json!(links));
    }
    for lang in LANGS {
        let ui = |k: &str| reg.ui(lang, k);
        let home = crumb_home(reg, lang);
        let index = crumb_section(reg, lang, Kind::Proofs, "proofs");
        for (n, i) in reg.proofs.iter().enumerate() {
            let place = |ctx: &Ctx, p: &Place| json!({"name": p.text, "path": p.file, "url": format!("{}#L{}", ctx.gh(&p.file), p.line)});
            let Some(said) = theorem(&lean, &i.theorem) else {
                ctx.problem(format!("{FILE}: {}: no statement of {}", i.id, i.theorem));
                continue;
            };
            let mut tests = Vec::new();
            for t in &i.rust_tests {
                match function(&rust, t) {
                    Some(p) => tests.push(place(ctx, &p)),
                    None => ctx.problem(format!("{FILE}: {}: no function {t}", i.id)),
                }
            }
            let shown = |s: &&String| reg.use_cases.iter().any(|u| u.scenario == **s);
            let runs: Vec<Value> = reg
                .use_cases
                .iter()
                .filter(|u| i.scenarios.contains(&u.scenario))
                .map(|u| ctx.link_use_case(&u.id, lang))
                .collect();
            let files: Vec<Value> = i
                .scenarios
                .iter()
                .filter(|s| !shown(s))
                .map(|s| {
                    let file = format!("fixtures/scenarios/{s}.scenario.json");
                    json!({"name": s, "url": ctx.gh(&file)})
                })
                .collect();
            let near = |j: usize| reg.proofs[j % reg.proofs.len()].link(reg, lang);
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("proof"));
            extra.insert("id".into(), json!(i.key()));
            extra.insert("number".into(), json!(i.id));
            extra.insert("formal".into(), json!(i.pick(lang, &i.cs.title, &i.title)));
            extra.insert("status".into(), json!(i.status));
            extra.insert(
                "status_label".into(),
                json!(status_label(reg, lang, &i.status)),
            );
            extra.insert("plain".into(), json!(i.pick(lang, &i.cs.plain, &i.plain)));
            let assumes = if lang == "cs" {
                &i.cs.assumes
            } else {
                &i.assumes
            };
            extra.insert("assumes".into(), json!(assumes));
            extra.insert("exercised".into(), json!(exercised(i)));
            extra.insert("gap".into(), json!(i.pick(lang, &i.cs.gap, &i.gap)));
            let mut stated = place(ctx, &said);
            stated["name"] = json!(i.theorem);
            stated["statement"] = json!(said.text);
            extra.insert("theorem".into(), stated);
            extra.insert("tests".into(), json!(tests));
            extra.insert("runs".into(), json!(runs));
            extra.insert("fixtures".into(), json!(files));
            let rules: Vec<Value> = i.rules.iter().map(|r| ctx.link_rule(r, lang)).collect();
            extra.insert("rules".into(), json!(rules));
            extra.insert(
                "more".into(),
                json!([near(n + reg.proofs.len() - 1), near(n + 1)]),
            );
            extra.insert(
                "graph_src".into(),
                json!(super::topology::src(&format!("proof-{}", i.key()), lang)),
            );
            extra.insert(
                "graph_alt".into(),
                json!(format!("{}: {}", ui("proof_graph"), i.name(lang))),
            );
            pages.push(Page {
                kind: Kind::Proof,
                lang: lang.into(),
                path: i.path(lang),
                alt: i.path(other(lang)),
                title: i.name(lang).into(),
                description: i.lead(lang).into(),
                template: "gf/proof.html",
                weight: Some(n as i64 + 1),
                crumbs: vec![home.clone(), index.clone()],
                social: social("proof", &i.key(), lang, i.name(lang).into()),
                extra,
                masthead: None,
                body: String::new(),
            });
        }
        // The gaps are a group of their own, so nobody has to open a page to find them.
        let group = |id: &str, open: bool| {
            let all = reg.proofs.iter().filter(|i| i.gap.is_empty() != open);
            json!({"id": id, "title": ui(&format!("proof_group_{id}")),
                   "items": all.map(|i| i.link(reg, lang)).collect::<Vec<_>>()})
        };
        let items = reg.proofs.iter().map(|i| i.link(reg, lang)).collect();
        let mut page = list_page(reg, lang, Kind::Proofs, "proofs", items, home);
        page.extra.insert("intro".into(), json!(ui("proof_limit")));
        page.extra.insert(
            "groups".into(),
            json!([group("exercised", false), group("gaps", true)]),
        );
        pages.push(page);
    }
}

/// What an invariant rests on and what shows it, drawn: assumptions and theorem on one side, the
/// tests and scenarios on the other, the rules it stands behind after it.
pub fn diagrams(reg: &Registry, lang: &str) -> Vec<nav::Diagram> {
    let say = |k: &str| reg.ui(lang, &format!("proof_{k}"));
    let scenario = |s: &String| {
        let u = reg.use_cases.iter().find(|u| u.scenario == *s);
        u.map_or(s.clone(), |u| u.get(lang).title.clone())
    };
    let one = |i: &Invariant| {
        let mut node = vec![nav::part("claim".into(), "claim", i.name(lang), &i.status)];
        let mut edge = Vec::new();
        let mut add = |id: String, kind: &str, text: &str, status: &str, to: &str, words: &str| {
            edge.push(if to.is_empty() {
                nav::wire("claim", &id, words)
            } else {
                nav::wire(&id, to, words)
            });
            node.push(nav::part(id, kind, text, status));
        };
        let short = i.theorem.trim_start_matches("GrandFinale.");
        add(
            "theorem".into(),
            "theorem",
            short,
            "documented",
            "claim",
            &say("proves"),
        );
        let assumes = if lang == "cs" {
            &i.cs.assumes
        } else {
            &i.assumes
        };
        for (n, a) in assumes.iter().enumerate() {
            add(
                format!("assumes-{n}"),
                "assumption",
                a,
                "documented",
                "theorem",
                &say("assumed"),
            );
        }
        for (n, t) in i.rust_tests.iter().enumerate() {
            add(
                format!("test-{n}"),
                "test",
                t,
                "implemented",
                "claim",
                &say("exercises"),
            );
        }
        for (n, s) in i.scenarios.iter().enumerate() {
            add(
                format!("run-{n}"),
                "run",
                &scenario(s),
                "simulated",
                "claim",
                &say("exercises"),
            );
        }
        for r in reg.rules.iter().filter(|r| i.rules.contains(&r.id)) {
            let title = &r.get(lang).title;
            add(
                format!("rule-{}", r.id),
                "backed",
                title,
                &r.status,
                "",
                &say("backs"),
            );
        }
        nav::Diagram {
            entity: format!("proof:{}", i.key()),
            node,
            edge,
        }
    };
    reg.proofs.iter().map(one).collect()
}

/// A card shows the people whose stories rest on the rules the invariant stands behind.
pub fn cards(reg: &Registry, lang: &str, write: &mut CardWriter) -> Result<(), String> {
    let kicker = reg
        .site
        .sections
        .get(lang)
        .get("proofs")
        .cloned()
        .unwrap_or_default();
    for i in &reg.proofs {
        let told = |a: &&super::Audience| a.rules.iter().any(|r| i.rules.contains(r));
        let who: Vec<&str> = reg
            .audiences
            .iter()
            .filter(told)
            .map(|a| a.id.as_str())
            .collect();
        let name = format!("proof-{}", i.key());
        write(lang, &name, &kicker, i.name(lang), i.lead(lang), &who)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// The pages of a registry changed one way, and what the generator says about them.
    fn built(change: impl FnOnce(&mut Registry), at: &Path) -> (Vec<Page>, String) {
        let mut reg = Registry::load(&root()).unwrap();
        change(&mut reg);
        let mut ctx = Ctx {
            reg: &reg,
            root: at,
            sims: BTreeMap::new(),
            problems: vec![],
            paths: BTreeMap::new(),
        };
        let mut all = Vec::new();
        pages(&mut ctx, &mut all);
        (all, ctx.problems.join("\n"))
    }

    #[test]
    fn every_invariant_has_its_page_in_both_languages() {
        let (all, said) = built(|_| {}, &root());
        assert_eq!(said, "");
        let held = read(&root()).unwrap();
        for lang in LANGS {
            for i in &held {
                let p = all.iter().find(|p| p.path == i.path(lang)).expect(&i.id);
                assert_eq!(p.extra["number"], json!(i.id));
                assert_eq!(
                    p.extra["tests"].as_array().unwrap().len(),
                    i.rust_tests.len()
                );
                let runs = p.extra["runs"].as_array().unwrap().len();
                let files = p.extra["fixtures"].as_array().unwrap().len();
                assert_eq!(runs + files, i.scenarios.len(), "{}", i.id);
                let said = p.extra["theorem"]["statement"].as_str().unwrap();
                assert!(
                    said.starts_with("theorem ") && !said.contains(":= by"),
                    "{said}"
                );
            }
            let index = all
                .iter()
                .find(|p| p.path == route(Kind::Proofs, lang, None));
            let groups = index.unwrap().extra["groups"].as_array().unwrap().clone();
            let of = |n: usize| groups[n]["items"].as_array().unwrap().len();
            assert_eq!(of(0) + of(1), held.len());
            assert_eq!(of(1), held.iter().filter(|i| !i.gap.is_empty()).count());
        }
    }

    #[test]
    fn a_name_the_code_does_not_have_is_refused() {
        for (change, want) in [
            (
                (|r: &mut Registry| r.proofs[0].rules = vec!["ghost".into()]) as fn(&mut Registry),
                "INV-001: no rule 'ghost'",
            ),
            (
                |r| r.proofs[0].theorem = "GrandFinale.inv001".into(),
                "INV-001: no statement of GrandFinale.inv001",
            ),
            (
                |r| r.proofs[0].rust_tests = vec!["no_such_test".into()],
                "INV-001: no function no_such_test",
            ),
        ] {
            let (_, said) = built(change, &root());
            assert!(said.contains(want), "{want} in {said}");
        }
        let (_, said) = built(|_| {}, Path::new("/nowhere"));
        assert!(said.contains("no statement of"), "{said}");
    }

    #[test]
    fn a_test_counts_as_a_part_when_a_gap_is_recorded() {
        let mut i = read(&root()).unwrap().remove(0);
        assert_eq!(exercised(&i), "yes");
        i.gap = "x".into();
        assert_eq!(exercised(&i), "part");
        i.rust_tests.clear();
        assert_eq!(exercised(&i), "no");
    }

    #[test]
    fn every_part_of_a_drawing_is_connected_to_the_claim() {
        let reg = Registry::load(&root()).unwrap();
        for lang in LANGS {
            for (d, i) in diagrams(&reg, lang).iter().zip(&reg.proofs) {
                let parts = 2 + i.assumes.len() + i.rust_tests.len() + i.scenarios.len();
                assert_eq!(d.node.len(), parts + i.rules.len(), "{}", d.entity);
                assert_eq!(d.edge.len(), d.node.len() - 1, "{}", d.entity);
            }
        }
    }
}
