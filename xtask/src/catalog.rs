//! The generic catalogue. Every file under `registry/catalog/` declares one kind (people, actions,
//! feedback, activity, ...) and its entries; this module turns all of them into bilingual pages,
//! list pages, navigation, social cards and links in both directions. Adding a kind is adding a
//! TOML file: no template, route or Rust code per kind.
//!
//! Every entry says why it matters (`motives`) and what follows from it (`consequences`), in both
//! languages with the same number of items. Its `links` name other entries by kind key and id, or
//! the built-in kinds (`academy`, `audiences`, `use_cases`, `features`, `rules`) and the engine's
//! trace rule ids (`trace`); each is checked, and each link is shown on both ends.
//!
//! An entry is also shown happening: its page plays the situations it belongs to, each opened on
//! the step of the engine's trace where the entry's own rule ids were recorded (`situations`).

use super::connectors::CardWriter;
use super::{
    cases, chars, crumb_home, link_lesson, other, social, steps, Ctx, Kind, Page, Qa, Registry,
    DESC_MAX, DESC_MIN, LANGS, SITE_NAME, TITLE_MAX,
};
use crate::portrait::persona;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::masthead::{Focus, Masthead, Picture};
use crate::svg;
use crate::util::Out;

/// The link targets that are not catalogue kinds.
const BUILTIN: [&str; 6] = [
    "academy",
    "audiences",
    "use_cases",
    "features",
    "rules",
    "trace",
];
/// The most situations an entry's page plays.
const MAX_SITUATIONS: usize = 3;
/// The fewest motives and consequences an entry may give.
const MIN_REASONS: usize = 2;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindFile {
    kind: KindDef,
    #[serde(default)]
    entry: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindDef {
    key: String,
    order: i64,
    /// An SVG path (24x24 viewBox) for the sidebar and the social cards.
    icon: String,
    /// Each entry is a person with a portrait of their own (`crate::portrait::persona`, by entry
    /// id), shown on the pages and on the social cards of everything that links to them.
    #[serde(default)]
    portraits: bool,
    /// Targets this kind must explain in full: every id of each (a built-in kind, `trace`, or
    /// another catalogue kind) is linked by at least one entry of this kind.
    #[serde(default)]
    covers: Vec<String>,
    cs: KindText,
    en: KindText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindText {
    name: String,
    singular: String,
    slug: String,
    description: String,
    lead: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    slug_cs: String,
    slug_en: String,
    #[serde(default)]
    links: BTreeMap<String, Vec<String>>,
    cs: EntryText,
    en: EntryText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryText {
    title: String,
    description: String,
    lead: String,
    body: String,
    motives: Vec<String>,
    consequences: Vec<String>,
    #[serde(default)]
    example: String,
    #[serde(default)]
    steps: Vec<String>,
    #[serde(default)]
    faq: Vec<Qa>,
}

impl KindDef {
    fn text(&self, lang: &str) -> &KindText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

impl Entry {
    fn text(&self, lang: &str) -> &EntryText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
    fn slug(&self, lang: &str) -> &str {
        if lang == "cs" {
            &self.slug_cs
        } else {
            &self.slug_en
        }
    }
}

/// Every catalogue kind, in navigation order.
#[derive(Default)]
pub struct Catalog {
    kinds: Vec<KindFile>,
}

impl Catalog {
    pub fn load(root: &Path) -> Result<Self, String> {
        let dir = root.join("registry/catalog");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .map_err(|e| format!("registry/catalog: {e}"))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".toml"))
            .collect();
        names.sort();
        let mut kinds = Vec::new();
        for n in names {
            kinds.push(super::load::<KindFile>(
                root,
                &format!("registry/catalog/{n}"),
            )?);
        }
        kinds.sort_by_key(|k| (k.kind.order, k.kind.key.clone()));
        Ok(Catalog { kinds })
    }

    fn kind(&self, key: &str) -> Option<&KindFile> {
        self.kinds.iter().find(|k| k.kind.key == key)
    }

    /// Navigation keys, names, list routes and icons, for the site configuration.
    pub fn nav(&self, lang: &str) -> Vec<(String, String, String, String)> {
        self.kinds
            .iter()
            .map(|k| {
                let t = k.kind.text(lang);
                (
                    k.kind.key.clone(),
                    t.name.clone(),
                    list_route(&k.kind, lang),
                    k.kind.icon.clone(),
                )
            })
            .collect()
    }

    /// One card per kind for the landing page's list of sections.
    pub fn tiles(&self, lang: &str) -> Vec<Value> {
        let tile = |k: &KindFile| {
            let t = k.kind.text(lang);
            json!({"title": t.name, "description": t.description, "path": list_route(&k.kind, lang)})
        };
        self.kinds.iter().map(tile).collect()
    }
}

fn prefix(lang: &str) -> &'static str {
    if lang == "cs" {
        ""
    } else {
        "en/"
    }
}

fn list_route(k: &KindDef, lang: &str) -> String {
    format!("{}{}/", prefix(lang), k.text(lang).slug)
}

fn entry_route(k: &KindDef, e: &Entry, lang: &str) -> String {
    format!("{}{}/", list_route(k, lang), e.slug(lang))
}

/// The registry checks: unique keys, ids and slugs, resolvable links, both languages complete
/// and parallel, and enough motives and consequences.
pub fn check(ctx: &mut Ctx) {
    let reg = ctx.reg;
    let cat = &reg.catalog;
    let mut probs = Vec::new();
    let mut keys = BTreeSet::new();
    let mut kind_slugs = BTreeSet::new();
    let labels: Vec<&str> = reg.labels.iter().map(|l| l.id.as_str()).collect();
    if cat.kinds.is_empty() {
        probs.push("registry/catalog: no kind is declared".to_string());
    }
    for kf in &cat.kinds {
        let k = &kf.kind;
        let at = format!("catalog kind '{}'", k.key);
        if !keys.insert(k.key.clone()) || BUILTIN.contains(&k.key.as_str()) {
            probs.push(format!("{at}: the key is taken"));
        }
        for lang in LANGS {
            let t = k.text(lang);
            if !kind_slugs.insert(format!("{lang}:{}", t.slug)) {
                probs.push(format!("{at}: slug '{}' ({lang}) is taken", t.slug));
            }
            let n = chars(&t.description);
            if !(DESC_MIN..=DESC_MAX).contains(&n) {
                probs.push(format!("{at}: {lang} description is {n} characters"));
            }
            if t.name.is_empty() || t.singular.is_empty() || t.lead.is_empty() {
                probs.push(format!("{at}: {lang} name, singular or lead is empty"));
            }
        }
        if !k.icon.starts_with('M') || k.icon.contains('"') {
            probs.push(format!("{at}: icon must be an SVG path starting with M"));
        }
        if k.portraits {
            for e in &kf.entry {
                if persona(&e.id).is_err() {
                    probs.push(format!(
                        "{at}: entry '{}' has no person in xtask/src/portrait.rs",
                        e.id
                    ));
                }
            }
        }
        if kf.entry.is_empty() {
            probs.push(format!("{at}: no entries"));
        }
        let mut ids = BTreeSet::new();
        let mut slugs = BTreeSet::new();
        for e in &kf.entry {
            let at = format!("{}/{}", k.key, e.id);
            if !ids.insert(e.id.clone()) {
                probs.push(format!("{at}: duplicate id"));
            }
            for (lang, s) in [("cs", &e.slug_cs), ("en", &e.slug_en)] {
                let ok = !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
                if !ok || !slugs.insert(format!("{lang}:{s}")) {
                    probs.push(format!("{at}: slug '{s}' ({lang}) is invalid or taken"));
                }
            }
            let (cs, en) = (&e.cs, &e.en);
            for (lang, t) in [("cs", cs), ("en", en)] {
                let n = chars(&t.description);
                if !(DESC_MIN..=DESC_MAX).contains(&n) {
                    probs.push(format!(
                        "{at}: {lang} description is {n} characters, want {DESC_MIN}..{DESC_MAX}"
                    ));
                }
                if chars(&t.title) > TITLE_MAX {
                    probs.push(format!(
                        "{at}: {lang} title is {} characters, want at most {TITLE_MAX}",
                        chars(&t.title)
                    ));
                }
                if t.title.is_empty() || t.lead.is_empty() || t.body.trim().is_empty() {
                    probs.push(format!("{at}: {lang} title, lead or body is empty"));
                }
                if t.motives.len() < MIN_REASONS || t.consequences.len() < MIN_REASONS {
                    probs.push(format!(
                        "{at}: {lang} needs at least {MIN_REASONS} motives and {MIN_REASONS} consequences"
                    ));
                }
                if [&t.motives, &t.consequences, &t.steps]
                    .iter()
                    .any(|v| v.iter().any(|s| s.trim().is_empty()))
                {
                    probs.push(format!("{at}: {lang} has an empty list item"));
                }
            }
            if cs.motives.len() != en.motives.len()
                || cs.consequences.len() != en.consequences.len()
                || cs.steps.len() != en.steps.len()
                || cs.faq.len() != en.faq.len()
                || cs.example.is_empty() != en.example.is_empty()
            {
                probs.push(format!("{at}: cs and en differ in shape (motives, consequences, steps, faq or example)"));
            }
            for (target, list) in &e.links {
                if list.is_empty() {
                    probs.push(format!("{at}: links.{target} is empty"));
                }
                let mut seen = BTreeSet::new();
                for id in list {
                    if !seen.insert(id) {
                        probs.push(format!("{at}: links.{target} names '{id}' twice"));
                    }
                    let ok = match target.as_str() {
                        "academy" => reg.academy.lesson.iter().any(|x| &x.id == id),
                        "audiences" => reg.audiences.iter().any(|x| &x.id == id),
                        "use_cases" => reg.use_cases.iter().any(|x| &x.id == id),
                        "features" => reg.features.iter().any(|x| &x.id == id),
                        "rules" => reg.rules.iter().any(|x| &x.id == id),
                        "trace" => labels.contains(&id.as_str()),
                        other => match cat.kind(other) {
                            Some(t) => {
                                t.entry.iter().any(|x| &x.id == id)
                                    && !(other == k.key && id == &e.id)
                            }
                            None => {
                                probs.push(format!("{at}: links.{other}: no such kind"));
                                true
                            }
                        },
                    };
                    if !ok {
                        probs.push(format!(
                            "{at}: links.{target} names '{id}', which does not resolve"
                        ));
                    }
                }
            }
        }
    }
    for kf in &cat.kinds {
        for target in &kf.kind.covers {
            let all: Vec<&str> = match target.as_str() {
                "academy" => reg.academy.lesson.iter().map(|x| x.id.as_str()).collect(),
                "audiences" => reg.audiences.iter().map(|x| x.id.as_str()).collect(),
                "use_cases" => reg.use_cases.iter().map(|x| x.id.as_str()).collect(),
                "features" => reg.features.iter().map(|x| x.id.as_str()).collect(),
                "rules" => reg.rules.iter().map(|x| x.id.as_str()).collect(),
                "trace" => labels.clone(),
                other => match cat.kind(other) {
                    Some(t) => t.entry.iter().map(|x| x.id.as_str()).collect(),
                    None => {
                        probs.push(format!(
                            "catalog kind '{}': covers names no kind '{other}'",
                            kf.kind.key
                        ));
                        continue;
                    }
                },
            };
            let linked: BTreeSet<&str> = kf
                .entry
                .iter()
                .filter_map(|e| e.links.get(target))
                .flatten()
                .map(String::as_str)
                .collect();
            for id in all.into_iter().filter(|id| !linked.contains(id)) {
                probs.push(format!(
                    "catalog kind '{}': covers {target}, but no entry explains '{id}'",
                    kf.kind.key
                ));
            }
        }
    }
    for p in probs {
        ctx.problem(p);
    }
}

/// A card for an entry, as list items and link lists show it.
fn card(k: &KindDef, e: &Entry, lang: &str) -> Value {
    let t = e.text(lang);
    let mut v = json!({"id": e.id, "title": t.title, "description": t.description, "path": entry_route(k, e, lang)});
    if k.portraits {
        v["image"] = json!(portrait_file(&e.id));
    }
    v
}

/// Where a person's portrait goes, under `site/static/`.
fn portrait_file(id: &str) -> String {
    format!("gen/person-{id}.svg")
}

/// A person of the guide (an entry of a kind with portraits), whose page shows them in its head.
struct Person<'a>(&'a Entry);

