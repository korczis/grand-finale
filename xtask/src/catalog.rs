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
    /// Each entry is someone of the guide with an editorial photograph of their own (its `photo`,
    /// a ready asset of registry/images/manifest.toml that shows `<kind>-<id>`), shown on the list,
    /// in the head of its page and on its social card, and a drawn person
    /// (`crate::portrait::persona`, by entry id) for the group on the cards of the pages that link
    /// to it.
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
    /// The id of its photograph in registry/images/manifest.toml, for an entry of a kind with
    /// portraits; any other entry names none.
    #[serde(default)]
    photo: Option<String>,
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
    let photos = photos::Photos::read(ctx.root);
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
        probs.extend(photo_problems(&at, kf, &photos));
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

/// A card for an entry, as list items and link lists show it: a person of the guide with the
/// card crop of their photograph.
fn card(k: &KindDef, e: &Entry, lang: &str, people: &People) -> Value {
    let t = e.text(lang);
    let mut v = json!({"id": e.id, "title": t.title, "description": t.description, "path": entry_route(k, e, lang)});
    if let Some(p) = people.get(&entity(k, e)) {
        v["image"] = json!(p.file("card"));
    }
    v
}

/// What is wrong with the photographs of one kind: a person of the guide without a ready
/// photograph of themselves, or an entry of a kind without portraits that names one anyway.
fn photo_problems(at: &str, kf: &KindFile, photos: &Result<photos::Photos, String>) -> Vec<String> {
    let k = &kf.kind;
    if !k.portraits {
        let named = kf.entry.iter().filter(|e| e.photo.is_some());
        return named
            .map(|e| {
                format!(
                    "{at}: entry '{}' names a photo, but the kind has no portraits",
                    e.id
                )
            })
            .collect();
    }
    let photos = match photos {
        Ok(p) => p,
        Err(why) => return vec![format!("{at}: {why}")],
    };
    let refused = |e: &Entry| match &e.photo {
        None => Some(format!(
            "{at}: entry '{}' has no photo (an asset of {} that shows {})",
            e.id,
            photos::MANIFEST,
            entity(k, e)
        )),
        Some(id) => (photos.person(id, &entity(k, e)).err())
            .map(|why| format!("{at}: entry '{}': {why}", e.id)),
    };
    kf.entry.iter().filter_map(refused).collect()
}

/// What a photograph of the image manifest shows when it shows an entry: `<kind>-<id>`.
fn entity(k: &KindDef, e: &Entry) -> String {
    format!("{}-{}", k.key, e.id)
}

/// The photograph of every person of the guide, by the entity it shows. A person whose photograph
/// is missing or not ready is left out here and refused by `check`, so no page is written.
type People = BTreeMap<String, photos::Photo>;

fn people_photos(root: &Path, cat: &Catalog) -> People {
    let Ok(photos) = photos::Photos::read(root) else {
        return People::new();
    };
    let kinds = cat.kinds.iter().filter(|k| k.kind.portraits);
    kinds
        .flat_map(|kf| kf.entry.iter().map(move |e| (&kf.kind, e)))
        .filter_map(|(k, e)| {
            let id = e.photo.as_deref()?;
            Some((entity(k, e), photos.person(id, &entity(k, e)).ok()?))
        })
        .collect()
}

/// The social crop of every person's photograph, by entry id: the card of a page whose front
/// person is someone of the guide shows them (xtask/src/site.rs `cards`).
pub fn photographs(root: &Path, reg: &Registry) -> BTreeMap<String, String> {
    let people = people_photos(root, &reg.catalog);
    let kinds = reg.catalog.kinds.iter().filter(|k| k.kind.portraits);
    kinds
        .flat_map(|kf| kf.entry.iter().map(move |e| (&kf.kind, e)))
        .filter_map(|(k, e)| {
            let p = people.get(&entity(k, e))?;
            Some((e.id.clone(), p.file("social").to_string()))
        })
        .collect()
}

/// A person of the guide (an entry of a kind with portraits), whose page shows their photograph
/// in its head.
struct Person<'a>(&'a photos::Photo);

