//! The documentation of the site: `registry/documentation.toml` names the chapters, and
//! `docs/chapters/<id>.<lang>.md` holds the text of each.
//!
//! A chapter is published only in both languages, and both say the same: the same sections in the same
//! order, the same tokens and the same names in code type, or the generator refuses it. Every section
//! opens with a sentence, the last one is the limits, and a source comes from
//! `registry/references.toml`. The tokens are those of the paper (about.rs). A wiki page a chapter
//! took over becomes its summary, which keeps the anchors others link to.

use super::about::{page_link, plain, table, As, Facts, Reference, Writer};
use super::{
    crumb_home, list_page, other, route, slug, social, status_label, Ctx, Kind, Lang, Page,
    Registry,
};
use crate::papers::{self, Bibliography};
use gf_bench::METHODS;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const FILE: &str = "registry/documentation.toml";
const DIR: &str = "docs/chapters";
const SCHEMA: &str = "grand-finale.documentation/v1";
/// What a chapter can show, each at its marker in the text: `<!-- <name> -->`.
const SHOWN: [&str; 2] = ["figure", "results"];
/// The run whose plan the figure draws.
const REFERENCE: &str = "silent-release";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DocsFile {
    schema: String,
    bench_max_age_hours: usize,
    chapter: Vec<Meta>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    id: String,
    slug_cs: String,
    slug_en: String,
    shows: String,
    wiki: Option<String>,
    #[serde(default)]
    wiki_anchors: Vec<String>,
    cs: MetaText,
    en: MetaText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MetaText {
    description: String,
}

/// A chapter's text in one language, taken apart.
#[derive(Debug, PartialEq)]
struct Text {
    title: String,
    summary: String,
    sections: Vec<Section>,
}

#[derive(Debug, PartialEq)]
struct Section {
    id: String,
    title: String,
    body: String,
}

pub struct Chapter {
    meta: Meta,
    text: Lang<Text>,
}

/// The documentation as loaded and judged.
pub struct Docs {
    pub bench_max_age_hours: usize,
    pub chapters: Vec<Chapter>,
    books: Bibliography,
}

impl Chapter {
    pub fn id(&self) -> &str {
        &self.meta.id
    }

    fn slug(&self, lang: &str) -> &str {
        slug(lang, &self.meta.slug_cs, &self.meta.slug_en)
    }

    pub fn path(&self, lang: &str) -> String {
        route(Kind::Chapter, lang, Some(self.slug(lang)))
    }

    pub fn title(&self, lang: &str) -> &str {
        &self.text.get(lang).title
    }

    pub fn description(&self, lang: &str) -> &str {
        if lang == "cs" {
            &self.meta.cs.description
        } else {
            &self.meta.en.description
        }
    }

    fn link(&self, lang: &str) -> Value {
        json!({"title": self.title(lang), "description": self.description(lang), "path": self.path(lang)})
    }

    fn marker(&self) -> String {
        format!("<!-- {} -->", self.meta.shows)
    }
}

/// `# Title`, one paragraph, then `## Title {#id}` with the section's text.
fn parse(text: &str) -> Result<Text, String> {
    let (head, rest) = text.trim().split_once('\n').unwrap_or((text.trim(), ""));
    let title = head
        .strip_prefix("# ")
        .ok_or("it does not open with '# '")?;
    let mut out = Text {
        title: title.trim().into(),
        summary: String::new(),
        sections: Vec::new(),
    };
    let mut fenced = false;
    for line in rest.lines() {
        fenced ^= line.starts_with("```");
        if let Some(head) = line.strip_prefix("## ").filter(|_| !fenced) {
            let named = head.trim_end().strip_suffix('}');
            let (title, id) = named
                .and_then(|h| h.split_once(" {#"))
                .ok_or_else(|| format!("the heading '{head}' has no {{#id}}"))?;
            out.sections.push(Section {
                id: id.into(),
                title: title.into(),
                body: String::new(),
            });
            continue;
        }
        let into = match out.sections.last_mut() {
            Some(s) => &mut s.body,
            None => &mut out.summary,
        };
        into.push_str(line);
        into.push('\n');
    }
    out.summary = out.summary.trim().into();
    for s in &mut out.sections {
        s.body = s.body.trim().into();
    }
    Ok(out)
}

/// The first paragraph of a section.
fn opening(body: &str) -> &str {
    body.split("\n\n").next().unwrap_or_default()
}

/// The tokens of a text without their words: what it draws on, wherever the sentence puts it.
fn tokens(text: &str) -> Vec<&str> {
    let heads = text.split("{{").skip(1).map(|t| {
        let end = t.find(['|', '}']).unwrap_or(t.len());
        &t[..end]
    });
    let mut all: Vec<&str> = heads.collect();
    all.sort();
    all
}

impl Text {
    fn whole(&self) -> String {
        let bodies = self.sections.iter().map(|s| s.body.as_str());
        let all: Vec<&str> = std::iter::once(self.summary.as_str())
            .chain(bodies)
            .collect();
        all.join("\n\n")
    }

    fn ids(&self) -> Vec<&str> {
        self.sections.iter().map(|s| s.id.as_str()).collect()
    }

    /// What is wrong with a text on its own.
    fn problems(&self, marker: &str) -> Vec<String> {
        let mut out = Vec::new();
        if self.summary.is_empty() || self.summary.contains("\n\n") {
            out.push("its abstract is not one paragraph below the title".into());
        }
        let ids = self.ids();
        if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            out.push("two sections have one id".into());
        }
        if ids.last() != Some(&"limits") {
            out.push("its last section is not {#limits}".into());
        }
        for s in &self.sections {
            let first = opening(&s.body);
            if !first.starts_with(char::is_alphabetic) {
                out.push(format!(
                    "the section {} does not open with a sentence",
                    s.id
                ));
            }
        }
        if self.whole().matches(marker).count() != 1 {
            out.push(format!("it does not hold {marker} once"));
        }
        out
    }
}

