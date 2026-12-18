//! The About page and its paper: the project told at five lengths (one sentence, a perex, a
//! paragraph, one page, a detailed paper) from `registry/about.toml`, in both languages.
//!
//! The text is written by hand; what the repository can state is not. A token in the text is
//! expanded here: `{{n:…}}` to a count, `{{table:…}}` to a table read from the engine's traces,
//! `formal/invariants.toml` and `formal/threats.json`, and `{{<kind>:<id>|<words>}}` to a link.
//! An unknown token, a link to nothing, a source nobody cites and a section without both
//! languages are refused.

use super::{
    cases, chars, content_file, crumb_home, node_kind, other, route, slug, social, status_label,
    Ctx, Kind, Lang, Page, Registry,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FILE: &str = "registry/about.toml";
/// Where the paper's figure goes: the template puts the plan's graph at this marker.
const FIGURE: &str = "<!-- figure -->";
/// Where the fifteen theorems stand that the paper calls proven.
const THEOREMS: &str = "formal/GrandFinale/GrandFinale/Invariants.lean";
/// Words a reader takes in per minute, for the reading time beside each length.
const WORDS_PER_MINUTE: usize = 200;
/// The plan the paper draws and tabulates.
const REFERENCE: &str = "silent-release";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AboutFile {
    pub about: Lang<AboutText>,
    pub paper: Lang<PaperText>,
    section: Vec<Section>,
    reference: Vec<Reference>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AboutText {
    pub title: String,
    pub description: String,
    sentence: String,
    perex: String,
    paragraph: String,
    page: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaperText {
    pub title: String,
    pub description: String,
    #[serde(rename = "abstract")]
    summary: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    id: String,
    cs: SectionText,
    en: SectionText,
}

impl Section {
    fn get(&self, lang: &str) -> &SectionText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionText {
    title: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    id: String,
    text: String,
    url: String,
}

/// What the text may draw on, read once: the counts, and the formal model's two registers.
struct Facts {
    counts: BTreeMap<&'static str, usize>,
    invariants: Vec<toml::Value>,
    threats: Vec<Value>,
}

impl Facts {
    fn load(ctx: &mut Ctx) -> Result<Facts, String> {
        let file = |name: &str| {
            std::fs::read_to_string(ctx.root.join(name)).map_err(|e| format!("{name}: {e}"))
        };
        let inv: toml::Value = toml::from_str(&file("formal/invariants.toml")?)
            .map_err(|e| format!("formal/invariants.toml: {e}"))?;
        let invariants = inv["invariant"].as_array().cloned().unwrap_or_default();
        let thr: Value = serde_json::from_str(&file("formal/threats.json")?)
            .map_err(|e| format!("formal/threats.json: {e}"))?;
        let threats = thr["threats"].as_array().cloned().unwrap_or_default();
        let gaps = invariants.iter().filter(|i| i.get("gap").is_some()).count();
        let answered = threats.iter().filter(|t| t["operational"] == true).count();
        let situations = cases::played(ctx, REFERENCE).len();
        let reg = ctx.reg;
        let counts = BTreeMap::from([
            ("invariants", invariants.len()),
            ("invariants_gap", gaps),
            ("threats", threats.len()),
            ("threats_answered", answered),
            ("threats_open", threats.len() - answered),
            ("scenarios", ctx.sims.len()),
            ("situations", situations),
            ("rules", reg.rules.len()),
            ("node_kinds", gf_model::NODE_KINDS.len()),
            ("max_nodes", gf_model::validate::MAX_NODES),
            ("max_edges", gf_model::validate::MAX_EDGES),
            ("max_cycles", gf_engine::eval::MAX_CYCLES as usize),
        ]);
        Ok(Facts {
            counts,
            invariants,
            threats,
        })
    }
}

/// How a text is expanded: as Markdown for the page, or as plain words to count or to copy.
#[derive(Clone, Copy, PartialEq)]
enum As {
    Markdown,
    Words,
}

struct Writer<'a, 'b> {
    ctx: &'a mut Ctx<'b>,
    about: &'a AboutFile,
    facts: &'a Facts,
    lang: &'a str,
    cited: BTreeSet<String>,
}

impl Writer<'_, '_> {
    fn expand(&mut self, text: &str, form: As) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(i) = rest.find("{{") {
            out.push_str(&rest[..i]);
            let after = &rest[i + 2..];
            let end = after
                .find("}}")
                .ok_or_else(|| format!("{FILE}: a token is never closed: {}", head(after)))?;
            out.push_str(&self.token(&after[..end], form)?);
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn token(&mut self, token: &str, form: As) -> Result<String, String> {
        let unknown = || format!("{FILE}: unknown token {{{{{token}}}}}");
        let (kind, arg) = token.split_once(':').ok_or_else(unknown)?;
        match kind {
            "n" => {
                let n = self.facts.counts.get(arg).ok_or_else(unknown)?;
                return Ok(n.to_string());
            }
            "table" => {
                let t = self.table(arg)?.ok_or_else(unknown)?;
                return Ok(if form == As::Words { String::new() } else { t });
            }
            "ref" => {
                let n = self.about.reference.iter().position(|r| r.id == arg);
                let n = n.ok_or_else(unknown)? + 1;
                self.cited.insert(arg.to_string());
                // The list of sources is the template's, so this link is HTML: Zola checks only the
                // anchors of the text itself, and the link gate checks this one on the built page.
                let mark = format!("<a href=\"#ref-{arg}\">[{n}]</a>");
                return Ok(if form == As::Words {
                    String::new()
                } else {
                    mark
                });
            }
            _ => {}
        }
        let (id, words) = arg.split_once('|').ok_or_else(unknown)?;
        let href = self.href(kind, id)?.ok_or_else(unknown)?;
        Ok(match form {
            As::Markdown => format!("[{words}]({href})"),
            As::Words => words.to_string(),
        })
    }

    /// Where a link token leads. A page is linked as Zola's `@/` file, so the build itself
    /// refuses a target that is not there.
    fn href(&self, kind: &str, id: &str) -> Result<Option<String>, String> {
        let (reg, lang) = (self.ctx.reg, self.lang);
        let entity = |k: Kind, cs: &str, en: &str| page_link(k, lang, Some(slug(lang, cs, en)));
        Ok(match kind {
            "rule" => self
                .ctx
                .rule(id)
                .map(|r| entity(Kind::Rule, &r.slug_cs, &r.slug_en)),
            "feature" => self
                .ctx
                .feature(id)
                .map(|f| entity(Kind::Feature, &f.slug_cs, &f.slug_en)),
            "sim" => self
                .ctx
                .use_case(id)
                .map(|u| entity(Kind::Simulation, &u.slug_cs, &u.slug_en)),
            "arch" => reg
                .arch
                .iter()
                .find(|a| a.id == id)
                .map(|a| entity(Kind::ArchPage, &a.slug_cs, &a.slug_en)),
            "page" => section(id).map(|k| page_link(k, lang, None)),
            "case" => self.ctx.sims.get(id).map(|_| case_url(reg, lang, id)),
            "repo" => {
                let p = self.ctx.root.join(id);
                if !p.exists() {
                    return Err(format!("{FILE}: the repository has no {id}"));
                }
                let view = if p.is_dir() { "tree" } else { "blob" };
                Some(format!("{}/{view}/main/{id}", reg.site.repo))
            }
            _ => None,
        })
    }

    fn table(&mut self, name: &str) -> Result<Option<String>, String> {
        let (reg, lang) = (self.ctx.reg, self.lang);
        let ui = |k: &str| reg.ui(lang, k);
        let word = |v: &toml::Value, key: &str| -> String {
            let own = if lang == "cs" {
                v.get("cs").and_then(|c| c.get(key))
            } else {
                v.get(key)
            };
            own.and_then(|s| s.as_str()).unwrap_or_default().to_string()
        };
        Ok(Some(match name {
            "plan" => {
                let plan = &self.ctx.sims[REFERENCE].plan;
                let rows = plan.nodes.iter().map(|n| {
                    let kind = node_kind(plan, Some(&n.id)).unwrap_or_default();
                    vec![
                        ui(&format!("nodename_{kind}")),
                        format!("`{kind}`"),
                        gf_model::graph::sub(&n.spec, plan, &|k| ui(k)),
                        ui(&format!("node_{kind}")),
                    ]
                });
                let head = ["tab_step", "tab_kind", "tab_setting", "tab_what"].map(ui);
                table(&head, rows.collect())
            }
            "run" => {
                let run = cases::project(self.ctx, REFERENCE, lang);
                let steps = run["steps"].as_array().cloned().unwrap_or_default();
                // The article explains the plan, so a step is named by its place in the plan.
                let rows = steps.iter().enumerate().map(|(i, s)| {
                    let text = |k: &str| s[k].as_str().unwrap_or_default().to_string();
                    vec![
                        text("offset"),
                        run["plan"]["names"][i]
                            .as_str()
                            .unwrap_or_default()
                            .to_string(),
                        text("label"),
                        format!("`{}`", text("engine_rule")),
                        text("gate_label"),
                    ]
                });
                let head = ["tab_when", "tab_step", "tab_event", "tab_rule", "tab_gate"].map(ui);
                table(&head, rows.collect())
            }
            "invariants" => {
                let lean = std::fs::read_to_string(self.ctx.root.join(THEOREMS))
                    .map_err(|e| format!("{THEOREMS}: {e}"))?;
                let rows = self.facts.invariants.iter().map(|i| {
                    let status = i["status"].as_str().unwrap_or_default();
                    let line = theorem_line(&lean, i["theorem"].as_str().unwrap_or_default())?;
                    let proof = format!("{}/blob/main/{THEOREMS}#L{line}", reg.site.repo);
                    Ok(vec![
                        i["id"].as_str().unwrap_or_default().to_string(),
                        format!("[{}]({proof})", word(i, "title")),
                        status_label(reg, lang, status),
                    ])
                });
                let head = ["tab_id", "tab_invariant", "tab_status"].map(ui);
                table(&head, rows.collect::<Result<_, String>>()?)
            }
            "gaps" => {
                let open = self.facts.invariants.iter();
                let rows = open.filter(|i| i.get("gap").is_some()).map(|i| {
                    vec![
                        i["id"].as_str().unwrap_or_default().to_string(),
                        word(i, "gap"),
                    ]
                });
                table(&["tab_id", "tab_gap"].map(ui), rows.collect())
            }
            "threats" => {
                let rows = self.facts.threats.iter().map(|t| {
                    let said = if lang == "cs" { &t["cs"] } else { t };
                    let text = |k: &str| said[k].as_str().unwrap_or_default().to_string();
                    vec![
                        text("threat"),
                        text("mitigation"),
                        status_label(reg, lang, t["status"].as_str().unwrap_or_default()),
                    ]
                });
                let head = ["tab_threat", "tab_answer", "tab_status"].map(ui);
                table(&head, rows.collect())
            }
            "results" => {
                let mut rows = Vec::new();
                for id in cases::played(self.ctx, REFERENCE) {
                    let c = cases::project(self.ctx, &id, lang);
                    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
                    let digest = s(&c["trace_digest"]);
                    let short = digest.trim_start_matches("sha256:");
                    rows.push(vec![
                        format!("[{}]({})", s(&c["title"]), self.situation(&id)),
                        s(&c["end_label"]),
                        s(&c["decided"]["label"]),
                        s(&c["decided"]["offset"]),
                        format!("`{}`", &short[..short.len().min(12)]),
                    ]);
                }
                let head = [
                    "tab_situation",
                    "tab_end",
                    "tab_decided",
                    "tab_when",
                    "tab_digest",
                ];
                table(&head.map(ui), rows)
            }
            _ => return Ok(None),
        }))
    }

    /// A situation's own page: played on the how-it-works page when it runs the reference plan,
    /// else its simulation.
    fn situation(&self, id: &str) -> String {
        let sims = &self.ctx.sims;
        if sims[id].trace.plan_digest == sims[REFERENCE].trace.plan_digest {
            return case_url(self.ctx.reg, self.lang, id);
        }
        let story = self.ctx.reg.use_cases.iter().find(|u| u.scenario == id);
        let u = story.expect("a situation on another plan comes from a lesson's use case");
        page_link(
            Kind::Simulation,
            self.lang,
            Some(slug(self.lang, &u.slug_cs, &u.slug_en)),
        )
    }

    /// One length of the text with its words and reading time, for the page's table of depths.
    fn depth(&mut self, id: &str, text: &str) -> Result<Value, String> {
        let words = self.expand(text, As::Words)?.split_whitespace().count();
        Ok(json!({
            "id": id,
            "label": self.ctx.reg.ui(self.lang, &format!("about_{id}")),
            "words": words,
            "minutes": words.div_ceil(WORDS_PER_MINUTE),
        }))
    }
}

/// A text a reader copies: counts only, so nothing of it is lost outside the site.
fn plain(text: &str) -> Result<&str, String> {
    let links = text.matches("{{").count() != text.matches("{{n:").count();
    if links || text.contains("](") {
        return Err(format!(
            "{FILE}: a text meant for copying has a link or a table: {}",
            head(text)
        ));
    }
    Ok(text)
}

fn head(text: &str) -> String {
    text.chars().take(60).collect()
}

fn section(id: &str) -> Option<Kind> {
    Some(match id {
        "how" => Kind::How,
        "audiences" => Kind::Audiences,
        "rules" => Kind::Rules,
        "simulate" => Kind::Simulate,
        "academy" => Kind::Academy,
        "about" => Kind::About,
        "paper" => Kind::Paper,
        _ => return None,
    })
}

fn page_link(kind: Kind, lang: &str, slug: Option<&str>) -> String {
    let file = content_file(kind, &route(kind, lang, slug), lang);
    format!("@/{}", file.trim_start_matches("site/content/"))
}

/// A situation chosen on the how-it-works page. Zola's `@/` links carry no query, so this one is
/// absolute.
fn case_url(reg: &Registry, lang: &str, id: &str) -> String {
    let base = reg.site.base_url.trim_end_matches('/');
    format!("{base}/{}?case={id}", route(Kind::How, lang, None))
}

/// The line where the theorem `GrandFinale.<name>` stands in `lean`: what is called proven links it.
fn theorem_line(lean: &str, theorem: &str) -> Result<usize, String> {
    let name = theorem.rsplit('.').next().unwrap_or_default();
    let here = |l: &str| l.split_whitespace().take(2).eq(["theorem", name]);
    lean.lines()
        .position(here)
        .map(|at| at + 1)
        .ok_or(format!("{THEOREMS} has no theorem '{theorem}'"))
}

fn table(head: &[String], rows: Vec<Vec<String>>) -> String {
    let line = |cells: &[String]| {
        let cells: Vec<String> = cells.iter().map(|c| c.replace('|', "\\|")).collect();
        format!("| {} |\n", cells.join(" | "))
    };
    let mut out = line(head);
    out.push_str(&format!("|{}\n", "---|".repeat(head.len())));
    for r in &rows {
        out.push_str(&line(r));
    }
    out.trim_end().to_string()
}

/// The About page's headings sit below the heading of its length.
fn one_level_down(markdown: &str) -> String {
    let lines = markdown
        .trim_start()
        .lines()
        .map(|l| match l.strip_prefix("## ") {
            Some(title) => format!("### {title}\n"),
            None => format!("{l}\n"),
        });
    lines.collect()
}

fn check(about: &AboutFile) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for id in about
        .section
        .iter()
        .map(|s| &s.id)
        .chain(about.reference.iter().map(|r| &r.id))
    {
        if !seen.insert(id) {
            return Err(format!("{FILE}: the id '{id}' is used twice"));
        }
    }
    for r in &about.reference {
        if !r.url.starts_with("https://") || chars(&r.text) < 10 {
            return Err(format!(
                "{FILE}: reference '{}' needs a text and an https address",
                r.id
            ));
        }
    }
    Ok(())
}

pub fn load(root: &Path) -> Result<AboutFile, String> {
    let about: AboutFile = super::load(root, FILE)?;
    check(&about)?;
    Ok(about)
}

/// Both pages in both languages.
pub fn pages(ctx: &mut Ctx, out: &mut Vec<Page>) -> Result<(), String> {
    let reg = ctx.reg;
    let about = &reg.about;
    let facts = Facts::load(ctx)?;
    for lang in super::LANGS {
        let home = crumb_home(reg, lang);
        let (a, p) = (about.about.get(lang), about.paper.get(lang));
        let mut w = Writer {
            ctx,
            about,
            facts: &facts,
            lang,
            cited: BTreeSet::new(),
        };
        let here = (a.title.clone(), route(Kind::About, lang, None));

        // The paper: numbered sections, the sources in the order they are listed.
        let (mut body, mut toc, mut all) = (String::new(), Vec::new(), p.summary.clone());
        for (i, s) in about.section.iter().enumerate() {
            let t = s.get(lang);
            body.push_str(&format!("## {}. {} {{#{}}}\n\n", i + 1, t.title, s.id));
            body.push_str(w.expand(&t.body, As::Markdown)?.trim());
            body.push_str("\n\n");
            if s.id == "plan" {
                body.push_str(&format!("{FIGURE}\n\n"));
            }
            all.push_str(&t.body);
            toc.push(json!({"id": s.id, "n": i + 1, "title": t.title}));
        }
        let body = format!("{}\n", body.trim_end());
        let paper = w.depth("paper", &all)?;
        let refs: Vec<Value> = about
            .reference
            .iter()
            .map(|r| json!({"id": r.id, "text": r.text, "url": r.url}))
            .collect();
        for r in &about.reference {
            if !w.cited.contains(&r.id) {
                return Err(format!("{FILE}: no {lang} section cites '{}'", r.id));
            }
        }
        let graph = super::graph_src(&w.ctx.sims[REFERENCE], lang);
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("paper"));
        extra.insert(
            "abstract".into(),
            json!(w.expand(plain(&p.summary)?, As::Words)?),
        );
        extra.insert("toc".into(), json!(toc));
        extra.insert("references".into(), json!(refs));
        extra.insert("depth".into(), paper.clone());
        extra.insert("graph_src".into(), json!(graph));
        let paper_path = route(Kind::Paper, lang, None);
        let paper_page = Page {
            kind: Kind::Paper,
            lang: lang.into(),
            path: paper_path.clone(),
            alt: route(Kind::Paper, other(lang), None),
            title: p.title.clone(),
            description: p.description.clone(),
            template: "gf/paper.html",
            weight: Some(1),
            crumbs: vec![home.clone(), here],
            social: social("page", "paper", lang, p.title.clone()),
            extra,
            body,
        };

        // The About page: the short texts, then the page.
        let mut short = Vec::new();
        for (id, text) in [
            ("sentence", &a.sentence),
            ("perex", &a.perex),
            ("paragraph", &a.paragraph),
        ] {
            let mut d = w.depth(id, plain(text)?)?;
            d["text"] = json!(w.expand(text, As::Words)?);
            short.push(d);
        }
        let facts_shown: Vec<Value> = [
            ("rules", Kind::Rules),
            ("situations", Kind::How),
            ("invariants", Kind::Paper),
            ("threats", Kind::Paper),
        ]
        .iter()
        .map(|(id, kind)| {
            let anchor = match *id {
                "invariants" => "#proofs",
                "threats" => "#threats",
                _ => "",
            };
            json!({"n": facts.counts[id], "label": reg.ui(lang, &format!("about_n_{id}")),
                   "path": format!("{}{anchor}", route(*kind, lang, None))})
        })
        .collect();
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("about"));
        extra.insert("short".into(), json!(short));
        extra.insert("page".into(), w.depth("page", &a.page)?);
        extra.insert("paper".into(), paper);
        extra.insert(
            "paper_link".into(),
            json!({"title": p.title, "description": p.description, "path": paper_path}),
        );
        extra.insert("facts".into(), json!(facts_shown));
        let body = one_level_down(&w.expand(&a.page, As::Markdown)?);
        out.push(Page {
            kind: Kind::About,
            lang: lang.into(),
            path: route(Kind::About, lang, None),
            alt: route(Kind::About, other(lang), None),
            title: a.title.clone(),
            description: a.description.clone(),
            template: "gf/about.html",
            weight: Some(10),
            crumbs: vec![home],
            social: social("page", "about", lang, a.title.clone()),
            extra,
            body,
        });
        out.push(paper_page);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    /// The pages of a registry whose About file was changed first.
    fn built(change: impl FnOnce(&mut AboutFile)) -> Result<Vec<Page>, String> {
        let root = Path::new(ROOT);
        let mut reg = Registry::load(root)?;
        change(&mut reg.about);
        let mut sims = BTreeMap::new();
        for e in std::fs::read_dir(root.join("fixtures/scenarios")).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".scenario.json") {
                sims.insert(id.to_string(), super::super::simulate(root, id)?);
            }
        }
        let mut ctx = Ctx {
            reg: &reg,
            root,
            sims,
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let mut out = Vec::new();
        pages(&mut ctx, &mut out)?;
        assert!(ctx.problems.is_empty(), "{:?}", ctx.problems);
        Ok(out)
    }

    fn refused(change: impl FnOnce(&mut AboutFile)) -> String {
        match built(change) {
            Ok(_) => panic!("the change was accepted"),
            Err(e) => e,
        }
    }

    #[test]
    fn five_lengths_grow_in_both_languages_and_no_token_is_left() {
        let pages = built(|_| ()).unwrap();
        assert_eq!(pages.len(), 4);
        for lang in super::super::LANGS {
            let find = |k: &str| {
                let of = |p: &&Page| p.lang == lang && p.extra["kind"] == k;
                pages.iter().find(of).unwrap()
            };
            let (about, paper) = (find("about"), find("paper"));
            let mut words: Vec<u64> = about.extra["short"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["words"].as_u64().unwrap())
                .collect();
            words.push(about.extra["page"]["words"].as_u64().unwrap());
            words.push(about.extra["paper"]["words"].as_u64().unwrap());
            assert_eq!(words.len(), 5);
            assert!(words.windows(2).all(|w| w[0] < w[1]), "{lang}: {words:?}");
            for p in [about, paper] {
                let text = format!("{}{}", p.body, Value::Object(p.extra.clone()));
                assert!(!text.contains("{{"), "{lang}: {}", p.path);
                assert!(!text.contains("[[missing"), "{lang}: {}", p.path);
            }
            assert_eq!(paper.body.matches(FIGURE).count(), 1);
            assert!(about.body.starts_with("### "), "{lang}");
            assert!(!about.body.lines().any(|l| l.starts_with("## ")), "{lang}");
        }
    }

    #[test]
    fn the_tables_hold_one_row_per_fact() {
        let pages = built(|_| ()).unwrap();
        for p in pages.iter().filter(|p| p.extra["kind"] == "paper") {
            let rows = |start: &str| p.body.lines().filter(|l| l.starts_with(start)).count();
            let inv: toml::Value = toml::from_str(
                &std::fs::read_to_string(format!("{ROOT}/formal/invariants.toml")).unwrap(),
            )
            .unwrap();
            let inv = inv["invariant"].as_array().unwrap();
            let gaps = inv.iter().filter(|i| i.get("gap").is_some()).count();
            assert_eq!(rows("| INV-"), inv.len() + gaps);
            let lean = std::fs::read_to_string(format!("{ROOT}/{THEOREMS}")).unwrap();
            for i in inv {
                let (id, name) = (i["id"].as_str().unwrap(), i["theorem"].as_str().unwrap());
                let row = |l: &&str| l.starts_with(&format!("| {id} | [")) && l.contains("#L");
                let row = p.body.lines().find(row).unwrap();
                let at = row.split("#L").nth(1).unwrap().split(')').next().unwrap();
                let line = lean.lines().nth(at.parse::<usize>().unwrap() - 1).unwrap();
                let stated = format!("theorem {}", name.trim_start_matches("GrandFinale."));
                assert!(line.starts_with(&stated), "{id}: line {at} is '{line}'");
            }
            assert!(
                rows("| [") >= 10,
                "the situations link to where they are played"
            );
        }
    }

    #[test]
    fn a_wrong_token_a_dead_link_and_an_uncited_source_are_refused() {
        let body = |t: &'static str| move |a: &mut AboutFile| a.section[0].cs.body = t.into();
        assert!(refused(body("{{n:unicorns}}")).contains("unknown token"));
        assert!(refused(body("{{table:none}}")).contains("unknown token"));
        assert!(refused(body("{{ref:nobody}}")).contains("unknown token"));
        assert!(refused(body("{{rule:nothing|x}}")).contains("unknown token"));
        assert!(refused(body("{{page:nowhere|x}}")).contains("unknown token"));
        assert!(refused(body("{{planet:mars|x}}")).contains("unknown token"));
        assert!(refused(body("{{rule}}")).contains("unknown token"));
        assert!(refused(body("{{n:rules")).contains("never closed"));
        assert!(refused(body("{{repo:no/such/file|x}}")).contains("has no no/such/file"));
        assert!(refused(|a| a.reference.push(Reference {
            id: "spare".into(),
            text: "A source nobody cites".into(),
            url: "https://example.org/".into(),
        }))
        .contains("cites 'spare'"));
        assert!(refused(|a| a.about.en.sentence = "{{page:how|x}}".into()).contains("copying"));
    }

    #[test]
    fn a_repeated_id_and_a_source_without_an_address_are_refused() {
        let file = || load(Path::new(ROOT)).unwrap();
        let mut a = file();
        a.section[1].id = a.section[0].id.clone();
        assert!(check(&a).unwrap_err().contains("used twice"));
        let mut a = file();
        a.reference[0].url = "http://example.org/".into();
        assert!(check(&a).unwrap_err().contains("https"));
        let gone = theorem_line("theorem one : x\n-- theorem two", "GrandFinale.two");
        assert!(gone.unwrap_err().contains("no theorem 'GrandFinale.two'"));
        let cell = table(&["a".into()], vec![vec!["x|y".into()]]);
        assert_eq!(cell, "| a |\n|---|\n| x\\|y |");
    }
}
