//! Articles: the long text of a page, one TOML file each in `registry/articles/<family>/<page>.toml`
//! (`grand-finale.article/v1`). `registry/articles/skeletons.toml` declares the families: which
//! pages have an article, its parts, its length and what it must link; nothing here knows a family
//! by name. An article has the parts of its skeleton, a checklist and questions, in both languages.
//! Its links name an entity (`[text](rule:unknown-is-not-silence)`) and are resolved against the
//! pages the site has, and every page an article cites links back. The generator refuses an article
//! that is missing, too short, harder to read than the doctrine allows, thinly linked, different in
//! its two languages, repeated from another page, or that states what its plan does not have. The
//! same numbers go to the browser test as a contract.

use super::stories::{claims, lix, sentences, words, Truth, LIX_MAX};
use super::{route, Ctx, Kind, Page, LANGS};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const DIR: &str = "registry/articles";
const SCHEMA: &str = "grand-finale.article/v1";
/// Where the browser test reads what every page must show (tests/e2e/articles.spec.mjs).
pub const CONTRACT: &str = "tests/e2e/articles.contract.json";
/// Where the shape of every page is stated (scripts/front-matter.mjs holds each page to it).
const PAGE_SCHEMA: &str = "site/front-matter.schema.json";
/// The layout every page with an article extends, and the blocks it fills in.
const LAYOUT: &str = "gf/skeleton.html";
const BLOCKS: [&str; 3] = ["hero", "body", "links"];
/// In how many parts an article names the person its page is about.
const PERSON_PARTS: usize = 3;
const SECTION_MIN_WORDS: usize = 90;
const PARAGRAPH_MAX_WORDS: usize = 120;
const ANSWER_MIN_WORDS: usize = 25;
/// This many words in a row may not stand in two articles, nor in the short story of any page.
const REPEATED_WORDS: usize = 10;
/// How fast a reader reads, in words a minute.
const WORDS_A_MINUTE: usize = 200;
/// Link texts that say nothing about where they lead.
const EMPTY_TEXTS: [&str; 10] = [
    "zde", "tady", "tu", "sem", "odkaz", "here", "link", "this", "more", "více",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Article {
    schema: String,
    /// The folder and the name of its file: the skeleton's id and the page's.
    #[serde(skip)]
    family: String,
    #[serde(skip)]
    id: String,
    cs: Lists,
    en: Lists,
    section: Vec<Section>,
    question: Vec<Question>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lists {
    /// What the reader can do today, one step a line.
    checklist: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    id: String,
    cs: SectionText,
    en: SectionText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionText {
    title: String,
    /// Markdown paragraphs and lists; no headings, images or HTML.
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    cs: Qa,
    en: Qa,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Qa {
    q: String,
    a: String,
}

/// Help, tools and laws outside this site an article or an answer of the FAQ may send a reader to,
/// cited as `out:<id>`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutFile {
    out: Vec<Outside>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Outside {
    id: String,
    url: String,
    /// The day a person last opened it.
    checked: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkeletonFile {
    skeleton: Vec<Skeleton>,
}

/// What an article of one page family is made of; registry/articles/skeletons.toml explains each.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Skeleton {
    id: String,
    pages: Vec<String>,
    cs: Heading,
    en: Heading,
    article: (usize, usize),
    page: usize,
    #[serde(default)]
    own: Vec<String>,
    links: usize,
    kinds: usize,
    checklist: (usize, usize),
    questions: (usize, usize),
    #[serde(default)]
    cites: Vec<String>,
    #[serde(default)]
    within: Vec<String>,
    #[serde(default)]
    runs: Vec<String>,
    person: Option<String>,
    outside: bool,
    section: Vec<Part>,
}

/// What the text is called on its page.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Heading {
    title: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Part {
    id: String,
    /// The question the part answers, for its author.
    asks: String,
}

/// Every article that could be read, and what was wrong with the files that could not.
pub struct Articles {
    skeletons: Vec<Skeleton>,
    all: Vec<Article>,
    outside: Vec<Outside>,
    broken: Vec<String>,
}

fn pick<'a, T>(lang: &str, cs: &'a T, en: &'a T) -> &'a T {
    if lang == "cs" {
        cs
    } else {
        en
    }
}

pub fn load(root: &Path) -> Result<Articles, String> {
    let skeletons = super::load::<SkeletonFile>(root, &format!("{DIR}/skeletons.toml"))?.skeleton;
    let outside = super::load::<OutFile>(root, &format!("{DIR}/outside.toml"))?.out;
    let (mut all, mut broken) = (Vec::new(), Vec::new());
    let mut folders: Vec<_> = std::fs::read_dir(root.join(DIR))
        .map_err(|e| format!("{DIR}: {e}"))?
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    folders.sort_by_key(std::fs::DirEntry::file_name);
    for folder in folders {
        let family = folder.file_name().to_string_lossy().into_owned();
        if !skeletons.iter().any(|s| s.id == family) {
            broken.push(format!("{DIR}/{family}: skeletons.toml has no such family"));
        }
        let mut names: Vec<String> = std::fs::read_dir(folder.path())
            .map_err(|e| format!("{DIR}/{family}: {e}"))?
            .flatten()
            .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".toml")?.to_string()))
            .collect();
        names.sort();
        for id in names {
            match super::load::<Article>(root, &format!("{DIR}/{family}/{id}.toml")) {
                Ok(a) => all.push(Article {
                    family: family.clone(),
                    id,
                    ..a
                }),
                Err(e) => broken.push(e),
            }
        }
    }
    Ok(Articles {
        skeletons,
        all,
        outside,
        broken,
    })
}

/// Every value at a dotted path, through lists: `consequences.text` is the text of each.
fn at_path<'a>(v: &'a Value, path: &str) -> Vec<&'a Value> {
    let mut now = vec![v];
    for key in path.split('.') {
        now = now
            .into_iter()
            .filter_map(|x| x.get(key))
            .flat_map(|x| x.as_array().map_or(vec![x], |a| a.iter().collect()))
            .collect();
    }
    now
}