/// What one language's text has and the other's lacks.
fn differences(cs: &Text, en: &Text) -> Vec<String> {
    let mut out = Vec::new();
    if cs.ids() != en.ids() {
        out.push("the sections of the two languages differ".into());
    }
    let (a, b) = (cs.whole(), en.whole());
    if tokens(&a) != tokens(&b) {
        out.push("the tokens of the two languages differ".into());
    }
    let (a, b) = (papers::names(&a), papers::names(&b));
    let only: Vec<&str> = a.symmetric_difference(&b).copied().collect();
    if !only.is_empty() {
        let only = only.join("`, `");
        out.push(format!("only one language names `{only}`"));
    }
    out
}

fn chapter(root: &Path, meta: Meta, problems: &mut Vec<String>) -> Option<Chapter> {
    let mut read = |lang: &str| {
        let file = format!("{DIR}/{}.{lang}.md", meta.id);
        let said = match std::fs::read_to_string(root.join(&file)) {
            Ok(text) => parse(&text),
            Err(_) => Err("missing, and a chapter is published only in both languages".into()),
        };
        said.map_err(|e| problems.push(format!("{file}: {e}"))).ok()
    };
    let (cs, en) = (read("cs"), read("en"));
    let c = Chapter {
        text: Lang { cs: cs?, en: en? },
        meta,
    };
    for lang in super::LANGS {
        let own = c.text.get(lang).problems(&c.marker());
        problems.extend(
            own.iter()
                .map(|p| format!("{DIR}/{}.{lang}.md: {p}", c.id())),
        );
    }
    let two = differences(&c.text.cs, &c.text.en);
    problems.extend(two.iter().map(|p| format!("{DIR}/{}: {p}", c.id())));
    if !SHOWN.contains(&c.meta.shows.as_str()) {
        problems.push(format!("{FILE}: {} shows '{}'", c.id(), c.meta.shows));
    }
    Some(c)
}

