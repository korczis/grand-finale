//! The public data as a static JSON API (`api/v1/`), its OpenAPI description, the tools an
//! assistant may call, and the page that explains them.
//!
//! There is no second model: a document is the projection of the page record the site is rendered
//! from, so it cannot say anything its page does not. Only terms and scenarios, which are parts of
//! a page, are projected from the record of that page and from the engine's run.
//!
//! The tools are the capabilities of `registry/capabilities/`, composed by
//! `registry/capabilities.toml` and compiled in `capabilities.rs` (ADR 0025). They read and
//! simulate, nothing else: a capability may ask the engine only for an operation the engine's own
//! table classes as reading or simulating, and a tool or a parameter named after a release, a
//! signature, a transfer or a key is refused there, before anything is written.

use super::{
    answers, cases, crumb_home, other, route, slug, social, Ctx, Kind, Lang, Page, Registry, LANGS,
    SITE_NAME,
};
use crate::util::json_pretty;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[path = "capabilities.rs"]
pub mod capabilities;
use capabilities::{Capability, COMPOSITION, SURFACES};

const FILE: &str = "registry/tools.toml";
/// Where the API lies on the site. A change that breaks a reader gets a new version beside it.
const ROOT: &str = "api/v1/";
const ENTITY: &str = "grand-finale.api-entity/v1";
const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";
/// Front matter that lays a page out and says nothing about the entry.
const LAYOUT: [&str; 14] = [
    "alt",
    "alt_lang",
    "crumbs",
    "graph_alt",
    "id",
    "image_alt",
    "kind",
    "lang",
    "og_alt",
    "og_image",
    "path",
    "timeline_alt",
    "title_tag",
    "views",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolsFile {
    /// A tool record left here, outside every module: read only to be refused (CAP021).
    #[serde(default)]
    tool: Vec<toml::Value>,
    kind: Vec<EntryKind>,
    page_kinds: BTreeMap<String, String>,
    pub page: Lang<PageText>,
    words: Lang<BTreeMap<String, String>>,
    more: More,
    /// The fields of the answers in words, by the name an output schema declares.
    names: BTreeMap<String, FieldName>,
    /// The values an output schema allows, in words.
    values: BTreeMap<String, Lang<String>>,
    /// The capability modules, in the composition's order.
    #[serde(skip)]
    pub modules: Vec<String>,
    #[serde(skip)]
    pub surfaces: Vec<capabilities::Surface>,
    #[serde(skip)]
    pub errors: Vec<capabilities::CallError>,
    /// Every capability, the modules' first.
    #[serde(skip)]
    pub capabilities: Vec<Capability>,
}

impl ToolsFile {
    /// What a kind of entry is called, in one language.
    pub fn kinds(&self, lang: &str) -> BTreeMap<String, String> {
        let name = |k: &EntryKind| pick(lang, &k.cs, &k.en).name.clone();
        self.kind.iter().map(|k| (k.id.clone(), name(k))).collect()
    }

    /// How many documents of the API an entry whose page is of this kind has, in one language.
    pub fn documents(&self, from: &str) -> usize {
        let of = |k: &&EntryKind| k.from.as_deref() == Some(from);
        self.kind.iter().filter(of).count()
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryKind {
    id: String,
    /// The page kind whose pages are the entries.
    from: Option<String>,
    cs: KindText,
    en: KindText,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct KindText {
    name: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageText {
    /// The name in the navigation.
    pub nav: String,
    pub title: String,
    pub description: String,
    lead: String,
    limit: String,
}

/// One field of an answer as the console names it, or the reason it stays out of the readable view.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldName {
    cs: Option<String>,
    en: Option<String>,
    hidden: Option<String>,
}

impl FieldName {
    /// Its words; English without words of its own is the field's name.
    fn said(&self, key: &str, lang: &str) -> Option<String> {
        if lang == "cs" {
            return self.cs.clone();
        }
        let (first, rest) = key.split_at(1);
        let own = format!("{}{}", first.to_uppercase(), rest.replace('_', " "));
        self.cs.as_ref().map(|_| self.en.clone().unwrap_or(own))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct More {
    keys: Vec<String>,
    rules: Vec<String>,
    features: Vec<String>,
}

fn pick<'a, T>(lang: &str, cs: &'a T, en: &'a T) -> &'a T {
    if lang == "cs" {
        cs
    } else {
        en
    }
}

pub fn load(root: &Path) -> Result<ToolsFile, String> {
    let mut file: ToolsFile = super::load(root, FILE)?;
    let loaded = capabilities::load(root)?;
    file.modules = loaded.modules;
    file.surfaces = loaded.surfaces;
    file.errors = loaded.errors;
    file.capabilities = loaded.capabilities;
    let mut problems: Vec<String> = loaded.findings.iter().map(ToString::to_string).collect();
    problems.extend(strays(&file.tool).iter().map(ToString::to_string));
    problems.extend(check(&file));
    sound(&problems).map(|_| file)
}

/// Refuses a capability registry with a problem, naming all of them.
fn sound(problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "the capability registry ({COMPOSITION}, {FILE}):\n  {}",
        problems.join("\n  ")
    ))
}

/// A tool declared in the tools file, outside every module: no surface would offer it, so it is
/// refused with the place it belongs (ADR 0025).
fn strays(records: &[toml::Value]) -> Vec<capabilities::Finding> {
    records
        .iter()
        .map(|r| {
            let name = r
                .get("name")
                .and_then(toml::Value::as_str)
                .unwrap_or("a tool");
            capabilities::Finding::new(
                "CAP021",
                FILE,
                name,
                "a [[tool]] record outside every module is not read",
                format!(
                    "declare it as a [[capability]] of its module under {}/",
                    capabilities::CONTRACTS
                ),
            )
        })
        .collect()
}

fn check(file: &ToolsFile) -> Vec<String> {
    let mut out = Vec::new();
    let mut kinds = BTreeSet::new();
    for k in file.kind.iter().filter(|k| !kinds.insert(&k.id)) {
        out.push(format!("kind {} is declared twice", k.id));
    }
    let found = capabilities::check(&file.capabilities);
    out.extend(found.iter().map(ToString::to_string));
    out.extend(unnamed(file));
    out
}

/// What an output schema declares, over all its depths: the names of its fields and the texts its
/// enumerations allow.
pub fn declared(schema: &Value, names: &mut BTreeSet<String>, values: &mut BTreeSet<String>) {
    match schema {
        Value::Array(a) => a.iter().for_each(|v| declared(v, names, values)),
        Value::Object(m) => {
            for (k, v) in m {
                match (k.as_str(), v) {
                    ("enum", Value::Array(a)) => {
                        values.extend(a.iter().filter_map(Value::as_str).map(str::to_string))
                    }
                    ("properties", Value::Object(fields)) => {
                        names.extend(fields.keys().cloned());
                        fields.values().for_each(|f| declared(f, names, values));
                    }
                    _ => declared(v, names, values),
                }
            }
        }
        _ => {}
    }
}

/// An answer is shown to a reader in words, so each field and each allowed value of an output
/// schema has its record, and no record is left that no schema needs.
fn unnamed(file: &ToolsFile) -> Vec<String> {
    let (mut names, mut values) = (BTreeSet::new(), BTreeSet::new());
    for c in &file.capabilities {
        // A schema that does not parse is refused by the check of the capabilities.
        let schema = serde_json::from_str(&c.output).unwrap_or_default();
        declared(&schema, &mut names, &mut values);
    }
    let mut out = Vec::new();
    for (table, used, held) in [
        ("names", &names, file.names.keys().cloned().collect()),
        (
            "values",
            &values,
            file.values.keys().cloned().collect::<BTreeSet<_>>(),
        ),
    ] {
        let missing = used.difference(&held);
        out.extend(missing.map(|k| format!("[{table}] has no words for '{k}' of an answer")));
        let spare = held.difference(used);
        out.extend(spare.map(|k| format!("[{table}] {k}: no answer has it")));
    }
    let told = |n: &FieldName| n.cs.is_some() != n.hidden.is_some();
    let odd = file.names.iter().filter(|(_, n)| !told(n));
    out.extend(
        odd.map(|(k, _)| format!("[names] {k}: give it words in Czech or the reason it is hidden")),
    );
    out
}

/// The fields an answer of the tool has at its top, by which the page chooses its parts.
fn answers(t: &Capability) -> Vec<String> {
    let schema: Value = serde_json::from_str(&t.output).expect("checked by the registry");
    let fields = schema["properties"]
        .as_object()
        .expect("an object's schema");
    fields.keys().cloned().collect()
}

/// The site's address with a trailing slash.
fn base(reg: &Registry) -> String {
    format!("{}/", reg.site.base_url.trim_end_matches('/'))
}

/// The site's own path (`/grand-finale/`), as Markdown links in the texts start with it.
fn base_path(reg: &Registry) -> String {
    let b = base(reg);
    let after = b.find("://").map_or(0, |i| i + 3);
    b[after..]
        .find('/')
        .map_or("/".into(), |i| b[after + i..].to_string())
}

/// Every kind the API publishes: those registry/tools.toml names, then each other family of pages
/// whose entries have an id, named by the page that lists it. A new family joins with no record.
fn kinds(reg: &Registry, pages: &[Page]) -> Result<Vec<EntryKind>, String> {
    let mut out = reg.tools.kind.clone();
    for p in pages.iter().filter(|p| p.lang == "cs") {
        let kind = p.extra["kind"].as_str().unwrap_or_default();
        let known = out.iter().any(|k| k.from.as_deref() == Some(kind));
        if known || kind.starts_with("list-") || reg.tools.page_kinds.contains_key(kind) {
            continue;
        }
        let at = |path: &str| pages.iter().find(|x| x.path == path);
        let list = p.crumbs.last().and_then(|c| at(&c.1));
        let key = list.and_then(|l| l.extra["kind"].as_str()?.strip_prefix("list-"));
        let twin = list.and_then(|l| at(&l.alt));
        let (true, Some(cs), Some(en), Some(key)) = (p.extra.contains_key("id"), list, twin, key)
        else {
            return Err(format!(
                "{FILE}: pages of kind '{kind}' ({}) have no id or no list page to name them, and page_kinds gives no reason",
                p.path
            ));
        };
        let id = key.replace('_', "-");
        if out.iter().any(|k| k.id == id) {
            return Err(format!(
                "{FILE}: pages of kind '{kind}' and a record both make {id}"
            ));
        }
        let text = |l: &Page| KindText {
            name: l.title.clone(),
            text: l.description.clone(),
        };
        out.push(EntryKind {
            id,
            from: Some(kind.into()),
            cs: text(cs),
            en: text(en),
        });
    }
    Ok(out)
}

/// Page kind and the kind of its documents, for the templates.
pub fn page_kinds(reg: &Registry, pages: &[Page]) -> Result<Vec<(String, String)>, String> {
    let all = kinds(reg, pages)?;
    Ok(all
        .into_iter()
        .filter_map(|k| Some((k.from?, k.id)))
        .collect())
}

fn file_of(lang: &str, kind: &str, id: &str) -> String {
    format!("{ROOT}{lang}/{kind}/{id}.json")
}

/// One entry of the API before its links are resolved.
struct Entry {
    kind: String,
    id: String,
    lang: &'static str,
    title: String,
    description: String,
    /// Where it stands on the site, with the fragment or query of a part of a page.
    path: String,
    alt: String,
    /// The page that lists its kind.
    list: String,
    data: Value,
    /// The record its links are read from.
    source: Value,
}

/// A value of a page record as data: site paths become addresses, so a document stands alone.
fn publish(v: &Value, base: &str, base_path: &str) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, v)| {
                    let site_path = v.is_string() && !m.contains_key("url");
                    match (k.as_str(), v) {
                        ("path", Value::String(p)) if site_path => {
                            ("url".to_string(), json!(format!("{base}{p}")))
                        }
                        (k, Value::String(p)) if k.ends_with("_path") => (
                            format!("{}_url", k.trim_end_matches("_path")),
                            json!(format!("{base}{p}")),
                        ),
                        (k, v) => (k.to_string(), publish(v, base, base_path)),
                    }
                })
                .collect(),
        ),
        Value::Array(a) => a.iter().map(|v| publish(v, base, base_path)).collect(),
        Value::String(s) if ["gen/", "sim/", "img/"].iter().any(|p| s.starts_with(p)) => {
            json!(format!("{base}{s}"))
        }
        Value::String(s) => json!(s.replace(&format!("]({base_path}"), &format!("]({base}"))),
        v => v.clone(),
    }
}