impl Masthead for Person<'_> {
    fn masthead(&self) -> Picture {
        Picture::new(portrait_file(&self.0.id), None, Focus::Center, true)
    }
}

/// Writes the portrait of every entry of a kind that has portraits.
pub fn write(root: &Path, reg: &Registry, out: &mut Out) -> Result<(), String> {
    for kf in reg.catalog.kinds.iter().filter(|k| k.kind.portraits) {
        for e in &kf.entry {
            let file = format!("site/static/{}", portrait_file(&e.id));
            out.write(root, &file, &svg::portrait(&e.id)?)?;
        }
    }
    Ok(())
}

/// The engine's trace rule ids an entry stands for, nearest first: its own, then those of the
/// entries it links to. The second answers for a role that names none, and for a record a run
/// that happens never holds (a plan refused before it starts).
fn recorded(cat: &Catalog, e: &Entry) -> [BTreeSet<String>; 2] {
    let of = |x: &Entry| x.links.get("trace").cloned().unwrap_or_default();
    [
        of(e).into_iter().collect(),
        linked(cat, e).flat_map(of).collect(),
    ]
}

/// The catalogue entries an entry links to.
fn linked<'a>(cat: &'a Catalog, e: &'a Entry) -> impl Iterator<Item = &'a Entry> {
    e.links.iter().flat_map(move |(target, ids)| {
        cat.kind(target)
            .into_iter()
            .flat_map(move |k| k.entry.iter().filter(move |x| ids.contains(&x.id)))
    })
}