pub fn load(root: &Path) -> Result<Docs, String> {
    let file: DocsFile = super::load(root, FILE)?;
    let mut problems = benches(root);
    if file.schema != SCHEMA {
        problems.push(format!("{FILE}: schema is '{}'", file.schema));
    }
    let mut known: BTreeSet<String> = BTreeSet::from(["README.md".into()]);
    let mut chapters = Vec::new();
    for meta in file.chapter {
        for lang in super::LANGS {
            if !known.insert(format!("{}.{lang}.md", meta.id)) {
                problems.push(format!("{FILE}: the chapter '{}' stands twice", meta.id));
            }
        }
        chapters.extend(chapter(root, meta, &mut problems));
    }
    let dir = std::fs::read_dir(root.join(DIR)).map_err(|e| format!("{DIR}: {e}"))?;
    for f in dir.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if !known.contains(&name) {
            problems.push(format!("{DIR}/{name}: no chapter of {FILE} has this file"));
        }
    }
    if !problems.is_empty() {
        return Err(format!("documentation:\n  {}", problems.join("\n  ")));
    }
    Ok(Docs {
        bench_max_age_hours: file.bench_max_age_hours,
        chapters,
        books: papers::bibliography(root)?,
    })
}

/// The counts a chapter may draw on beside those of the paper.
pub fn counts(reg: &Registry) -> [(&'static str, usize); 2] {
    let settle = gf_model::time::HEALTH_SETTLE / gf_model::time::HOUR;
    [
        ("health_settle_hours", settle as usize),
        ("bench_max_age_hours", reg.docs.bench_max_age_hours),
    ]
}

/// The tokens a chapter has beside those of the paper, written out; none of them is a link.
pub fn token(reg: &Registry, kind: &str, arg: &str, form: As, lang: &str) -> Option<String> {
    let ui = |k: &str| reg.ui(lang, k);
    match (kind, arg) {
        ("status", "proposed" | "simulated" | "implemented") => Some(status_label(reg, lang, arg)),
        ("commands", "benches") => Some(METHODS.map(|m| m.command()).join("\n")),
        ("table", "benches") if form == As::Words => Some(String::new()),
        ("table", "benches") => {
            let rows = METHODS.iter().map(|m| {
                let budgets = m.budgets.iter().map(|(c, ms)| format!("`{c}` {ms} ms"));
                let budgets: Vec<String> = budgets.collect();
                let name = ui(&format!("bench_{}", m.id));
                vec![name, m.runs.to_string(), budgets.join(", ")]
            });
            let head = ["tab_bench", "tab_samples", "tab_budget"].map(ui);
            Some(table(&head, rows.collect()))
        }
        _ => None,
    }
}

/// Where a link to a chapter or to a page of the wiki leads.
pub fn target(ctx: &Ctx, kind: &str, id: &str, lang: &str) -> Option<String> {
    let reg = ctx.reg;
    match kind {
        "chapter" => {
            let c = reg.docs.chapters.iter().find(|c| c.id() == id)?;
            Some(page_link(Kind::Chapter, lang, Some(c.slug(lang))))
        }
        "wiki" => {
            let there = ctx.exists(&format!("docs/wiki/{id}.md"));
            there.then(|| format!("{}/wiki/{id}", reg.site.repo))
        }
        _ => None,
    }
}

/// The benchmarks of the workspace (`crates/*/benches/*.rs`) against `gf_bench::METHODS`, both ways.
fn benches(root: &Path) -> Vec<String> {
    let mut there = BTreeSet::new();
    let list = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten();
    for krate in list(&root.join("crates")) {
        for f in list(&krate.path().join("benches")) {
            let name = f.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".rs") {
                there.insert(format!(
                    "crates/{}/benches/{id}.rs",
                    krate.file_name().to_string_lossy()
                ));
            }
        }
    }
    let known = METHODS.map(|m| format!("crates/{}/benches/{}.rs", m.package, m.id));
    let known = BTreeSet::from(known);
    let unlisted = there.difference(&known);
    let gone = known.difference(&there);
    unlisted
        .map(|f| format!("{f}: a benchmark gf_bench::METHODS does not have, so no page shows it"))
        .chain(gone.map(|f| format!("{f}: gf_bench::METHODS has it and the workspace does not")))
        .collect()
}

