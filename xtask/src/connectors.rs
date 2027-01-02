//! The connector atlas: detection connectors (what collects, carries or judges a signal) and
//! release connectors (what delivers, grants, changes or publishes once its own policy holds),
//! one folder each under `modules/connectors/`, projected into bilingual pages, the family
//! indexes with their explorer, a page for every facet and every value of it, inverse links on
//! use cases and audiences, social cards and a public
//! machine-readable inventory.
//!
//! A facet the explorer filters by is never a query string only: every value of every property
//! facet (group, role, status, sensitivity, visibility, reversibility) is a route with its own
//! page, explained in both languages, derived from the registry and the constants below; the
//! relation facet (use case) links to the use-case pages. The generator refuses a value without
//! its explanation and an explorer facet without pages (rule project.every-facet-value-is-a-page).
//!
//! A connector's status is never typed. It is derived from the engine: a reference in
//! `simulated_by` must name something the engine really has (an adapter, a capability an adapter
//! provides, an evidence type, an effect type or a node kind) and makes the connector
//! `simulated`; `adapter` names the real carrier in `gf_engine::adapters::REGISTRY`, whose own
//! status (`inert` → `documented`, `planned` → `proposed`) applies when no simulation models it.

use super::stories::promises;
use super::{
    chars, crumb_home, nav, other, route, slug, social, Ctx, Kind, Page, Qa, Registry, Texts,
    DESC_MAX, DESC_MIN, LANGS, TITLE_MAX,
};
use crate::modules;
use gf_connect::binding::Binding;
use gf_engine::adapters::REGISTRY as ADAPTERS;
use gf_model::plan::{NodeSpec, Plan};
use gf_model::NODE_KINDS;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The two families and their groups, in page order. A group id is also a
/// translation key (`cgroup_<group>`).
pub const FAMILIES: [(&str, &[&str]); 2] = [
    (
        "detection",
        &["channels", "crypto", "people", "observation"],
    ),
    (
        "release",
        &[
            "messages",
            "documents",
            "secrets",
            "code",
            "publication",
            "continuity",
        ],
    ),
];

/// What a connector is, per family (translation key `crole_<role>`).
const ROLES: [(&str, &[&str]); 2] = [
    (
        "detection",
        &[
            "transport",
            "authenticator",
            "attestation",
            "evidence",
            "observer",
            "agreement",
        ],
    ),
    (
        "release",
        &[
            "notification",
            "private-delivery",
            "controlled-access",
            "delegation",
            "state-change",
            "public-disclosure",
        ],
    ),
];

const SENSITIVITY: [&str; 4] = ["low", "medium", "high", "critical"];
const VISIBILITY: [&str; 3] = ["recipients", "restricted", "public"];
const REVERSIBILITY: [&str; 3] = ["reversible", "revocable", "irreversible"];

/// The status ladder (project.honest-status plus the atlas's `documented` and
/// `integration-tested`), lowest first.
pub const STATUSES: [&str; 7] = [
    "proposed",
    "documented",
    "illustrated",
    "simulated",
    "implemented",
    "integration-tested",
    "verified",
];

/// The facets that are properties of a connector, each with the translation-key prefix of its
/// values: `<prefix><value>` is a value's label and `<prefix><value>_text` its explanation;
/// `cfacet_<facet>` and `cfacet_<facet>_text` name and explain the facet itself. Every value of
/// every facet is a route with a page of its own (rule project.every-facet-value-is-a-page).
pub const FACETS: [(&str, &str); 6] = [
    ("group", "cgroup_"),
    ("role", "crole_"),
    ("status", "status_"),
    ("sensitivity", "csens_"),
    ("visibility", "cvis_"),
    ("reversibility", "crev_"),
];

/// The one facet the explorer filters by that is a relation, not a property: its values are the
/// use cases, whose own pages list their connectors, so it needs no page of its own.
pub const RELATION_FACET: &str = "use_case";

/// The explorer script, whose `FACETS` list must name exactly the facets that have pages.
const EXPLORER_SCRIPT: &str = "site/static/js/gf-atlas.js";

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Connector {
    /// Its place on its group's page.
    pub weight: u32,
    pub id: String,
    pub family: String,
    pub group: String,
    pub role: String,
    /// Engine elements that model this connector's semantics in the simulator.
    #[serde(default)]
    pub simulated_by: Vec<String>,
    /// The real carrier or adapter registered in the engine's adapter registry, if any.
    #[serde(default)]
    pub adapter: Option<String>,
    pub sensitivity: String,
    /// Release only: who can read the outcome.
    #[serde(default)]
    pub visibility: Option<String>,
    /// Release only: whether the effect can be undone.
    #[serde(default)]
    pub reversibility: Option<String>,
    /// Release only: whether repeating the effect is safe.
    #[serde(default)]
    pub idempotent: Option<bool>,
    pub use_cases: Vec<String>,
    pub audiences: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    /// The use case whose simulation demonstrates this connector.
    pub demo: String,
    pub slug_cs: String,
    pub slug_en: String,
    pub cs: ConnectorText,
    pub en: ConnectorText,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ConnectorText {
    pub name: String,
    /// Page title (at most 65 characters, unique).
    pub title: String,
    /// Meta description (50..170 characters, unique).
    pub description: String,
    /// What it does for a person, in everyday words (detection Q1, release A).
    pub what: String,
    /// Who uses it, or who receives (detection Q2, release C).
    pub who: String,
    /// What makes a response valid (detection Q4), or what triggers it (release E).
    pub valid: String,
    /// What can be forged, replayed, scheduled or compromised; what can go wrong.
    pub threats: String,
    /// Permissions and authentication it needs.
    pub permissions: Vec<String>,
    /// How it is configured or prepared, step by step.
    pub configure: Vec<String>,
    /// What happens when it fails, and the recovery.
    pub failure: String,
    /// How timeouts are read (detection), or what happens afterwards (release).
    pub timing: String,
    /// What is retained and recorded.
    pub retention: String,
    /// How it works with other connectors.
    pub interacts: String,
    /// What the synthetic demonstration shows.
    pub demo: String,
    /// What is not modelled or built yet.
    pub not_built: String,
    /// Why a built connector cannot be tried in a browser; only one with no trial has it (ADR 0027).
    #[serde(default)]
    pub untried: Option<String>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// Five stage labels for the connector's own diagram (xtask/src/nav.rs).
    pub pipeline: Vec<String>,
    /// Release only: what can be delivered or changed.
    #[serde(default)]
    pub payload: Vec<String>,
    /// Release only: public or private, in words.
    #[serde(default)]
    pub visibility_note: Option<String>,
    pub story_title: String,
    pub story: String,
    pub faq: Vec<Qa>,
}

impl Connector {
    pub fn get(&self, lang: &str) -> &ConnectorText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
    pub fn kind(&self) -> Kind {
        if self.family == "detection" {
            Kind::DetectionConnector
        } else {
            Kind::ReleaseConnector
        }
    }
    pub fn path(&self, lang: &str) -> String {
        route(
            self.kind(),
            lang,
            Some(slug(lang, &self.slug_cs, &self.slug_en)),
        )
    }
}

/// Every module's `module.toml`, in page order: by family and group, then by weight.
pub fn load(root: &Path) -> Result<Vec<Connector>, String> {
    let mut all = Vec::new();
    for id in modules::folders(root)? {
        let rel = source(&id);
        let text = std::fs::read_to_string(root.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
        let c: Connector = toml::from_str(&text).map_err(|e| format!("{rel}: {e}"))?;
        if c.id != id {
            return Err(format!(
                "{rel}: connector {} belongs in its own folder",
                c.id
            ));
        }
        all.push(c);
    }
    // The families' groups by name, as their pages have always been written.
    all.sort_by(|a, b| {
        let key = |c: &Connector| (c.family.clone(), c.group.clone(), c.weight, c.id.clone());
        key(a).cmp(&key(b))
    });
    if let Some(w) = all.windows(2).find(|w| {
        (&w[0].family, &w[0].group, w[0].weight) == (&w[1].family, &w[1].group, w[1].weight)
    }) {
        return Err(format!("{} and {} have one weight", w[0].id, w[1].id));
    }
    Ok(all)
}

/// Where a connector is written down.
pub fn source(id: &str) -> String {
    format!("{}/{id}/module.toml", modules::DIR)
}

// ---------------------------------------------------------------------------------------------
// What the engine has: the only source of a connector's status.

/// Engine element → (what kind of element it is, the status it confers).
pub fn engine_index() -> BTreeMap<String, (&'static str, &'static str)> {
    let mut m = BTreeMap::new();
    let conferred = |s: &str| match s {
        "synthetic" => "simulated",
        "inert" => "documented",
        _ => "proposed",
    };
    for a in ADAPTERS {
        m.insert(a.id.to_string(), ("adapter", conferred(a.status)));
        for p in a.provides {
            m.insert(p.to_string(), ("capability", conferred(a.status)));
        }
    }
    for t in type_tags(schemars::schema_for!(gf_model::evidence::Evidence)) {
        m.insert(format!("evidence.{t}"), ("evidence", "simulated"));
    }
    for t in type_tags(schemars::schema_for!(gf_model::plan::Effect)) {
        m.insert(format!("effect.{t}"), ("effect", "simulated"));
    }
    for k in NODE_KINDS {
        m.insert(format!("node.{}", k.kind), ("node", "simulated"));
    }
    m
}

/// The `type` tags of an internally tagged enum's JSON schema.
fn type_tags(schema: schemars::Schema) -> BTreeSet<String> {
    fn walk(v: &Value, out: &mut BTreeSet<String>) {
        match v {
            Value::Object(o) => {
                if let Some(Value::Object(props)) = o.get("properties") {
                    if let Some(t) = props.get("type") {
                        if let Some(Value::String(s)) = t.get("const") {
                            out.insert(s.clone());
                        }
                        if let Some(Value::Array(a)) = t.get("enum") {
                            for s in a.iter().filter_map(Value::as_str) {
                                out.insert(s.to_string());
                            }
                        }
                    }
                }
                for x in o.values() {
                    walk(x, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    walk(
        &serde_json::to_value(schema).unwrap_or(Value::Null),
        &mut out,
    );
    out
}

/// What the fixture scenarios really run, read from their own logs and traces (I0054, I0058):
/// `channel.<kind>.simulated` for every channel their plans declare, `evidence.<type>` for every
/// entry of a log, `node.<kind>` for every step taken, `effect.<type>` for every effect given and
/// `document.<plan>/<id>` for every document handed over. What no run uses confers no more than
/// `documented`.
pub fn exercised(root: &Path) -> Result<BTreeSet<String>, String> {
    let dir = root.join("fixtures/scenarios");
    let mut out = BTreeSet::new();
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("fixtures/scenarios: {e}"))?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".scenario.json") {
            continue;
        }
        let read =
            |rel: &str| std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"));
        let rel = format!("fixtures/scenarios/{name}");
        let scenario =
            gf_engine::sim::parse_scenario(&read(&rel)?).map_err(|e| format!("{rel}: {e}"))?;
        let rel = format!("fixtures/plans/{}.plan.json", scenario.plan);
        let plan: Plan = serde_json::from_str(&read(&rel)?).map_err(|e| format!("{rel}: {e}"))?;
        let run = gf_engine::sim::run(&plan, &scenario);
        let tag = |v: Value| v["type"].as_str().unwrap_or_default().to_string();
        for c in &plan.channels {
            let kind = json!(c.kind);
            out.insert(format!(
                "channel.{}.simulated",
                kind.as_str().unwrap_or_default()
            ));
        }
        for e in &run.log {
            out.insert(format!("evidence.{}", tag(json!(e.evidence))));
        }
        for s in run.trace.cycles.iter().flat_map(|c| &c.path) {
            out.insert(format!("node.{}", s.kind));
        }
        for i in &run.trace.intents {
            let given = i.document.iter();
            out.extend(given.map(|d| format!("document.{}/{d}", scenario.plan)));
            for n in plan.nodes.iter().filter(|n| n.id == i.node) {
                if let NodeSpec::Action { effect, .. } = &n.spec {
                    out.insert(format!("effect.{}", tag(json!(effect))));
                }
            }
        }
    }
    Ok(out)
}

/// Whether a run judges this element: a channel, an effect, a kind of evidence or of step. An
/// adapter of the engine itself (its store, its clock) is judged by its own registry status.
fn judged(element: &str) -> bool {
    ["effect.", "evidence.", "node."]
        .iter()
        .any(|p| element.starts_with(p))
        || (element.starts_with("channel.") && element.ends_with(".simulated"))
}

/// The engine index as the fixtures prove it: what no fixture scenario runs confers `documented`,
/// never `simulated` (I0054, I0058).
pub fn proven_index(reg: &Registry) -> BTreeMap<String, (&'static str, &'static str)> {
    let mut m = engine_index();
    for (k, v) in m.iter_mut() {
        if judged(k) && v.1 == "simulated" && !reg.exercised.contains(k.as_str()) {
            v.1 = "documented";
        }
    }
    m
}

fn rank(status: &str) -> usize {
    STATUSES.iter().position(|s| *s == status).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// Facets: every property the explorer filters by is a route, and each of its values a page.

/// Every value a facet can take in a family, in page order; empty when it does not apply there
/// (visibility and reversibility are release properties).
pub fn domain(family: &str, facet: &str) -> Vec<&'static str> {
    let of = |table: &[(&str, &'static [&'static str])]| {
        table
            .iter()
            .find(|(f, _)| *f == family)
            .map(|(_, v)| v.to_vec())
            .unwrap_or_default()
    };
    let release = family == "release";
    match facet {
        "group" => of(&FAMILIES),
        "role" => of(&ROLES),
        "status" => STATUSES.to_vec(),
        "sensitivity" => SENSITIVITY.to_vec(),
        "visibility" if release => VISIBILITY.to_vec(),
        "reversibility" if release => REVERSIBILITY.to_vec(),
        _ => Vec::new(),
    }
}

/// A connector's value of a facet; its status is the derived one, never a typed one.
pub fn value_of<'a>(c: &'a Connector, facet: &str, status: &'a str) -> Option<&'a str> {
    match facet {
        "group" => Some(&c.group),
        "role" => Some(&c.role),
        "status" => Some(status),
        "sensitivity" => Some(&c.sensitivity),
        "visibility" => c.visibility.as_deref(),
        "reversibility" => c.reversibility.as_deref(),
        _ => unreachable!("a facet of FACETS"),
    }
}

fn prefix(facet: &str) -> &'static str {
    FACETS
        .iter()
        .find(|(f, _)| *f == facet)
        .map(|(_, p)| *p)
        .unwrap_or("")
}

/// A URL segment from a label: Czech letters lose their diacritics, everything is lower case
/// ASCII, and any run of other characters becomes one `-` (`Komunikační kanály` →
/// `komunikacni-kanaly`). A character with no ASCII form separates words like a space does.
pub fn slugify(label: &str) -> String {
    let mut out = String::new();
    for ch in label.chars().flat_map(char::to_lowercase) {
        let ascii = match ch {
            'á' | 'ä' => 'a',
            'č' | 'ç' => 'c',
            'ď' => 'd',
            'é' | 'ě' | 'ë' => 'e',
            'í' => 'i',
            'ľ' | 'ĺ' => 'l',
            'ň' => 'n',
            'ó' | 'ö' | 'ô' => 'o',
            'ř' | 'ŕ' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' | 'ů' | 'ü' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if ascii != '-' || !out.ends_with('-') {
            out.push(ascii);
        }
    }
    out.trim_matches('-').to_string()
}

/// The route segment of a facet: its id in English, its Czech label transliterated in Czech.
fn facet_segment(reg: &Registry, facet: &str, lang: &str) -> String {
    if lang == "cs" {
        slugify(&reg.ui(lang, &format!("cfacet_{facet}")))
    } else {
        facet.to_string()
    }
}

/// The route segment of a value, the same way.
fn value_segment(reg: &Registry, facet: &str, value: &str, lang: &str) -> String {
    if lang == "cs" {
        slugify(&reg.ui(lang, &format!("{}{value}", prefix(facet))))
    } else {
        value.to_string()
    }
}

fn facet_kind(family: &str, value: bool) -> Kind {
    match (family == "detection", value) {
        (true, false) => Kind::DetectionFacet,
        (true, true) => Kind::DetectionFacetValue,
        (false, false) => Kind::ReleaseFacet,
        (false, true) => Kind::ReleaseFacetValue,
    }
}

/// A facet's page: every value of it with its count (`konektory/detekce/skupina/`).
pub fn facet_path(reg: &Registry, family: &str, facet: &str, lang: &str) -> String {
    route(
        facet_kind(family, false),
        lang,
        Some(&facet_segment(reg, facet, lang)),
    )
}

/// A value's page: its connectors (`konektory/detekce/skupina/komunikacni-kanaly/`).
pub fn value_path(reg: &Registry, family: &str, facet: &str, value: &str, lang: &str) -> String {
    let seg = format!(
        "{}/{}",
        facet_segment(reg, facet, lang),
        value_segment(reg, facet, value, lang)
    );
    route(facet_kind(family, true), lang, Some(&seg))
}

/// The family explorer filtered to one value: the interactive view of a value page, read by
/// gf-atlas.js from the query string.
pub fn explore_path(family: &str, facet: &str, value: &str, lang: &str) -> String {
    format!("{}?{facet}={value}", route(family_kind(family), lang, None))
}

/// One facet of one family, derived: every value of its domain with the connectors that have
/// it. A value with connectors has a page; a value without any is listed on the facet's page as
/// such (an honest "none yet"), and gets a page the moment a connector has it.
pub struct Facet<'a> {
    pub family: &'static str,
    pub name: &'static str,
    pub values: Vec<(&'static str, Vec<&'a Connector>)>,
}

impl Facet<'_> {
    /// The values that have connectors, and so pages.
    pub fn present(&self) -> impl Iterator<Item = &(&'static str, Vec<&Connector>)> {
        self.values.iter().filter(|(_, cs)| !cs.is_empty())
    }
}