/// Every site path a record names: its `path` fields and the links in its texts.
fn mentions(v: &Value, base: &str, base_path: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, v) in m {
                match v {
                    Value::String(p) if (k == "path" || k.ends_with("_path")) => {
                        out.push(p.clone())
                    }
                    v => mentions(v, base, base_path, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| mentions(v, base, base_path, out)),
        Value::String(s) => {
            for part in s.split("](").skip(1) {
                let target = part.split(')').next().unwrap_or("");
                let here = target
                    .strip_prefix(base)
                    .or_else(|| target.strip_prefix(base_path));
                out.extend(here.map(str::to_string));
            }
        }
        _ => {}
    }
}

/// Every entry of one language, in the order of the kinds and of the pages.
fn entries(ctx: &mut Ctx, pages: &[Page], lang: &'static str) -> Result<Vec<Entry>, String> {
    let reg = ctx.reg;
    let (base, base_path) = (base(reg), base_path(reg));
    let mut out = Vec::new();
    for k in &kinds(reg, pages)? {
        let Some(from) = k.from.as_deref() else {
            match k.id.as_str() {
                "terms" => terms(pages, lang, &mut out),
                "scenarios" => scenarios(ctx, lang, &mut out),
                other => return Err(format!("{FILE}: kind {other} names no page kind")),
            }
            continue;
        };
        for p in pages
            .iter()
            .filter(|p| p.lang == lang && p.extra["kind"] == from)
        {
            let id = p.extra.get("id").and_then(Value::as_str);
            let id = id.ok_or_else(|| format!("{}: a page of {from} without an id", p.path))?;
            let mut record: Map<String, Value> = p
                .extra
                .iter()
                .filter(|(k, v)| !LAYOUT.contains(&k.as_str()) && !v.is_null())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if !p.body.trim().is_empty() {
                record.insert("body".into(), json!(p.body.trim()));
            }
            let record = Value::Object(record);
            out.push(Entry {
                kind: k.id.clone(),
                id: id.into(),
                lang,
                title: p.title.clone(),
                description: p.description.clone(),
                path: p.path.clone(),
                alt: p.alt.clone(),
                list: p.crumbs.last().map(|c| c.1.clone()).unwrap_or_default(),
                data: publish(&record, &base, &base_path),
                source: record,
            });
        }
    }
    let mut seen = BTreeSet::new();
    for e in &out {
        if !seen.insert((&e.kind, &e.id)) {
            return Err(format!("api: two entries are {}/{}", e.kind, e.id));
        }
    }
    Ok(out)
}

/// The terms of the glossary page, each at its own anchor.
fn terms(pages: &[Page], lang: &'static str, out: &mut Vec<Entry>) {
    let glossary = pages
        .iter()
        .filter(|p| p.lang == lang && p.kind == Kind::Glossary);
    for p in glossary {
        for g in p.extra["groups"].as_array().into_iter().flatten() {
            for t in g["terms"].as_array().into_iter().flatten() {
                let text = |k: &str| t[k].as_str().unwrap_or_default().to_string();
                let uses: Vec<Value> = t["uses"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|u| json!({"title": u["title"], "path": u["path"]}))
                    .collect();
                let id = text("id");
                out.push(Entry {
                    kind: "terms".into(),
                    lang,
                    title: text("name"),
                    description: text("definition"),
                    path: format!("{}#{id}", p.path),
                    alt: format!("{}#{id}", p.alt),
                    list: p.path.clone(),
                    data: json!({"group": g["id"], "group_title": g["title"], "in_other_language": t["other"]}),
                    source: json!(uses),
                    id,
                });
            }
        }
    }
}

/// Where a scenario is shown: the simulation of a use case, else the page that plays every
/// situation.
fn scenario_page(ctx: &Ctx, scenario: &str, lang: &str) -> String {
    let reg = ctx.reg;
    match reg.use_cases.iter().find(|u| u.scenario == scenario) {
        Some(u) => route(
            Kind::Simulation,
            lang,
            Some(slug(lang, &u.slug_cs, &u.slug_en)),
        ),
        None => cases::pinned_editor(reg, scenario, lang)
            .unwrap_or_else(|| format!("{}?case={scenario}", route(Kind::How, lang, None))),
    }
}

/// Every scenario the site plays, from the same run its pages are written from.
fn scenarios(ctx: &mut Ctx, lang: &'static str, out: &mut Vec<Entry>) {
    let base = base(ctx.reg);
    for id in cases::played(ctx, "silent-release") {
        let case = cases::project(ctx, &id, lang);
        let steps = case["steps"].as_array().map_or(0, Vec::len);
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let description = ctx.reg.tools.words.get(lang)["scenario"]
            .replace("{end}", &text(&case["end_label"]))
            .replace("{decided}", &text(&case["decided"]["label"]))
            .replace("{n}", &steps.to_string());
        let sim = &ctx.sims[&id];
        let data = json!({
            "plan": sim.plan.id,
            "plan_digest": sim.trace.plan_digest,
            "trace_digest": sim.trace.trace_digest,
            "state": sim.trace.status.state,
            "end": case["end"],
            "end_label": case["end_label"],
            "steps": steps,
            "run": format!("{base}sim/{id}.json"),
            "explained": format!("{base}{}", cases::path(&id, lang)),
            "cli": format!("grand-finale simulate fixtures/scenarios/{id}.scenario.json --json"),
        });
        let mut source = case.clone();
        source["shown_path"] = json!(scenario_page(ctx, &id, lang));
        out.push(Entry {
            kind: "scenarios".into(),
            lang,
            title: text(&case["title"]),
            description,
            path: scenario_page(ctx, &id, lang),
            alt: scenario_page(ctx, &id, other(lang)),
            list: route(Kind::How, lang, None),
            data,
            source,
            id,
        });
    }
}

fn item(e: &Entry, base: &str) -> Value {
    json!({"kind": e.kind, "id": e.id, "title": e.title, "description": e.description,
           "url": format!("{base}{}", e.path), "api": format!("{base}{}", file_of(e.lang, &e.kind, &e.id))})
}