/// The sources of a chapter in the order it first cites them.
fn sources(c: &Chapter, lang: &str, books: &Bibliography) -> Vec<Reference> {
    let whole = c.text.get(lang).whole();
    let mut seen = BTreeSet::new();
    papers::tokens_cited(&whole)
        .filter(|key| seen.insert(*key))
        .filter_map(|key| books.reference.iter().find(|r| r.key == key))
        .map(|r| Reference {
            id: r.key.clone(),
            text: format!("{}: {}. {}, {}.", r.authors, r.title, r.venue, r.year),
            url: r.url.clone(),
        })
        .collect()
}

/// The index and every chapter, in both languages; the mechanisms' index leads to it.
pub fn pages(ctx: &mut Ctx, out: &mut Vec<Page>) -> Result<(), String> {
    let reg = ctx.reg;
    let facts = Facts::load(ctx)?;
    for lang in super::LANGS {
        let home = crumb_home(reg, lang);
        let sec = reg.site.sections.get(lang);
        let title = sec.get("documentation").cloned().unwrap_or_default();
        let hub = route(Kind::Documentation, lang, None);
        for (i, c) in reg.docs.chapters.iter().enumerate() {
            let t = c.text.get(lang);
            let refs = sources(c, lang, &reg.docs.books);
            let mut w = Writer::new(ctx, DIR, &refs, &facts, lang);
            let (mut body, mut toc) = (String::new(), Vec::new());
            for (n, s) in t.sections.iter().enumerate() {
                body.push_str(&format!("## {}. {} {{#{}}}\n\n", n + 1, s.title, s.id));
                body.push_str(&w.expand(&s.body, As::Markdown)?);
                body.push_str("\n\n");
                toc.push(json!({"id": s.id, "n": n + 1, "title": s.title}));
            }
            let summary = w.expand(plain(&t.summary)?, As::Words)?;
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("chapter"));
            extra.insert("id".into(), json!(c.id()));
            extra.insert("shows".into(), json!(c.meta.shows));
            extra.insert("abstract".into(), json!(summary));
            extra.insert("toc".into(), json!(toc));
            extra.insert("depth".into(), w.depth("paper", &t.whole())?);
            let listed = refs
                .iter()
                .map(|r| json!({"id": r.id, "text": r.text, "url": r.url}));
            extra.insert("references".into(), listed.collect());
            if c.meta.shows == "figure" {
                let graph = super::graph_src(&w.ctx.sims[REFERENCE], lang);
                extra.insert("graph_src".into(), json!(graph));
            } else {
                let name = |id: &str| reg.ui(lang, &format!("bench_{id}"));
                let all = METHODS
                    .iter()
                    .map(|m| json!({"id": m.id, "name": name(m.id)}));
                extra.insert("benches".into(), all.collect());
                // The tables come with the report, after the page is written.
                extra.insert("tables".into(), json!(true));
            }
            let rest = reg.docs.chapters.iter().filter(|o| o.id() != c.id());
            extra.insert("others".into(), rest.map(|o| o.link(lang)).collect());
            out.push(Page {
                kind: Kind::Chapter,
                lang: lang.into(),
                path: c.path(lang),
                alt: c.path(other(lang)),
                title: t.title.clone(),
                description: c.description(lang).into(),
                template: "gf/paper.html",
                weight: Some(i as i64 + 1),
                crumbs: vec![home.clone(), (title.clone(), hub.clone())],
                social: social("chapter", c.id(), lang, t.title.clone()),
                extra,
                masthead: None,
                body: format!("{}\n", body.trim_end()),
            });
        }
        let items = reg.docs.chapters.iter().map(|c| c.link(lang)).collect();
        let mut index = list_page(reg, lang, Kind::Documentation, "documentation", items, home);
        let paper = reg.about.paper.get(lang);
        let arch = route(Kind::Architecture, lang, None);
        let more = json!([
            {"title": paper.title, "description": paper.description, "path": route(Kind::Paper, lang, None)},
            {"title": sec.get("architecture"), "description": sec.get("architecture_desc"), "path": arch},
        ]);
        index.extra.insert("more".into(), more);
        let words = json!(reg.ui(lang, "docs_more"));
        index.extra.insert("more_title".into(), words);
        let here = json!({"title": index.title, "description": index.description, "path": hub});
        let from = out.iter_mut().find(|p| p.path == arch);
        if let Some(Value::Array(more)) = from.and_then(|p| p.extra.get_mut("more")) {
            more.push(here);
        }
        out.push(index);
    }
    Ok(())
}