/// Every facet of every family, in page order, with the statuses the fixtures prove (the same
/// index every connector page reads, so a status never links to a page that is not there).
pub fn facets(reg: &Registry) -> Vec<Facet<'_>> {
    let conns = &reg.connectors;
    let idx = proven_index(reg);
    let status: BTreeMap<&str, &'static str> = conns
        .iter()
        .map(|c| (c.id.as_str(), derive(reg, c, &idx).status))
        .collect();
    let mut out = Vec::new();
    for (family, _) in FAMILIES {
        for (name, _) in FACETS {
            let dom = domain(family, name);
            if dom.is_empty() {
                continue;
            }
            let values = dom
                .into_iter()
                .map(|v| {
                    let have: Vec<&Connector> = conns
                        .iter()
                        .filter(|c| {
                            c.family == family
                                && value_of(c, name, status[c.id.as_str()]) == Some(v)
                        })
                        .collect();
                    (v, have)
                })
                .collect();
            out.push(Facet {
                family,
                name,
                values,
            });
        }
    }
    out
}

/// The facets `gf-atlas.js` filters by: the strings of its `const FACETS = [...]`.
pub fn script_facets(js: &str) -> Vec<String> {
    let Some(start) = js.find("const FACETS = [") else {
        return Vec::new();
    };
    let rest = &js[start + "const FACETS = [".len()..];
    let list = &rest[..rest.find(']').unwrap_or(0)];
    list.split(',')
        .map(|s| s.trim().trim_matches(|c| c == '\'' || c == '"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// A facet the explorer filters by with no page per value is a query string only, and is
/// refused; so is a facet with pages that the explorer cannot filter to (the value pages link
/// into the explorer filtered by their value).
pub fn facet_parity(script: &[String]) -> Vec<String> {
    let mut probs = Vec::new();
    for f in script {
        if f != RELATION_FACET && !FACETS.iter().any(|(n, _)| n == f) {
            probs.push(format!(
                "{EXPLORER_SCRIPT}: facet '{f}' is a query string only; every facet value is a \
                 page of its own (add it to FACETS in xtask/src/connectors.rs) or it is removed"
            ));
        }
    }
    for (n, _) in FACETS.iter().chain([(RELATION_FACET, "")].iter()) {
        if !script.iter().any(|f| f == n) {
            probs.push(format!(
                "{EXPLORER_SCRIPT}: cannot filter by '{n}', which the value pages link into"
            ));
        }
    }
    probs
}

/// Every text a facet and its values need, in one language, missing or empty: each facet's
/// label and introduction, each value's label and explanation. A value page explains itself,
/// so a value without its text has no page and the generator refuses it.
pub fn missing_texts(ui: &BTreeMap<String, String>) -> Vec<String> {
    let mut keys = BTreeSet::new();
    for (family, _) in FAMILIES {
        for (name, prefix) in FACETS {
            let dom = domain(family, name);
            if dom.is_empty() {
                continue;
            }
            keys.insert(format!("cfacet_{name}"));
            keys.insert(format!("cfacet_{name}_text"));
            for v in dom {
                keys.insert(format!("{prefix}{v}"));
                keys.insert(format!("{prefix}{v}_text"));
            }
        }
    }
    keys.into_iter()
        .filter(|k| ui.get(k).is_none_or(|t| t.trim().is_empty()))
        .collect()
}

fn check_facets(ctx: &Ctx, probs: &mut Vec<String>) {
    let reg = ctx.reg;
    for lang in LANGS {
        for k in missing_texts(reg.site.ui.get(lang)) {
            probs.push(format!(
                "facet text ui.{lang}.{k} is missing: every facet value is a page and explains \
                 itself in both languages (registry/site.toml)"
            ));
        }
    }
    // Routes: a segment per facet and value, unique where they meet, and never a connector's.
    for (family, _) in FAMILIES {
        for lang in LANGS {
            let mut facet_segs = BTreeMap::new();
            for (name, _) in FACETS {
                let dom = domain(family, name);
                if dom.is_empty() {
                    continue;
                }
                let seg = facet_segment(reg, name, lang);
                if seg.is_empty() {
                    probs.push(format!(
                        "facet {family}/{name} ({lang}): empty route segment"
                    ));
                }
                if let Some(prev) = facet_segs.insert(seg.clone(), name) {
                    probs.push(format!(
                        "facets {family}/{prev} and {family}/{name} ({lang}): one route segment '{seg}'"
                    ));
                }
                let hub = facet_path(reg, family, name, lang);
                if let Some(c) = reg.connectors.iter().find(|c| c.path(lang) == hub) {
                    probs.push(format!(
                        "facet {family}/{name} ({lang}): route {hub} is connector {}'s",
                        c.id
                    ));
                }
                let mut value_segs = BTreeMap::new();
                for v in dom {
                    let vs = value_segment(reg, name, v, lang);
                    if vs.is_empty() {
                        probs.push(format!(
                            "facet {family}/{name} value {v} ({lang}): empty route segment"
                        ));
                    }
                    if let Some(prev) = value_segs.insert(vs.clone(), v) {
                        probs.push(format!(
                            "facet {family}/{name} ({lang}): values {prev} and {v} share the route segment '{vs}'"
                        ));
                    }
                }
            }
        }
    }
    match std::fs::read_to_string(ctx.root.join(EXPLORER_SCRIPT)) {
        Ok(js) => probs.extend(facet_parity(&script_facets(&js))),
        Err(e) => probs.push(format!("{EXPLORER_SCRIPT}: {e}")),
    }
}

/// A connector's derived status and the evidence for it: (status, simulated-by refs with their
/// element kind, the real adapter with its registry status and summary).
pub struct Derived {
    pub status: &'static str,
    pub simulated: Vec<(String, &'static str)>,
    pub adapter: Option<(String, &'static str, &'static str)>,
}

/// The status of a connector: the best of what models it. An element connectors share (one simulated
/// release, one kind of attestation, one kind of activity) tells nothing about one of them, so it
/// confers `simulated` only to a connector whose own content some run hands over.
pub fn derive(
    reg: &Registry,
    c: &Connector,
    idx: &BTreeMap<String, (&'static str, &'static str)>,
) -> Derived {
    let own = reg
        .nav
        .documents(&c.id)
        .iter()
        .any(|d| reg.exercised.contains(&format!("document.{d}")));
    let mut status = "proposed";
    let mut simulated = Vec::new();
    for r in &c.simulated_by {
        if let Some((kind, s)) = idx.get(r) {
            simulated.push((r.clone(), *kind));
            let s = if *s == "simulated" && !own && nav::shared_element(r) {
                "documented"
            } else {
                *s
            };
            if rank(s) > rank(status) {
                status = s;
            }
        }
    }
    let adapter = c.adapter.as_ref().and_then(|id| {
        ADAPTERS
            .iter()
            .find(|a| a.id == id)
            .map(|a| (a.id.to_string(), a.status, a.summary))
    });
    if let Some((id, _, _)) = &adapter {
        if let Some((_, s)) = idx.get(id) {
            if rank(s) > rank(status) {
                status = s;
            }
        }
    }
    Derived {
        status,
        simulated,
        adapter,
    }
}

/// Where a connector stands in the connector contract (ADR 0018), read from `gf_connect`'s
/// registry and never typed: built, and verified against the provider's emulator, or pending with
/// the issue that builds it and the core issues it waits for. It is a level of verification beside
/// the status, not a rung of it: a public or key connector built here still reads as documented
/// (I0058), because no example publishes or hands over a key.
pub fn contract(c: &Connector) -> Option<Value> {
    use gf_connect::registry::{find, Connector as C};
    match find(&c.id)? {
        // Both are gf_connect's derivations, said on every built connector, true or false: whether a
        // host accepts it (a host runtime and nothing awaited), and whether it is operational (a run
        // against the real provider on record as well).
        C::Built { descriptor, .. } => Some(json!({
            "state": "built",
            "verified": "emulator",
            "idempotency_window": descriptor.idempotency_window,
            "config_version": descriptor.config_version,
            "settings": descriptor.settings,
            "host_accepts": descriptor.host_accepts(),
            "operational": descriptor.operational(),
            "awaits": descriptor.awaits,
        })),
        k @ C::Pending { issue, blocker, .. } => Some(json!({
            "state": if k.declined() { "declined" } else { "pending" },
            "issue": issue,
            "waits_for": waits_for(blocker),
        })),
    }
}

/// The issue ids a pending connector's blocker names, in order: every `I` and four digits.
pub fn waits_for(blocker: &str) -> Vec<String> {
    blocker
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| {
            s.len() == 5 && s.starts_with('I') && s[1..].bytes().all(|b| b.is_ascii_digit())
        })
        .map(str::to_string)
        .collect()
}

/// What a page says about the contract, in its language.
fn contract_text(reg: &Registry, c: &Connector, lang: &str) -> Option<Value> {
    let k = contract(c)?;
    Some(if k["state"] == "built" {
        let text = if k["host_accepts"] == true {
            "c_contract_built"
        } else {
            "c_contract_built_simulator"
        };
        json!({"state": "built", "operational": k["operational"], "text": reg.ui(lang, text)})
    } else {
        let waits: Vec<Value> = k["waits_for"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| {
                let i = i.as_str().unwrap_or_default();
                json!({"issue": i, "text": reg.ui(lang, &format!("c_waits_{i}"))})
            })
            .collect();
        let state = k["state"].as_str().unwrap_or_default();
        json!({"state": state, "issue": k["issue"], "text": reg.ui(lang, &format!("c_contract_{state}")), "waits_for": waits})
    })
}

/// The file of example plans the forms offer, read by the page when a form is first used.
pub const FORM_PLANS: &str = "gen/form/plans.json";

/// How many recipients the form's example names: as many as the fullest case the rules accept, or
/// two when no case names any.
fn fill_recipients(m: &modules::Config) -> usize {
    let accepted = m.cases.iter().filter(|k| k.refused.is_empty());
    match accepted.map(|k| k.recipients.len()).max() {
        Some(0) | None => 2,
        Some(n) => n,
    }
}

/// The configuration form of a built connector: its settings, the words of every refusal, its
/// rules and the cases they are tested with, all from its folder.
fn form(reg: &Registry, c: &Connector, lang: &str, gh: impl Fn(&str) -> String) -> Option<Value> {
    let m = reg.modules.configs.get(&c.id)?;
    let d = gf_connect::registry::find(&c.id)?.descriptor();
    let refusals = || reg.modules.refusals.iter().chain(&m.refusals);
    let word = |cs: &str, en: &str| if lang == "cs" { cs } else { en }.to_string();
    let mut problems: Map<String, Value> = gf_connect::binding::CODES
        .iter()
        .map(|k| (k.to_string(), json!(reg.ui(lang, &format!("cproblem_{k}")))))
        .collect();
    problems.extend(refusals().map(|(k, r)| (k.clone(), json!(word(&r.cs, &r.en)))));
    let settings: Vec<Value> = m
        .settings
        .iter()
        .map(|(name, s)| {
            let w = if lang == "cs" { &s.cs } else { &s.en };
            json!({"name": name, "kind": s.kind.name(), "required": s.required,
                   "label": w.label, "help": w.help, "example": s.example})
        })
        .collect();
    let cases: Vec<Value> = m
        .cases
        .iter()
        .map(|k| {
            let why: Vec<&Value> = k.refused.iter().filter_map(|r| problems.get(r)).collect();
            json!({"name": k.name, "refused": why})
        })
        .collect();
    // A plan's own title is part of what was signed and stays English; the reader chooses by the
    // name its template has. A plan only safety sessions run has no template, so its name is here.
    let mut titles: Map<String, Value> = reg
        .templates
        .iter()
        .map(|t| (t.id.clone(), json!(word(&t.title.cs, &t.title.en))))
        .collect();
    titles.insert(
        "walk-home".into(),
        json!(reg.ui(lang, "cform_plan_walk_home")),
    );
    Some(json!({
        "connector": c.id,
        "titles": titles,
        "trial": gf_connect::trial::of(&c.id).map(|t| trial(reg, &t, lang))
            .or_else(|| gf_connect::notice::of(&c.id).map(|n| notice(reg, &n, lang))),
        "untried": c.get(lang).untried,
        "schema": gf_connect::binding::BINDING_SCHEMA,
        "config_version": m.version,
        "channels": d.channels,
        "recipients": c.family == "release" && !d.public,
        "fill": fill_recipients(m),
        "proof": d.proof,
        "host_accepts": d.host_accepts(),
        "settings": settings,
        "problems": problems,
        "plans": FORM_PLANS,
        "rules": m.rules,
        "cases": cases,
        "source": gh(&format!("{}/{}", modules::DIR, c.id)),
    }))
}

/// How the reader's application is opened with a message.
/// One without a way to hand the message over is reached through the system's own share sheet.
const CARRIERS: [(&str, &str); 13] = [
    ("email", "mailto:?subject={subject}&body={body}"),
    ("sms", "sms:?&body={body}"),
    ("telegram", "tg://msg_url?url={page}&text={body}"),
    ("matrix", ""),
    ("team_chat", ""),
    ("webhook", ""),
    ("git", ""),
    ("attestation", ""),
    ("notice_mail", "mailto:?subject={subject}&body={body}"),
    ("notice_sms", "sms:?&body={body}"),
    ("notice_messenger", ""),
    ("notice_team", ""),
    ("file", ""),
];
/// The verdicts of a trial by the rule that gave them, and the words for each; a rule with no words
/// of its own is `other`.
const TRIAL_RULES: [(&str, &str); 3] = [
    ("evidence.accepted.late_confirmation", "late"),
    (gf_connect::trial::WINDOW_OVER, "window_over"),
    ("other", "other"),
];
/// Those only an answer with a code meets, and those only a signed one does.
const CODE_RULES: [(&str, &str); 3] = [
    ("evidence.accepted.deliberate_confirmation", "confirmed"),
    ("evidence.ignored.activity_is_not_confirmation", "no_code"),
    ("evidence.rejected.bad_code", "bad_code"),
];
const SIGNED_RULES: [(&str, &str); 6] = [
    ("attestation.no_contact", "attested"),
    (
        "evidence.accepted.deliberate_confirmation",
        "signed_confirmed",
    ),
    ("evidence.ignored.activity_is_not_confirmation", "no_answer"),
    ("evidence.rejected.signature_mismatch", "bad_signature"),
    ("evidence.rejected.bad_signature_encoding", "bad_signature"),
    ("evidence.rejected.malformed", "malformed"),
];

const NOTICE_RULES: [(&str, &str); 3] = [
    (gf_connect::notice::WHOLE, "notice_whole"),
    (gf_connect::notice::CHANGED, "notice_changed"),
    (gf_connect::notice::OTHER, "notice_other"),
];

/// Whether a reader can try a connector in a browser.
pub fn tried(id: &str) -> bool {
    gf_connect::trial::of(id).is_some() || gf_connect::notice::of(id).is_some()
}

/// The real trial of a connector that sends (ADR 0027): the words around a message it words itself.
fn notice(reg: &Registry, n: &gf_connect::notice::Notice, lang: &str) -> Value {
    let ui = |key: String| json!(reg.ui(lang, &format!("ctrial_{key}")));
    let link = CARRIERS.iter().find(|(kind, _)| *kind == n.carrier);
    let mut out = json!({
        "notice": true, "file": n.means == "file", "signed": false, "attests": false, "title": ui("title".into()),
        "link": link.expect("a trial has a way to open its message").1,
        "skipped": n.skipped.iter().map(|s| ui(format!("skip_{s}"))).collect::<Vec<_>>(),
    });
    for part in ["lead", "start"] {
        out[part] = ui(format!("{}_{part}", n.carrier));
    }
    if n.means == "file" {
        for part in ["again", "digest", "back", "back_help"] {
            out[part] = ui(format!("file_{part}"));
        }
        for (outcome, rule) in [("confirmed", "file_whole"), ("refused", "file_changed")] {
            out["outcomes"][outcome] = ui(format!("outcome_{rule}"));
            out["rules"][rule] = ui(format!("rule_{rule}"));
        }
        return out;
    }
    for part in [
        "sent",
        "again",
        "answer",
        "answer_help",
        "body",
        "judge",
        "copied",
    ] {
        out[part] = ui(format!("notice_{part}"));
    }
    for outcome in ["confirmed", "refused"] {
        out["outcomes"][outcome] = ui(format!("outcome_notice_{outcome}"));
    }
    for (rule, word) in NOTICE_RULES {
        out["rules"][rule] = ui(format!("rule_{word}"));
    }
    out
}

/// The real trial of a connector in the reader's browser (ADR 0027): its words, and how its
/// message is opened.
fn trial(reg: &Registry, t: &gf_connect::trial::Trial, lang: &str) -> Value {
    let ui = |key: String| json!(reg.ui(lang, &format!("ctrial_{key}")));
    let link = CARRIERS.iter().find(|(kind, _)| *kind == t.carrier);
    let mut out = json!({
        "link": link.expect("a trial has a way to open its message").1,
        "skipped": t.skipped.iter().map(|s| ui(format!("skip_{s}"))).collect::<Vec<_>>(),
    });
    let signed = t.means == "signature";
    out["signed"] = json!(signed);
    out["attests"] = json!(t.after_silence);
    let (own, shared): (&[&str], &[&str]) = if signed {
        (
            &["lead"],
            &["signed_start", "signed_answer", "signed_answer_help"],
        )
    } else {
        (
            &["lead", "start", "sent", "again"],
            &["answer", "answer_help", "subject", "body"],
        )
    };
    for part in own {
        out[part] = ui(format!("{}_{part}", t.carrier));
    }
    for part in ["title", "judge", "copied"] {
        out[part] = ui(part.into());
    }
    for part in shared {
        out[part.trim_start_matches("signed_")] = ui(part.to_string());
    }
    for outcome in ["confirmed", "late", "refused"] {
        let whose = if t.after_silence { "attested_" } else { "" };
        out["outcomes"][outcome] = ui(format!("outcome_{whose}{outcome}"));
    }
    let means: &[_] = if signed { &SIGNED_RULES } else { &CODE_RULES };
    for (rule, word) in TRIAL_RULES.iter().chain(means) {
        out["rules"][*rule] = ui(format!("rule_{word}"));
    }
    out
}

/// The derived status of every connector, by id.
pub fn statuses(reg: &Registry) -> BTreeMap<&str, &'static str> {
    let idx = proven_index(reg);
    reg.connectors
        .iter()
        .map(|c| (c.id.as_str(), derive(reg, c, &idx).status))
        .collect()
}

/// What search engines and language models read about a connector: its status, then its
/// description (I0055). The page itself shows the status as a badge.
fn described(reg: &Registry, c: &Connector, status: &str, lang: &str) -> String {
    let label = reg.ui(lang, &format!("status_{status}"));
    let mut letters = label.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{first}{}. {}", letters.as_str(), c.get(lang).description)
}

// ---------------------------------------------------------------------------------------------
// Checks

pub fn check(ctx: &mut Ctx) {
    let reg = ctx.reg;
    let idx = proven_index(reg);
    let mut probs = Vec::new();
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    let use_cases: BTreeSet<&str> = reg.use_cases.iter().map(|u| u.id.as_str()).collect();
    let all: BTreeSet<&str> = reg.connectors.iter().map(|c| c.id.as_str()).collect();
    for c in &reg.connectors {
        let at = format!("connector {}", c.id);
        if !ids.insert(c.id.as_str()) {
            probs.push(format!("{at}: duplicate id"));
        }
        let Some((_, groups)) = FAMILIES.iter().find(|(f, _)| *f == c.family) else {
            probs.push(format!("{at}: unknown family '{}'", c.family));
            continue;
        };
        if !groups.contains(&c.group.as_str()) {
            probs.push(format!("{at}: unknown group '{}'", c.group));
        }
        let roles = ROLES.iter().find(|(f, _)| *f == c.family).unwrap().1;
        if !roles.contains(&c.role.as_str()) {
            probs.push(format!(
                "{at}: role '{}' is not a {} role",
                c.role, c.family
            ));
        }
        if !SENSITIVITY.contains(&c.sensitivity.as_str()) {
            probs.push(format!("{at}: unknown sensitivity '{}'", c.sensitivity));
        }
        let release = c.family == "release";
        match (&c.visibility, release) {
            (Some(v), true) if VISIBILITY.contains(&v.as_str()) => {}
            (None, false) => {}
            (v, _) => probs.push(format!(
                "{at}: visibility {v:?} (release needs one of {VISIBILITY:?}, detection none)"
            )),
        }
        match (&c.reversibility, release) {
            (Some(v), true) if REVERSIBILITY.contains(&v.as_str()) => {}
            (None, false) => {}
            (v, _) => probs.push(format!(
                "{at}: reversibility {v:?} (release needs one of {REVERSIBILITY:?}, detection none)"
            )),
        }
        if c.idempotent.is_some() != release {
            probs.push(format!(
                "{at}: idempotent is for release connectors only, and required there"
            ));
        }
        // A built connector's provider decides whether a repeat duplicates nothing: only a key it
        // drops forever makes it so. (That the contract's registry holds every catalog connector
        // is gf-connect's own test, which reads this catalog.)
        match gf_connect::registry::find(&c.id) {
            None => {}
            Some(gf_connect::registry::Connector::Built { descriptor, .. }) => {
                let forever =
                    descriptor.idempotency_window == Some(gf_connect::descriptor::FOREVER);
                if release && c.idempotent != Some(forever) {
                    probs.push(format!(
                        "{at}: idempotent = {:?}, but its provider {} (gf-connect)",
                        c.idempotent,
                        if forever {
                            "drops every repeat"
                        } else {
                            "may act on a repeat"
                        }
                    ));
                }
            }
            Some(gf_connect::registry::Connector::Pending { blocker, .. }) => {
                for i in waits_for(blocker) {
                    for lang in ["cs", "en"] {
                        if !reg.site.ui.get(lang).contains_key(&format!("c_waits_{i}")) {
                            probs.push(format!(
                                "{at}: no c_waits_{i} ({lang}) in registry/site.toml"
                            ));
                        }
                    }
                }
            }
        }
        // Honesty: a public disclosure is irreversible and never critical-by-default silent; a
        // secret is never published.
        if c.role == "public-disclosure" && c.visibility.as_deref() != Some("public") {
            probs.push(format!(
                "{at}: a public disclosure must declare visibility 'public'"
            ));
        }
        if c.group == "secrets" && c.visibility.as_deref() == Some("public") {
            probs.push(format!("{at}: secret material is never released publicly"));
        }
        if c.group == "secrets" && c.sensitivity != "critical" {
            probs.push(format!("{at}: secret material is 'critical'"));
        }
        for r in &c.simulated_by {
            if !idx.contains_key(r) {
                probs.push(format!(
                    "{at}: simulated_by '{r}' is nothing the engine has"
                ));
            }
        }
        if let Some(a) = &c.adapter {
            if !ADAPTERS.iter().any(|x| x.id == a) {
                probs.push(format!(
                    "{at}: adapter '{a}' is not in the engine's adapter registry"
                ));
            }
        }
        for u in &c.use_cases {
            if !use_cases.contains(u.as_str()) {
                probs.push(format!("{at}: unknown use case '{u}'"));
            }
        }
        if c.use_cases.is_empty() {
            probs.push(format!("{at}: names no use case"));
        }
        if !c.use_cases.contains(&c.demo) {
            probs.push(format!(
                "{at}: demo '{}' is not among its use cases",
                c.demo
            ));
        }
        if c.audiences.is_empty() {
            probs.push(format!("{at}: names no audience"));
        }
        for a in &c.audiences {
            match reg.audiences.iter().find(|x| &x.id == a) {
                None => probs.push(format!("{at}: unknown audience '{a}'")),
                // An audience lists the connector groups its situation uses; a tag outside them
                // puts an unrelated connector on its page (journalists listed SSH key handover).
                Some(x) if !x.connector_groups.contains(&c.group) => probs.push(format!(
                    "{at}: audience '{a}' uses no '{}' connectors (its connector_groups)",
                    c.group
                )),
                Some(_) => {}
            }
        }
        for r in &c.related {
            if !all.contains(r.as_str()) || r == &c.id {
                probs.push(format!("{at}: related '{r}' is no other connector"));
            }
        }
        for lang in LANGS {
            let t = c.get(lang);
            let p = c.path(lang);
            if !paths.insert(p.clone()) {
                probs.push(format!("{at}: route {p} is taken"));
            }
            let n = chars(&described(reg, c, derive(reg, c, &idx).status, lang));
            if !(DESC_MIN..=DESC_MAX).contains(&n) {
                probs.push(format!(
                    "{at} ({lang}): description with its status is {n} characters, want {DESC_MIN}..{DESC_MAX}"
                ));
            }
            if chars(&t.title) > TITLE_MAX {
                probs.push(format!(
                    "{at} ({lang}): title is {} characters, want at most {TITLE_MAX}",
                    chars(&t.title)
                ));
            }
            if t.pipeline.len() != 5 {
                probs.push(format!(
                    "{at} ({lang}): pipeline has {} stages, want 5",
                    t.pipeline.len()
                ));
            }
            if t.permissions.is_empty()
                || t.configure.is_empty()
                || t.inputs.is_empty()
                || t.outputs.is_empty()
            {
                probs.push(format!(
                    "{at} ({lang}): permissions, configure, inputs and outputs are required"
                ));
            }
            if t.faq.len() < 2 {
                probs.push(format!("{at} ({lang}): at least two questions and answers"));
            }
            if release && (t.payload.is_empty() || t.visibility_note.is_none()) {
                probs.push(format!(
                    "{at} ({lang}): a release connector says what it delivers and who can read it"
                ));
            }
            if !release && (!t.payload.is_empty() || t.visibility_note.is_some()) {
                probs.push(format!(
                    "{at} ({lang}): payload and visibility_note are for release connectors"
                ));
            }
            for (field, text) in [
                ("what", &t.what),
                ("who", &t.who),
                ("valid", &t.valid),
                ("threats", &t.threats),
                ("failure", &t.failure),
                ("timing", &t.timing),
                ("retention", &t.retention),
                ("interacts", &t.interacts),
                ("demo", &t.demo),
                ("not_built", &t.not_built),
                ("story", &t.story),
                ("name", &t.name),
            ] {
                if text.trim().is_empty() {
                    probs.push(format!("{at} ({lang}): {field} is empty"));
                }
            }
            let built = reg.modules.configs.contains_key(&c.id);
            if (built && !tried(&c.id)) != t.untried.is_some() {
                probs.push(format!(
                    "{at} ({lang}): untried says why a built connector has no trial, and only there"
                ));
            }
            let faq = t.faq.iter().map(|f| f.a.as_str());
            let own = [
                &t.what,
                &t.valid,
                &t.failure,
                &t.timing,
                &t.interacts,
                &t.demo,
                &t.story,
            ]
            .into_iter()
            .map(String::as_str)
            .chain(t.configure.iter().map(String::as_str))
            .chain(faq);
            for p in own.flat_map(promises) {
                probs.push(format!("{at} ({lang}): {p}"));
            }
            if sensitive(&format!("{} {}", t.story, t.demo)) {
                probs.push(format!("{at} ({lang}): text looks like a real credential; use an obviously synthetic one"));
            }
        }
        let other_lang_slug = (c.slug_cs.as_str(), c.slug_en.as_str());
        if other_lang_slug.0.is_empty() || other_lang_slug.1.is_empty() {
            probs.push(format!("{at}: both slugs are required"));
        }
    }
    for (fam, groups) in FAMILIES {
        for g in groups.iter() {
            if !reg
                .connectors
                .iter()
                .any(|c| c.family == fam && c.group == *g)
            {
                probs.push(format!("connector group {fam}/{g} is empty"));
            }
        }
    }
    probs.extend(repeated_limits(&reg.connectors));
    check_facets(ctx, &mut probs);
    for p in probs {
        ctx.problem(p);
    }
}

/// The sentences about limits that two connectors share (I0174). What can go wrong, what happens
/// then and what is not built belong to one connector: a sentence that fits two says nothing
/// about either. The rules every plan keeps (what triggers an effect, what is recorded) may repeat.
fn repeated_limits(connectors: &[Connector]) -> Vec<String> {
    let mut probs = Vec::new();
    for lang in LANGS {
        let mut said: BTreeMap<&str, &str> = BTreeMap::new();
        for c in connectors {
            let t = c.get(lang);
            for (field, text) in [
                ("threats", t.threats.as_str()),
                ("failure", &t.failure),
                ("not_built", &t.not_built),
                ("untried", t.untried.as_deref().unwrap_or_default()),
            ] {
                for s in text.split_inclusive(['.', '!', '?']).map(str::trim) {
                    let first = *said.entry(s).or_insert(&c.id);
                    if first != c.id {
                        probs.push(format!(
                            "connector {} ({lang}): {field} repeats a sentence of '{first}': \"{s}\"",
                            c.id
                        ));
                    }
                }
            }
        }
    }
    probs
}

/// A crude guard: text that looks like a live credential (a private-key armour, a cloud key id,
/// a long token) never reaches a public page.
pub fn sensitive(text: &str) -> bool {
    text.contains("PRIVATE KEY-----")
        || text.contains("AKIA")
        || text.contains("ghp_")
        || text.contains("xoxb-")
        || text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w.len() >= 40 && w.chars().any(|c| c.is_ascii_digit()))
}

// ---------------------------------------------------------------------------------------------
// Pages

pub fn link(c: &Connector, lang: &str, status: &str, reg: &Registry) -> Value {
    let t = c.get(lang);
    json!({
        "id": c.id, "title": t.name, "description": t.description, "path": c.path(lang),
        "status": status, "status_label": reg.ui(lang, &format!("status_{status}")),
        "family": c.family, "group": c.group, "role": c.role,
        "role_label": reg.ui(lang, &format!("crole_{}", c.role)),
        "group_label": reg.ui(lang, &format!("cgroup_{}", c.group)),
        "sensitivity": c.sensitivity,
        "sensitivity_label": reg.ui(lang, &format!("csens_{}", c.sensitivity)),
        "visibility": c.visibility, "reversibility": c.reversibility,
        "visibility_label": c.visibility.as_ref().map(|v| reg.ui(lang, &format!("cvis_{v}"))),
        "reversibility_label": c.reversibility.as_ref().map(|v| reg.ui(lang, &format!("crev_{v}"))),
        "use_cases": c.use_cases,
    })
}

fn family_kind(family: &str) -> Kind {
    if family == "detection" {
        Kind::DetectionConnectors
    } else {
        Kind::ReleaseConnectors
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

/// A translation with `{name}` placeholders filled in.
fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(template.to_string(), |t, (k, v)| {
        t.replace(&format!("{{{k}}}"), v)
    })
}

fn family_title(reg: &Registry, lang: &str, family: &str) -> String {
    reg.site
        .sections
        .get(lang)
        .get(&format!("connectors_{family}"))
        .cloned()
        .unwrap_or_default()
}

/// The title and description of a facet's page: the facet and the family, then the facet's
/// explanation.
fn hub_head(reg: &Registry, lang: &str, family: &str, facet: &str) -> (String, String) {
    let fam = family_title(reg, lang, family);
    let title = format!("{} · {fam}", reg.ui(lang, &format!("cfacet_{facet}")));
    let text = reg.ui(lang, &format!("cfacet_{facet}_text"));
    let desc = fill(
        &reg.ui(lang, "cf_hub_desc"),
        &[("text", &text), ("family", &lower_first(&fam))],
    );
    (title, desc)
}

/// The title and description of a value's page: the facet, the value and the family, then the
/// value's explanation and its derived count.
fn value_head(
    reg: &Registry,
    lang: &str,
    family: &str,
    facet: &str,
    value: &str,
    n: usize,
) -> (String, String) {
    let fam = family_title(reg, lang, family);
    let title = format!(
        "{}: {} · {fam}",
        reg.ui(lang, &format!("cfacet_{facet}")),
        reg.ui(lang, &format!("{}{value}", prefix(facet)))
    );
    let text = reg.ui(lang, &format!("{}{value}_text", prefix(facet)));
    let desc = fill(
        &reg.ui(lang, "cf_value_desc"),
        &[("text", &text), ("family", &fam), ("n", &n.to_string())],
    );
    (title, desc)
}

/// The facet pages of one language: per family and facet one page with every value of the
/// facet, and per value with connectors one page with those connectors, how they divide along
/// the family's other facets, the sibling values, the same value in the other family, their use
/// cases and a way into the explorer filtered to it.
fn facet_pages(
    ctx: &Ctx,
    lang: &str,
    model: &[Facet],
    derived: &BTreeMap<&str, Derived>,
    out: &mut Vec<Page>,
) {
    let reg = ctx.reg;
    let sec = reg.site.sections.get(lang);
    let home = crumb_home(reg, lang);
    let root_crumb = (
        sec.get("connectors").cloned().unwrap_or_default(),
        route(Kind::Connectors, lang, None),
    );
    let label = |facet: &str| reg.ui(lang, &format!("cfacet_{facet}"));
    let vlabel = |facet: &str, v: &str| reg.ui(lang, &format!("{}{v}", prefix(facet)));
    let vtext = |facet: &str, v: &str| reg.ui(lang, &format!("{}{v}_text", prefix(facet)));
    for f in model {
        let fam = f.family;
        let fam_crumb = (
            family_title(reg, lang, fam),
            route(family_kind(fam), lang, None),
        );
        let hub = facet_path(reg, fam, f.name, lang);
        let others: Vec<Value> = model
            .iter()
            .filter(|g| g.family == fam)
            .map(|g| {
                json!({"facet": g.name, "title": label(g.name), "current": g.name == f.name,
                       "path": facet_path(reg, fam, g.name, lang)})
            })
            .collect();
        let values: Vec<Value> = f
            .values
            .iter()
            .map(|(v, cs)| {
                let mut o = json!({"value": v, "label": vlabel(f.name, v),
                                   "text": vtext(f.name, v), "count": cs.len()});
                if !cs.is_empty() {
                    o["path"] = json!(value_path(reg, fam, f.name, v, lang));
                    o["explore"] = json!(explore_path(fam, f.name, v, lang));
                }
                o
            })
            .collect();
        let (title, description) = hub_head(reg, lang, fam, f.name);
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("connector-facet"));
        extra.insert("family".into(), json!(fam));
        extra.insert("facet".into(), json!(f.name));
        extra.insert("facet_label".into(), json!(label(f.name)));
        extra.insert(
            "facet_text".into(),
            json!(reg.ui(lang, &format!("cfacet_{}_text", f.name))),
        );
        extra.insert("explore".into(), json!(route(family_kind(fam), lang, None)));
        extra.insert("values".into(), json!(values));
        // The values that have pages, for the page's ItemList.
        extra.insert(
            "linked".into(),
            json!(f
                .present()
                .map(|(v, _)| json!({"label": vlabel(f.name, v),
                                     "path": value_path(reg, fam, f.name, v, lang)}))
                .collect::<Vec<_>>()),
        );
        extra.insert("facets".into(), json!(&others));
        out.push(Page {
            kind: facet_kind(fam, false),
            lang: lang.into(),
            path: hub.clone(),
            alt: facet_path(reg, fam, f.name, other(lang)),
            title: title.clone(),
            description,
            template: "gf/connector-facet.html",
            weight: None,
            crumbs: vec![home.clone(), root_crumb.clone(), fam_crumb.clone()],
            social: social("facet", &format!("{fam}-{}", f.name), lang, title),
            extra,
            masthead: None,
            body: String::new(),
        });
        for (v, cs) in f.present() {
            let items: Vec<Value> = cs
                .iter()
                .map(|c| link(c, lang, derived[c.id.as_str()].status, reg))
                .collect();
            // How the same connectors divide along the family's other facets.
            let breakdown: Vec<Value> = model
                .iter()
                .filter(|g| g.family == fam && g.name != f.name)
                .map(|g| {
                    let vals: Vec<Value> = g
                        .values
                        .iter()
                        .filter_map(|(gv, gcs)| {
                            let n = cs
                                .iter()
                                .filter(|c| gcs.iter().any(|x| x.id == c.id))
                                .count();
                            (n > 0).then(|| {
                                json!({"value": gv, "label": vlabel(g.name, gv), "count": n,
                                       "path": value_path(reg, fam, g.name, gv, lang)})
                            })
                        })
                        .collect();
                    json!({"facet": g.name, "title": label(g.name),
                           "path": facet_path(reg, fam, g.name, lang), "values": vals})
                })
                .collect();
            let siblings: Vec<Value> = f
                .present()
                .filter(|(o, _)| o != v)
                .map(|(o, ocs)| {
                    json!({"value": o, "label": vlabel(f.name, o), "count": ocs.len(),
                           "path": value_path(reg, fam, f.name, o, lang)})
                })
                .collect();
            // The same value in the other family, when connectors there have it too.
            let other_family = model
                .iter()
                .filter(|g| g.family != fam && g.name == f.name)
                .flat_map(|g| g.present().map(move |p| (g.family, p)))
                .find(|(_, (gv, _))| gv == v)
                .map(|(gf, (_, gcs))| {
                    json!({"path": value_path(reg, gf, f.name, v, lang),
                           "title": family_title(reg, lang, gf), "count": gcs.len()})
                });
            // The use cases are the relation facet: their own pages list their connectors.
            let mut ucs: Vec<&str> = Vec::new();
            for c in cs {
                for u in &c.use_cases {
                    if !ucs.contains(&u.as_str()) {
                        ucs.push(u);
                    }
                }
            }
            let (title, description) = value_head(reg, lang, fam, f.name, v, cs.len());
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("connector-facet-value"));
            extra.insert("family".into(), json!(fam));
            extra.insert("facet".into(), json!(f.name));
            extra.insert("facet_label".into(), json!(label(f.name)));
            extra.insert(
                "facet_text".into(),
                json!(reg.ui(lang, &format!("cfacet_{}_text", f.name))),
            );
            extra.insert("value".into(), json!(v));
            extra.insert("value_label".into(), json!(vlabel(f.name, v)));
            extra.insert("value_text".into(), json!(vtext(f.name, v)));
            extra.insert("count".into(), json!(cs.len()));
            extra.insert("explore".into(), json!(explore_path(fam, f.name, v, lang)));
            extra.insert("hub".into(), json!({"path": hub, "title": label(f.name)}));
            extra.insert("items".into(), json!(items));
            extra.insert("breakdown".into(), json!(breakdown));
            extra.insert("siblings".into(), json!(siblings));
            extra.insert("other_family".into(), json!(other_family));
            extra.insert("facets".into(), json!(&others));
            extra.insert(
                "use_cases".into(),
                json!(ucs
                    .iter()
                    .map(|u| ctx.link_use_case(u, lang))
                    .collect::<Vec<_>>()),
            );
            out.push(Page {
                kind: facet_kind(fam, true),
                lang: lang.into(),
                path: value_path(reg, fam, f.name, v, lang),
                alt: value_path(reg, fam, f.name, v, other(lang)),
                title: title.clone(),
                description,
                template: "gf/connector-facet.html",
                weight: None,
                crumbs: vec![
                    home.clone(),
                    root_crumb.clone(),
                    fam_crumb.clone(),
                    (label(f.name), hub.clone()),
                ],
                social: social("facet", &format!("{fam}-{}-{v}", f.name), lang, title),
                extra,
                masthead: None,
                body: String::new(),
            });
        }
    }
}