/// The documents of one language: path below the site -> document.
fn language(
    ctx: &mut Ctx,
    pages: &[Page],
    kinds: &[EntryKind],
    lang: &'static str,
    out: &mut BTreeMap<String, Value>,
) -> Result<(), String> {
    let all = entries(ctx, pages, lang)?;
    let reg = ctx.reg;
    let (base, base_path) = (base(reg), base_path(reg));
    let at: BTreeMap<&str, &Entry> = all.iter().map(|e| (e.path.as_str(), e)).collect();
    for e in &all {
        let mut named = Vec::new();
        mentions(&e.source, &base, &base_path, &mut named);
        // A simulation plays a scenario, which shares its page and so is named by its id.
        let played = e.source["sim"]["scenario"].as_str().unwrap_or("");
        let by_id = all.iter().find(|x| x.kind == "scenarios" && x.id == played);
        let links: BTreeMap<(&str, &str), Value> = named
            .iter()
            .filter_map(|p| at.get(p.as_str()).copied())
            .chain(by_id)
            .filter(|x| (&x.kind, &x.id) != (&e.kind, &e.id))
            .map(|x| ((x.kind.as_str(), x.id.as_str()), item(x, &base)))
            .collect();
        let links: Vec<Value> = links
            .into_values()
            .map(|mut l| {
                l.as_object_mut().expect("an item").remove("description");
                l
            })
            .collect();
        let there = other(lang);
        out.insert(
            file_of(lang, &e.kind, &e.id),
            json!({
                "schema": ENTITY, "kind": e.kind, "id": e.id, "lang": lang,
                "title": e.title, "description": e.description,
                "url": format!("{base}{}", e.path),
                "api": format!("{base}{}", file_of(lang, &e.kind, &e.id)),
                "alternate": {"lang": there, "url": format!("{base}{}", e.alt),
                              "api": format!("{base}{}", file_of(there, &e.kind, &e.id))},
                "links": links, "data": e.data,
            }),
        );
    }
    let mut lists = Vec::new();
    for k in kinds {
        let items: Vec<Value> = all
            .iter()
            .filter(|e| e.kind == k.id)
            .map(|e| item(e, &base))
            .collect();
        let t = pick(lang, &k.cs, &k.en);
        let file = file_of(lang, &k.id, "index");
        lists.push(json!({"kind": k.id, "name": t.name, "description": t.text,
                          "count": items.len(), "api": format!("{base}{file}")}));
        out.insert(
            file,
            json!({"schema": "grand-finale.api-index/v1", "lang": lang, "kind": k.id,
                   "name": t.name, "description": t.text, "count": items.len(), "items": items}),
        );
    }
    let items: Vec<Value> = all.iter().map(|e| item(e, &base)).collect();
    out.insert(
        format!("{ROOT}{lang}/index.json"),
        json!({"schema": "grand-finale.api-index/v1", "lang": lang, "count": items.len(),
               "kinds": lists, "items": items}),
    );
    out.insert(format!("{ROOT}{lang}/tools.json"), tools(ctx, kinds, lang));
    Ok(())
}

/// The allowed values a parameter takes from the site.
fn filled(ctx: &mut Ctx, kinds: &[EntryKind], fill: &str) -> Vec<String> {
    match fill {
        "kinds" => kinds.iter().map(|k| k.id.clone()).collect(),
        "langs" => LANGS.iter().map(|l| l.to_string()).collect(),
        _ => cases::played(ctx, "silent-release").into_iter().collect(),
    }
}

/// The JSON Schema of a tool's arguments.
fn input(ctx: &mut Ctx, kinds: &[EntryKind], t: &Capability, lang: &str) -> Value {
    let mut props = Map::new();
    for p in &t.param {
        let text = pick(lang, &p.cs, &p.en);
        let mut s = Map::new();
        let ty = p
            .json()
            .map_or_else(|| json!(p.ty), |ty| json!([ty, "string"]));
        s.insert("type".into(), ty);
        s.insert("title".into(), json!(text.label));
        s.insert("description".into(), json!(text.help));
        if let Some(f) = &p.fill {
            s.insert("enum".into(), json!(filled(ctx, kinds, f)));
        }
        if !p.options.is_empty() {
            let values: Vec<&str> = p.options.iter().map(|o| o.value.as_str()).collect();
            s.insert("enum".into(), json!(values));
        }
        for (k, v) in [
            ("pattern", p.pattern.as_ref().map(|v| json!(v))),
            ("minLength", p.min_length.map(|v| json!(v))),
            ("maxLength", p.max_length.map(|v| json!(v))),
            ("default", p.default.map(|v| json!(v))),
            ("minimum", p.minimum.map(|v| json!(v))),
            ("maximum", p.maximum.map(|v| json!(v))),
        ] {
            s.extend(v.map(|v| (k.to_string(), v)));
        }
        props.insert(p.name.clone(), Value::Object(s));
    }
    let required: Vec<&str> = t
        .param
        .iter()
        .filter(|p| p.required)
        .map(|p| p.name.as_str())
        .collect();
    json!({"type": "object", "additionalProperties": false, "required": required, "properties": props})
}

/// A value of the example as a form shows it: JSON as its text.
fn as_text(value: Option<&Value>) -> Option<Value> {
    value.map(|v| match v {
        Value::Object(_) | Value::Array(_) => crate::util::json_pretty(v).trim_end().into(),
        plain => plain.clone(),
    })
}

fn example<'a>(t: &'a Capability, lang: &str) -> &'a Map<String, Value> {
    match &t.example_cs {
        Some(cs) if lang == "cs" => cs,
        _ => &t.example,
    }
}

/// The compiled registry with no language in it: what the fingerprint is taken over and what
/// `api/v1/capabilities.json` publishes. A capability's input schema keeps its types and allowed
/// values and drops the words, which differ by language.
fn registry(ctx: &mut Ctx, kinds: &[EntryKind]) -> Value {
    let reg = ctx.reg;
    let caps: Vec<Value> = reg
        .tools
        .capabilities
        .iter()
        .map(|t| {
            let mut input = input(ctx, kinds, t, "en");
            for p in input["properties"]
                .as_object_mut()
                .expect("an object")
                .values_mut()
            {
                let p = p.as_object_mut().expect("a schema");
                p.remove("title");
                p.remove("description");
            }
            let engine: Vec<Value> = t
                .engine
                .iter()
                .map(|op| {
                    let class = gf_wasm::operation(op).expect("checked on load").class;
                    json!({"op": op, "class": class.name()})
                })
                .collect();
            json!({
                "id": t.id(), "version": t.version, "name": t.name, "module": t.module,
                "behavior": t.behavior(), "exposure": t.exposure, "aliases": t.alias, "engine": engine,
                "answer": t.answer,
                "untrusted": t.untrusted, "input": input,
                "output": serde_json::from_str::<Value>(&t.output).expect("checked on load"),
            })
        })
        .collect();
    let operations: Vec<Value> = gf_wasm::OPERATIONS
        .iter()
        .map(|o| {
            json!({"op": o.name, "class": o.class.name(), "public": o.public(),
                        "kept": o.kept().map(|w| w.to_string())})
        })
        .collect();
    let errors = reg.tools.errors.iter();
    let errors: Vec<Value> = errors
        .map(|e| json!({"id": e.id, "exit": e.exit}))
        .collect();
    let compiled = json!({
        "schema": "grand-finale.capabilities/v1", "modules": reg.tools.modules, "errors": errors,
        "surfaces": SURFACES, "operations": operations, "capabilities": caps,
    });
    let fingerprint = fingerprint(&compiled);
    let mut out = compiled;
    out["fingerprint"] = json!(fingerprint);
    out
}

/// The registry's fingerprint (ADR 0025 decision 6): SHA-256 over GF-CJ1 of the compiled registry
/// with each list in one order (modules by name, operations by name, capabilities by id). The order
/// in which modules are composed, their files are read or their capabilities are declared changes
/// nothing, and the registry holds no path or other fact of the machine; a fact a caller can notice
/// changes it.
fn fingerprint(compiled: &Value) -> String {
    let mut c = compiled.clone();
    let sort = |list: &mut Value, key: Option<&str>| {
        if let Some(items) = list.as_array_mut() {
            let of = |v: &Value| {
                key.map_or(v, |k| &v[k])
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            };
            items.sort_by_key(of);
        }
    };
    sort(&mut c["modules"], None);
    sort(&mut c["operations"], Some("op"));
    sort(&mut c["capabilities"], Some("id"));
    gf_model::canonical::digest_value(&c).expect("JSON of strings and integers")
}