/// The situations an entry's page plays: its own use cases, or those of the entries it links to
/// when it names none. Each opens on the step where one of the entry's rules was recorded; an
/// entry no situation ever shows is refused.
fn situations(ctx: &mut Ctx, e: &Entry, lang: &str) -> Vec<Value> {
    let reg = ctx.reg;
    let mut ids: Vec<&String> = e.links.get("use_cases").into_iter().flatten().collect();
    if ids.is_empty() {
        for id in linked(&reg.catalog, e)
            .filter_map(|x| x.links.get("use_cases"))
            .flatten()
        {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let ids: Vec<String> = ids.into_iter().cloned().collect();
    for rules in recorded(&reg.catalog, e) {
        let out = playing(ctx, &ids, lang, |rule| reg.names(rule, &rules));
        if !out.is_empty() {
            return out;
        }
    }
    ctx.problem(format!(
        "catalogue entry '{}': no situation records any of its trace rules",
        e.id
    ));
    Vec::new()
}

/// The first few of these use cases whose run records a rule that `is` wanted, each opened on its
/// first such moment: what a page's player offers.
pub fn playing(
    ctx: &mut Ctx,
    use_cases: &[String],
    lang: &str,
    is: impl Fn(&str) -> bool,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for id in use_cases {
        let scenario = ctx.use_case(id).expect("checked").scenario.clone();
        let hits = moments(&steps(ctx, &scenario, lang), &is);
        if hits.is_empty() || out.len() == MAX_SITUATIONS {
            continue;
        }
        let mut case = cases::summary(&cases::project(ctx, &scenario, lang), lang);
        case["use_case"] = ctx.link_use_case(id, lang);
        case["start"] = hits[0]["n"].clone();
        case["hits"] = json!(hits);
        out.push(case);
    }
    out
}

/// The steps of a run whose engine rule `is` wanted. A run repeats a step every cycle, so only
/// the first with each label is kept.
fn moments(steps: &[Value], is: impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for s in steps {
        if is(s["engine_rule"].as_str().unwrap_or_default())
            && !out.iter().any(|h| h["label"] == s["label"])
        {
            out.push(json!({"n": s["n"], "label": s["label"], "offset": s["offset"]}));
        }
    }
    out
}

/// Every link of every entry, as (from kind, from id) -> [(to kind, to id)], plus its inverse.
fn graph(cat: &Catalog) -> BTreeMap<(String, String), BTreeSet<(String, String)>> {
    let mut g: BTreeMap<(String, String), BTreeSet<(String, String)>> = BTreeMap::new();
    for kf in &cat.kinds {
        for e in &kf.entry {
            let from = (kf.kind.key.clone(), e.id.clone());
            g.entry(from.clone()).or_default();
            for (target, ids) in &e.links {
                for id in ids {
                    let to = (target.clone(), id.clone());
                    g.entry(from.clone()).or_default().insert(to.clone());
                    if cat.kind(target).is_some() {
                        g.entry(to).or_default().insert(from.clone());
                    }
                }
            }
        }
    }
    g
}

/// Shows every guide entry on the built-in pages it links to (lessons, audiences, use cases,
/// features, rules), grouped by kind in `extra.guide`, so a link from the guide is seen on both ends.
pub fn backlinks(ctx: &Ctx, pages: &mut [Page]) {
    let reg: &Registry = ctx.reg;
    let cat = &reg.catalog;
    for lang in LANGS {
        let targets: Vec<(&str, Vec<(String, String)>)> = vec![
            (
                "academy",
                reg.academy
                    .lesson
                    .iter()
                    .map(|x| (x.id.clone(), path_of(&link_lesson(x, lang))))
                    .collect(),
            ),
            (
                "audiences",
                reg.audiences
                    .iter()
                    .map(|x| (x.id.clone(), path_of(&ctx.link_audience(&x.id, lang))))
                    .collect(),
            ),
            (
                "use_cases",
                reg.use_cases
                    .iter()
                    .map(|x| (x.id.clone(), path_of(&ctx.link_use_case(&x.id, lang))))
                    .collect(),
            ),
            (
                "features",
                reg.features
                    .iter()
                    .map(|x| (x.id.clone(), path_of(&ctx.link_feature(&x.id, lang))))
                    .collect(),
            ),
            (
                "rules",
                reg.rules
                    .iter()
                    .map(|x| (x.id.clone(), path_of(&ctx.link_rule(&x.id, lang))))
                    .collect(),
            ),
        ];
        for (target, ids) in targets {
            for (id, path) in ids {
                let groups: Vec<Value> = cat
                    .kinds
                    .iter()
                    .filter_map(|kf| {
                        let items: Vec<Value> = kf
                            .entry
                            .iter()
                            .filter(|e| e.links.get(target).is_some_and(|l| l.contains(&id)))
                            .map(|e| card(&kf.kind, e, lang))
                            .collect();
                        (!items.is_empty()).then(|| {
                            json!({"key": kf.kind.key, "title": kf.kind.text(lang).name, "items": items})
                        })
                    })
                    .collect();
                if groups.is_empty() {
                    continue;
                }
                if let Some(pg) = pages.iter_mut().find(|p| p.lang == *lang && p.path == path) {
                    pg.extra.insert("guide".into(), json!(groups));
                }
            }
        }
    }
}

fn path_of(link: &Value) -> String {
    link["path"].as_str().unwrap_or_default().to_string()
}

/// The list page of every kind and the page of every entry, in both languages.
pub fn pages(ctx: &mut Ctx) -> Vec<Page> {
    let reg: &Registry = ctx.reg;
    let cat = &reg.catalog;
    let g = graph(cat);
    let sections = |lang: &str| reg.site.sections.get(lang).clone();
    let mut out = Vec::new();
    for lang in LANGS {
        let sec = sections(lang);
        let home = crumb_home(reg, lang);
        let kind_links: Vec<Value> = cat
            .kinds
            .iter()
            .map(|kf| {
                let t = kf.kind.text(lang);
                json!({"key": kf.kind.key, "name": t.name, "path": list_route(&kf.kind, lang),
                       "count": kf.entry.len()})
            })
            .collect();
        for kf in &cat.kinds {
            let k = &kf.kind;
            let kt = k.text(lang);
            let items: Vec<Value> = kf.entry.iter().map(|e| card(k, e, lang)).collect();
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("catalog"));
            extra.insert("catalog_key".into(), json!(k.key));
            extra.insert("lead".into(), json!(kt.lead));
            extra.insert("items".into(), json!(items));
            extra.insert("kinds".into(), json!(kind_links));
            out.push(Page {
                kind: Kind::Catalog,
                lang: lang.into(),
                path: list_route(k, lang),
                alt: list_route(k, other(lang)),
                title: kt.name.clone(),
                description: kt.description.clone(),
                template: "gf/catalog.html",
                weight: None,
                crumbs: vec![home.clone()],
                social: social("page", &k.key, lang, kt.name.clone()),
                extra,
                masthead: None,
                body: String::new(),
            });
            for (i, e) in kf.entry.iter().enumerate() {
                let t = e.text(lang);
                let mut related: Vec<Value> = Vec::new();
                let links = &g[&(k.key.clone(), e.id.clone())];
                let mut trace: Vec<Value> = Vec::new();
                // Catalogue kinds first, in navigation order, then the built-in kinds.
                for other_kind in &cat.kinds {
                    let items: Vec<Value> = links
                        .iter()
                        .filter(|(tk, _)| tk == &other_kind.kind.key)
                        .filter_map(|(_, id)| other_kind.entry.iter().find(|x| &x.id == id))
                        .map(|x| card(&other_kind.kind, x, lang))
                        .collect();
                    if !items.is_empty() {
                        related.push(json!({"key": other_kind.kind.key,
                            "title": other_kind.kind.text(lang).name, "items": items}));
                    }
                }
                for b in ["academy", "audiences", "use_cases", "features", "rules"] {
                    let items: Vec<Value> = links
                        .iter()
                        .filter(|(tk, _)| tk == b)
                        .map(|(_, id)| match b {
                            "academy" => {
                                let l = reg.academy.lesson.iter().find(|l| &l.id == id);
                                link_lesson(l.expect("checked"), lang)
                            }
                            "audiences" => ctx.link_audience(id, lang),
                            "use_cases" => ctx.link_use_case(id, lang),
                            "features" => ctx.link_feature(id, lang),
                            _ => ctx.link_rule(id, lang),
                        })
                        .collect();
                    if !items.is_empty() {
                        related.push(json!({"key": b,
                            "title": sec.get(b).cloned().unwrap_or_default(), "items": items}));
                    }
                }
                for (tk, id) in links {
                    if tk == "trace" {
                        let label = reg.labels.iter().find(|l| &l.id == id).expect("checked");
                        trace.push(json!({"id": id, "label": if lang == "cs" { &label.cs } else { &label.en }}));
                    }
                }
                let cases = situations(ctx, e, lang);
                let faq: Vec<Value> = t.faq.iter().map(|q| json!({"q": q.q, "a": q.a})).collect();
                let mut extra = Map::new();
                extra.insert("kind".into(), json!("entry"));
                extra.insert("id".into(), json!(e.id));
                if k.portraits {
                    extra.insert("portrait".into(), json!(portrait_file(&e.id)));
                }
                extra.insert("graphs".into(), json!(cases::graphs(&cases)));
                extra.insert("cases".into(), json!(cases));
                extra.insert("catalog_key".into(), json!(k.key));
                extra.insert("kind_singular".into(), json!(kt.singular));
                extra.insert("kind_path".into(), json!(list_route(k, lang)));
                extra.insert("lead".into(), json!(t.lead));
                extra.insert("motives".into(), json!(t.motives));
                extra.insert("consequences".into(), json!(t.consequences));
                extra.insert("example".into(), json!(t.example));
                extra.insert("steps".into(), json!(t.steps));
                extra.insert("faq".into(), json!(faq));
                // Reading order within the kind: the previous and next entry, wrapping around.
                let n = kf.entry.len();
                let prev = &kf.entry[(i + n - 1) % n];
                let next = &kf.entry[(i + 1) % n];
                if n > 1 {
                    extra.insert("prev".into(), card(k, prev, lang));
                    extra.insert("next".into(), card(k, next, lang));
                }
                extra.insert("position".into(), json!([i + 1, n]));
                extra.insert("related".into(), json!(related));
                extra.insert("trace".into(), json!(trace));
                out.push(Page {
                    kind: Kind::CatalogEntry,
                    lang: lang.into(),
                    path: entry_route(k, e, lang),
                    alt: entry_route(k, e, other(lang)),
                    title: t.title.clone(),
                    description: t.description.clone(),
                    template: "gf/entry.html",
                    weight: None,
                    crumbs: vec![home.clone(), (kt.name.clone(), list_route(k, lang))],
                    social: social(&k.key, &e.id, lang, t.title.clone()),
                    extra,
                    masthead: k.portraits.then(|| Person(e).masthead()),
                    body: format!("{}\n", t.body.trim()),
                });
            }
        }
    }
    out
}

/// The people of the guide: every portrait, by the entry it belongs to.
pub fn people(reg: &Registry) -> Result<Vec<(String, crate::portrait::Persona)>, String> {
    let kinds = reg.catalog.kinds.iter().filter(|k| k.kind.portraits);
    kinds
        .flat_map(|k| &k.entry)
        .map(|e| Ok((e.id.clone(), persona(&e.id)?)))
        .collect()
}

/// The social cards of every list and entry page. An entry's card shows its own person, else the
/// people it links to, else the audiences it is for.
pub fn cards(reg: &Registry, lang: &str, write: &mut CardWriter) -> Result<(), String> {
    let cat = &reg.catalog;
    let g = graph(cat);
    for kf in &cat.kinds {
        let (key, kt) = (&kf.kind.key, kf.kind.text(lang));
        let page = format!("page-{key}");
        let all: Vec<&str> = if kf.kind.portraits {
            kf.entry.iter().map(|e| e.id.as_str()).collect()
        } else {
            Vec::new()
        };
        write(lang, &page, SITE_NAME, &kt.name, &kt.description, &all)?;
        for e in &kf.entry {
            let t = e.text(lang);
            let links = &g[&(key.clone(), e.id.clone())];
            let portraits = |k: &str| cat.kind(k).is_some_and(|k| k.kind.portraits);
            let mut who: Vec<&str> = if kf.kind.portraits {
                vec![&e.id]
            } else {
                let people = links.iter().filter(|(k, _)| portraits(k));
                people.map(|(_, id)| id.as_str()).collect()
            };
            if who.is_empty() {
                let audiences = links.iter().filter(|(k, _)| k == "audiences");
                who = audiences.map(|(_, id)| id.as_str()).collect();
            }
            let name = format!("{key}-{}", e.id);
            write(lang, &name, &kt.singular, &t.title, &t.description, &who)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(key: &str) -> KindDef {
        let t = |slug: &str| KindText {
            name: "N".into(),
            singular: "S".into(),
            slug: slug.into(),
            description: "d".into(),
            lead: "l".into(),
        };
        KindDef {
            key: key.into(),
            order: 1,
            icon: "M0 0".into(),
            portraits: false,
            covers: vec![],
            cs: t("lide"),
            en: t("people"),
        }
    }

    fn entry(id: &str, links: &[(&str, &[&str])]) -> Entry {
        let t = || EntryText {
            title: id.into(),
            description: "d".into(),
            lead: "l".into(),
            body: "b".into(),
            motives: vec!["m".into(), "m".into()],
            consequences: vec!["c".into(), "c".into()],
            example: String::new(),
            steps: vec![],
            faq: vec![],
        };
        Entry {
            id: id.into(),
            slug_cs: format!("{id}-cs"),
            slug_en: id.into(),
            links: links
                .iter()
                .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
                .collect(),
            cs: t(),
            en: t(),
        }
    }

    #[test]
    fn routes_are_derived_from_the_kind_and_entry_slugs() {
        let k = kind("people");
        let e = entry("friend", &[]);
        assert_eq!(list_route(&k, "cs"), "lide/");
        assert_eq!(list_route(&k, "en"), "en/people/");
        assert_eq!(entry_route(&k, &e, "cs"), "lide/friend-cs/");
        assert_eq!(entry_route(&k, &e, "en"), "en/people/friend/");
    }

    #[test]
    fn links_are_shown_on_both_ends() {
        let cat = Catalog {
            kinds: vec![
                KindFile {
                    kind: kind("people"),
                    entry: vec![entry(
                        "friend",
                        &[("actions", &["attest"]), ("rules", &["quorum-of-friends"])],
                    )],
                },
                KindFile {
                    kind: kind("actions"),
                    entry: vec![entry("attest", &[])],
                },
            ],
        };
        let g = graph(&cat);
        let f = &g[&("people".to_string(), "friend".to_string())];
        assert!(f.contains(&("actions".to_string(), "attest".to_string())));
        assert!(f.contains(&("rules".to_string(), "quorum-of-friends".to_string())));
        let a = &g[&("actions".to_string(), "attest".to_string())];
        assert!(
            a.contains(&("people".to_string(), "friend".to_string())),
            "the inverse is derived"
        );
        assert!(
            !g.contains_key(&("rules".to_string(), "quorum-of-friends".to_string())),
            "built-in kinds get no inverse here"
        );
        assert_eq!(cat.kind("actions").map(|k| k.entry.len()), Some(1));
        assert!(cat.kind("nothing").is_none());
    }

    #[test]
    fn an_entry_is_shown_by_its_own_records_then_by_those_of_its_links() {
        let cat = Catalog {
            kinds: vec![
                KindFile {
                    kind: kind("people"),
                    entry: vec![entry("principal", &[("actions", &["confirm"])])],
                },
                KindFile {
                    kind: kind("actions"),
                    entry: vec![entry("confirm", &[("trace", &["window.confirmed"])])],
                },
            ],
        };
        let of = |k: usize| recorded(&cat, &cat.kinds[k].entry[0]).map(|s| s.len());
        assert_eq!(of(0), [0, 1]);
        assert_eq!(of(1), [1, 0]);
    }

    #[test]
    fn a_step_every_cycle_repeats_is_one_moment() {
        let step = |n: u32, rule: &str, label: &str| json!({"n": n, "engine_rule": rule, "label": label, "offset": "0 h"});
        let run = [
            step(1, "schedule.due", "due"),
            step(2, "window.confirmed", "confirmed"),
            step(3, "schedule.due", "due"),
        ];
        let hits = moments(&run, |r| r == "schedule.due");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["n"], 1);
        assert!(moments(&run, |r| r == "plan.invalid").is_empty());
    }
}