/// The anchor GitHub gives a heading.
fn anchor(title: &str) -> String {
    let kept = title.to_lowercase().replace(' ', "-");
    let word = |c: &char| c.is_alphanumeric() || "-_".contains(*c);
    kept.chars().filter(word).collect()
}

/// The wiki pages the chapters took over: each section by its first paragraph, with a link to the
/// rest, under the headings the page had.
pub fn wiki(ctx: &mut Ctx) -> Result<BTreeMap<String, String>, String> {
    let reg = ctx.reg;
    let facts = Facts::load(ctx)?;
    let site = reg.site.base_url.trim_end_matches('/');
    let mut out = BTreeMap::new();
    for c in &reg.docs.chapters {
        let Some(name) = &c.meta.wiki else { continue };
        let t = c.text.get("en");
        let refs = sources(c, "en", &reg.docs.books);
        let mut w = Writer::new(ctx, DIR, &refs, &facts, "en");
        let mut words = |text: &str| {
            let said = w.expand(text, As::Words)?;
            Ok::<_, String>(said.replace(" .", ".").replace(" ,", ","))
        };
        let (en, cs) = (
            format!("{site}/{}", c.path("en")),
            format!("{site}/{}", c.path("cs")),
        );
        let mut page = format!(
            "# {}\n\n<!-- Written by cargo xtask gen from {DIR}/{}.en.md: edit the chapter. -->\n\n{}\n\n\
             > This page is a summary. The whole chapter, with its tables, runs and sources:\n\
             > [in English]({en}) · [česky]({cs})\n",
            t.title,
            c.id(),
            words(&t.summary)?
        );
        for s in &t.sections {
            let first = words(opening(&s.body))?;
            page.push_str(&format!("\n## {}\n\n{first}\n\n", s.title));
            page.push_str(&format!("[Read the section]({en}#{})\n", s.id));
        }
        page.push_str(&format!(
            "\n## References\n\nThe chapter lists [its sources]({en}#references).\n"
        ));
        let whole = t.whole();
        let near: BTreeSet<&str> = tokens(&whole)
            .into_iter()
            .filter_map(|x| x.strip_prefix("wiki:"))
            .collect();
        let near: Vec<String> = near
            .iter()
            .map(|n| format!("[[{}]]", n.replace('-', " ")))
            .collect();
        page.push_str(&format!("\n## Related\n\n{}\n", near.join(" · ")));
        let kept: BTreeSet<String> = page
            .lines()
            .filter_map(|l| l.strip_prefix("## "))
            .map(anchor)
            .collect();
        if let Some(a) = c.meta.wiki_anchors.iter().find(|a| !kept.contains(*a)) {
            return Err(format!("{FILE}: docs/wiki/{name}.md loses its anchor #{a}"));
        }
        out.insert(format!("docs/wiki/{name}.md"), page);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{assemble, Registry};
    use super::*;
    use crate::util::broken;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    const TEXT: &str = "# T\n\nOne claim.\n\n## First {#first}\n\nA sentence with `a_name` {{ref:x}}.\n\n```sh\n## no heading\n```\n\n<!-- figure -->\n\n## Limits {#limits}\n\nNone {{n:rules}}.\n";

    #[test]
    fn a_text_is_taken_apart_by_its_headings_and_not_by_its_code() {
        let t = parse(TEXT).unwrap();
        assert_eq!((t.title.as_str(), t.summary.as_str()), ("T", "One claim."));
        assert_eq!(t.ids(), ["first", "limits"]);
        assert!(t.sections[0].body.contains("## no heading"));
        assert_eq!(
            opening(&t.sections[0].body),
            "A sentence with `a_name` {{ref:x}}."
        );
        assert_eq!(tokens(&t.whole()), ["n:rules", "ref:x"]);
        assert_eq!(t.problems("<!-- figure -->"), [""; 0]);
        assert!(parse("No title").unwrap_err().contains("'# '"));
        assert!(parse("# T\n\n## Bare\n").unwrap_err().contains("{#id}"));
    }

    #[test]
    fn a_text_without_its_parts_is_refused() {
        let said = |from: &str, to: &str| {
            let t = parse(&TEXT.replace(from, to)).unwrap();
            t.problems("<!-- figure -->").join("; ")
        };
        assert!(said("One claim.", "").contains("abstract"));
        assert!(said("One claim.", "One.\n\nTwo.").contains("abstract"));
        assert!(said("{#limits}", "{#first}").contains("one id"));
        assert!(said("{#limits}", "{#end}").contains("last section"));
        assert!(said("A sentence", "| a").contains("first does not open"));
        assert!(said("<!-- figure -->", "").contains("figure"));
    }

    #[test]
    fn two_languages_that_say_different_things_are_refused() {
        let en = parse(TEXT).unwrap();
        let said = |from: &str, to: &str| {
            let cs = parse(&TEXT.replace(from, to)).unwrap();
            differences(&cs, &en).join("; ")
        };
        assert_eq!(said("A sentence with", "Věta, ve které je"), "");
        assert!(said("{#first}", "{#other}").contains("sections"));
        assert!(said(" {{ref:x}}", "").contains("tokens"));
        assert!(said("`a_name`", "a name").contains("names `a_name`"));
    }

    #[test]
    fn a_chapter_that_lacks_one_language_is_refused() {
        let refused = |name: &str, change: &dyn Fn(&Path)| {
            let root = broken(name, "docs");
            change(&root.join(DIR));
            let said = load(&root).err().unwrap();
            std::fs::remove_dir_all(root).unwrap();
            said
        };
        let gone = refused("docs-cs", &|d| {
            std::fs::remove_file(d.join("benchmarks.cs.md")).unwrap()
        });
        assert!(gone.contains("benchmarks.cs.md: missing"), "{gone}");
        assert!(gone.contains("only in both languages"), "{gone}");
        let more = refused("docs-more", &|d| {
            std::fs::write(d.join("draft.en.md"), "# D\n").unwrap()
        });
        assert!(more.contains("draft.en.md: no chapter"), "{more}");
        let limits = refused("docs-limits", &|d| {
            let f = d.join("benchmarks.en.md");
            let t = std::fs::read_to_string(&f).unwrap();
            std::fs::write(f, t.replace("{#limits}", "{#end}")).unwrap()
        });
        assert!(limits.contains("last section"), "{limits}");
        assert!(limits.contains("sections of the two"), "{limits}");
        let none = refused("docs-none", &|d| std::fs::remove_dir_all(d).unwrap());
        assert!(none.starts_with(DIR), "{none}");
    }

    #[test]
    fn a_benchmark_the_page_does_not_know_is_refused() {
        assert_eq!(benches(&root()), [""; 0]);
        let root = broken("docs-benches", "crates");
        let dir = root.join("crates/gf-wasm/benches");
        std::fs::rename(dir.join("operations.rs"), dir.join("new.rs")).unwrap();
        let said = load(&root).err().unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            said.contains("gf-wasm/benches/new.rs: a benchmark"),
            "{said}"
        );
        assert!(
            said.contains("operations.rs: gf_bench::METHODS has it"),
            "{said}"
        );
    }

    #[test]
    fn the_register_is_judged_too() {
        let root = broken("docs-register", "registry");
        let f = root.join(FILE);
        let t = std::fs::read_to_string(&f).unwrap();
        let twice = &t[t.rfind("[[chapter]]").unwrap()..];
        let t = t
            .replace("documentation/v1", "documentation/v0")
            .replace("shows = \"figure\"", "shows = \"film\"");
        std::fs::write(&f, format!("{t}\n{twice}")).unwrap();
        let said = load(&root).err().unwrap();
        std::fs::remove_dir_all(root).unwrap();
        for why in [
            "documentation/v0",
            "shows 'film'",
            "stands twice",
            "<!-- film -->",
        ] {
            assert!(said.contains(why), "{why}: {said}");
        }
    }

    #[test]
    fn every_chapter_has_its_two_pages_and_the_index_leads_to_them() {
        let root = root();
        let reg = Registry::load(&root).unwrap();
        let (_, pages) = assemble(&root, &reg).unwrap();
        for lang in super::super::LANGS {
            let at = |path: &str| pages.iter().find(|p| p.path == path).unwrap();
            let index = at(&route(Kind::Documentation, lang, None));
            let listed = index.extra["items"].as_array().unwrap();
            assert_eq!(listed.len(), reg.docs.chapters.len());
            let arch = at(&route(Kind::Architecture, lang, None));
            assert!(json!(arch.extra["more"]).to_string().contains(&index.path));
            for c in &reg.docs.chapters {
                let p = at(&c.path(lang));
                assert_eq!(at(&p.alt).alt, p.path);
                let all = format!("{}{}", p.body, Value::Object(p.extra.clone()));
                assert!(
                    !all.contains("{{") && !all.contains("[[missing"),
                    "{}",
                    p.path
                );
                assert_eq!(p.body.matches(&c.marker()).count(), 1);
                let toc = p.extra["toc"].as_array().unwrap();
                assert_eq!(toc.len(), c.text.get(lang).sections.len());
            }
            let cycle = at(&reg.docs.chapters[0].path(lang));
            assert_eq!(cycle.extra["references"].as_array().unwrap().len(), 3);
            assert!(cycle.extra["graph_src"].is_string());
        }
    }

    #[test]
    fn the_wiki_page_keeps_its_anchors_and_leads_to_the_chapter() {
        let root = root();
        let mut reg = Registry::load(&root).unwrap();
        let made = |reg: &Registry| {
            let (mut ctx, _) = assemble(&root, reg).unwrap();
            wiki(&mut ctx)
        };
        let pages = made(&reg).unwrap();
        let page = &pages["docs/wiki/Cycle-Evaluation.md"];
        assert!(page.contains("(https://ifever.dev/en/documentation/cycle-evaluation/#the-window)"));
        assert!(page.contains("/dokumentace/vyhodnoceni-cyklu/"));
        assert!(page.contains("[[Evidence and Trust]]"));
        assert!(!page.contains("{{") && !page.contains(" ."), "{page}");
        let first = &mut reg.docs.chapters[0].meta;
        first.wiki_anchors.push("gone".into());
        assert!(made(&reg).unwrap_err().contains("#gone"));
        assert_eq!(anchor("Kdy je `to`, co?"), "kdy-je-to-co");
    }
}