/// The tools in one language: what the browser, the console and the MCP server all read.
fn tools(ctx: &mut Ctx, kinds: &[EntryKind], lang: &str) -> Value {
    let reg = ctx.reg;
    let fingerprint = registry(ctx, kinds)["fingerprint"].clone();
    let list: Vec<Value> = reg
        .tools
        .capabilities
        .iter()
        .map(|t| {
            let text = pick(lang, &t.cs, &t.en);
            let mut d = json!({
                "name": t.name, "title": text.title, "description": text.description,
                "inputSchema": input(ctx, kinds, t, lang),
                "outputSchema": serde_json::from_str::<Value>(&t.output).expect("checked on load"),
                "annotations": {
                    "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true,
                    "openWorldHint": false, "consequentialHint": false,
                    "untrustedContentHint": t.untrusted,
                },
                "engine": t.engine, "example": example(t, lang),
            });
            d["answer"] = json!(t.answer);
            d["id"] = json!(t.id());
            d["version"] = json!(t.version);
            d["module"] = json!(t.module);
            d["behavior"] = t.behavior();
            d["exposure"] = json!(t.exposure);
            d
        })
        .collect();
    let page = reg.tools.page.get(lang);
    let errors = reg.tools.errors.iter();
    let errors: Vec<Value> = errors
        .map(|e| json!({"id": e.id, "exit": e.exit, "text": pick(lang, &e.cs, &e.en)}))
        .collect();
    json!({
        "schema": "grand-finale.tools/v1", "lang": lang, "fingerprint": fingerprint, "errors": errors,
        "server": {"name": "grand-finale", "title": SITE_NAME, "version": env!("CARGO_PKG_VERSION"),
                   "websiteUrl": format!("{}{}", base(reg), route(Kind::Api, lang, None))},
        "instructions": format!("{} {}", page.description, page.limit),
        "tools": list,
    })
}

/// Where the matrix of capabilities and surfaces is written, for the site's page of the API.
const MATRIX: &str = "site/static/gen/capability-matrix.json";

/// The words of a surface, as the matrix carries them.
fn surface_words(s: &capabilities::Surface) -> Value {
    let of = |t: &capabilities::SurfaceText| json!({"name": t.name, "needs": t.needs, "absent": t.absent});
    json!({"id": s.id, "cs": of(&s.cs), "en": of(&s.en)})
}

/// How the capability's example is called on a surface, ready to copy.
fn example_call(t: &Capability, surface: &str) -> String {
    // A file's contents are long, so the call names the file where its text belongs.
    let mut args = t.example.clone();
    for (argument, path) in &t.example_files {
        args.insert(argument.clone(), format!("<the text of {path}>").into());
    }
    let (name, args) = (t.name_on(surface), Value::Object(args));
    match surface {
        // The form's own address; a document is pasted there and never put into it.
        "console" => {
            let documents = t.param.iter().any(|p| p.json().is_some());
            let given = t.example.iter().filter(|_| !documents);
            let plain = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
            let given: String = given
                .map(|(k, v)| format!("&{k}={}", plain(v).replace(' ', "+")))
                .collect();
            format!("en/api/?tool={name}{given}#tool-{name}")
        }
        "cli" => {
            let args = args.to_string().replace('\'', "'\\''");
            format!("grand-finale tool call {name} --input '{args}'")
        }
        "mcp" => {
            json!({"method": "tools/call", "params": {"name": name, "arguments": args}}).to_string()
        }
        _ => json!({"name": name, "input": args}).to_string(),
    }
}

/// Every capability on every surface: whether it is offered there and how it is called.
fn matrix(tools: &ToolsFile) -> Value {
    let rows = tools.capabilities.iter().map(|t| {
        let on = SURFACES.iter().map(|s| {
            let offered = t.exposure.iter().any(|e| e == s);
            let planned = tools.surfaces.iter().find(|x| x.id == **s);
            let planned = planned.and_then(|x| x.planned.as_ref());
            json!({"surface": s, "offered": offered, "call": offered.then(|| example_call(t, s)),
                   "owed": t.owed.get(*s).or(planned)})
        });
        json!({"id": t.id(), "name": t.name, "cs": t.cs.title, "en": t.en.title,
               "on": on.collect::<Vec<_>>()})
    });
    json!({"schema": "grand-finale.capability-matrix/v1",
           "surfaces": tools.surfaces.iter().map(surface_words).collect::<Vec<_>>(),
           "capabilities": rows.collect::<Vec<_>>()})
}