/// The same paths of a page's front matter, for each of `keys`.
fn relations<'a>(page: &'a Page, keys: &'a [String]) -> impl Iterator<Item = &'a Value> {
    keys.iter().flat_map(|k| {
        let (first, rest) = k.split_once('.').unwrap_or((k, ""));
        let top = page.extra.get(first).into_iter();
        let all = top.flat_map(|x| x.as_array().map_or(vec![x], |a| a.iter().collect()));
        all.flat_map(move |x| {
            if rest.is_empty() {
                vec![x]
            } else {
                at_path(x, rest)
            }
        })
    })
}

/// The page a relation leads to: its `path`, or the text itself, without a fragment or a query.
fn leads_to(v: &Value) -> Option<&str> {
    let path = v.get("path").unwrap_or(v).as_str()?;
    path.split(['#', '?']).next()
}

/// A link in an article: its text and what it names.
#[derive(Debug, PartialEq)]
struct Link {
    text: String,
    to: String,
}

/// Markdown with every link passed through `turn`, which gives what stands in its place.
fn links(body: &str, mut turn: impl FnMut(Link) -> String) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let tail = &rest[open + 1..];
        let link = tail.split_once("](").and_then(|(text, after)| {
            let (to, left) = after.split_once(')')?;
            (!text.contains(['[', '\n'])).then_some((text, to, left))
        });
        match link {
            Some((text, to, left)) => {
                out.push_str(&turn(Link {
                    text: text.into(),
                    to: to.into(),
                }));
                rest = left;
            }
            None => {
                out.push('[');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What a reader reads: link texts without their targets, no emphasis marks and no list marks.
fn plain(body: &str) -> String {
    links(body, |l| l.text)
        .lines()
        .map(|l| {
            let l = l.trim();
            let numbered = l.trim_start_matches(|c: char| c.is_ascii_digit());
            let l = numbered.strip_prefix(". ").unwrap_or(l);
            l.strip_prefix("- ").unwrap_or(l)
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("**", "")
        .trim()
        .to_string()
}

fn targets(body: &str) -> Vec<Link> {
    let mut all = Vec::new();
    links(body, |l| {
        all.push(l);
        String::new()
    });
    all
}

/// Every run of `REPEATED_WORDS` words in a text.
fn runs_of_words(text: &str) -> Vec<String> {
    let w = words(text);
    w.windows(REPEATED_WORDS).map(|x| x.join(" ")).collect()
}

impl Article {
    fn at(&self) -> String {
        format!("{DIR}/{}/{}.toml", self.family, self.id)
    }

    /// Every text of one language that can hold links, in reading order, with the part it is.
    fn texts(&self, lang: &str) -> Vec<(String, &str)> {
        let sections = self
            .section
            .iter()
            .map(|s| (s.id.clone(), pick(lang, &s.cs, &s.en).body.as_str()));
        let list = pick(lang, &self.cs, &self.en).checklist.iter();
        let answers = self.question.iter().enumerate().map(|(i, q)| {
            let answer = pick(lang, &q.cs, &q.en).a.as_str();
            (format!("question {}", i + 1), answer)
        });
        sections
            .chain(list.map(|x| ("checklist".to_string(), x.as_str())))
            .chain(answers)
            .collect()
    }

    /// The whole article in one language, as it reads.
    fn read(&self, lang: &str) -> String {
        let all: Vec<String> = self.texts(lang).iter().map(|(_, t)| plain(t)).collect();
        all.join("\n\n")
    }

    /// What the two languages must have in common: each part with the pages it links.
    fn shape(&self, lang: &str) -> Vec<(String, BTreeSet<String>)> {
        self.texts(lang)
            .iter()
            .map(|(part, t)| (part.clone(), targets(t).into_iter().map(|l| l.to).collect()))
            .collect()
    }

    /// What is wrong with the form of one language: lengths, sections, lists, reading level.
    fn form(&self, lang: &str, k: &Skeleton) -> Vec<String> {
        let mut out = Vec::new();
        let mut no = |p: String| out.push(p);
        let want: Vec<&str> = k.section.iter().map(|s| s.id.as_str()).collect();
        let have: Vec<&str> = self.section.iter().map(|s| s.id.as_str()).collect();
        if have != want {
            no(format!("its sections are {have:?}, not {want:?}"));
        }
        let text = self.read(lang);
        let n = text.chars().count();
        let (least, most) = k.article;
        if !(least..=most).contains(&n) {
            no(format!("reads {n} characters, not {least} to {most}"));
        }
        let hard = lix(&text);
        if hard > LIX_MAX {
            no(format!("reads at LIX {hard:.0}, over {LIX_MAX:.0}"));
        }
        if !text.contains("simul") {
            no("never says that this version only simulates".into());
        }
        let mut titles = BTreeSet::new();
        for s in &self.section {
            let t = pick(lang, &s.cs, &s.en);
            if words(&t.title).len() < 2 || !titles.insert(t.title.to_lowercase()) {
                no(format!(
                    "the title of '{}' is one word or stands twice",
                    s.id
                ));
            }
            let count = words(&plain(&t.body)).len();
            if count < SECTION_MIN_WORDS {
                no(format!(
                    "'{}' has {count} words, under {SECTION_MIN_WORDS}",
                    s.id
                ));
            }
            let blocks: Vec<&str> = t.body.trim().split("\n\n").collect();
            if blocks.len() < 2 {
                no(format!("'{}' is one block of text, not paragraphs", s.id));
            }
            for b in &blocks {
                let long = words(&plain(b)).len();
                let list = b.trim_start().starts_with("- ") || b.trim_start().starts_with("1. ");
                if long > PARAGRAPH_MAX_WORDS && !list {
                    no(format!(
                        "'{}' has a paragraph of {long} words, over {PARAGRAPH_MAX_WORDS}",
                        s.id
                    ));
                }
            }
        }
        for (part, t) in self.texts(lang) {
            let heading = t.lines().any(|l| l.trim_start().starts_with('#'));
            if heading || t.contains('<') || t.contains("![") {
                no(format!("'{part}' holds a heading, an image or HTML"));
            }
        }
        let list = &pick(lang, &self.cs, &self.en).checklist;
        let (least, most) = k.checklist;
        if !(least..=most).contains(&list.len()) {
            let have = list.len();
            no(format!(
                "the checklist has {have} steps, not {least} to {most}"
            ));
        }
        for x in list {
            if sentences(x).is_empty() || words(&plain(x)).len() < 5 {
                no(format!("the checklist step '{x}' says too little"));
            }
        }
        let (least, most) = k.questions;
        if !(least..=most).contains(&self.question.len()) {
            let have = self.question.len();
            no(format!("has {have} questions, not {least} to {most}"));
        }
        for q in &self.question {
            let t = pick(lang, &q.cs, &q.en);
            if !t.q.trim_end().ends_with('?') {
                no(format!("'{}' is not a question", t.q));
            }
            let count = words(&plain(&t.a)).len();
            if count < ANSWER_MIN_WORDS {
                no(format!(
                    "the answer to '{}' has {count} words, under {ANSWER_MIN_WORDS}",
                    t.q
                ));
            }
        }
        out
    }

    /// What is wrong with the links of one language, given the pages (`kind:id`) that exist.
    fn linked(&self, lang: &str, k: &Skeleton, known: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut out = Vec::new();
        let mut no = |p: String| out.push(p);
        let mut seen = BTreeSet::new();
        for (part, t) in self.texts(lang) {
            let all = targets(t);
            let section = self.section.iter().any(|s| s.id == part);
            if section && all.is_empty() {
                no(format!("'{part}' links nothing"));
            }
            for l in all {
                if !known(&l.to) {
                    no(format!("'{part}' links '{}', which is no page", l.to));
                }
                let w = words(&l.text);
                if w.is_empty() || w.len() > 12 || EMPTY_TEXTS.contains(&w.join(" ").as_str()) {
                    no(format!(
                        "'{part}': the link text '{}' does not say where it leads",
                        l.text
                    ));
                }
                if !seen.insert(l.to.clone()) {
                    no(format!("links '{}' twice; once, at its first use", l.to));
                }
            }
        }
        let inside: Vec<&String> = seen.iter().filter(|t| !t.starts_with("out:")).collect();
        let kinds: BTreeSet<&str> = inside.iter().filter_map(|t| t.split(':').next()).collect();
        if inside.len() < k.links || kinds.len() < k.kinds {
            no(format!(
                "links {} pages of {} kinds, under {} of {}",
                inside.len(),
                kinds.len(),
                k.links,
                k.kinds
            ));
        }
        if k.outside && inside.len() == seen.len() {
            no("sends the reader to no help or tool outside this site (out:)".into());
        }
        out
    }
}

/// The name an article gives a page: its kind and id, or `page:<kind>` for a page without one.
fn name_of(page: &Page) -> Option<String> {
    let kind = page.extra.get("kind").and_then(Value::as_str)?;
    let kind = match kind {
        "academy-lesson" => "lesson",
        "entry" => "guide",
        other => other,
    };
    Some(match page.extra.get("id").and_then(Value::as_str) {
        Some(id) => format!("{kind}:{id}"),
        None => format!("page:{kind}"),
    })
}

/// Which skeleton a page has, and what its article is called: the page's id, or its kind when it
/// has none.
fn skeleton<'a>(all: &'a Articles, page: &Page) -> Option<(&'a Skeleton, String)> {
    let kind = page.extra.get("kind")?.as_str()?;
    let k = all
        .skeletons
        .iter()
        .find(|s| s.pages.iter().any(|p| p == kind))?;
    let id = page.extra.get("id").and_then(Value::as_str);
    Some((k, id.unwrap_or(kind).to_string()))
}

impl Articles {
    fn of(&self, page: &Page) -> Option<&Article> {
        let (k, id) = skeleton(self, page)?;
        self.all.iter().find(|a| a.family == k.id && a.id == id)
    }
}

/// Where each thing an article can name is: (language, `kind:id`) to its address and title.
type Places = BTreeMap<(String, String), (String, String)>;

fn places(ctx: &Ctx, pages: &[Page]) -> Places {
    let mut at = Places::new();
    for p in pages {
        if let Some(name) = name_of(p) {
            at.insert((p.lang.clone(), name), (p.path.clone(), p.title.clone()));
        }
    }
    // A topic's page is made last, from what every page links, and the glossary once its terms
    // are linked, so their addresses come from the registry.
    for lang in LANGS {
        for t in &ctx.reg.topics {
            let name = (lang.to_string(), format!("topic:{}", t.id));
            at.insert(name, (t.path(lang), t.get(lang).name.clone()));
        }
        let title = ctx.reg.site.sections.get(lang).get("glossary").cloned();
        let name = (lang.to_string(), "page:glossary".to_string());
        at.entry(name)
            .or_insert((route(Kind::Glossary, lang, None), title.unwrap_or_default()));
    }
    at
}

/// Puts each article on its page. Runs once the pages stand, and again for those made after.
pub fn place(ctx: &Ctx, pages: &mut [Page]) {
    let all = &ctx.reg.articles;
    let at = places(ctx, pages);
    for p in pages
        .iter_mut()
        .filter(|p| !p.extra.contains_key("article"))
    {
        if let (Some(a), Some((k, _))) = (all.of(p), skeleton(all, p)) {
            let mut value = a.page(&p.lang, &ctx.reg.site.base_url, &all.outside, &at);
            value["title"] = json!(pick(&p.lang, &k.cs, &k.en).title);
            p.extra.insert("article".into(), value);
        }
    }
}

/// Leaves what is wrong with the articles, their skeletons and their templates with the context.
pub fn judge(ctx: &mut Ctx, pages: &[Page]) {
    let reg = ctx.reg;
    let all = &reg.articles;
    let mut problems: Vec<String> = all.broken.clone();
    let at = places(ctx, pages);
    for o in &all.outside {
        if !o.url.starts_with("https://") || o.checked.len() != 10 {
            problems.push(format!(
                "{DIR}/outside.toml: '{}' wants https and a day",
                o.id
            ));
        }
        let cited = format!("(out:{})", o.id);
        let used = |a: &Article| a.texts("cs").iter().any(|(_, t)| t.contains(&cited));
        let answers = |q: &super::Faq| q.cs.a.contains(&cited) || q.en.a.contains(&cited);
        if !all.all.iter().any(used) && !reg.site.faq.iter().any(answers) {
            problems.push(format!(
                "{DIR}/outside.toml: no article or answer cites '{}'",
                o.id
            ));
        }
    }
    for k in &all.skeletons {
        for kind in &k.pages {
            let is = |p: &Page| p.extra.get("kind").and_then(Value::as_str) == Some(kind);
            if !pages.iter().any(is) {
                problems.push(format!("{DIR}/skeletons.toml: no page is a '{kind}'"));
            }
        }
        if let Some(s) = k.section.iter().find(|s| !s.asks.ends_with('?')) {
            problems.push(format!(
                "{DIR}/skeletons.toml: '{}' of '{}' asks nothing",
                s.id, k.id
            ));
        }
    }
    problems.extend(laid_out(ctx.root, all, pages));
    let schema = std::fs::read_to_string(ctx.root.join(PAGE_SCHEMA)).unwrap_or_default();
    problems.extend(required_by(&schema, all));
    let mut read: BTreeSet<String> = BTreeSet::new();
    for p in pages {
        let Some((k, id)) = skeleton(all, p) else {
            continue;
        };
        let Some(a) = all.of(p) else {
            problems.push(format!("{DIR}/{}/{id}.toml: the article is missing", k.id));
            continue;
        };
        if read.insert(a.at()) {
            if a.schema != SCHEMA {
                problems.push(format!("{}: the schema is not {SCHEMA}", a.at()));
            }
            let (cs, en) = (a.shape("cs"), a.shape("en"));
            if cs != en {
                let differ = cs.iter().zip(&en).find(|(x, y)| x != y);
                problems.push(format!(
                    "{}: the two languages link different pages: {differ:?}",
                    a.at()
                ));
            }
        }
        let said = judged(ctx, a, k, p, &at);
        problems.extend(said.iter().map(|x| format!("{} ({}): {x}", a.at(), p.lang)));
    }
    for a in all.all.iter().filter(|a| !read.contains(&a.at())) {
        problems.push(format!("{}: there is no such page", a.at()));
    }
    problems.extend(repeated(all, pages));
    problems.into_iter().for_each(|p| ctx.problem(p));
}

/// What is wrong with the article of one page.
fn judged(ctx: &Ctx, a: &Article, k: &Skeleton, p: &Page, at: &Places) -> Vec<String> {
    let all = &ctx.reg.articles;
    let lang = p.lang.as_str();
    let known = |to: &str| match to.strip_prefix("out:") {
        Some(id) => all.outside.iter().any(|o| o.id == id),
        None => at.contains_key(&(lang.to_string(), to.to_string())),
    };
    let mut said = a.form(lang, k);
    said.extend(a.linked(lang, k, &known));
    let text = a.read(lang);
    let own: usize = own(k, p).iter().map(|t| t.chars().count()).sum();
    let whole = own + text.chars().count();
    if whole < k.page {
        said.push(format!(
            "leaves its page with {whole} characters, under {}",
            k.page
        ));
    }
    let runs: BTreeSet<&str> = if k.runs.is_empty() {
        ctx.reg.use_cases.iter().map(|u| u.id.as_str()).collect()
    } else {
        relations(p, &k.runs)
            .filter_map(|v| v.get("id").unwrap_or(v).as_str())
            .collect()
    };
    let may = Truth::any(runs.into_iter().filter_map(|id| {
        let sim = &ctx.sims[&ctx.use_case(id)?.scenario];
        Some(Truth::of(&sim.plan, &sim.scenario_json, &sim.trace.events))
    }));
    said.extend(claims(&text, &may));
    let named: BTreeSet<String> = a.shape(lang).into_iter().flat_map(|(_, t)| t).collect();
    let place = |to: &String| Some(at.get(&(lang.to_string(), to.clone()))?.0.as_str());
    let cited: BTreeSet<&str> = named.iter().filter_map(place).collect();
    if cited.contains(p.path.as_str()) {
        said.push("links its own page".into());
    }
    for path in relations(p, &k.cites).filter_map(leads_to) {
        if !cited.contains(path) {
            said.push(format!("never links '{path}', which its page is about"));
        }
    }
    if !k.within.is_empty() {
        let offered: BTreeSet<&str> = relations(p, &k.within).filter_map(Value::as_str).collect();
        for c in named.iter().filter_map(|t| t.strip_prefix("connector:")) {
            let found = ctx.reg.connectors.iter().find(|x| x.id == c);
            if found.is_some_and(|x| !offered.contains(x.group.as_str())) {
                said.push(format!("links '{c}', of a group its page does not offer"));
            }
        }
    }
    let person = k.person.iter().cloned().collect::<Vec<_>>();
    if let Some(name) = relations(p, &person).find_map(Value::as_str) {
        let told = a.section.iter().filter(|s| {
            let body = &pick(lang, &s.cs, &s.en).body;
            body.contains(stem(name))
        });
        if told.count() < PERSON_PARTS {
            said.push(format!("tells of {name} in under {PERSON_PARTS} sections"));
        }
    }
    said
}

/// The running text a page has besides its article, as it reads.
fn own(k: &Skeleton, p: &Page) -> Vec<String> {
    relations(p, &k.own)
        .filter_map(Value::as_str)
        .map(plain)
        .collect()
}

/// The schema of every page demands an article of exactly the kinds the skeletons name, so a page
/// written around the generator is refused too.
fn required_by(schema: &str, all: &Articles) -> Option<String> {
    let schema: Value = serde_json::from_str(schema).unwrap_or_default();
    let demanded = schema.pointer("/$defs/extra/if/properties/kind/enum");
    let demanded: BTreeSet<&str> = demanded
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let declared = all.skeletons.iter().flat_map(|k| &k.pages);
    let declared: BTreeSet<&str> = declared.map(String::as_str).collect();
    (demanded != declared).then(|| {
        format!("{PAGE_SCHEMA}: demands an article of {demanded:?}, the skeletons of {declared:?}")
    })
}

/// Every page with an article is laid out by one template: it extends `LAYOUT`, fills in its
/// blocks and leaves the breadcrumbs and the article to it.
fn laid_out(root: &Path, all: &Articles, pages: &[Page]) -> Vec<String> {
    let used: BTreeSet<&str> = pages
        .iter()
        .filter(|p| skeleton(all, p).is_some())
        .map(|p| p.template)
        .collect();
    let mut out = Vec::new();
    for t in used {
        let file = format!("site/templates/{t}");
        let text = std::fs::read_to_string(root.join(&file)).unwrap_or_default();
        out.extend(layout(&text).into_iter().map(|p| format!("{file}: {p}")));
    }
    out
}

fn layout(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    if !text.contains(&format!("{{% extends \"{LAYOUT}\" %}}")) {
        out.push(format!(
            "a page with an article extends {LAYOUT} (registry/articles/skeletons.toml)"
        ));
    }
    for b in BLOCKS {
        if !text.contains(&format!("{{% block {b} %}}")) {
            out.push(format!("fills in no block '{b}'"));
        }
    }
    for part in ["crumbs", "article"] {
        if text.contains(&format!("gf/parts/{part}.html")) {
            out.push(format!("includes parts/{part}.html, which {LAYOUT} places"));
        }
    }
    out
}

/// The part of a name that no Czech case changes: "Tomáš" in "Tomáše", "Petr" in "Petře".
fn stem(name: &str) -> &str {
    let end = name.char_indices().next_back().map_or(0, |(i, _)| i);
    let vowel = name.ends_with(['a', 'e', 'i', 'o', 'u', 'á', 'í']);
    if vowel {
        &name[..end]
    } else {
        name
    }
}

/// A run of words that stands in two articles, or in an article and the short text of a page.
fn repeated(all: &Articles, pages: &[Page]) -> Vec<String> {
    let mut out = Vec::new();
    for lang in LANGS {
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for p in pages.iter().filter(|p| p.lang == lang) {
            let Some((k, _)) = skeleton(all, p) else {
                continue;
            };
            for run in own(k, p).iter().flat_map(|t| runs_of_words(t)) {
                seen.insert(run, p.path.clone());
            }
        }
        for a in &all.all {
            let mut mine = BTreeSet::new();
            let mut said = None;
            for (_, t) in a.texts(lang) {
                for run in runs_of_words(&plain(t)) {
                    if said.is_none() {
                        let twice = mine.contains(&run).then(|| a.at());
                        said = seen.get(&run).cloned().or(twice).map(|f| (run.clone(), f));
                    }
                    mine.insert(run);
                }
            }
            if let Some((run, from)) = said {
                out.push(format!("{} ({lang}): '{run}' repeats {from}", a.at()));
            }
            seen.extend(mine.into_iter().map(|r| (r, a.at())));
        }
    }
    out
}

/// An answer with its sources outside this site in place, and the ones nobody declared.
pub fn sourced(all: &Articles, answer: &str) -> (String, usize, Vec<String>) {
    let (mut found, mut unknown) = (0, Vec::new());
    let text = links(answer, |l| {
        let id = l.to.strip_prefix("out:").unwrap_or_default();
        match all.outside.iter().find(|o| o.id == id) {
            Some(o) => {
                found += 1;
                format!("[{}]({})", l.text, o.url)
            }
            None => {
                unknown.push(l.to);
                l.text
            }
        }
    });
    (text, found, unknown)
}

impl Article {
    /// The article as its page prints it: links resolved, with the pages it links as a list.
    fn page(&self, lang: &str, base_url: &str, outside: &[Outside], at: &Places) -> Value {
        let site = base_url.splitn(4, '/').nth(3).unwrap_or_default();
        let mut cited: Vec<Value> = Vec::new();
        let mut out: Vec<String> = Vec::new();
        let mut resolve = |body: &str| {
            links(body.trim(), |l| {
                if let Some(id) = l.to.strip_prefix("out:") {
                    let found = outside.iter().find(|o| o.id == id);
                    let url = found.map_or("", |o| o.url.as_str());
                    out.push(url.to_string());
                    return format!("[{}]({url})", l.text);
                }
                let Some((path, title)) = at.get(&(lang.to_string(), l.to)) else {
                    return l.text;
                };
                cited.push(json!({"path": path, "title": title}));
                format!("[{}](/{site}{path})", l.text)
            })
        };
        let sections: Vec<Value> = self
            .section
            .iter()
            .map(|s| {
                let t = pick(lang, &s.cs, &s.en);
                json!({"id": format!("article-{}", s.id), "title": t.title, "body": resolve(&t.body)})
            })
            .collect();
        let list = &pick(lang, &self.cs, &self.en).checklist;
        let checklist: Vec<String> = list.iter().map(|x| resolve(x)).collect();
        let questions: Vec<Value> = self
            .question
            .iter()
            .map(|q| {
                let t = pick(lang, &q.cs, &q.en);
                json!({"q": t.q, "a": resolve(&t.a)})
            })
            .collect();
        let text = self.read(lang);
        json!({
            "minutes": words(&text).len().div_ceil(WORDS_A_MINUTE),
            "characters": text.chars().count(),
            "sections": sections,
            "checklist": checklist,
            "questions": questions,
            "links": cited,
            "outside": out,
        })
    }
}

/// Every page an article cites links back to it, unless it already lists that page. Runs after
/// the topics are derived: a page is about what it links itself, not about who cites it.
pub fn backlinks(pages: &mut [Page]) {
    for (path, by) in citations(pages) {
        let Some(page) = pages.iter_mut().find(|p| p.path == path) else {
            continue;
        };
        if page.extra.get("id").and_then(Value::as_str).is_none() {
            continue;
        }
        let shown: BTreeSet<String> = page
            .extra
            .iter()
            .filter(|(key, _)| *key != "crumbs" && *key != "tags")
            .filter_map(|(_, v)| v.as_array())
            .flatten()
            .filter_map(|x| Some(x.get("path")?.as_str()?.to_string()))
            .collect();
        let new = by
            .into_iter()
            .filter(|l| l["path"].as_str().is_some_and(|p| !shown.contains(p)));
        let new: Vec<Value> = new.collect();
        if !new.is_empty() {
            page.extra.insert("read_in".into(), json!(new));
        }
    }
}

/// Each cited page with the pages whose articles cite it.
fn citations(pages: &[Page]) -> BTreeMap<String, Vec<Value>> {
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for p in pages {
        let cited = p.extra.get("article").and_then(|a| a["links"].as_array());
        for l in cited.into_iter().flatten() {
            let path = l["path"].as_str().unwrap_or_default().to_string();
            let by = json!({"title": p.title, "path": p.path});
            out.entry(path).or_default().push(by);
        }
    }
    out
}

/// The browser test's contract: what each page must show, so the test is generated from the
/// registry and a new page is tested the moment it exists.
pub fn contract(all: &Articles, pages: &[Page]) -> Value {
    let cases: Vec<Value> = pages
        .iter()
        .filter_map(|p| {
            let a = p.extra.get("article")?;
            let (k, _) = skeleton(all, p)?;
            let heads = |key: &str, field: &str| -> Vec<Value> {
                let items = a[key].as_array().into_iter().flatten();
                items.map(|x| x[field].clone()).collect()
            };
            let links = a["links"].as_array().into_iter().flatten();
            let links: Vec<&Value> = links.map(|l| &l["path"]).collect();
            Some(json!({
                "family": k.id,
                "path": p.path,
                "twin": p.alt,
                "lang": p.lang,
                "ids": heads("sections", "id"),
                "titles": heads("sections", "title"),
                "steps": a["checklist"].as_array().map_or(0, Vec::len),
                "questions": heads("questions", "q"),
                "links": links,
                "outside": a["outside"],
            }))
        })
        .collect();
    let back: Vec<Value> = pages
        .iter()
        .filter_map(|p| {
            let by = p.extra.get("read_in")?.as_array()?;
            let by: Vec<&Value> = by.iter().map(|l| &l["path"]).collect();
            Some(json!({"path": p.path, "by": by}))
        })
        .collect();
    let bar = |k: &Skeleton| {
        let bar = json!({"characters": k.article.0, "links": k.links, "steps": k.checklist.0,
            "questions": k.questions.0, "outside": k.outside});
        (k.id.clone(), bar)
    };
    json!({
        "schema": "grand-finale.article-contract/v1",
        "generated": "cargo xtask gen, from registry/articles/",
        "bar": all.skeletons.iter().map(bar).collect::<serde_json::Map<_, _>>(),
        "pages": cases,
        "backlinks": back,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    /// The real article of the journalists, to break one thing at a time.
    fn sound() -> String {
        std::fs::read_to_string(root().join(DIR).join("audience/journalists.toml")).unwrap()
    }

    fn read(text: &str) -> Article {
        toml::from_str(text).unwrap()
    }

    fn any(_: &str) -> bool {
        true
    }

    fn bar() -> Skeleton {
        load(root()).unwrap().skeletons.swap_remove(0)
    }

    fn refused(a: &Article, what: &str) {
        let mut all = a.form("en", &bar());
        all.extend(a.linked("en", &bar(), &any));
        assert!(all.iter().any(|p| p.contains(what)), "{what}: {all:?}");
    }

    #[test]
    fn the_real_article_is_accepted() {
        let a = read(&sound());
        for lang in LANGS {
            assert_eq!(a.form(lang, &bar()), Vec::<String>::new());
            assert_eq!(a.linked(lang, &bar(), &any), Vec::<String>::new());
        }
        assert_eq!(a.shape("cs"), a.shape("en"));
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let said = toml::from_str::<Article>(&format!("note = \"x\"\n{}", sound()));
        assert!(said.err().unwrap().to_string().contains("unknown field"));
    }

    #[test]
    fn a_thin_or_misshapen_article_is_refused() {
        let mut a = read(&sound());
        a.section[0].en.title = "Why".into();
        a.section[0].en.body = "# Too short, <b>and</b> one block.".into();
        a.section[1].en.body = format!("{}\n\nEnd.", "word ".repeat(PARAGRAPH_MAX_WORDS + 1));
        a.en.checklist = vec!["Do it.".into()];
        a.question.truncate(1);
        a.question[0].en.q = "No question".into();
        a.question[0].en.a = "Short.".into();
        for what in [
            "is one word",
            "under 90",
            "one block",
            "over 120",
            "a heading, an image or HTML",
            "checklist has 1",
            "says too little",
            "has 1 questions",
            "is not a question",
            "under 25",
        ] {
            refused(&a, what);
        }
        a.section.truncate(2);
        refused(&a, "its sections are");
        refused(&a, "characters, not");
    }

    #[test]
    fn hard_words_and_a_missing_simulation_are_refused() {
        let mut a = read(&sound());
        let hard = "extraordinarily complicated considerations notwithstanding ".repeat(20);
        for s in &mut a.section {
            s.en.body = format!("{hard}\n\n{hard}");
        }
        a.en.checklist = vec![hard.clone(); 5];
        for q in &mut a.question {
            q.en.a = hard.clone();
        }
        refused(&a, "LIX");
        refused(&a, "only simulates");
        refused(&a, "links nothing");
        refused(&a, "links 0 pages");
        refused(&a, "outside this site");
    }

    #[test]
    fn a_link_that_leads_nowhere_twice_home_or_says_nothing_is_refused() {
        let mut a = read(&sound());
        let more = "\n\n[here](rule:no-such) [here](rule:no-such)";
        a.section[0].en.body.push_str(more);
        let known = |to: &str| to != "rule:no-such";
        let said = a.linked("en", &bar(), &known).join("\n");
        for what in [
            "which is no page",
            "twice; once",
            "does not say where it leads",
        ] {
            assert!(said.contains(what), "{what}: {said}");
        }
        assert_ne!(a.shape("cs"), a.shape("en"));
    }

    #[test]
    fn links_are_read_and_replaced_and_brackets_stay() {
        let text = "A [b c](rule:x) and [not a link] and [open";
        let link = Link {
            text: "b c".into(),
            to: "rule:x".into(),
        };
        assert_eq!(targets(text), vec![link]);
        assert_eq!(plain(text), "A b c and [not a link] and [open");
        assert_eq!(plain("1. **One**\n2. Two\n- Three"), "One\nTwo\nThree");
    }

    #[test]
    fn a_name_is_found_in_every_czech_case() {
        assert!("Tomášovi".contains(stem("Tomáš")));
        assert!("Petře".starts_with(stem("Petra").trim_end_matches('r')));
        assert_eq!(stem("Petra"), "Petr");
        assert_eq!(stem(""), "");
    }

    #[test]
    fn a_broken_file_and_an_undeclared_family_are_reported_not_fatal() {
        let dir = std::env::temp_dir().join(format!("gf-articles-{}", std::process::id()));
        let at = dir.join(DIR).join("poems");
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(dir.join(DIR).join("outside.toml"), "out = []").unwrap();
        std::fs::write(dir.join(DIR).join("skeletons.toml"), "skeleton = []").unwrap();
        std::fs::write(at.join("bad.toml"), "audience = 1").unwrap();
        std::fs::write(at.join("good.toml"), sound()).unwrap();
        let read = load(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.all[0].at(), "registry/articles/poems/good.toml");
        assert!(
            read.broken[0].contains("no such family"),
            "{:?}",
            read.broken
        );
        assert!(read.broken[1].contains("poems/bad.toml"));
    }

    #[test]
    fn a_page_that_is_not_laid_out_by_the_skeleton_is_refused() {
        let own = "{% extends \"base.html\" %}{% include \"gf/parts/article.html\" %}";
        let said = layout(own).join("\n");
        for what in [
            "extends gf/skeleton.html",
            "no block 'hero'",
            "no block 'links'",
            "includes parts/article.html",
        ] {
            assert!(said.contains(what), "{what}: {said}");
        }
    }

    #[test]
    fn a_dotted_path_goes_through_lists() {
        let v = json!({"a": [{"b": "x"}, {"b": ["y", "z"]}, {}]});
        assert_eq!(at_path(&v, "a.b"), [&json!("x"), &json!("y"), &json!("z")]);
        assert_eq!(leads_to(&json!({"path": "p/?a=1#b"})), Some("p/"));
        assert_eq!(leads_to(&json!("q/#b")), Some("q/"));
        assert_eq!(leads_to(&json!({"title": "x"})), None);
    }

    /// The registry as it is, assembled whole, so that each refusal is proven on the real pages.
    fn problems_with(change: impl FnOnce(&mut Articles)) -> Vec<String> {
        let mut reg = super::super::Registry::load(root()).unwrap();
        change(&mut reg.articles);
        let (ctx, _) = super::super::assemble(root(), &reg).unwrap();
        ctx.problems
    }

    #[test]
    fn the_registry_has_every_article_and_each_is_sound() {
        assert_eq!(problems_with(|_| {}), Vec::<String>::new());
    }

    #[test]
    fn what_the_site_cannot_stand_behind_is_refused() {
        let said = problems_with(|all| {
            all.all.retain(|a| a.id != "researchers");
            let find = |all: &Articles, id: &str| all.all.iter().position(|a| a.id == id).unwrap();
            let i = find(all, "living-alone");
            all.all[i].schema = "other/v1".into();
            let lie =
                "\n\nThe plan waits 11 days and [signs a token](connector:api-token-handover), \
                       says [this page](audience:living-alone).";
            all.all[i].section[0].en.body.push_str(lie);
            let copied = all.all[i].section[2].en.body.clone();
            let j = find(all, "walking-home");
            all.all[j].section[2].en.body = copied;
            for part in [0, 1, 3] {
                let body = &mut all.all[j].section[part].en.body;
                *body = body.replace("Mai", "she");
            }
            let k = find(all, "list-audiences");
            all.all[k].section[1].en.body = "Nothing.\n\nMore nothing.".into();
            let mut stranger = read(&sound());
            (stranger.family, stranger.id) = ("audience".into(), "nobody".into());
            all.all.push(stranger);
            all.outside.push(Outside {
                id: "unused".into(),
                url: "http://example.org".into(),
                checked: "today".into(),
            });
            all.skeletons[0].page = 90_000;
            all.skeletons[1].pages.push("poem".into());
            all.skeletons[1].section[0].asks = "Why.".into();
        })
        .join("\n");
        for what in [
            "audience/researchers.toml: the article is missing",
            "living-alone.toml: the schema is not",
            "says '11 days'",
            "of a group its page does not offer",
            "link different pages",
            "links its own page",
            "repeats registry/articles/audience/living-alone.toml",
            "tells of Mai in under 3 sections",
            "which its page is about",
            "nobody.toml: there is no such page",
            "wants https and a day",
            "no article or answer cites 'unused'",
            "characters, under 90000",
            "no page is a 'poem'",
            "front-matter.schema.json: demands an article of",
            "'why' of 'hub' asks nothing",
        ] {
            assert!(said.contains(what), "{what}:\n{said}");
        }
    }

    #[test]
    fn the_contract_and_the_backlinks_follow_the_articles() {
        let reg = super::super::Registry::load(root()).unwrap();
        let (_, pages) = super::super::assemble(root(), &reg).unwrap();
        let c = contract(&reg.articles, &pages);
        let cases = c["pages"].as_array().unwrap();
        assert_eq!(cases.len(), 2 * reg.articles.all.len());
        for b in c["backlinks"].as_array().unwrap() {
            for by in b["by"].as_array().unwrap() {
                let from = cases.iter().find(|x| x["path"] == *by).unwrap();
                assert!(from["links"].as_array().unwrap().contains(&b["path"]));
            }
        }
    }

    #[test]
    fn a_link_that_leads_nowhere_leaves_its_words() {
        let page = read(&sound()).page("en", "https://example.test/", &[], &Places::new());
        assert_eq!(page["links"], json!([]));
        assert!(!page["sections"].to_string().contains("](/"));
    }
}
