//! The generic catalogue. Every file under `registry/catalog/` declares one kind (people, actions,
//! feedback, activity, the academy, ...) and its entries; this module turns all of them into
//! bilingual pages, list pages, navigation, social cards and links in both directions. Adding a
//! kind is adding a TOML file: no template, route or Rust code per kind.
//!
//! Every entry says why it matters (`motives`) and what follows from it (`consequences`), in both
//! languages with the same number of items. Its `links` name other entries by kind key and id, or
//! the built-in kinds (`audiences`, `use_cases`, `features`, `rules`) and the engine's trace rule
//! ids (`trace`); each is checked, and each link is shown on both ends.

use super::{
    chars, crumb_home, other, social, Ctx, Kind, Page, Qa, Registry, DESC_MAX, DESC_MIN, LANGS,
    TITLE_MAX,
};
use crate::portrait::{persona, Art};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The link targets that are not catalogue kinds.
const BUILTIN: [&str; 5] = ["audiences", "use_cases", "features", "rules", "trace"];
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
    /// What the social cards show on the right: `icon` (the kind's icon) or `person` (a painted
    /// person per entry id, `crate::portrait::persona`).
    #[serde(default = "icon_card")]
    card: String,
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

    /// Each kind's key and number of entries.
    pub fn counts(&self) -> Vec<(String, usize)> {
        self.kinds
            .iter()
            .map(|k| (k.kind.key.clone(), k.entry.len()))
            .collect()
    }

    /// One tile per kind for the landing page: name, description, icon, count and route.
    pub fn tiles(&self, lang: &str) -> Value {
        json!(self
            .kinds
            .iter()
            .map(|k| {
                let t = k.kind.text(lang);
                json!({"key": k.kind.key, "title": t.name, "description": t.description,
                       "icon": k.kind.icon, "count": k.entry.len(), "path": list_route(&k.kind, lang)})
            })
            .collect::<Vec<_>>())
    }
}

fn icon_card() -> String {
    "icon".into()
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
        if k.card != "icon" && k.card != "person" {
            probs.push(format!("{at}: card must be 'icon' or 'person'"));
        }
        if k.card == "person" {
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
    json!({"id": e.id, "title": t.title, "description": t.description, "path": entry_route(k, e, lang)})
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

/// Shows every guide entry on the built-in pages it links to (audiences, use cases, features,
/// rules), grouped by kind in `extra.guide`, so a link from the guide is seen on both ends.
pub fn backlinks(ctx: &Ctx, pages: &mut [Page]) {
    let reg: &Registry = ctx.reg;
    let cat = &reg.catalog;
    for lang in LANGS {
        let targets: Vec<(&str, Vec<(String, String)>)> = vec![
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
                for b in ["audiences", "use_cases", "features", "rules"] {
                    let items: Vec<Value> = links
                        .iter()
                        .filter(|(tk, _)| tk == b)
                        .map(|(_, id)| match b {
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
                let faq: Vec<Value> = t.faq.iter().map(|q| json!({"q": q.q, "a": q.a})).collect();
                let mut extra = Map::new();
                extra.insert("kind".into(), json!("entry"));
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
                    body: format!("{}\n", t.body.trim()),
                });
            }
        }
    }
    out
}

/// Writes one card: language, file name, kicker, title, summary and the art on the right.
pub type CardWriter<'w> = dyn FnMut(&str, &str, &str, &str, &str, &Art) -> Result<(), String> + 'w;

/// The social cards of every list and entry page.
pub fn cards(reg: &Registry, lang: &str, write: &mut CardWriter) -> Result<(), String> {
    for kf in &reg.catalog.kinds {
        let kt = kf.kind.text(lang);
        let icon = Art::Icon(&kf.kind.icon);
        write(
            lang,
            &format!("page-{}", kf.kind.key),
            "Grand Finale",
            &kt.name,
            &kt.description,
            &icon,
        )?;
        for e in &kf.entry {
            let t = e.text(lang);
            // A kind whose cards show people draws each entry's own person.
            let art = if kf.kind.card == "person" {
                Art::Person(persona(&e.id)?)
            } else {
                Art::Icon(&kf.kind.icon)
            };
            write(
                lang,
                &format!("{}-{}", kf.kind.key, e.id),
                &kt.singular,
                &t.title,
                &t.description,
                &art,
            )?;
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
            card: icon_card(),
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
}