pub fn pages(ctx: &mut Ctx, out: &mut Vec<Page>) {
    let reg = ctx.reg;
    let idx = proven_index(reg);
    let derived: BTreeMap<&str, Derived> = reg
        .connectors
        .iter()
        .map(|c| (c.id.as_str(), derive(reg, c, &idx)))
        .collect();
    let model = facets(reg);
    for lang in LANGS {
        let sec = reg.site.sections.get(lang);
        let home = crumb_home(reg, lang);
        let root_crumb = (
            sec.get("connectors").cloned().unwrap_or_default(),
            route(Kind::Connectors, lang, None),
        );
        // The atlas root: both families with their groups.
        let mut fams = Vec::new();
        for (fam, groups) in FAMILIES {
            let key = format!("connectors_{fam}");
            let items: Vec<Value> = reg
                .connectors
                .iter()
                .filter(|c| c.family == fam)
                .map(|c| link(c, lang, derived[c.id.as_str()].status, reg))
                .collect();
            fams.push(json!({
                "family": fam, "title": sec.get(&key).cloned().unwrap_or_default(),
                "description": sec.get(&format!("{key}_desc")).cloned().unwrap_or_default(),
                "path": route(family_kind(fam), lang, None), "count": items.len(),
                "groups": groups.iter().map(|g| json!({
                    "group": g, "label": reg.ui(lang, &format!("cgroup_{g}")),
                    "count": items.iter().filter(|i| i["group"] == *g).count(),
                    "path": value_path(reg, fam, "group", g, lang),
                })).collect::<Vec<_>>(),
            }));
        }
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("connectors"));
        extra.insert("families".into(), json!(fams));
        let rows = super::parts::rows(ctx.root, reg, lang);
        extra.insert("parts_table".into(), super::parts::table(reg, lang, &rows));
        let title = sec.get("connectors").cloned().unwrap_or_default();
        out.push(Page {
            kind: Kind::Connectors,
            lang: lang.into(),
            path: route(Kind::Connectors, lang, None),
            alt: route(Kind::Connectors, other(lang), None),
            title: title.clone(),
            description: sec.get("connectors_desc").cloned().unwrap_or_default(),
            template: "gf/connectors.html",
            weight: None,
            crumbs: vec![home.clone()],
            social: social("page", "connectors", lang, title),
            extra,
            masthead: None,
            body: String::new(),
        });
        // One explorer per family: cards with filterable facets and a comparison table.
        for (fam, groups) in FAMILIES {
            let key = format!("connectors_{fam}");
            let kind = family_kind(fam);
            let items: Vec<Value> = reg
                .connectors
                .iter()
                .filter(|c| c.family == fam)
                .map(|c| {
                    let mut v = link(c, lang, derived[c.id.as_str()].status, reg);
                    let t = c.get(lang);
                    v["what"] = json!(t.what);
                    v["inputs"] = json!(t.inputs);
                    v["outputs"] = json!(t.outputs);
                    v["use_case_titles"] = json!(c
                        .use_cases
                        .iter()
                        .filter_map(|u| ctx.use_case(u).map(|x| x.get(lang).title.clone()))
                        .collect::<Vec<_>>());
                    v
                })
                .collect();
            let fam_conns: Vec<&Connector> =
                reg.connectors.iter().filter(|c| c.family == fam).collect();
            // The facets: each value links to its own page and filters the cards here.
            let mut facets: Vec<Value> = model
                .iter()
                .filter(|f| f.family == fam)
                .map(|f| {
                    json!({"name": f.name, "label": reg.ui(lang, &format!("cfacet_{}", f.name)),
                           "path": facet_path(reg, fam, f.name, lang),
                           "values": f.present().map(|(v, cs)| json!({"value": v,
                               "label": reg.ui(lang, &format!("{}{v}", prefix(f.name))),
                               "path": value_path(reg, fam, f.name, v, lang),
                               "count": cs.len()})).collect::<Vec<_>>()})
                })
                .collect();
            let mut uc: Vec<String> = Vec::new();
            for c in &fam_conns {
                for u in &c.use_cases {
                    if !uc.contains(u) {
                        uc.push(u.clone());
                    }
                }
            }
            // The relation facet: its values are the use-case pages.
            facets.push(
                json!({"name": RELATION_FACET, "label": reg.ui(lang, "cfacet_use_case"),
                "values": uc.iter().filter_map(|u| ctx.use_case(u).map(|x| json!({"value": u,
                    "label": x.get(lang).title,
                    "path": route(Kind::UseCase, lang, Some(slug(lang, &x.slug_cs, &x.slug_en))),
                    "count": fam_conns.iter().filter(|c| c.use_cases.contains(u)).count()})))
                    .collect::<Vec<_>>()}),
            );
            let mut extra = Map::new();
            extra.insert("kind".into(), json!(format!("connectors-{fam}")));
            extra.insert("family".into(), json!(fam));
            extra.insert("items".into(), json!(items));
            extra.insert("facets".into(), json!(facets));
            extra.insert(
                "groups".into(),
                json!(groups
                    .iter()
                    .map(
                        |g| json!({"group": g, "label": reg.ui(lang, &format!("cgroup_{g}")),
                                    "path": value_path(reg, fam, "group", g, lang)})
                    )
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "other_family".into(),
                json!({"path": route(family_kind(if fam == "detection" {"release"} else {"detection"}), lang, None),
                       "title": sec.get(if fam == "detection" {"connectors_release"} else {"connectors_detection"}).cloned().unwrap_or_default()}),
            );
            let title = sec.get(&key).cloned().unwrap_or_default();
            out.push(Page {
                kind,
                lang: lang.into(),
                path: route(kind, lang, None),
                alt: route(kind, other(lang), None),
                title: title.clone(),
                description: sec.get(&format!("{key}_desc")).cloned().unwrap_or_default(),
                template: "gf/connectors-family.html",
                weight: None,
                crumbs: vec![home.clone(), root_crumb.clone()],
                social: social("page", &key, lang, title),
                extra,
                masthead: None,
                body: String::new(),
            });
        }
        // Every facet, and every value of it, is a page.
        facet_pages(ctx, lang, &model, &derived, out);
        // One page per connector.
        for c in &reg.connectors {
            let t = c.get(lang);
            let d = &derived[c.id.as_str()];
            let fam_key = format!("connectors_{}", c.family);
            let fam_crumb = (
                sec.get(&fam_key).cloned().unwrap_or_default(),
                route(family_kind(&c.family), lang, None),
            );
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("connector"));
            extra.insert("id".into(), json!(c.id));
            extra.insert("family".into(), json!(c.family));
            extra.insert("group".into(), json!(c.group));
            extra.insert(
                "group_label".into(),
                json!(reg.ui(lang, &format!("cgroup_{}", c.group))),
            );
            extra.insert("role".into(), json!(c.role));
            extra.insert(
                "role_label".into(),
                json!(reg.ui(lang, &format!("crole_{}", c.role))),
            );
            extra.insert(
                "role_text".into(),
                json!(reg.ui(lang, &format!("crole_{}_text", c.role))),
            );
            extra.insert("status".into(), json!(d.status));
            if let Some(k) = contract_text(reg, c, lang) {
                extra.insert("contract".into(), k);
            }
            if let Some(f) = form(reg, c, lang, |rel| ctx.gh(rel)) {
                extra.insert("form".into(), f);
            }
            extra.insert(
                "status_label".into(),
                json!(reg.ui(lang, &format!("status_{}", d.status))),
            );
            extra.insert(
                "simulated_by".into(),
                json!(d
                    .simulated
                    .iter()
                    .map(|(r, k)| json!({"ref": r, "kind": reg.ui(lang, &format!("cengine_{k}"))}))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "adapter".into(),
                json!(d
                    .adapter
                    .as_ref()
                    .map(|(id, s, sum)| json!({"id": id, "status": s, "summary": sum,
                    "label": reg.ui(lang, &format!("cadapter_{s}"))}))),
            );
            extra.insert(
                "adapters_source".into(),
                json!(ctx.gh("crates/gf-engine/src/adapters.rs")),
            );
            extra.insert("lead".into(), json!(t.description));
            extra.insert("sensitivity".into(), json!(c.sensitivity));
            extra.insert(
                "sensitivity_label".into(),
                json!(reg.ui(lang, &format!("csens_{}", c.sensitivity))),
            );
            if let Some(v) = &c.visibility {
                extra.insert("visibility".into(), json!(v));
                extra.insert(
                    "visibility_label".into(),
                    json!(reg.ui(lang, &format!("cvis_{v}"))),
                );
            }
            if let Some(v) = &c.reversibility {
                extra.insert("reversibility".into(), json!(v));
                extra.insert(
                    "reversibility_label".into(),
                    json!(reg.ui(lang, &format!("crev_{v}"))),
                );
            }
            if let Some(v) = c.idempotent {
                extra.insert("idempotent".into(), json!(v));
            }
            let mut facet_links = Map::new();
            for (name, _) in FACETS {
                if let Some(v) = value_of(c, name, d.status) {
                    facet_links.insert(
                        name.into(),
                        json!({"path": value_path(reg, &c.family, name, v, lang),
                               "label": reg.ui(lang, &format!("cfacet_{name}"))}),
                    );
                }
            }
            extra.insert("facet_links".into(), Value::Object(facet_links));
            extra.insert(
                "text".into(),
                serde_json::to_value(TextOut::from(t)).unwrap_or(Value::Null),
            );
            extra.insert(
                "graph_alt".into(),
                json!(format!(
                    "{}: {}",
                    reg.ui(lang, "cpipeline"),
                    t.pipeline.join(" → ")
                )),
            );
            let uc: Vec<Value> = c
                .use_cases
                .iter()
                .map(|u| ctx.link_use_case(u, lang))
                .collect();
            extra.insert("use_cases".into(), json!(uc));
            extra.insert(
                "audiences".into(),
                json!(c
                    .audiences
                    .iter()
                    .map(|a| ctx.link_audience(a, lang))
                    .collect::<Vec<_>>()),
            );
            // Related: declared both ways (a connector that names this one is related too).
            let mut rel: Vec<&str> = c.related.iter().map(String::as_str).collect();
            for o in &reg.connectors {
                if o.related.contains(&c.id) && !rel.contains(&o.id.as_str()) {
                    rel.push(o.id.as_str());
                }
            }
            let rel_links: Vec<Value> = rel
                .iter()
                .filter_map(|r| reg.connectors.iter().find(|x| x.id == *r))
                .map(|x| link(x, lang, derived[x.id.as_str()].status, reg))
                .collect();
            extra.insert("related".into(), json!(rel_links));
            // Shared use cases: the other family's connectors on the same use cases.
            let other_fam: Vec<Value> = reg
                .connectors
                .iter()
                .filter(|o| {
                    o.family != c.family && o.use_cases.iter().any(|u| c.use_cases.contains(u))
                })
                .map(|x| link(x, lang, derived[x.id.as_str()].status, reg))
                .collect();
            extra.insert("other_family".into(), json!(other_fam));
            let demo = ctx.use_case(&c.demo).expect("checked");
            extra.insert(
                "demo_sim".into(),
                json!({"path": route(Kind::Simulation, lang, Some(slug(lang, &demo.slug_cs, &demo.slug_en))),
                       "title": demo.get(lang).title}),
            );
            out.push(Page {
                kind: c.kind(),
                lang: lang.into(),
                path: c.path(lang),
                alt: c.path(other(lang)),
                title: t.title.clone(),
                description: described(reg, c, d.status, lang),
                template: "gf/connector.html",
                weight: None,
                crumbs: vec![home.clone(), root_crumb.clone(), fam_crumb],
                social: social("connector", &c.id, lang, t.title.clone()),
                extra,
                masthead: None,
                body: String::new(),
            });
        }
    }
    // The scenario and audience pages list the connectors that name them.
    for p in out.iter_mut() {
        let lang = p.lang.clone();
        if p.kind == Kind::Home {
            let sec = reg.site.sections.get(&lang);
            let fams: Vec<Value> = FAMILIES
                .iter()
                .map(|(fam, _)| {
                    let key = format!("connectors_{fam}");
                    json!({"family": fam, "title": sec.get(&key).cloned().unwrap_or_default(),
                           "description": sec.get(&format!("{key}_desc")).cloned().unwrap_or_default(),
                           "path": route(family_kind(fam), &lang, None),
                           "count": reg.connectors.iter().filter(|c| c.family == *fam).count()})
                })
                .collect();
            p.extra.insert("connector_families".into(), json!(fams));
            p.extra.insert(
                "connectors_path".into(),
                json!(route(Kind::Connectors, &lang, None)),
            );
            continue;
        }
        let id = p
            .extra
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_string);
        let field = match p.kind {
            Kind::UseCase => "use_cases",
            Kind::Audience => "audiences",
            _ => continue,
        };
        let Some(id) = id else { continue };
        for fam in ["detection", "release"] {
            let list: Vec<Value> = reg
                .connectors
                .iter()
                .filter(|c| {
                    c.family == fam
                        && (if field == "use_cases" {
                            &c.use_cases
                        } else {
                            &c.audiences
                        })
                        .contains(&id)
                })
                .map(|c| link(c, &lang, derived[c.id.as_str()].status, reg))
                .collect();
            p.extra.insert(format!("connectors_{fam}"), json!(list));
        }
    }
}