/// The same matrix for the wiki: which surface offers what, what a surface needs or why it does not
/// offer the rest, and an example call for each.
pub fn matrix_table(root: &Path) -> Result<String, String> {
    let m = matrix(&load(root)?);
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().replace('|', "\\|");
    let surfaces = list(&m["surfaces"]);
    let heads: Vec<String> = surfaces.iter().map(|s| text(&s["en"]["name"])).collect();
    let rule = "---|".repeat(heads.len());
    let mut offered = format!("| Capability | {} |\n|---|{rule}\n", heads.join(" | "));
    let mut calls = String::from("| Capability | Where | Example |\n|---|---|---|\n");
    for c in list(&m["capabilities"]) {
        let name = text(&c["name"]);
        let on = list(&c["on"]);
        let mark = |o: &Value| match o["owed"].as_str() {
            Some(issue) => format!("no ({issue})"),
            None => "yes".to_string(),
        };
        let marks: Vec<String> = on.iter().map(mark).collect();
        offered.push_str(&format!("| `{name}` | {} |\n", marks.join(" | ")));
        for (o, head) in on.iter().zip(&heads).filter(|(o, _)| o["offered"] == true) {
            calls.push_str(&format!("| `{name}` | {head} | `{}` |\n", text(&o["call"])));
        }
    }
    let mut needs = String::from(
        "| Surface | What a call needs | Why a capability is not there |\n|---|---|---|\n",
    );
    for s in surfaces.iter().map(|s| &s["en"]) {
        let cells = [text(&s["name"]), text(&s["needs"]), text(&s["absent"])];
        needs.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    Ok(format!("{offered}\n{needs}\n{calls}"))
}

/// The files of the registry that are kept in the repository: the tools as the command line carries
/// them, and the matrix.
pub fn tracked(ctx: &mut Ctx, pages: &[Page]) -> Result<Vec<(String, String)>, String> {
    let kinds = kinds(ctx.reg, pages)?;
    let mut out: Vec<(String, String)> = LANGS
        .iter()
        .map(|lang| {
            let doc = tools(ctx, &kinds, lang);
            (
                format!("crates/gf-cli/src/tools.{lang}.json"),
                json_pretty(&doc),
            )
        })
        .collect();
    let compiled = registry(ctx, &kinds);
    // What the engine itself believes of each tool, whatever registry a surface was served.
    let engine = compiled["capabilities"].as_array().into_iter().flatten();
    let engine = engine.map(|c| {
        let ops = c["engine"].as_array().into_iter().flatten();
        let ops: Vec<&Value> = ops.map(|o| &o["op"]).collect();
        json!({"name": c["name"], "engine": ops, "answer": c["answer"], "input": c["input"]})
    });
    let engine = json!({"tools": engine.collect::<Vec<_>>()});
    out.push(("crates/gf-wasm/src/tools.json".into(), json_pretty(&engine)));
    let mut m = matrix(&ctx.reg.tools);
    m["fingerprint"] = compiled["fingerprint"].clone();
    out.push((MATRIX.into(), json_pretty(&m)));
    Ok(out)
}

/// The JSON Schema every one of `values` meets: the fields they have, and as required those all of
/// them have. It is read from the data, so a field the site gains or loses shows in the API.
fn infer(values: &[&Value]) -> Value {
    let mut types: BTreeSet<&str> = BTreeSet::new();
    let mut fields: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    let mut objects = 0;
    let mut items = Vec::new();
    for v in values {
        types.insert(match v {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(n) if n.is_f64() => "number",
            Value::Number(_) => "integer",
            Value::String(_) => "string",
            Value::Array(a) => {
                items.extend(a);
                "array"
            }
            Value::Object(o) => {
                objects += 1;
                for (k, v) in o {
                    fields.entry(k).or_default().push(v);
                }
                "object"
            }
        });
    }
    let mut s = Map::new();
    let types: Vec<&str> = types.into_iter().collect();
    s.insert(
        "type".into(),
        match types.as_slice() {
            [one] => json!(one),
            many => json!(many),
        },
    );
    if !items.is_empty() {
        s.insert("items".into(), infer(&items));
    }
    if objects > 0 {
        let always: Vec<&str> = fields
            .iter()
            .filter(|(_, v)| v.len() == objects)
            .map(|(k, _)| *k)
            .collect();
        s.insert("required".into(), json!(always));
        let of: Map<String, Value> = fields
            .iter()
            .map(|(k, v)| (k.to_string(), infer(v)))
            .collect();
        s.insert("properties".into(), Value::Object(of));
    }
    Value::Object(s)
}

fn strict(required: &[&str], props: Value) -> Value {
    json!({"type": "object", "additionalProperties": false, "required": required, "properties": props})
}

/// The schema of each document, beside the API: one per kind, one for the lists, one for the tools.
fn schemas(
    reg: &Registry,
    kinds: &[EntryKind],
    docs: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let base = base(reg);
    let text = || json!({"type": "string", "minLength": 1});
    let url = || json!({"type": "string", "format": "uri", "pattern": format!("^{base}")});
    let lang = || json!({"enum": LANGS});
    let link = |more: &[&str]| {
        let mut p =
            json!({"kind": text(), "id": text(), "title": text(), "url": url(), "api": url()});
        let mut req = vec!["kind", "id", "title", "url", "api"];
        for m in more {
            p[*m] = text();
            req.push(m);
        }
        strict(&req, p)
    };
    let head = |name: &str, title: String, mut s: Value| {
        s["$schema"] = json!(DIALECT);
        s["$id"] = json!(format!("{base}{ROOT}schemas/{name}.json"));
        s["title"] = json!(title);
        (format!("{ROOT}schemas/{name}.json"), s)
    };
    let mut out = BTreeMap::new();
    for k in kinds {
        let data: Vec<&Value> = docs
            .values()
            .filter(|d| d["schema"] == ENTITY && d["kind"] == json!(k.id))
            .map(|d| &d["data"])
            .collect();
        let s = strict(
            &[
                "schema",
                "kind",
                "id",
                "lang",
                "title",
                "description",
                "url",
                "api",
                "alternate",
                "links",
                "data",
            ],
            json!({
                "schema": {"const": ENTITY}, "kind": {"const": k.id}, "id": text(), "lang": lang(),
                "title": text(), "description": text(), "url": url(), "api": url(),
                "alternate": strict(&["lang", "url", "api"], json!({"lang": lang(), "url": url(), "api": url()})),
                "links": {"type": "array", "items": link(&[])},
                "data": infer(&data),
            }),
        );
        out.extend([head(&k.id, format!("{}: {}", k.en.name, k.en.text), s)]);
    }
    let listed = strict(
        &["kind", "name", "description", "count", "api"],
        json!({"kind": text(), "name": text(), "description": text(), "count": {"type": "integer", "minimum": 1}, "api": url()}),
    );
    out.extend([head(
        "index",
        "A list of entries".into(),
        strict(
            &["schema", "lang", "count", "items"],
            json!({
                "schema": {"const": "grand-finale.api-index/v1"}, "lang": lang(), "kind": text(),
                "name": text(), "description": text(), "count": {"type": "integer", "minimum": 1},
                "kinds": {"type": "array", "minItems": 1, "items": listed},
                "items": {"type": "array", "minItems": 1, "items": link(&["description"])},
            }),
        ),
    )]);
    let schema = || json!({"type": "object", "required": ["type", "properties"]});
    let hint = || json!({"type": "boolean"});
    let public_ops: Vec<&str> = gf_wasm::OPERATIONS
        .iter()
        .filter(|o| o.public())
        .map(|o| o.name)
        .collect();
    // What every capability's behaviour says (capabilities.rs `behavior`): its class, and what the
    // executor gives all of them.
    let behavior = strict(
        &["class", "effects", "deterministic", "cancellation"],
        json!({"class": {"enum": ["query", "simulation"]}, "effects": {"const": "none"},
               "deterministic": {"const": true}, "cancellation": {"const": "before_and_after"}}),
    );
    // The operation that answers it, or none when its handler does.
    let answer = json!({"anyOf": [{"enum": public_ops.clone()}, {"type": "null"}]});
    let exit = || json!({"type": "integer", "minimum": 1, "maximum": 255});
    let code = || json!({"enum": gf_wasm::tool::ERRORS});
    let tool = strict(
        &[
            "name",
            "title",
            "description",
            "inputSchema",
            "outputSchema",
            "annotations",
            "engine",
            "answer",
            "example",
            "id",
            "version",
            "module",
            "behavior",
            "exposure",
        ],
        json!({
            "name": {"type": "string", "pattern": "^[A-Za-z0-9_.-]{1,64}$"}, "title": text(), "description": text(),
            "inputSchema": schema(), "outputSchema": schema(),
            "annotations": strict(
                &["readOnlyHint", "destructiveHint", "idempotentHint", "openWorldHint", "consequentialHint", "untrustedContentHint"],
                json!({"readOnlyHint": {"const": true}, "destructiveHint": {"const": false}, "idempotentHint": hint(),
                       "openWorldHint": {"const": false}, "consequentialHint": {"const": false}, "untrustedContentHint": hint()})),
            "engine": {"type": "array", "uniqueItems": true, "items": {"enum": public_ops.clone()}},
            "answer": answer.clone(),
            "example": {"type": "object"},
            "id": {"type": "string", "pattern": "^gf\\.[a-z][a-z0-9_]*\\.[a-z][a-z0-9_]*$"},
            "version": {"type": "integer", "minimum": 1},
            "module": {"type": "string", "pattern": "^[a-z][a-z0-9_]*$"},
            "behavior": behavior.clone(),
            "exposure": {"type": "array", "uniqueItems": true, "items": {"enum": SURFACES}},
        }),
    );
    let fingerprint = || json!({"type": "string", "pattern": "^sha256:[0-9a-f]{64}$"});
    let operation = strict(
        &["op", "class", "public", "kept"],
        json!({"op": text(), "class": {"enum": ["read", "simulate", "test_sign"]}, "public": hint(),
            // Why no tool may ask for it: null when one may.
            "kept": {"type": ["string", "null"],
                "pattern": "^(signs|serves|trial|within:[a-z_]+)$"}}),
    );
    let capability = strict(
        &[
            "id",
            "version",
            "name",
            "module",
            "behavior",
            "exposure",
            "aliases",
            "engine",
            "answer",
            "untrusted",
            "input",
            "output",
        ],
        json!({
            "id": text(), "version": {"type": "integer", "minimum": 1}, "name": text(), "module": text(),
            "behavior": behavior,
            "exposure": {"type": "array", "uniqueItems": true, "items": {"enum": SURFACES}},
            "aliases": {"type": "object", "additionalProperties": text()},
            "engine": {"type": "array", "items": strict(&["op", "class"],
                json!({"op": {"enum": public_ops.clone()}, "class": {"enum": ["read", "simulate"]}}))},
            "answer": answer, "untrusted": hint(), "input": schema(), "output": schema(),
        }),
    );
    out.extend([head(
        "capabilities",
        "The compiled capability registry".into(),
        strict(
            &["schema", "modules", "surfaces", "errors", "operations", "capabilities", "fingerprint"],
            json!({
                "schema": {"const": "grand-finale.capabilities/v1"},
                "modules": {"type": "array", "minItems": 1, "uniqueItems": true, "items": text()},
                "errors": {"type": "array", "minItems": 1,
                    "items": strict(&["id", "exit"], json!({"id": code(), "exit": exit()}))},
                "surfaces": {"const": SURFACES}, "operations": {"type": "array", "items": operation},
                "capabilities": {"type": "array", "minItems": 1, "items": capability},
                "fingerprint": fingerprint(),
            }),
        ),
    )]);
    out.extend([head(
        "tools",
        "The tools an assistant may call".into(),
        strict(
            &["schema", "lang", "fingerprint", "errors", "server", "instructions", "tools"],
            json!({
                "schema": {"const": "grand-finale.tools/v1"}, "lang": lang(), "instructions": text(),
                "fingerprint": fingerprint(),
                "errors": {"type": "array", "minItems": 1,
                    "items": strict(&["id", "exit", "text"], json!({"id": code(), "exit": exit(), "text": text()}))},
                "server": strict(&["name", "title", "version", "websiteUrl"],
                    json!({"name": text(), "title": text(), "version": text(), "websiteUrl": url()})),
                "tools": {"type": "array", "minItems": 1, "items": tool},
            }),
        ),
    )]);
    out
}

/// OpenAPI 3.1 over the files: one path per list and per kind, whose ids are enumerated.
fn openapi(reg: &Registry, kinds: &[EntryKind], docs: &BTreeMap<String, Value>) -> Value {
    let base = base(reg);
    let reply = |schema: &str, text: &str| {
        json!({"200": {"description": text, "content": {"application/json":
            {"schema": {"$ref": format!("./schemas/{schema}.json")}}}}})
    };
    // Every operation stands under the kind it reads, or under the files about the API itself.
    const ABOUT: &str = "About the API";
    let under = |tag: &str, id: String, summary: &str, responses: Value| json!({"get": {"operationId": id, "summary": summary, "tags": [tag], "responses": responses}});
    let get = |id: String, summary: &str, responses: Value| under(ABOUT, id, summary, responses);
    let lang = json!({"name": "lang", "in": "path", "required": true,
                      "description": "The language of the texts.", "schema": {"enum": LANGS}});
    let with = |mut p: Value, params: Vec<Value>| {
        p["parameters"] = json!(params);
        p
    };
    let mut paths = Map::new();
    let any = json!({"200": {"description": "The document.", "content": {"application/json": {"schema": {"type": "object"}}}}});
    paths.insert(
        "/index.json".into(),
        get("overview".into(), "What the API holds", any.clone()),
    );
    paths.insert(
        "/openapi.json".into(),
        get("openapi".into(), "This description", any.clone()),
    );
    let names: Vec<&str> = docs
        .keys()
        .filter_map(|f| {
            f.strip_prefix(ROOT)?
                .strip_prefix("schemas/")?
                .strip_suffix(".json")
        })
        .collect();
    paths.insert(
        "/schemas/{name}.json".into(),
        with(
            get("schema".into(), "The JSON Schema of a document", any),
            vec![
                json!({"name": "name", "in": "path", "required": true, "schema": {"enum": names}}),
            ],
        ),
    );
    paths.insert(
        "/{lang}/index.json".into(),
        with(
            get(
                "list_all".into(),
                "Every entry of every kind",
                reply("index", "The list."),
            ),
            vec![lang.clone()],
        ),
    );
    paths.insert(
        "/capabilities.json".into(),
        get(
            "capabilities".into(),
            "The compiled capability registry, with its fingerprint",
            reply("capabilities", "The registry."),
        ),
    );
    paths.insert(
        "/{lang}/tools.json".into(),
        with(
            get(
                "tools".into(),
                "The tools an assistant may call",
                reply("tools", "The tools."),
            ),
            vec![lang.clone()],
        ),
    );
    for k in kinds {
        let ids: BTreeSet<&str> = docs
            .values()
            .filter(|d| d["schema"] == ENTITY && d["kind"] == json!(k.id))
            .filter_map(|d| d["id"].as_str())
            .collect();
        let op = k.id.replace('-', "_");
        paths.insert(
            format!("/{{lang}}/{}/index.json", k.id),
            with(
                under(
                    &k.en.name,
                    format!("list_{op}"),
                    &k.en.text,
                    reply("index", "The list."),
                ),
                vec![lang.clone()],
            ),
        );
        paths.insert(
            format!("/{{lang}}/{}/{{id}}.json", k.id),
            with(
                under(&k.en.name, format!("get_{op}"), &k.en.name, reply(&k.id, "The entry.")),
                vec![lang.clone(), json!({"name": "id", "in": "path", "required": true,
                                          "description": "The entry's id.", "schema": {"enum": ids}})],
            ),
        );
    }
    let about = json!({"name": ABOUT, "description": "What it holds, its schemas and its tools."});
    let of_kind = |k: &EntryKind| json!({"name": k.en.name, "description": k.en.text});
    let tags: Vec<Value> = kinds.iter().map(of_kind).chain([about]).collect();
    let page = &reg.tools.page.en;
    json!({
        "openapi": "3.1.1",
        "tags": tags,
        "info": {"title": format!("{SITE_NAME} API"), "version": env!("CARGO_PKG_VERSION"),
                 "summary": page.title, "description": format!("{} {}", page.description, page.limit),
                 "license": {"name": "MIT", "identifier": "MIT"}},
        "jsonSchemaDialect": DIALECT,
        "servers": [{"url": format!("{base}{}", ROOT.trim_end_matches('/'))}],
        "externalDocs": {"url": format!("{base}{}", route(Kind::Api, "en", None))},
        "paths": paths,
    })
}

/// Every file of the API: path below the site -> document.
pub fn documents(ctx: &mut Ctx, pages: &[Page]) -> Result<BTreeMap<String, Value>, String> {
    let kinds = kinds(ctx.reg, pages)?;
    let mut docs = BTreeMap::new();
    for lang in LANGS {
        language(ctx, pages, &kinds, lang, &mut docs)?;
    }
    docs.extend(schemas(ctx.reg, &kinds, &docs));
    let base = base(ctx.reg);
    let count = |k: &str| docs[&file_of("en", k, "index")]["count"].clone();
    let listed: Vec<Value> = kinds
        .iter()
        .map(|k| {
            let at = |lang: &str| format!("{base}{}", file_of(lang, &k.id, "index"));
            json!({"kind": k.id, "count": count(&k.id), "schema": format!("{base}{ROOT}schemas/{}.json", k.id),
                   "cs": {"name": k.cs.name, "api": at("cs")}, "en": {"name": k.en.name, "api": at("en")}})
        })
        .collect();
    let page = |lang| format!("{base}{}", route(Kind::Api, lang, None));
    let file = |name: &str| format!("{base}{ROOT}{name}");
    let overview = json!({
        "schema": "grand-finale.api/v1", "title": format!("{SITE_NAME} API"),
        "note": ctx.reg.tools.page.en.limit,
        "url": {"cs": page("cs"), "en": page("en")},
        "openapi": file("openapi.json"),
        "index": {"cs": file("cs/index.json"), "en": file("en/index.json")},
        "tools": {"cs": file("cs/tools.json"), "en": file("en/tools.json")},
        "capabilities": file("capabilities.json"),
        "kinds": listed,
    });
    docs.insert(format!("{ROOT}index.json"), overview);
    docs.insert(format!("{ROOT}capabilities.json"), registry(ctx, &kinds));
    let spec = openapi(ctx.reg, &kinds, &docs);
    docs.insert(format!("{ROOT}openapi.json"), spec);
    Ok(docs)
}

/// Writes the API into `site/static/api/`, which is ignored: the build makes it anew.
pub fn write(root: &Path, docs: &BTreeMap<String, Value>) -> Result<usize, String> {
    let dir = root.join("site/static/api");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("site/static/api: {e}"))?;
    }
    for (file, doc) in docs {
        let p = root.join("site/static").join(file);
        std::fs::create_dir_all(p.parent().expect("a file in a folder"))
            .and_then(|_| std::fs::write(&p, json_pretty(doc)))
            .map_err(|e| format!("{file}: {e}"))?;
    }
    Ok(docs.len())
}