impl Masthead for Person<'_> {
    fn masthead(&self) -> Picture {
        Picture::new(self.0.file("detail").to_string(), None, Focus::Center, true)
    }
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
    let people = people_photos(ctx.root, cat);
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
                            .map(|e| card(&kf.kind, e, lang, &people))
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
    let people = people_photos(ctx.root, cat);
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
            let items: Vec<Value> = kf.entry.iter().map(|e| card(k, e, lang, &people)).collect();
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("catalog"));
            extra.insert("catalog_key".into(), json!(k.key));
            extra.insert("lead".into(), json!(kt.lead));
            // The list says once that its people are invented and photographed by AI.
            if k.portraits {
                extra.insert("photographs".into(), json!(true));
            }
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
                        .map(|x| card(&other_kind.kind, x, lang, &people))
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
                let photo = people.get(&entity(k, e));
                if let Some(p) = photo {
                    extra.insert("portrait".into(), json!(p.file("detail")));
                    extra.insert("photo_caption".into(), json!(p.caption(lang)));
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
                    extra.insert("prev".into(), card(k, prev, lang, &people));
                    extra.insert("next".into(), card(k, next, lang, &people));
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
                    masthead: photo.map(|p| Person(p).masthead()),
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

/// The editorial photographs as the generator reads them (registry/images/manifest.toml, I0401).
/// scripts/images.mjs builds every served file from its master and checks the manifest; the
/// generator only finds the file each slot serves, and refuses a photograph that is missing, not
/// ready, of someone else, without a caption or short of a slot.
mod photos {
    use serde::Deserialize;
    use std::collections::BTreeMap;
    use std::path::Path;

    /// The manifest, relative to the repository root.
    pub const MANIFEST: &str = "registry/images/manifest.toml";
    /// Where a person of the guide is shown: the list's card, the head of their page and their
    /// social card (the slots of registry/images/style.toml).
    pub const SLOTS: [&str; 3] = ["card", "detail", "social"];

    #[derive(Deserialize)]
    struct Manifest {
        #[serde(default)]
        asset: Vec<Asset>,
    }

    #[derive(Deserialize)]
    struct Asset {
        asset_id: String,
        entities: Vec<String>,
        status: String,
        caption: Option<Text>,
        #[serde(default)]
        variant: Vec<Variant>,
    }

    #[derive(Deserialize)]
    struct Text {
        cs: String,
        en: String,
    }

    #[derive(Deserialize)]
    struct Variant {
        slot: String,
        screen: String,
        path: String,
        width: u32,
    }

    /// A photograph as a page shows it: the widest file of each slot for any screen, under
    /// site/static, and its caption, which says the scene is invented and the picture made by AI.
    #[derive(Debug, PartialEq)]
    pub struct Photo {
        files: BTreeMap<&'static str, String>,
        caption: [String; 2],
    }

    impl Photo {
        /// The file of one of [`SLOTS`]; `Photos::person` has found every one.
        pub fn file(&self, slot: &str) -> &str {
            &self.files[slot]
        }

        pub fn caption(&self, lang: &str) -> &str {
            &self.caption[usize::from(lang != "cs")]
        }
    }

    /// Every asset of the manifest, by id.
    pub struct Photos(BTreeMap<String, Asset>);

    impl Photos {
        pub fn read(root: &Path) -> Result<Photos, String> {
            let text = std::fs::read_to_string(root.join(MANIFEST))
                .map_err(|e| format!("{MANIFEST}: {e}"))?;
            Photos::parse(&text)
        }

        pub fn parse(text: &str) -> Result<Photos, String> {
            let m: Manifest = toml::from_str(text).map_err(|e| format!("{MANIFEST}: {e}"))?;
            Ok(Photos(
                m.asset
                    .into_iter()
                    .map(|a| (a.asset_id.clone(), a))
                    .collect(),
            ))
        }

        /// The photograph `id`, which must be ready, show `entity`, carry a caption and serve
        /// every one of [`SLOTS`] from under site/static.
        pub fn person(&self, id: &str, entity: &str) -> Result<Photo, String> {
            let a = self
                .0
                .get(id)
                .ok_or_else(|| format!("photograph '{id}' is not in {MANIFEST}"))?;
            if a.status != "ready" {
                return Err(format!(
                    "photograph '{id}' is {}, and a page shows only a ready one",
                    a.status
                ));
            }
            if !a.entities.iter().any(|e| e == entity) {
                return Err(format!(
                    "photograph '{id}' shows {}, not {entity}",
                    a.entities.join(", ")
                ));
            }
            let c = a
                .caption
                .as_ref()
                .ok_or_else(|| format!("photograph '{id}' has no caption"))?;
            let mut files = BTreeMap::new();
            for slot in SLOTS {
                let v = a
                    .variant
                    .iter()
                    .filter(|v| v.slot == slot && v.screen == "any")
                    .max_by_key(|v| v.width)
                    .ok_or_else(|| format!("photograph '{id}' has no {slot} variant"))?;
                let file = v.path.strip_prefix("site/static/").ok_or_else(|| {
                    format!("photograph '{id}': {} is not under site/static", v.path)
                })?;
                files.insert(slot, file.to_string());
            }
            Ok(Photo {
                files,
                caption: [c.cs.clone(), c.en.clone()],
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::refusals::refused;
    use super::*;

    /// The catalogue's own checks, each on the flaw it is there for.
    #[test]
    fn a_flaw_of_the_catalogue_is_refused() {
        refused(&[("registry/catalog: no kind is declared", |r| {
            r.catalog.kinds.clear()
        })]);
        refused(&[("': covers names no kind 'nothing'", |r| {
            r.catalog.kinds[0].kind.covers = vec!["nothing".into()]
        })]);
        refused(&[
            (": the key is taken", |r| {
                r.catalog.kinds[1].kind.key = "rules".into()
            }),
            ("(en) is taken", |r| {
                r.catalog.kinds[1].kind.en.slug = r.catalog.kinds[0].kind.en.slug.clone()
            }),
            (": cs description is 5 characters\n", |r| {
                r.catalog.kinds[1].kind.cs.description = "short".into()
            }),
            (": en name, singular or lead is empty", |r| {
                r.catalog.kinds[1].kind.en.lead.clear()
            }),
            (": icon must be an SVG path starting with M", |r| {
                r.catalog.kinds[1].kind.icon = "<svg>".into()
            }),
            ("' has no person in xtask/src/portrait.rs", |r| {
                r.catalog.kinds[1].kind.portraits = true
            }),
            (": no entries", |r| {
                r.catalog.kinds.last_mut().unwrap().entry.clear()
            }),
            ("': covers trace, but no entry explains '", |r| {
                r.catalog.kinds.last_mut().unwrap().kind.covers = vec!["trace".into()]
            }),
        ]);
    }

    #[test]
    fn a_flaw_of_a_catalogue_entry_is_refused() {
        refused(&[
            (": duplicate id", |r| {
                let of = &mut r.catalog.kinds[0].entry;
                of[1].id = of[0].id.clone()
            }),
            (": slug '' (cs) is invalid or taken", |r| {
                r.catalog.kinds[0].entry[1].slug_cs.clear()
            }),
            (": cs description is 5 characters, want", |r| {
                r.catalog.kinds[0].entry[1].cs.description = "short".into()
            }),
            (": en title is 66 characters, want at most", |r| {
                r.catalog.kinds[0].entry[1].en.title = "x".repeat(TITLE_MAX + 1)
            }),
            (": en title, lead or body is empty", |r| {
                r.catalog.kinds[0].entry[1].en.body.clear()
            }),
            (": cs needs at least", |r| {
                r.catalog.kinds[0].entry[1].cs.motives.clear()
            }),
            (": cs has an empty list item", |r| {
                r.catalog.kinds[0].entry[1].cs.consequences[0].clear()
            }),
            (": cs and en differ in shape", |_| ()),
            (": links.rules is empty", |r| {
                let links = &mut r.catalog.kinds[0].entry[1].links;
                links.insert("rules".into(), vec![]);
            }),
            (": links.features names 'nothing' twice", |r| {
                let links = &mut r.catalog.kinds[0].entry[1].links;
                links.insert("features".into(), vec!["nothing".into(); 2]);
            }),
            ("names 'nothing', which does not resolve", |_| ()),
            (": links.planets: no such kind", |r| {
                let links = &mut r.catalog.kinds[0].entry[1].links;
                links.insert("planets".into(), vec!["mars".into()]);
            }),
        ]);
    }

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
            photo: None,
            cs: t(),
            en: t(),
        }
    }

    /// A manifest of one ready photograph with every slot, and the ways one can fall short.
    const MANIFEST_TEXT: &str = r#"
[[asset]]
asset_id = "ok"
entities = ["people-x"]
status = "ready"
caption = { cs = "Smyšlená ilustrační scéna.", en = "An invented, illustrative scene." }
variant = [
  { slot = "card", screen = "any", path = "site/static/img/ok-card-480.webp", width = 480 },
  { slot = "card", screen = "any", path = "site/static/img/ok-card-640.webp", width = 640 },
  { slot = "hero", screen = "phone", path = "site/static/img/ok-hero-phone-768.webp", width = 768 },
  { slot = "detail", screen = "phone", path = "site/static/img/ok-detail-phone-900.webp", width = 900 },
  { slot = "detail", screen = "any", path = "site/static/img/ok-detail-768.webp", width = 768 },
  { slot = "social", screen = "any", path = "site/static/img/ok-social-600.webp", width = 600 },
]

[[asset]]
asset_id = "draft"
entities = ["people-x"]
status = "reviewed"

[[asset]]
asset_id = "silent"
entities = ["people-x"]
status = "ready"

[[asset]]
asset_id = "short"
entities = ["people-x"]
status = "ready"
caption = { cs = "c", en = "e" }
variant = [
  { slot = "card", screen = "any", path = "site/static/img/short-card-640.webp", width = 640 },
  { slot = "detail", screen = "any", path = "site/static/img/short-detail-768.webp", width = 768 },
]

[[asset]]
asset_id = "outside"
entities = ["people-x"]
status = "ready"
caption = { cs = "c", en = "e" }
variant = [
  { slot = "card", screen = "any", path = "img/outside-card-640.webp", width = 640 },
]
"#;

    #[test]
    fn a_photograph_serves_the_widest_file_of_each_slot_for_any_screen() {
        let photos = photos::Photos::parse(MANIFEST_TEXT).unwrap();
        let p = photos.person("ok", "people-x").unwrap();
        assert_eq!(p.file("card"), "img/ok-card-640.webp");
        assert_eq!(p.file("detail"), "img/ok-detail-768.webp");
        assert_eq!(p.file("social"), "img/ok-social-600.webp");
        assert_eq!(p.caption("cs"), "Smyšlená ilustrační scéna.");
        assert_eq!(p.caption("en"), "An invented, illustrative scene.");
        assert_eq!(Person(&p).masthead().src, "img/ok-detail-768.webp");
    }

    #[test]
    fn a_photograph_that_is_missing_not_ready_of_someone_else_or_short_is_refused() {
        let photos = photos::Photos::parse(MANIFEST_TEXT).unwrap();
        let why = |id: &str, entity: &str| photos.person(id, entity).unwrap_err();
        assert!(why("none", "people-x").contains("'none' is not in registry/images/manifest.toml"));
        assert!(why("draft", "people-x").contains("is reviewed, and a page shows only a ready one"));
        assert!(why("ok", "people-y").contains("shows people-x, not people-y"));
        assert!(why("silent", "people-x").contains("has no caption"));
        assert!(why("short", "people-x").contains("has no social variant"));
        assert!(why("outside", "people-x")
            .contains("img/outside-card-640.webp is not under site/static"));
        assert!(photos::Photos::parse("asset = 1")
            .err()
            .unwrap()
            .starts_with(photos::MANIFEST));
        let nowhere = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-root");
        assert!(photos::Photos::read(&nowhere).is_err());
    }

    #[test]
    fn every_person_names_a_ready_photograph_of_themselves_and_nobody_else_names_one() {
        let photos = photos::Photos::parse(MANIFEST_TEXT);
        let with = |photo: Option<&str>| Entry {
            photo: photo.map(str::to_string),
            ..entry("x", &[])
        };
        let file = |portraits: bool, e: Vec<Entry>| {
            let mut kind = kind("people");
            kind.portraits = portraits;
            KindFile { kind, entry: e }
        };
        let problems = |kf: &KindFile| photo_problems("at", kf, &photos);
        assert!(problems(&file(true, vec![with(Some("ok"))])).is_empty());
        assert!(problems(&file(false, vec![with(None)])).is_empty());
        assert_eq!(
            problems(&file(false, vec![with(Some("ok"))])),
            ["at: entry 'x' names a photo, but the kind has no portraits"]
        );
        assert_eq!(
            problems(&file(true, vec![with(None)])),
            ["at: entry 'x' has no photo (an asset of registry/images/manifest.toml that shows people-x)"]
        );
        assert_eq!(
            problems(&file(true, vec![with(Some("draft"))])),
            ["at: entry 'x': photograph 'draft' is reviewed, and a page shows only a ready one"]
        );
        let unreadable = Err("no manifest".to_string());
        let kf = file(true, vec![with(Some("ok"))]);
        assert_eq!(photo_problems("at", &kf, &unreadable), ["at: no manifest"]);
    }

    /// The real registry: every person of the guide is shown by their own photograph, on the list,
    /// in the head of their page and on their social card, and every file is there to serve.
    #[test]
    fn every_person_of_the_guide_is_photographed_in_every_slot() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let reg = Registry::load(&root).unwrap();
        let people = people_photos(&root, &reg.catalog);
        let social = photographs(&root, &reg);
        let kinds = reg.catalog.kinds.iter().filter(|k| k.kind.portraits);
        let mut n = 0;
        for kf in kinds {
            for e in &kf.entry {
                let p = &people[&entity(&kf.kind, e)];
                for slot in photos::SLOTS {
                    assert!(
                        root.join("site/static").join(p.file(slot)).is_file(),
                        "{}: {slot}",
                        e.id
                    );
                }
                assert_eq!(social[&e.id], p.file("social"));
                let c = card(&kf.kind, e, "en", &people);
                assert_eq!(c["image"], p.file("card"));
                n += 1;
            }
        }
        assert!(n > 0 && social.len() == n);
        let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-root");
        assert!(people_photos(&none, &reg.catalog).is_empty());
        let plain = &reg
            .catalog
            .kinds
            .iter()
            .find(|k| !k.kind.portraits)
            .unwrap();
        assert!(card(&plain.kind, &plain.entry[0], "en", &people)
            .get("image")
            .is_none());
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

    /// An entry whose rules no run records has nothing to play.
    #[test]
    fn an_entry_no_situation_shows_is_refused() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."));
        let mut reg = Registry::load(root).unwrap();
        let e = &mut reg.catalog.kinds[0].entry[0];
        e.links.clear();
        e.links
            .insert("trace".into(), vec!["never.recorded".into()]);
        let mut ctx = Ctx {
            reg: &reg,
            root,
            sims: BTreeMap::new(),
            problems: vec![],
            paths: BTreeMap::new(),
        };
        assert!(situations(&mut ctx, &reg.catalog.kinds[0].entry[0], "en").is_empty());
        assert!(ctx.problems[0].contains("no situation records any of its trace rules"));
    }

    #[test]
    fn a_kind_that_covers_another_names_what_it_leaves_out() {
        refused(&[("but no entry explains", |r| {
            let other = r.catalog.kinds[1].kind.key.clone();
            r.catalog.kinds[0].kind.covers = vec![other]
        })]);
    }
}