#[derive(serde::Serialize)]
struct TextOut<'a> {
    name: &'a str,
    what: &'a str,
    who: &'a str,
    valid: &'a str,
    threats: &'a str,
    permissions: &'a [String],
    configure: &'a [String],
    failure: &'a str,
    timing: &'a str,
    retention: &'a str,
    interacts: &'a str,
    demo: &'a str,
    not_built: &'a str,
    inputs: &'a [String],
    outputs: &'a [String],
    pipeline: &'a [String],
    payload: &'a [String],
    visibility_note: Option<&'a str>,
    story_title: &'a str,
    story: &'a str,
    faq: Vec<Value>,
}

impl<'a> From<&'a ConnectorText> for TextOut<'a> {
    fn from(t: &'a ConnectorText) -> Self {
        TextOut {
            name: &t.name,
            what: &t.what,
            who: &t.who,
            valid: &t.valid,
            threats: &t.threats,
            permissions: &t.permissions,
            configure: &t.configure,
            failure: &t.failure,
            timing: &t.timing,
            retention: &t.retention,
            interacts: &t.interacts,
            demo: &t.demo,
            not_built: &t.not_built,
            inputs: &t.inputs,
            outputs: &t.outputs,
            pipeline: &t.pipeline,
            payload: &t.payload,
            visibility_note: t.visibility_note.as_deref(),
            story_title: &t.story_title,
            story: &t.story,
            faq: t
                .faq
                .iter()
                .enumerate()
                .map(|(i, q)| json!({"id": format!("q{}", i + 1), "q": q.q, "a": q.a}))
                .collect(),
        }
    }
}