/// The page that explains the API, in both languages; `fill` adds what is derived from all pages.
pub fn pages(ctx: &mut Ctx, out: &mut Vec<Page>) -> Result<(), String> {
    let reg = ctx.reg;
    let of = |ids: &[String], link: &dyn Fn(&str) -> Option<Value>| -> Result<Vec<Value>, String> {
        ids.iter()
            .map(|id| link(id).ok_or_else(|| format!("{FILE}: more names no entry '{id}'")))
            .collect()
    };
    for lang in LANGS {
        let text = reg.tools.page.get(lang);
        let more: Vec<Value> = reg
            .tools
            .more
            .keys
            .iter()
            .map(|key| {
                let sec = reg.site.sections.get(lang);
                let path = out
                    .iter()
                    .find(|p| p.lang == lang && p.extra["kind"] == json!(if key == "connectors" { key.clone() } else { format!("list-{key}") }))
                    .map(|p| p.path.clone())
                    .ok_or_else(|| format!("{FILE}: more names no section '{key}'"))?;
                Ok(json!({"title": sec.get(key), "description": sec.get(&format!("{key}_desc")), "path": path}))
            })
            .collect::<Result<_, String>>()?;
        let mut rests = of(&reg.tools.more.rules, &|id| {
            ctx.rule(id).map(|_| ctx.link_rule(id, lang))
        })?;
        rests.extend(of(&reg.tools.more.features, &|id| {
            ctx.feature(id).map(|_| ctx.link_feature(id, lang))
        })?);
        let config = json!({"mcpServers": {"grand-finale": {"command": "node",
            "args": ["grand-finale/scripts/mcp-server.mjs", "--lang", lang]}}});
        let extra: Map<String, Value> = [
            ("kind", json!("api")),
            ("lead", json!(text.lead)),
            ("limit", json!(text.limit)),
            ("words", json!(reg.tools.words.get(lang))),
            ("rests", json!(rests)),
            ("more", json!(more)),
            ("config", json!(json_pretty(&config).trim())),
            (
                "files",
                json!({"openapi": format!("{ROOT}openapi.json"), "index": format!("{ROOT}{lang}/index.json"),
                       "tools": format!("{ROOT}{lang}/tools.json")}),
            ),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        out.push(Page {
            kind: Kind::Api,
            lang: lang.into(),
            path: route(Kind::Api, lang, None),
            alt: route(Kind::Api, other(lang), None),
            title: text.title.clone(),
            description: text.description.clone(),
            template: "gf/api.html",
            weight: Some(11),
            crumbs: vec![crumb_home(reg, lang)],
            social: social("page", "api", lang, text.title.clone()),
            extra,
            masthead: None,
            body: String::new(),
        });
    }
    Ok(())
}

/// Where the drawing of a tool's example lies, for a tool that answers with steps and connections.
fn drawn(t: &Capability, lang: &str) -> Option<String> {
    let fields = answers(t);
    let graph = ["nodes", "edges"]
        .iter()
        .all(|k| fields.iter().any(|f| f == k));
    let plan = t.example.get("plan")?["id"].as_str()?;
    graph.then(|| super::topology::src(plan, lang))
}

/// What the readable view of an answer says (`gen/answers.<lang>.json`, read by js/gf-console.js):
/// the fields, the values and what the engine writes. A field the registry hides has an empty name.
pub fn words(reg: &Registry, lang: &str) -> Value {
    let names = reg.tools.names.iter();
    let names = names.map(|(k, n)| (k, n.said(k, lang).unwrap_or_default()));
    let values = reg.tools.values.iter().map(|(k, v)| (k, v.get(lang)));
    let mut out = answers::page(reg, lang);
    out["names"] = json!(names.collect::<BTreeMap<_, _>>());
    out["values"] = json!(values.collect::<BTreeMap<_, _>>());
    out
}

/// The kinds and the tools on the page of the API. It runs last: they are derived from every page.
pub fn fill(ctx: &mut Ctx, out: &mut [Page]) -> Result<(), String> {
    let reg = ctx.reg;
    let wordless = answers::problems(ctx.root, reg)?;
    if !wordless.is_empty() {
        return Err(format!("{}:\n  {}", answers::FILE, wordless.join("\n  ")));
    }
    let kinds = kinds(reg, out)?;
    for lang in LANGS {
        let all = entries(ctx, out, lang)?;
        let shown: Vec<Value> = kinds
            .iter()
            .map(|k| {
                let of: Vec<&Entry> = all.iter().filter(|e| e.kind == k.id).collect();
                let first = of
                    .first()
                    .ok_or_else(|| format!("{FILE}: the site has no {}", k.id))?;
                let t = pick(lang, &k.cs, &k.en);
                Ok(json!({
                    "id": k.id, "name": t.name, "text": t.text, "count": of.len(), "path": first.list,
                    "index": file_of(lang, &k.id, "index"),
                    "example": {"title": first.title, "file": file_of(lang, &k.id, &first.id)},
                }))
            })
            .collect::<Result<_, String>>()?;
        let names: BTreeMap<&str, &str> = kinds
            .iter()
            .map(|k| (k.id.as_str(), pick(lang, &k.cs, &k.en).name.as_str()))
            .chain(if lang == "cs" {
                [("cs", "čeština"), ("en", "angličtina")]
            } else {
                [("cs", "Czech"), ("en", "English")]
            })
            .chain(
                all.iter()
                    .filter(|e| e.kind == "scenarios")
                    .map(|e| (e.id.as_str(), e.title.as_str())),
            )
            .collect();
        let tools: Vec<Value> = reg
            .tools
            .capabilities
            .iter()
            .filter(|t| t.exposure.iter().any(|s| s == "console"))
            .map(|t| {
                let tt = pick(lang, &t.cs, &t.en);
                let params: Vec<Value> = t
                    .param
                    .iter()
                    .map(|p| {
                        let pt = pick(lang, &p.cs, &p.en);
                        let options: Vec<Value> = p
                            .fill
                            .as_deref()
                            .map(|f| filled(ctx, &kinds, f))
                            .unwrap_or_default()
                            .iter()
                            .map(|v| json!({"value": v, "label": names[v.as_str()]}))
                            .chain(p.options.iter().map(
                                |o| json!({"value": o.value, "label": pick(lang, &o.cs, &o.en)}),
                            ))
                            .collect();
                        json!({"name": p.name, "type": p.ty, "required": p.required, "label": pt.label,
                               "help": pt.help, "options": options, "pattern": p.pattern,
                               "min": p.minimum, "max": p.maximum, "max_length": p.max_length,
                               "pasted": p.json().is_some(), "value": as_text(example(t, lang).get(&p.name))})
                    })
                    .collect();
                let types: BTreeMap<&str, &str> =
                    t.param.iter().map(|p| (p.name.as_str(), p.ty.as_str())).collect();
                json!({"name": t.name, "title": tt.title, "description": tt.description,
                       "id": t.id(), "version": t.version,
                       "params": params, "types": types, "example": example(t, lang),
                       "answers": answers(t), "graph_src": drawn(t, lang).unwrap_or_default()})
            })
            .collect();
        let page = out
            .iter_mut()
            .find(|p| p.kind == Kind::Api && p.lang == lang)
            .expect("pages() made it");
        page.extra.insert("kinds".into(), json!(shown));
        page.extra.insert("tools".into(), json!(tools));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    type Built = (
        BTreeMap<String, Value>,
        Vec<(String, String, String, String)>,
        BTreeMap<String, String>,
    );

    /// The documents of the repository and (kind, id, language, path) of every page with an id.
    fn built() -> &'static Built {
        static BUILT: OnceLock<Built> = OnceLock::new();
        BUILT.get_or_init(|| {
            let root = Path::new(REPO);
            let reg = Registry::load(root).unwrap();
            let (mut ctx, pages) = super::super::assemble(root, &reg).unwrap();
            let docs = documents(&mut ctx, &pages).unwrap();
            let of = pages
                .iter()
                .filter_map(|p| {
                    let kind = p.extra["kind"].as_str()?.to_string();
                    let id = p.extra.get("id")?.as_str()?.to_string();
                    Some((kind, id, p.lang.clone(), p.path.clone()))
                })
                .collect();
            let kinds = page_kinds(&reg, &pages).unwrap().into_iter().collect();
            (docs, of, kinds)
        })
    }

    fn file() -> ToolsFile {
        load(Path::new(REPO)).unwrap()
    }

    fn refusal(change: impl FnOnce(&mut ToolsFile)) -> String {
        let mut f = file();
        change(&mut f);
        check(&f).join("\n")
    }

    #[test]
    fn every_page_of_an_entry_has_its_document_in_its_language() {
        let (docs, pages, kinds) = built();
        let reg = Registry::load(Path::new(REPO)).unwrap();
        let base = base(&reg);
        assert!(!pages.is_empty());
        for (kind, id, lang, path) in pages {
            let file = file_of(lang, &kinds[kind], id);
            let doc = docs
                .get(&file)
                .unwrap_or_else(|| panic!("{file} is missing"));
            assert_eq!(doc["url"], json!(format!("{base}{path}")), "{file}");
            assert_eq!(doc["api"], json!(format!("{base}{file}")));
        }
        for t in &reg.terms {
            for lang in LANGS {
                let doc = &docs[&file_of(lang, "terms", &t.id)];
                assert_eq!(doc["title"], json!(t.get(lang).name));
            }
        }
    }

    #[test]
    fn a_document_names_its_twin_and_links_only_to_documents() {
        let (docs, ..) = built();
        let base = base(&Registry::load(Path::new(REPO)).unwrap());
        let at = |url: &Value| docs.get(url.as_str().unwrap().strip_prefix(&base).unwrap());
        for (file, d) in docs.iter().filter(|(_, d)| d["schema"] == ENTITY) {
            let twin = at(&d["alternate"]["api"]).unwrap_or_else(|| panic!("{file}: no twin"));
            assert_eq!(twin["alternate"]["api"], d["api"], "{file}");
            for l in d["links"].as_array().unwrap() {
                let to = at(&l["api"]).unwrap_or_else(|| panic!("{file}: {l}"));
                assert_eq!(
                    (&to["url"], &to["title"]),
                    (&l["url"], &l["title"]),
                    "{file}"
                );
                assert_ne!(l["api"], d["api"], "{file} links to itself");
            }
            for key in LAYOUT {
                assert!(d["data"].get(key).is_none(), "{file}: layout field {key}");
            }
        }
    }

    #[test]
    fn a_scenario_carries_the_digest_of_its_run() {
        let (docs, ..) = built();
        let scenarios: Vec<&Value> = docs
            .values()
            .filter(|d| d["kind"] == "scenarios" && d["schema"] == ENTITY)
            .collect();
        assert!(!scenarios.is_empty());
        for d in scenarios {
            let sim = super::super::simulate(Path::new(REPO), d["id"].as_str().unwrap()).unwrap();
            assert_eq!(d["data"]["trace_digest"], json!(sim.trace.trace_digest));
            assert_eq!(d["data"]["steps"], json!(sim.trace.events.len()));
        }
    }

    #[test]
    fn an_effect_a_signature_a_key_or_an_unknown_operation_is_refused() {
        assert_eq!(refusal(|_| ()), "");
        for (name, word) in [
            ("release_now", "release"),
            ("sign_plan", "sign"),
            ("execute", "execute"),
            ("send-message", "send"),
            ("keys.export", "keys"),
            ("authorize_plan", "authorize"),
        ] {
            let said = refusal(|f| f.capabilities[0].name = name.into());
            assert!(said.contains(&format!("('{word}')")), "{name}: {said}");
        }
        let said = refusal(|f| f.capabilities[0].param[0].name = "private_key".into());
        assert!(said.contains("'private_key' names an effect or a secret"));
        for op in ["sign_test", "test_public_key", "safety_sign_test"] {
            let said = refusal(|f| f.capabilities[0].engine = vec![op.into()]);
            assert!(said.contains(&format!("engine operation '{op}'")), "{said}");
        }
    }

    #[test]
    fn every_tool_is_a_capability_of_a_module_and_a_stray_record_is_refused() {
        let f = file();
        assert!(f.tool.is_empty(), "registry/tools.toml declares no tool");
        let names: Vec<String> = f.capabilities.iter().map(Capability::id).collect();
        assert_eq!(
            names,
            [
                "gf.catalog.list_entities",
                "gf.catalog.get_entity",
                "gf.catalog.search_site",
                "gf.catalog.describe_api",
                "gf.plan.validate_plan",
                "gf.plan.describe_plan",
                "gf.plan.draw_plan",
                "gf.plan.evaluate_plan",
                "gf.plan.statement_text",
                "gf.plan.list_building_blocks",
                "gf.connectors.list_connectors",
                "gf.connectors.describe_connector",
                "gf.connectors.check_connector_binding",
                "gf.simulation.simulate_scenario",
                "gf.simulation.explain_run",
                "gf.safety.check_session",
                "gf.safety.simulate_session",
                "gf.safety.evaluate_positions",
                "gf.safety.zones_to_geojson",
                "gf.safety.zones_from_geojson",
            ]
        );
        let records: toml::Value =
            toml::from_str("[[tool]]\nname = \"look\"\n[[tool]]\nengine = []\n").unwrap();
        let said: Vec<String> = strays(records["tool"].as_array().unwrap())
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(said.len(), 2);
        assert!(
            said[0].starts_with("CAP021 registry/tools.toml: look: a [[tool]] record outside")
                && said[0].ends_with("its module under registry/capabilities/"),
            "{said:?}"
        );
        assert!(
            said[1].starts_with("CAP021 registry/tools.toml: a tool:"),
            "{said:?}"
        );
    }

    /// ADR 0025 decision 6 and I0480: the fingerprint changes with a fact a caller can notice, and
    /// with nothing else: not the order of the modules, of their files or of their records, and
    /// not the machine, whose paths the registry never holds.
    #[test]
    fn the_fingerprint_follows_the_facts_and_not_their_order() {
        let (docs, _, _) = built();
        let published = &docs[&format!("{ROOT}capabilities.json")];
        let mut compiled = published.clone();
        compiled.as_object_mut().unwrap().remove("fingerprint");
        let own = fingerprint(&compiled);
        assert_eq!(published["fingerprint"], json!(own));
        assert!(own.starts_with("sha256:") && own.len() == 71, "{own}");
        let mut turned = compiled.clone();
        for list in ["modules", "operations", "capabilities"] {
            turned[list].as_array_mut().unwrap().reverse();
        }
        assert_ne!(turned, compiled);
        assert_eq!(fingerprint(&turned), own);
        let mut changed = compiled.clone();
        changed["capabilities"][0]["version"] = json!(2);
        assert_ne!(fingerprint(&changed), own);
        let text = compiled.to_string();
        let repo = std::fs::canonicalize(REPO).unwrap();
        assert!(!text.contains(repo.to_str().unwrap()) && !text.contains("/Users/"));
        // Every language's tools repeat it.
        for lang in LANGS {
            assert_eq!(
                docs[&format!("{ROOT}{lang}/tools.json")]["fingerprint"],
                json!(own)
            );
        }
    }

    #[test]
    fn a_tool_that_does_not_fit_is_refused() {
        let first = |f: &mut ToolsFile, name: &str| f.capabilities[0].name = name.into();
        assert!(refusal(|f| first(f, "two words")).contains("not a tool name"));
        assert!(refusal(|f| first(f, "")).contains("not a tool name"));
        let second = file().capabilities[1].name.clone();
        assert!(refusal(|f| first(f, &second)).contains("declared twice"));
        assert!(
            refusal(|f| f.capabilities[0].param[0].ty = "date".into()).contains("no type 'date'")
        );
        let fill = |f: &mut ToolsFile| f.capabilities[0].param[0].fill = Some("people".into());
        assert!(refusal(fill).contains("filled from 'people'"));
        assert!(refusal(|f| f.capabilities[0].example.clear()).contains("the example has no "));
        assert!(refusal(|f| f.capabilities[0].output = "{".into()).contains("output is not JSON"));
        assert!(
            refusal(|f| f.capabilities[0].output = "[]".into()).contains("no schema of an object")
        );
    }

    #[test]
    fn an_answer_without_words_for_a_field_or_a_value_is_refused() {
        assert_eq!(unnamed(&file()), Vec::<String>::new());
        let no_words = "[names] has no words for 'soonest'";
        assert!(refusal(|f| _ = f.names.remove("soonest")).contains(no_words));
        let no_value = "[values] has no words for 'inert'";
        assert!(refusal(|f| _ = f.values.remove("inert")).contains(no_value));
        let spare = |f: &mut ToolsFile| {
            let title = f.names.remove("title").unwrap();
            f.names.insert("gone".into(), title);
        };
        assert!(refusal(spare).contains("[names] gone: no answer has it"));
        let both = |f: &mut ToolsFile| {
            f.names.get_mut("title").unwrap().hidden = Some("why".into());
        };
        assert!(refusal(both).contains("or the reason it is hidden"));
        let names = file().names;
        assert_eq!(
            names["plan_digest"].said("plan_digest", "cs").unwrap(),
            "Otisk plánu"
        );
        assert_eq!(
            names["effect_id"].said("effect_id", "en").unwrap(),
            "Effect id"
        );
        assert_eq!(
            names["engine_rule"].said("engine_rule", "en").unwrap(),
            "Engine rule"
        );
        assert_eq!(names["schema"].said("schema", "en"), None);
    }

    #[test]
    fn only_an_answer_with_steps_and_connections_is_drawn() {
        let drawings: Vec<(String, String)> = file()
            .capabilities
            .iter()
            .filter_map(|t| Some((t.name.clone(), drawn(t, "en")?)))
            .collect();
        let src = super::super::topology::src("away-for-a-while", "en");
        assert_eq!(drawings, [("draw_plan".to_string(), src)]);
    }

    #[test]
    fn a_site_whose_answers_lack_a_word_of_the_engine_is_not_assembled() {
        let root = Path::new(REPO);
        let mut reg = Registry::load(root).unwrap();
        reg.answers.words.get_mut("kind").unwrap().remove("circle");
        let said = super::super::assemble(root, &reg).map(|_| ()).unwrap_err();
        assert_eq!(
            said,
            "registry/answers.toml:\n  [words.kind] has no words for 'circle'"
        );
    }

    #[test]
    fn a_page_kind_nobody_placed_and_a_kind_without_pages_are_refused() {
        let root = Path::new(REPO);
        let with = |change: &dyn Fn(&mut ToolsFile)| {
            let mut reg = Registry::load(root).unwrap();
            change(&mut reg.tools);
            super::super::assemble(root, &reg).map(|_| ()).unwrap_err()
        };
        let said = with(&|f| drop(f.page_kinds.remove("faq")));
        assert!(said.contains("pages of kind 'faq'"), "{said}");
        // A family of pages with no record is named by the page that lists it.
        let mut reg = Registry::load(root).unwrap();
        reg.tools.kind.retain(|k| k.id != "rules");
        let (mut ctx, pages) = super::super::assemble(root, &reg).unwrap();
        let docs = documents(&mut ctx, &pages).unwrap();
        let list = pages
            .iter()
            .find(|p| p.lang == "en" && p.extra["kind"] == "list-rules")
            .unwrap();
        for lang in LANGS {
            let file = file_of(lang, "rules", "index");
            assert_eq!(docs[&file]["items"], built().0[&file]["items"]);
        }
        let rules = &docs[&file_of("en", "rules", "index")];
        assert_eq!(rules["name"], json!(list.title));
        let tools = docs["api/v1/en/tools.json"].to_string();
        assert!(tools.contains("\"rules\""), "the tools offer it too");
        let said = with(&|f| f.more.rules.push("moon".into()));
        assert!(said.contains("no entry 'moon'"), "{said}");
        let said = with(&|f| f.kind[0].from = Some("nothing".into()));
        assert!(said.contains("both make audiences"), "{said}");
        let moons = |f: &mut ToolsFile, from: &str| {
            f.kind[0].id = "moons".into();
            f.kind[0].from = Some(from.into());
        };
        let said = with(&|f| {
            moons(f, "nothing");
            f.kind[0].from = None;
        });
        assert!(said.contains("moons names no page kind"), "{said}");
        let said = with(&|f| moons(f, "nothing"));
        assert!(said.contains("the site has no moons"), "{said}");
        let twice = |f: &mut ToolsFile| {
            f.kind[1].id = f.kind[0].id.clone();
            f.kind[1].from = f.kind[0].from.clone();
        };
        assert!(refusal(twice).contains("kind audiences is declared twice"));
        let said = with(&twice);
        assert!(said.contains("two entries are audiences/"), "{said}");
        let said = with(&|f| f.more.keys.push("moon".into()));
        assert!(said.contains("no section 'moon'"), "{said}");
        let said = with(&|f| moons(f, "connectors"));
        assert!(said.contains("without an id"), "{said}");
    }

    #[test]
    fn a_record_becomes_data_with_addresses() {
        let (base, path) = ("https://example.org/x/", "/x/");
        let v = json!({"path": "a/", "sim_path": "b/", "pic": "gen/c.svg", "n": [1, null],
                       "text": "see [a](/x/a/#b)", "file": {"path": "src/a.rs", "url": "https://h/"}});
        assert_eq!(
            publish(&v, base, path),
            json!({"url": "https://example.org/x/a/", "sim_url": "https://example.org/x/b/",
                   "pic": "https://example.org/x/gen/c.svg", "n": [1, null],
                   "text": "see [a](https://example.org/x/a/#b)",
                   "file": {"path": "src/a.rs", "url": "https://h/"}})
        );
        let mut seen = Vec::new();
        mentions(&v, base, path, &mut seen);
        seen.sort();
        assert_eq!(seen, ["a/", "a/#b", "b/", "src/a.rs"]);
    }

    #[test]
    fn a_schema_is_read_from_the_values() {
        let (a, b) = (
            json!({"n": 1, "l": ["x"]}),
            json!({"n": null, "f": 1.5, "b": true}),
        );
        let s = infer(&[&a, &b]);
        assert_eq!(s["type"], "object");
        assert_eq!(s["required"], json!(["n"]));
        assert_eq!(s["properties"]["n"]["type"], json!(["integer", "null"]));
        assert_eq!(s["properties"]["l"]["items"]["type"], "string");
        assert_eq!(s["properties"]["f"]["type"], "number");
        assert_eq!(s["properties"]["b"]["type"], "boolean");
    }

    #[test]
    fn the_files_are_written_anew() {
        let dir = std::env::temp_dir().join(format!("gf-api-{}", std::process::id()));
        let docs = |id: &str| BTreeMap::from([(file_of("en", "rules", id), json!({"id": id}))]);
        assert_eq!(write(&dir, &docs("old")).unwrap(), 1);
        assert_eq!(write(&dir, &docs("new")).unwrap(), 1);
        let rules = dir.join("site/static/api/v1/en/rules");
        assert!(rules.join("new.json").exists());
        assert!(!rules.join("old.json").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_problem_of_the_registry_is_told_with_its_files() {
        assert_eq!(sound(&[]), Ok(()));
        let e = sound(&["one".into(), "two".into()]).unwrap_err();
        assert!(e.contains(FILE) && e.ends_with("\n  one\n  two"), "{e}");
    }
}