/// The public, synthetic, machine-readable inventory (`site/static/data/connectors.json`):
/// stable ids, both languages' routes and the derived status, for agents and tools.
pub fn inventory(reg: &Registry, base: &str) -> Value {
    let idx = proven_index(reg);
    let items: Vec<Value> = reg
        .connectors
        .iter()
        .map(|c| {
            let d = derive(reg, c, &idx);
            json!({
                "id": c.id, "family": c.family, "group": c.group, "role": c.role,
                "status": d.status,
                "contract": contract(c),
                "simulated_by": d.simulated.iter().map(|(r, _)| r).collect::<Vec<_>>(),
                "adapter": d.adapter.as_ref().map(|(id, s, _)| json!({"id": id, "status": s})),
                "sensitivity": c.sensitivity, "visibility": c.visibility,
                "reversibility": c.reversibility, "idempotent": c.idempotent,
                "use_cases": c.use_cases, "audiences": c.audiences, "related": c.related,
                "url": {"cs": format!("{base}{}", c.path("cs")), "en": format!("{base}{}", c.path("en"))},
                "name": {"cs": c.cs.name, "en": c.en.name},
                "summary": {"cs": c.cs.description, "en": c.en.description},
            })
        })
        .collect();
    // Every facet and value with its derived count and, when it has connectors, its pages.
    let url = |path: &dyn Fn(&str) -> String| json!({"cs": format!("{base}{}", path("cs")), "en": format!("{base}{}", path("en"))});
    let facets: Vec<Value> = facets(reg)
        .iter()
        .map(|f| {
            json!({
                "family": f.family, "facet": f.name,
                "url": url(&|l| facet_path(reg, f.family, f.name, l)),
                "values": f.values.iter().map(|(v, cs)| {
                    let mut o = json!({"value": v, "count": cs.len()});
                    if !cs.is_empty() {
                        o["url"] = url(&|l| value_path(reg, f.family, f.name, v, l));
                    }
                    o
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "schema": "grand-finale.connectors/v1",
        "note": "Public, synthetic metadata. Status is derived from the engine's adapter registry; no connector here performs a real external effect.",
        "statuses": STATUSES,
        "connectors": items,
        "facets": facets,
    })
}

/// The pipeline stage a connector itself owns, derived from its role.
pub fn own_stage(c: &Connector) -> usize {
    match c.role.as_str() {
        "attestation" => 0,
        "transport" => 1,
        "authenticator" => 2,
        "evidence" | "observer" => 3,
        "agreement" => 4,
        _ => 3, // every release role is the delivery stage
    }
}

/// The public inventory.
pub fn write(root: &Path, reg: &Registry, out: &mut crate::util::Out) -> Result<(), String> {
    modules::readmes(root, &reg.modules, &reg.connectors, out)?;
    examples(root, reg, out)?;
    out.write(
        root,
        &format!("site/static/{FORM_PLANS}"),
        &crate::util::json_pretty(&form_plans(root)?),
    )?;
    let base = format!("{}/", reg.site.base_url.trim_end_matches('/'));
    out.write(
        root,
        "site/static/data/connectors.json",
        &crate::util::json_pretty(&inventory(reg, &base)),
    )
}

/// A complete binding of a built connector to a plan, from its own settings: each secret under its
/// own name, each text its declared example, the first channel whose proof it reads, and as many
/// people as its rules let it name (`fill_recipients`). The same choices the form's example fill makes (js/gf-form.js).
fn example_binding(
    d: &gf_connect::descriptor::Descriptor,
    c: &modules::Config,
    plan: &Plan,
) -> Binding {
    use gf_model::plan::Role;
    let secret = |name: &str| format!("secret:{name}");
    let channels = plan
        .channels
        .iter()
        .filter(|ch| d.channels && d.proof.is_none_or(|p| ch.proof == p))
        .take(1)
        .map(|ch| ch.id.clone())
        .collect();
    let others = || plan.verifiers.iter().filter(|v| v.role != Role::Principal);
    let friends = others().filter(|v| v.role == Role::Friend).map(|v| &v.id);
    let named = d.direction == gf_connect::descriptor::Direction::Outbound && !d.public;
    let recipients = plan
        .recipients
        .iter()
        .map(|r| &r.id)
        .chain(friends)
        .take(if named { fill_recipients(c) } else { 0 })
        .map(|id| (id.clone(), secret(&format!("{id}-address"))))
        .collect();
    let two: Vec<&str> = others().take(2).map(|v| v.id.as_str()).collect();
    let settings = c
        .settings
        .iter()
        .filter_map(|(name, s)| {
            let value = match s.kind {
                modules::Kind::Secret => Some(secret(&format!("{}.{name}", d.id))),
                modules::Kind::List => Some(two.join(", ")),
                modules::Kind::Text => s.example.clone(),
            };
            value.map(|v| (name.clone(), v))
        })
        .collect();
    Binding {
        schema: gf_connect::binding::BINDING_SCHEMA.into(),
        connector: d.id.into(),
        config_version: c.version,
        plan_digest: gf_model::validate::validate(plan)
            .digest
            .unwrap_or_default(),
        channels,
        recipients,
        settings,
    }
}

/// The plan the example bindings are made for: it has channels of both proofs, recipients, friends
/// and coordinators, so every connector has something to do in it.
pub const EXAMPLE_PLAN: &str = "journalist";

/// One example binding per built connector (I0511): the file a person runs `grand-finale connectors
/// check` on, and the same for the site and the tools. One its own check refuses fails the build.
fn examples(root: &Path, reg: &Registry, out: &mut crate::util::Out) -> Result<(), String> {
    const DIR: &str = "fixtures/bindings";
    let path = format!("fixtures/plans/{EXAMPLE_PLAN}.plan.json");
    let text = std::fs::read_to_string(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    let plan: Plan = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    let mut kept = BTreeSet::new();
    for (id, config) in &reg.modules.configs {
        let c = gf_connect::registry::find(id).ok_or_else(|| format!("no connector {id}"))?;
        let binding = example_binding(c.descriptor(), config, &plan);
        let verdict = gf_connect::surface::check_binding(&plan, &binding);
        if verdict["ok"] != true {
            return Err(format!(
                "{}/{id}: its example binding is refused: {}",
                modules::DIR,
                verdict["problems"]
            ));
        }
        let name = format!("{EXAMPLE_PLAN}.{id}.binding.json");
        out.write(
            root,
            &format!("{DIR}/{name}"),
            &crate::util::json_pretty(&binding),
        )?;
        kept.insert(name);
        out.write(
            root,
            &format!("site/static/gen/bindings/{id}.json"),
            &crate::util::json_pretty(&json!({"plan": path, "binding": binding})),
        )?;
    }
    for f in std::fs::read_dir(root.join(DIR))
        .map_err(|e| format!("{DIR}: {e}"))?
        .flatten()
    {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.ends_with(".binding.json") && !kept.contains(&name) {
            out.remove(root, &format!("{DIR}/{name}"))?;
        }
    }
    Ok(())
}

/// The example plans, whole, in name order: a form reads a plan's channels and people from it and
/// the engine judges the binding against it.
fn form_plans(root: &Path) -> Result<Vec<Value>, String> {
    let dir = root.join("fixtures/plans");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("fixtures/plans: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".plan.json"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
        })
        .collect()
}

/// Writes one card: language, slug, kicker, title, description and an optional portrait.
pub type CardWriter<'a> =
    dyn FnMut(&str, &str, &str, &str, &str, &[&str]) -> Result<(), String> + 'a;

/// Social cards for the atlas pages.
pub fn cards(reg: &Registry, lang: &str, write: &mut CardWriter) -> Result<(), String> {
    let sec = reg.site.sections.get(lang);
    let k = |key: &str| sec.get(key).cloned().unwrap_or_default();
    for key in ["connectors", "connectors_detection", "connectors_release"] {
        write(
            lang,
            &format!("page-{key}"),
            super::SITE_NAME,
            &k(key),
            &k(&format!("{key}_desc")),
            &[],
        )?;
    }
    let idx = proven_index(reg);
    for c in &reg.connectors {
        let d = derive(reg, c, &idx);
        let kicker = format!(
            "{} · {}",
            k(&format!("connectors_{}", c.family)),
            reg.ui(lang, &format!("status_{}", d.status))
        );
        write(
            lang,
            &format!("connector-{}", c.id),
            &kicker,
            &c.get(lang).title,
            &c.get(lang).description,
            &c.audiences.iter().map(String::as_str).collect::<Vec<_>>(),
        )?;
    }
    for f in facets(reg) {
        let kicker = format!(
            "{} · {}",
            k(&format!("connectors_{}", f.family)),
            reg.ui(lang, &format!("cfacet_{}", f.name))
        );
        let (title, desc) = hub_head(reg, lang, f.family, f.name);
        let name = format!("facet-{}-{}", f.family, f.name);
        write(lang, &name, &kicker, &title, &desc, &[])?;
        for (v, cs) in f.present() {
            let (title, desc) = value_head(reg, lang, f.family, f.name, v, cs.len());
            // The people a value page is for: the audiences of the connectors that have it.
            let who: Vec<&str> = reg
                .audiences
                .iter()
                .map(|a| a.id.as_str())
                .filter(|a| cs.iter().any(|c| c.audiences.iter().any(|x| x == a)))
                .collect();
            write(lang, &format!("{name}-{v}"), &kicker, &title, &desc, &who)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::refusals::refused;
    use super::*;
    use std::path::PathBuf;

    /// The catalogue's checks of a connector, each on the flaw it is there for.
    #[test]
    fn a_flaw_of_a_connector_is_refused() {
        refused(&[
            (": duplicate id", |r| {
                r.connectors[1].id = r.connectors[0].id.clone()
            }),
            (": unknown family 'nothing'", |r| {
                r.connectors[2].family = "nothing".into()
            }),
            (": unknown group 'nothing'", |r| {
                r.connectors[3].group = "nothing".into()
            }),
            (": role 'nothing' is not a detection role", |r| {
                r.connectors[3].role = "nothing".into()
            }),
            (": unknown sensitivity 'nothing'", |r| {
                r.connectors[3].sensitivity = "nothing".into()
            }),
            (": visibility Some(\"public\") (release needs", |r| {
                r.connectors[3].visibility = Some("public".into())
            }),
            (": reversibility Some(\"revocable\") (release needs", |r| {
                r.connectors[3].reversibility = Some("revocable".into())
            }),
            (": idempotent is for release connectors only", |r| {
                r.connectors[3].idempotent = Some(true)
            }),
            (": adapter 'nothing' is not in the engine's", |r| {
                r.connectors[3].adapter = Some("nothing".into())
            }),
            (": unknown use case 'nothing'", |r| {
                r.connectors[3].use_cases = vec!["nothing".into()]
            }),
            (": demo 'elsewhere' is not among its use cases", |r| {
                r.connectors[3].demo = "elsewhere".into()
            }),
            (": names no use case", |r| r.connectors[4].use_cases.clear()),
            (": names no audience", |r| r.connectors[4].audiences.clear()),
            (": unknown audience 'nothing'", |r| {
                r.connectors[3].audiences = vec!["nothing".into()]
            }),
            (": related 'nothing' is no other connector", |r| {
                r.connectors[3].related = vec!["nothing".into()]
            }),
            (": both slugs are required", |r| {
                r.connectors[4].slug_cs.clear()
            }),
            ("must declare visibility 'public'", |r| {
                let public = |c: &&mut Connector| c.role == "public-disclosure";
                r.connectors.iter_mut().find(public).unwrap().visibility = None
            }),
            ("connector group release/continuity is empty", |r| {
                r.connectors.retain(|c| c.group != "continuity")
            }),
        ]);
    }

    #[test]
    fn a_flaw_of_what_a_connector_says_is_refused() {
        refused(&[
            (" is taken", |r| {
                r.connectors[1].slug_en = r.connectors[0].slug_en.clone()
            }),
            ("(cs): description with its status is", |r| {
                r.connectors[1].cs.description = "x".into()
            }),
            ("(en): title is 66 characters", |r| {
                r.connectors[1].en.title = "x".repeat(TITLE_MAX + 1)
            }),
            ("(en): pipeline has 1 stages, want 5", |r| {
                r.connectors[1].en.pipeline.truncate(1)
            }),
            ("(en): at least two questions and answers", |r| {
                r.connectors[1].en.faq.clear()
            }),
            ("(en): payload and visibility_note are for release", |r| {
                r.connectors[1].en.visibility_note = Some("x".into())
            }),
            ("(en): text looks like a real credential", |r| {
                r.connectors[1].en.story = "-----BEGIN PRIVATE KEY-----".into()
            }),
        ]);
    }

    #[test]
    fn a_flaw_of_a_facets_route_is_refused() {
        refused(&[
            ("facet detection/group (cs): empty route segment", |r| {
                r.site.ui.cs.insert("cfacet_group".into(), "?".into());
                r.site.ui.cs.insert("cgroup_people".into(), "?".into());
            }),
            ("facet detection/group value people (cs): empty", |_| ()),
            (" is connector ", |r| {
                r.connectors[0].slug_cs = facet_segment(r, "role", "cs")
            }),
        ]);
    }

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn ctx(reg: &Registry) -> Ctx<'_> {
        let root: &'static Path = Box::leak(root().into_boxed_path());
        Ctx {
            reg,
            root,
            sims: BTreeMap::new(),
            problems: Vec::new(),
            paths: BTreeMap::new(),
        }
    }

    /// A limit of one connector is written for it; a sentence taken from another is named (I0174).
    #[test]
    fn a_limit_shared_by_two_connectors_is_refused() {
        let mut all = load(&root()).unwrap();
        assert_eq!(repeated_limits(&all), Vec::<String>::new());
        let (from, taken) = (all[0].id.clone(), all[0].en.failure.clone());
        let first = taken.split_inclusive('.').next().unwrap().to_string();
        all[1].en.not_built = format!("Not built. {first}");
        let probs = repeated_limits(&all);
        assert_eq!(probs.len(), 1, "{probs:?}");
        assert!(probs[0].contains(&all[1].id) && probs[0].contains("(en): not_built"));
        assert!(probs[0].contains(&format!("'{from}'")) && probs[0].contains(&first));
        // A connector may say its own sentence twice.
        all[1].en.not_built = "Not built. Not built.".into();
        assert_eq!(repeated_limits(&all), Vec::<String>::new());
    }

    /// Every built connector has an example of its own, made from its settings; one whose connector
    /// is gone is taken away, and one its own check refuses stops the generation (I0511).
    #[test]
    fn every_built_connector_gets_an_example_its_check_accepts() {
        let mut reg = Registry::load(&root()).unwrap();
        let mut out = crate::util::Out::new(true);
        write(&root(), &reg, &mut out).unwrap();
        assert_eq!(out.stale, Vec::<String>::new());

        let dir = std::env::temp_dir().join(format!("gf-examples-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plan = format!("fixtures/plans/{EXAMPLE_PLAN}.plan.json");
        std::fs::create_dir_all(dir.join("fixtures/plans")).unwrap();
        std::fs::create_dir_all(dir.join("fixtures/bindings")).unwrap();
        std::fs::copy(root().join(&plan), dir.join(&plan)).unwrap();
        let gone = dir.join("fixtures/bindings/journalist.gone.binding.json");
        std::fs::write(&gone, "{}").unwrap();
        let mut out = crate::util::Out::new(false);
        examples(&dir, &reg, &mut out).unwrap();
        assert!(!gone.exists());
        let read = |id: &str| -> Binding {
            let rel = format!("fixtures/bindings/{EXAMPLE_PLAN}.{id}.binding.json");
            serde_json::from_str(&std::fs::read_to_string(dir.join(rel)).unwrap()).unwrap()
        };
        let mail = read("email-check-in");
        assert_eq!(mail.channels, ["ch.email"]);
        assert_eq!(mail.settings["account"], "secret:email-check-in.account");
        assert_eq!(
            read("signed-webhook").channels,
            ["ch.git"],
            "the proof decides"
        );
        assert_eq!(read("email-message").recipients.len(), 2);
        assert_eq!(
            read("trusted-friend-attestation").settings["attesters"]
                .matches(',')
                .count(),
            1
        );

        let config = reg.modules.configs.get_mut("scheduled-heartbeat").unwrap();
        for (_, s) in &mut config.settings {
            s.example = None;
        }
        let e = examples(&dir, &reg, &mut out).unwrap_err();
        assert!(
            e.contains("scheduled-heartbeat: its example binding is refused"),
            "{e}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_engine_index_holds_what_the_engine_has() {
        let idx = engine_index();
        assert_eq!(idx["channel.git.simulated"], ("capability", "simulated"));
        assert_eq!(idx["channel.git.signed"], ("adapter", "documented"));
        assert_eq!(idx["action.encrypted_bundle"], ("adapter", "proposed"));
        assert_eq!(idx["evidence.response"].0, "evidence");
        assert_eq!(idx["evidence.channel_health"].0, "evidence");
        assert_eq!(idx["effect.simulated_release"].0, "effect");
        assert_eq!(idx["node.quorum"].0, "node");
        assert!(!idx.contains_key("evidence.telepathy"));
    }

    #[test]
    fn the_status_is_derived_never_typed() {
        let reg = Registry::load(&root()).unwrap();
        let idx = engine_index();
        let mut c = reg
            .connectors
            .iter()
            .find(|c| c.id == "git-signed-commit")
            .unwrap()
            .clone();
        assert_eq!(derive(&reg, &c, &idx).status, "simulated");
        c.simulated_by.clear();
        assert_eq!(derive(&reg, &c, &idx).status, "documented");
        c.adapter = Some("action.encrypted_bundle".into());
        assert_eq!(derive(&reg, &c, &idx).status, "proposed");
        c.adapter = None;
        let d = derive(&reg, &c, &idx);
        assert_eq!((d.status, d.adapter.is_none()), ("proposed", true));
    }

    #[test]
    fn a_credential_shaped_string_is_refused() {
        assert!(sensitive("-----BEGIN OPENSSH PRIVATE KEY-----"));
        assert!(sensitive("token ghp_abc"));
        assert!(sensitive("AKIAEXAMPLE"));
        assert!(sensitive("xoxb-1"));
        assert!(sensitive("a3f9c2e8b7d6a5f4e3d2c1b0a9f8e7d6c5b4a3f2e1"));
        assert!(!sensitive("Ondra answers with a signed commit."));
    }

    #[test]
    fn the_registry_is_valid() {
        let reg = Registry::load(&root()).unwrap();
        let mut c = ctx(&reg);
        check(&mut c);
        assert_eq!(c.problems, Vec::<String>::new());
    }

    /// Where each connector stands in the contract is read from gf-connect, and a page says it in
    /// its language: built ones as verified against the emulator, pending ones with their issue
    /// and every core issue they wait for (ADR 0018).
    #[test]
    fn the_contract_state_is_derived_from_gf_connect() {
        let reg = Registry::load(&root()).unwrap();
        let (mut built, mut not_operational) = (0, 0);
        for c in &reg.connectors {
            let k = contract(c).unwrap();
            for lang in ["cs", "en"] {
                let said = contract_text(&reg, c, lang).unwrap().to_string();
                assert!(!said.contains("[[missing"), "{} ({lang}): {said}", c.id);
            }
            if k["state"] == "built" {
                built += 1;
                assert_eq!(k["verified"], "emulator");
                // Only emulators have answered, so none is operational; one that waits for signed
                // bindings is not accepted by a host either, and says so in words.
                let waits = !k["awaits"].as_array().unwrap().is_empty();
                assert_eq!(k["operational"], json!(false), "{}", c.id);
                assert_eq!(k["host_accepts"], json!(!waits), "{}", c.id);
                let said = contract_text(&reg, c, "en").unwrap();
                assert_eq!(said["operational"], json!(false), "{}", c.id);
                // The seven were written before they were built: their pages say what they do now.
                for lang in LANGS.iter().filter(|_| waits) {
                    let t = c.get(lang);
                    for old in [
                        "jen navržený",
                        "nemodeluje",
                        "only proposed",
                        "does not model",
                    ] {
                        let stale = [&t.not_built, &t.demo].iter().any(|s| s.contains(old));
                        assert!(!stale, "{} ({lang}) still says '{old}'", c.id);
                    }
                }
                assert_eq!(
                    said["text"].as_str().unwrap().contains("not operational"),
                    waits,
                    "{}",
                    c.id
                );
                not_operational += usize::from(waits);
            } else {
                assert!(!k["waits_for"].as_array().unwrap().is_empty(), "{}", c.id);
                let declined = ["legal-document-verification", "death-record-evidence"]
                    .contains(&c.id.as_str());
                assert_eq!(k["state"] == "declined", declined, "{}", c.id);
            }
        }
        assert_eq!((built, reg.connectors.len()), (38, 60));
        assert_eq!(
            not_operational, 7,
            "the code and secrets connectors of I0302"
        );
        assert_eq!(
            waits_for("waits for a (I0301) and b (I0098), not (x), (I12) or (Ix123)"),
            ["I0301", "I0098"]
        );
        assert_eq!(
            waits_for("declined: an outside document is never evidence (ADR 0024, I0304)"),
            ["I0304"]
        );
        let mut probe = reg.connectors[0].clone();
        probe.id = "zz-nowhere".into();
        assert_eq!(contract(&probe), None);
        assert_eq!(contract_text(&reg, &probe, "en"), None);
    }

    /// The catalog cannot say a repeat duplicates nothing when the built connector's provider may
    /// act twice, and a pending connector cannot wait for an issue the pages cannot name.
    #[test]
    fn the_catalog_agrees_with_the_contract() {
        let mut reg = Registry::load(&root()).unwrap();
        let i = reg
            .connectors
            .iter()
            .position(|c| c.id == "email-message")
            .unwrap();
        reg.connectors[i].idempotent = Some(true);
        let j = reg
            .connectors
            .iter()
            .position(|c| c.id == "github-release")
            .unwrap();
        reg.connectors[j].idempotent = Some(false);
        reg.site.ui.cs.remove("c_waits_I0301");
        let mut c = ctx(&reg);
        check(&mut c);
        let probs: Vec<&String> = c
            .problems
            .iter()
            .filter(|p| p.contains("gf-connect") || p.contains("c_waits_"))
            .collect();
        assert!(probs.iter().any(|p| p.starts_with("connector email-message: idempotent = Some(true), but its provider may act on a repeat")), "{probs:?}");
        assert!(probs.iter().any(|p| p.starts_with("connector github-release: idempotent = Some(false), but its provider drops every repeat")), "{probs:?}");
        assert!(
            probs
                .iter()
                .any(|p| p.ends_with("no c_waits_I0301 (cs) in registry/site.toml")),
            "{probs:?}"
        );
        assert!(
            !probs.iter().any(|p| p.contains("(en) in registry")),
            "{probs:?}"
        );
    }

    /// Extensibility: a new detection and a new release connector are added by registry data
    /// alone; they get both pages, an index card and inverse links with no template or code.
    #[test]
    fn a_connector_is_added_by_data_alone() {
        let mut reg = Registry::load(&root()).unwrap();
        let mut det = reg
            .connectors
            .iter()
            .find(|c| c.family == "detection")
            .unwrap()
            .clone();
        let mut rel = reg
            .connectors
            .iter()
            .find(|c| c.family == "release")
            .unwrap()
            .clone();
        for (c, id) in [
            (&mut det, "zz-detection-probe"),
            (&mut rel, "zz-release-probe"),
        ] {
            c.id = id.into();
            c.related.clear();
            c.slug_cs = format!("{id}-cs");
            c.slug_en = format!("{id}-en");
            for lang in ["cs", "en"] {
                let t = if lang == "cs" { &mut c.cs } else { &mut c.en };
                t.title = format!("Probe {id} {lang}");
                t.description = format!("{id} ({lang}): a synthetic probe added by data alone to prove the atlas is generic.");
                // Its limits are its own, as for every connector (I0174).
                t.threats = format!("What can go wrong with {id} ({lang}).");
                t.failure = format!("What happens when {id} fails ({lang}).");
                t.not_built = format!("What {id} does not do yet ({lang}).");
                // Nothing has built it, so it has no reason why a built one cannot be tried.
                t.untried = None;
            }
        }
        reg.connectors.push(det);
        reg.connectors.push(rel);
        let mut c = ctx(&reg);
        check(&mut c);
        assert_eq!(c.problems, Vec::<String>::new());
        let mut pages = Vec::new();
        super::pages(&mut c, &mut pages);
        for id in ["zz-detection-probe", "zz-release-probe"] {
            let own: Vec<&Page> = pages
                .iter()
                .filter(|p| p.extra.get("id").and_then(Value::as_str) == Some(id))
                .collect();
            assert_eq!(own.len(), 2, "{id}: one page per language");
            assert!(own.iter().all(|p| p.template == "gf/connector.html"));
            let listed = pages.iter().any(|p| {
                p.extra
                    .get("items")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|i| i["id"] == id))
            });
            assert!(listed, "{id}: on its family index");
        }
        let inv = inventory(&reg, "https://example.test/");
        assert!(inv["connectors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["id"] == "zz-release-probe"));
    }

    #[test]
    fn a_channel_is_simulated_only_when_a_fixture_plan_runs_it() {
        let mut reg = Registry::load(&root()).unwrap();
        assert!(reg.exercised.contains("channel.email.simulated"));
        assert!(!reg.exercised.contains("channel.chain.simulated"));
        let chain = reg
            .connectors
            .iter()
            .find(|c| c.id == "blockchain-signed-message")
            .unwrap()
            .clone();
        assert_eq!(
            derive(&reg, &chain, &proven_index(&reg)).status,
            "documented"
        );
        // The facet pages read the same index: the connector is listed under `documented`.
        let listed = |status: &str| {
            facets(&reg)
                .iter()
                .filter(|f| f.name == "status")
                .flat_map(|f| f.present())
                .any(|(v, cs)| *v == status && cs.iter().any(|c| c.id == chain.id))
        };
        assert!(listed("documented") && !listed("simulated"));
        reg.exercised.insert("channel.chain.simulated".into());
        assert_eq!(
            derive(&reg, &chain, &proven_index(&reg)).status,
            "simulated"
        );
    }

    /// The engine can publish, but no example ever does, so what depends on it alone is described
    /// and not simulated; a notice and an SOS are simulated because a defensive example gives them.
    #[test]
    fn an_effect_is_simulated_only_when_a_fixture_scenario_gives_it() {
        let mut reg = Registry::load(&root()).unwrap();
        for used in [
            "effect.simulated_release",
            "effect.safety_notice",
            "evidence.attestation",
            "node.quorum",
            "document.family-legacy/doc.archive",
        ] {
            assert!(reg.exercised.contains(used), "{used}");
        }
        let status = |reg: &Registry, id: &str, by: &str| {
            let mut c = reg.connectors.iter().find(|c| c.id == id).unwrap().clone();
            c.simulated_by = vec![by.into()];
            derive(reg, &c, &proven_index(reg)).status
        };
        // No example publishes, so what depends on publishing alone stays described.
        let (id, by) = ("static-website", "effect.simulated_publish");
        assert!(!reg.exercised.contains(by), "{by}");
        assert_eq!(status(&reg, id, by), "documented", "{id}");
        reg.exercised.insert(by.into());
        assert_eq!(status(&reg, id, by), "simulated", "{id}");
        // The defensive scenarios send a notice and route a verified SOS (I0402): what depends on
        // those is simulated, and only because a fixture gives it.
        for (id, by) in [
            ("email-message", "effect.simulated_notify"),
            ("email-check-in", "evidence.sos"),
        ] {
            assert!(reg.exercised.contains(by), "{by}");
            assert_eq!(status(&reg, id, by), "simulated", "{id}");
            reg.exercised.remove(by);
            assert_eq!(status(&reg, id, by), "documented", "{id}");
        }
    }

    /// One simulated release stands behind nine connectors, and one attestation behind three. Only
    /// those whose own content a run hands over are simulated by it.
    #[test]
    fn a_shared_element_simulates_only_what_a_run_hands_over() {
        let mut reg = Registry::load(&root()).unwrap();
        let by_release: Vec<String> = reg
            .connectors
            .iter()
            .filter(|c| c.family == "release" && statuses(&reg)[c.id.as_str()] == "simulated")
            .map(|c| c.id.clone())
            .collect();
        // A release hands over its documents; a defensive notice (I0402) simulates the notice
        // connectors of the release family.
        assert_eq!(
            by_release,
            [
                "infrastructure-runbook",
                "team-escalation",
                "private-document-handover",
                "photo-video-delivery",
                "email-message",
                "sms-retrieval-notice",
                "secure-messenger-notice",
                "team-notification"
            ]
        );
        for id in [
            "encrypted-archive",
            "multi-recipient-package",
            "recovery-package",
            "independent-witness",
            "emergency-contact",
            // Every plan with friends takes the step that asks them; none sends this connector's text.
            "emergency-escalation",
            "scheduled-heartbeat",
        ] {
            assert_eq!(statuses(&reg)[id], "documented", "{id}");
        }
        // The maintainer's plan names its source archive `doc.archive` too, and never hands it over.
        assert!(!reg
            .exercised
            .contains("document.maintainer-founder/doc.archive"));
        for plausible in ["doc.archive", "maintainer-founder/doc.archive"] {
            reg.nav.stand_for("source-archive", plausible);
            assert_eq!(
                statuses(&reg)["source-archive"],
                "documented",
                "{plausible}"
            );
        }
        reg.nav
            .stand_for("source-archive", "family-legacy/doc.archive");
        assert_eq!(statuses(&reg)["source-archive"], "simulated");
        reg.exercised
            .remove("document.maintainer-founder/doc.runbook");
        assert_eq!(statuses(&reg)["infrastructure-runbook"], "documented");
    }

    /// Nothing goes public and no key is handed over in any example (I0058).
    #[test]
    fn no_public_or_key_connector_reads_as_simulated() {
        let reg = Registry::load(&root()).unwrap();
        let status = statuses(&reg);
        let unsafe_ones: Vec<&Connector> = reg
            .connectors
            .iter()
            .filter(|c| c.visibility.as_deref() == Some("public") || c.group == "secrets")
            .collect();
        assert_eq!(unsafe_ones.len(), 16);
        for c in unsafe_ones {
            assert!(
                rank(status[c.id.as_str()]) <= rank("documented"),
                "{}",
                c.id
            );
        }
    }

    #[test]
    fn every_connector_description_starts_with_its_status() {
        let reg = Registry::load(&root()).unwrap();
        let status = statuses(&reg);
        let pages = pages_of(&reg);
        let mut seen = 0;
        for p in pages.iter().filter(|p| p.template == "gf/connector.html") {
            let label = reg.ui(
                &p.lang,
                &format!("status_{}", status[p.extra["id"].as_str().unwrap()]),
            );
            let said = p.description.split(". ").next().unwrap();
            assert_eq!(said.to_lowercase(), label, "{}", p.path);
            assert!(p.description.ends_with(p.extra["lead"].as_str().unwrap()));
            seen += 1;
        }
        assert_eq!(seen, reg.connectors.len() * LANGS.len());
    }

    #[test]
    fn honesty_rules_refuse_a_public_secret() {
        let mut reg = Registry::load(&root()).unwrap();
        if let Some(s) = reg.connectors.iter_mut().find(|c| c.group == "secrets") {
            s.visibility = Some("public".into());
            s.sensitivity = "low".into();
            s.simulated_by.push("evidence.telepathy".into());
        }
        let mut c = ctx(&reg);
        check(&mut c);
        let all = c.problems.join("\n");
        assert!(all.contains("never released publicly"), "{all}");
        assert!(all.contains("is 'critical'"), "{all}");
        assert!(all.contains("nothing the engine has"), "{all}");
    }

    /// A connector on the page of an audience whose situation never uses its group is refused
    /// (I0149): journalists once listed the handover of SSH keys.
    #[test]
    fn a_connector_outside_an_audiences_groups_is_refused() {
        let mut reg = Registry::load(&root()).unwrap();
        let of = |id: &str| reg.connectors.iter().position(|c| c.id == id).unwrap();
        let keys = of("ssh-key-handover");
        reg.connectors[keys].audiences.push("journalists".into());
        let mut c = ctx(&reg);
        check(&mut c);
        let all = c.problems.join("\n");
        let want = "ssh-key-handover: audience 'journalists' uses no 'secrets' connectors";
        assert!(all.contains(want), "{all}");
    }

    /// A page that leaves a question open is refused, whichever text or list is missing (I0174).
    #[test]
    fn a_connector_that_leaves_a_question_open_is_refused() {
        let mut reg = Registry::load(&root()).unwrap();
        let of = |family: &str| reg.connectors.iter().position(|c| c.family == family);
        let (detection, release) = (of("detection").unwrap(), of("release").unwrap());
        reg.connectors[detection].cs.threats = " ".into();
        reg.connectors[detection].en.not_built = String::new();
        reg.connectors[release].en.permissions.clear();
        reg.connectors[release].cs.payload.clear();
        let ids = [detection, release].map(|i| reg.connectors[i].id.clone());
        let mut c = ctx(&reg);
        check(&mut c);
        let all = c.problems.join("\n");
        for want in [
            format!("{} (cs): threats is empty", ids[0]),
            format!("{} (en): not_built is empty", ids[0]),
            format!("{} (en): permissions, configure", ids[1]),
            format!("{} (cs): a release connector says what it delivers", ids[1]),
        ] {
            assert!(all.contains(&want), "{want}\n{all}");
        }
    }

    /// A built connector is tried for real or says why it cannot be, in both languages (ADR 0027).
    #[test]
    fn a_connector_with_neither_a_trial_nor_a_reason_is_refused() {
        let mut reg = Registry::load(&root()).unwrap();
        let at = |reg: &Registry, id: &str| reg.connectors.iter().position(|c| c.id == id).unwrap();
        let (none, tried, pending) = (
            at(&reg, "event-webhook"),
            at(&reg, "blog-post"),
            at(&reg, "blockchain-signed-message"),
        );
        reg.connectors[none].cs.untried = None;
        reg.connectors[tried].en.untried = Some("It can.".into());
        reg.connectors[pending].en.untried = Some("It is not built.".into());
        let mut c = ctx(&reg);
        check(&mut c);
        let all = c.problems.join("\n");
        for want in [
            "event-webhook (cs): untried says",
            "blog-post (en): untried says",
            "blockchain-signed-message (en): untried says",
        ] {
            assert!(all.contains(want), "{want}\n{all}");
        }
    }

    // -----------------------------------------------------------------------------------------
    // Facets: every value is a page.

    fn pages_of(reg: &Registry) -> Vec<Page> {
        let mut c = ctx(reg);
        let mut pages = Vec::new();
        super::pages(&mut c, &mut pages);
        pages
    }

    #[test]
    fn a_slug_is_the_label_transliterated() {
        assert_eq!(slugify("Komunikační kanály"), "komunikacni-kanaly");
        assert_eq!(
            slugify("Kód, repozitáře a infrastruktura"),
            "kod-repozitare-a-infrastruktura"
        );
        assert_eq!(slugify("Co dělá"), "co-dela");
        assert_eq!(
            slugify("Ťuk, ŽLUŤOUČKÝ kůň úpěl ďábelské ódy"),
            "tuk-zlutoucky-kun-upel-dabelske-ody"
        );
        assert_eq!(slugify("  — integration-tested —  "), "integration-tested");
        assert_eq!(slugify("…"), "");
        assert_eq!(slugify("Ľudia"), "ludia");
    }

    #[test]
    fn facet_routes_are_derived_from_labels_and_ids() {
        let reg = Registry::load(&root()).unwrap();
        // The owner's example: ?group=channels is now a page of its own in both languages.
        assert_eq!(
            value_path(&reg, "detection", "group", "channels", "cs"),
            "konektory/detekce/skupina/komunikacni-kanaly/"
        );
        assert_eq!(
            value_path(&reg, "detection", "group", "channels", "en"),
            "en/connectors/detection/group/channels/"
        );
        assert_eq!(
            facet_path(&reg, "release", "visibility", "cs"),
            "konektory/predani/kdo-uvidi/"
        );
        assert_eq!(
            facet_path(&reg, "release", "visibility", "en"),
            "en/connectors/release/visibility/"
        );
        assert_eq!(
            explore_path("detection", "group", "channels", "cs"),
            "konektory/detekce/?group=channels"
        );
        // A property of the other family only has no domain here.
        assert!(domain("detection", "visibility").is_empty());
        assert_eq!(domain("release", "reversibility"), REVERSIBILITY.to_vec());
        assert!(domain("release", RELATION_FACET).is_empty());
    }

    /// Every value the explorer offers has its page in both languages, listing exactly the
    /// connectors the explorer would show for it; every facet has its page; titles and
    /// descriptions are unique and within bounds.
    #[test]
    fn every_facet_value_is_a_page() {
        let reg = Registry::load(&root()).unwrap();
        let pages = pages_of(&reg);
        let by_path: BTreeMap<&str, &Page> = pages.iter().map(|p| (p.path.as_str(), p)).collect();
        let mut offered = 0;
        for explorer in pages
            .iter()
            .filter(|p| matches!(p.kind, Kind::DetectionConnectors | Kind::ReleaseConnectors))
        {
            for f in explorer.extra["facets"].as_array().unwrap() {
                let name = f["name"].as_str().unwrap();
                if name == RELATION_FACET {
                    continue;
                }
                let hub = by_path[f["path"].as_str().unwrap()];
                assert!(matches!(
                    hub.kind,
                    Kind::DetectionFacet | Kind::ReleaseFacet
                ));
                for v in f["values"].as_array().unwrap() {
                    offered += 1;
                    let page = by_path
                        .get(v["path"].as_str().unwrap())
                        .unwrap_or_else(|| panic!("{name}={}: no page", v["value"]));
                    assert!(matches!(
                        page.kind,
                        Kind::DetectionFacetValue | Kind::ReleaseFacetValue
                    ));
                    assert_eq!(page.extra["value"], v["value"]);
                    let items = page.extra["items"].as_array().unwrap();
                    assert_eq!(json!(items.len()), v["count"]);
                    let want: Vec<&Value> = explorer.extra["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|i| i[name] == v["value"])
                        .map(|i| &i["id"])
                        .collect();
                    let got: Vec<&Value> = items.iter().map(|i| &i["id"]).collect();
                    assert_eq!(got, want, "{name}={}", v["value"]);
                    assert!(by_path.contains_key(page.alt.as_str()), "{}", page.alt);
                }
            }
        }
        let model = facets(&reg);
        let present: usize = model.iter().map(|f| f.present().count()).sum();
        assert_eq!(offered, present * LANGS.len());
        let facet_pages: Vec<&Page> = pages
            .iter()
            .filter(|p| p.template == "gf/connector-facet.html")
            .collect();
        assert_eq!(facet_pages.len(), (model.len() + present) * LANGS.len());
        let mut titles = BTreeSet::new();
        let mut descs = BTreeSet::new();
        for p in &facet_pages {
            assert!(titles.insert(&p.title), "title twice: {}", p.title);
            assert!(
                descs.insert(&p.description),
                "description twice: {}",
                p.path
            );
            assert!(chars(&p.title) <= TITLE_MAX, "{}", p.title);
            assert!(
                (DESC_MIN..=DESC_MAX).contains(&chars(&p.description)),
                "{}",
                p.path
            );
            assert!(!p.description.contains("[[missing"), "{}", p.path);
            assert!(
                p.extra.get("id").is_none(),
                "a facet page is no entity of another kind"
            );
        }
    }

    /// Every path a connector or facet page names resolves to a generated page, and every
    /// explorer link filters by a facet the explorer script knows.
    #[test]
    fn facet_links_resolve() {
        let reg = Registry::load(&root()).unwrap();
        let pages = pages_of(&reg);
        let mut known: BTreeSet<String> = pages.iter().map(|p| p.path.clone()).collect();
        for lang in LANGS {
            known.insert(route(Kind::Home, lang, None));
            for u in &reg.use_cases {
                let s = slug(lang, &u.slug_cs, &u.slug_en);
                known.insert(route(Kind::UseCase, lang, Some(s)));
                known.insert(route(Kind::Simulation, lang, Some(s)));
            }
            for a in &reg.audiences {
                known.insert(route(
                    Kind::Audience,
                    lang,
                    Some(slug(lang, &a.slug_cs, &a.slug_en)),
                ));
            }
        }
        let js = std::fs::read_to_string(root().join(EXPLORER_SCRIPT)).unwrap();
        let script = script_facets(&js);
        fn walk(v: &Value, key: &str, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => {
                    for (k, x) in o {
                        if k == key {
                            if let Some(s) = x.as_str() {
                                out.push(s.to_string());
                            }
                        }
                        walk(x, key, out);
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, key, out)),
                _ => {}
            }
        }
        for p in pages.iter().filter(|p| {
            p.template == "gf/connector-facet.html" || p.template == "gf/connector.html"
        }) {
            let extra = Value::Object(p.extra.clone());
            let mut paths = Vec::new();
            walk(&extra, "path", &mut paths);
            for t in paths.iter().filter(|t| t.ends_with('/') || t.is_empty()) {
                assert!(
                    known.contains(t),
                    "{}: link to {t} resolves to no page",
                    p.path
                );
            }
            let mut explore = Vec::new();
            walk(&extra, "explore", &mut explore);
            for e in explore {
                let (path, query) = e.split_once('?').unwrap_or((&e, ""));
                assert!(known.contains(path), "{}: {e}", p.path);
                if let Some((facet, _)) = query.split_once('=') {
                    assert!(script.iter().any(|f| f == facet), "{}: {e}", p.path);
                }
            }
        }
    }

    #[test]
    fn a_connectors_badges_lead_to_its_value_pages() {
        let reg = Registry::load(&root()).unwrap();
        let pages = pages_of(&reg);
        for lang in LANGS {
            let git = pages
                .iter()
                .find(|p| {
                    p.lang == lang
                        && p.extra.get("id").and_then(Value::as_str) == Some("git-signed-commit")
                })
                .unwrap();
            let links = git.extra["facet_links"].as_object().unwrap();
            let names: Vec<&str> = links.keys().map(String::as_str).collect();
            assert_eq!(names, ["group", "role", "sensitivity", "status"]);
            assert_eq!(
                links["group"]["path"],
                json!(value_path(&reg, "detection", "group", "crypto", lang))
            );
            for l in links.values() {
                let target = pages.iter().find(|p| json!(p.path) == l["path"]).unwrap();
                assert!(target.extra["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["id"] == "git-signed-commit"));
            }
            let rel = pages
                .iter()
                .find(|p| {
                    p.lang == lang
                        && p.extra.get("id").and_then(Value::as_str) == Some("recovery-codes")
                })
                .unwrap();
            assert_eq!(rel.extra["facet_links"].as_object().unwrap().len(), 6);
        }
    }

    #[test]
    fn a_facet_value_without_its_explanation_is_refused() {
        let mut reg = Registry::load(&root()).unwrap();
        reg.site.ui.cs.remove("csens_low_text");
        reg.site
            .ui
            .en
            .insert("cfacet_role_text".into(), "  ".into());
        reg.site.ui.en.remove("cgroup_channels");
        let mut c = ctx(&reg);
        check(&mut c);
        let all = c.problems.join("\n");
        assert!(all.contains("ui.cs.csens_low_text is missing"), "{all}");
        assert!(all.contains("ui.en.cfacet_role_text is missing"), "{all}");
        assert!(all.contains("ui.en.cgroup_channels is missing"), "{all}");
        assert!(missing_texts(reg.site.ui.get("cs")).contains(&"csens_low_text".to_string()));
    }

    #[test]
    fn a_query_string_only_facet_is_refused() {
        let js = std::fs::read_to_string(root().join(EXPLORER_SCRIPT)).unwrap();
        let script = script_facets(&js);
        assert!(script.len() == FACETS.len() + 1, "{script:?}");
        assert_eq!(facet_parity(&script), Vec::<String>::new());
        let mut more = script.clone();
        more.push("mood".into());
        let probs = facet_parity(&more).join("\n");
        assert!(probs.contains("'mood' is a query string only"), "{probs}");
        let fewer: Vec<String> = script.into_iter().filter(|f| f != "status").collect();
        let probs = facet_parity(&fewer).join("\n");
        assert!(probs.contains("cannot filter by 'status'"), "{probs}");
        assert!(script_facets("no list here").is_empty());
    }

    #[test]
    fn two_values_on_one_route_are_refused() {
        let mut reg = Registry::load(&root()).unwrap();
        let same = reg.site.ui.cs["cvis_public"].clone();
        reg.site.ui.cs.insert("cvis_restricted".into(), same);
        reg.site
            .ui
            .cs
            .insert("cfacet_status".into(), "Skupina".into());
        let mut c = ctx(&reg);
        check(&mut c);
        let all = c.problems.join("\n");
        assert!(
            all.contains("values restricted and public share the route segment"),
            "{all}"
        );
        assert!(all.contains("one route segment 'skupina'"), "{all}");
    }

    /// A value gets its page the moment a connector has it, by data alone.
    #[test]
    fn a_value_gets_its_page_by_data_alone() {
        let mut reg = Registry::load(&root()).unwrap();
        let reversible = |reg: &Registry| {
            pages_of(reg)
                .iter()
                .filter(|p| p.extra.get("value").and_then(Value::as_str) == Some("reversible"))
                .count()
        };
        assert_eq!(reversible(&reg), 0);
        let c = reg
            .connectors
            .iter_mut()
            .find(|c| c.reversibility.as_deref() == Some("revocable"))
            .unwrap();
        c.reversibility = Some("reversible".into());
        assert_eq!(reversible(&reg), LANGS.len());
        let inv = inventory(&reg, "https://example.test/");
        let rev = inv["facets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["facet"] == "reversibility")
            .unwrap();
        let v = rev["values"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["value"] == "reversible")
            .unwrap();
        assert_eq!(v["count"], 1);
        assert_eq!(
            v["url"]["en"],
            "https://example.test/en/connectors/release/reversibility/reversible/"
        );
    }

    #[test]
    fn a_module_in_a_foreign_folder_and_two_of_one_weight_are_refused() {
        let root = crate::util::broken("modules", "modules");
        let sound = load(&root).unwrap();
        let pair = sound
            .windows(2)
            .find(|w| (&w[0].family, &w[0].group) == (&w[1].family, &w[1].group))
            .unwrap();
        let file = root.join(source(&pair[1].id));
        let text = std::fs::read_to_string(&file).unwrap();
        let put = |from: String, to: String| {
            assert!(text.contains(&from), "{from}");
            std::fs::write(&file, text.replacen(&from, &to, 1)).unwrap();
            load(&root).map(|_| ()).unwrap_err()
        };
        let weight = |n: i64| format!("weight = {n}\n");
        let e = put(weight(pair[1].weight.into()), weight(pair[0].weight.into()));
        assert!(e.ends_with(" have one weight"), "{e}");
        let id = |id: &str| format!("id = \"{id}\"");
        let e = put(id(&pair[1].id), id("elsewhere"));
        assert!(
            e.ends_with("connector elsewhere belongs in its own folder"),
            "{e}"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_schema_names_its_types_one_by_one_or_in_a_list() {
        let tags = json!({"oneOf": [
            {"properties": {"type": {"const": "a"}}},
            {"properties": {"type": {"enum": ["b", "c"]}}},
        ]});
        let tags = type_tags(schemars::Schema::try_from(tags).unwrap());
        assert_eq!(tags, BTreeSet::from(["a", "b", "c"].map(String::from)));
    }

    #[test]
    fn a_site_without_its_explorer_cannot_filter() {
        let reg = Registry::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))).unwrap();
        let ctx = Ctx {
            reg: &reg,
            root: Path::new("/nowhere"),
            sims: BTreeMap::new(),
            problems: vec![],
            paths: BTreeMap::new(),
        };
        let mut said = vec![];
        check_facets(&ctx, &mut said);
        assert!(
            said.iter().any(|p| p.starts_with(EXPLORER_SCRIPT)),
            "{said:?}"
        );
    }
}
