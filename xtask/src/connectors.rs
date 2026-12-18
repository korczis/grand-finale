//! The connector atlas: detection connectors (what collects, carries or judges a signal) and
//! release connectors (what delivers, grants, changes or publishes once its own policy holds),
//! one registry under `registry/connectors/*.toml`, projected into bilingual pages, the family
//! indexes with their explorer, inverse links on use cases and audiences, a pipeline diagram per
//! connector, social cards and a public machine-readable inventory.
//!
//! A connector's status is never typed. It is derived from the engine: a reference in
//! `simulated_by` must name something the engine really has (an adapter, a capability an adapter
//! provides, an evidence type, an effect type or a node kind) and makes the connector
//! `simulated`; `adapter` names the real carrier in `gf_engine::adapters::REGISTRY`, whose own
//! status (`inert` → `documented`, `planned` → `proposed`) applies when no simulation models it.

use super::{
    chars, crumb_home, other, route, slug, social, Ctx, Kind, Page, Qa, Registry, Texts, DESC_MAX,
    DESC_MIN, LANGS, TITLE_MAX,
};
use gf_engine::adapters::REGISTRY as ADAPTERS;
use gf_model::NODE_KINDS;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The two families and their groups, in page order. A group id is the registry file's suffix
/// (`registry/connectors/<family>-<group>.toml`) and a translation key (`cgroup_<group>`).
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectorFile {
    connector: Vec<Connector>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Connector {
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
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// Five stage labels for the pipeline diagram.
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

/// Every `registry/connectors/*.toml`, in file-name order.
pub fn load(root: &Path) -> Result<Vec<Connector>, String> {
    let dir = root.join("registry/connectors");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("registry/connectors: {e}"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".toml"))
        .collect();
    files.sort();
    let mut all = Vec::new();
    for f in files {
        let rel = format!("registry/connectors/{f}");
        let text = std::fs::read_to_string(root.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
        let file: ConnectorFile = toml::from_str(&text).map_err(|e| format!("{rel}: {e}"))?;
        let stem = f.trim_end_matches(".toml");
        for c in &file.connector {
            let want = format!("{}-{}", c.family, c.group);
            if stem != want {
                return Err(format!("{rel}: connector {} belongs in {want}.toml", c.id));
            }
        }
        all.extend(file.connector);
    }
    Ok(all)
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

/// What the fixture corpus runs (I0054): `channel.<kind>.simulated` for every channel kind a plan
/// under `fixtures/plans/` declares. A simulated carrier no plan uses has never run, so it confers
/// no more than `documented`.
pub fn exercised(root: &Path) -> Result<BTreeSet<String>, String> {
    let dir = root.join("fixtures/plans");
    let mut out = BTreeSet::new();
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("fixtures/plans: {e}"))?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".plan.json") {
            continue;
        }
        let rel = format!("fixtures/plans/{name}");
        let text = std::fs::read_to_string(e.path()).map_err(|e| format!("{rel}: {e}"))?;
        let plan: Value = serde_json::from_str(&text).map_err(|e| format!("{rel}: {e}"))?;
        for ch in plan["channels"].as_array().into_iter().flatten() {
            if let Some(kind) = ch["kind"].as_str() {
                out.insert(format!("channel.{kind}.simulated"));
            }
        }
    }
    Ok(out)
}

/// The engine index as the fixtures prove it: a simulated channel capability no fixture plan
/// runs confers `documented`, never `simulated` (I0054).
pub fn proven_index(reg: &Registry) -> BTreeMap<String, (&'static str, &'static str)> {
    let mut m = engine_index();
    for (k, v) in m.iter_mut() {
        let channel = k.starts_with("channel.") && k.ends_with(".simulated");
        if channel && v.1 == "simulated" && !reg.exercised.contains(k.as_str()) {
            v.1 = "documented";
        }
    }
    m
}

fn rank(status: &str) -> usize {
    STATUSES.iter().position(|s| *s == status).unwrap_or(0)
}

/// A connector's derived status and the evidence for it: (status, simulated-by refs with their
/// element kind, the real adapter with its registry status and summary).
pub struct Derived {
    pub status: &'static str,
    pub simulated: Vec<(String, &'static str)>,
    pub adapter: Option<(String, &'static str, &'static str)>,
}

pub fn derive(c: &Connector, idx: &BTreeMap<String, (&'static str, &'static str)>) -> Derived {
    let mut status = "proposed";
    let mut simulated = Vec::new();
    for r in &c.simulated_by {
        if let Some((kind, s)) = idx.get(r) {
            simulated.push((r.clone(), *kind));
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

// ---------------------------------------------------------------------------------------------
// Checks

pub fn check(ctx: &mut Ctx) {
    let reg = ctx.reg;
    let idx = proven_index(reg);
    let mut probs = Vec::new();
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    let use_cases: BTreeSet<&str> = reg.use_cases.iter().map(|u| u.id.as_str()).collect();
    let audiences: BTreeSet<&str> = reg.audiences.iter().map(|a| a.id.as_str()).collect();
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
        if !use_cases.contains(c.demo.as_str()) {
            probs.push(format!("{at}: demo '{}' is not a use case", c.demo));
        }
        for a in &c.audiences {
            if !audiences.contains(a.as_str()) {
                probs.push(format!("{at}: unknown audience '{a}'"));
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
            let n = chars(&t.description);
            if !(DESC_MIN..=DESC_MAX).contains(&n) {
                probs.push(format!(
                    "{at} ({lang}): description is {n} characters, want {DESC_MIN}..{DESC_MAX}"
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
    for p in probs {
        ctx.problem(p);
    }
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

pub fn pages(ctx: &mut Ctx, out: &mut Vec<Page>) {
    let reg = ctx.reg;
    let idx = proven_index(reg);
    let derived: BTreeMap<&str, Derived> = reg
        .connectors
        .iter()
        .map(|c| (c.id.as_str(), derive(c, &idx)))
        .collect();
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
                })).collect::<Vec<_>>(),
            }));
        }
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("connectors"));
        extra.insert("families".into(), json!(fams));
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
            let facet = |name: &str, values: Vec<String>, prefix: &str| -> Value {
                let mut seen = BTreeSet::new();
                json!({"name": name, "label": reg.ui(lang, &format!("cfacet_{name}")),
                       "values": values.into_iter().filter(|v| seen.insert(v.clone()))
                           .map(|v| json!({"value": v, "label": reg.ui(lang, &format!("{prefix}{v}"))}))
                           .collect::<Vec<_>>()})
            };
            let fam_conns: Vec<&Connector> =
                reg.connectors.iter().filter(|c| c.family == fam).collect();
            let mut facets = vec![
                facet(
                    "group",
                    groups.iter().map(|g| g.to_string()).collect(),
                    "cgroup_",
                ),
                facet(
                    "role",
                    fam_conns.iter().map(|c| c.role.clone()).collect(),
                    "crole_",
                ),
                facet(
                    "status",
                    STATUSES
                        .iter()
                        .filter(|s| {
                            fam_conns
                                .iter()
                                .any(|c| derived[c.id.as_str()].status == **s)
                        })
                        .map(|s| s.to_string())
                        .collect(),
                    "status_",
                ),
                facet(
                    "sensitivity",
                    SENSITIVITY
                        .iter()
                        .filter(|s| fam_conns.iter().any(|c| c.sensitivity == **s))
                        .map(|s| s.to_string())
                        .collect(),
                    "csens_",
                ),
            ];
            if fam == "release" {
                facets.push(facet(
                    "visibility",
                    VISIBILITY
                        .iter()
                        .filter(|s| {
                            fam_conns
                                .iter()
                                .any(|c| c.visibility.as_deref() == Some(**s))
                        })
                        .map(|s| s.to_string())
                        .collect(),
                    "cvis_",
                ));
                facets.push(facet(
                    "reversibility",
                    REVERSIBILITY
                        .iter()
                        .filter(|s| {
                            fam_conns
                                .iter()
                                .any(|c| c.reversibility.as_deref() == Some(**s))
                        })
                        .map(|s| s.to_string())
                        .collect(),
                    "crev_",
                ));
            }
            let mut uc: Vec<String> = Vec::new();
            for c in &fam_conns {
                for u in &c.use_cases {
                    if !uc.contains(u) {
                        uc.push(u.clone());
                    }
                }
            }
            facets.push(json!({"name": "use_case", "label": reg.ui(lang, "cfacet_use_case"),
                "values": uc.iter().filter_map(|u| ctx.use_case(u).map(|x| json!({"value": u, "label": x.get(lang).title}))).collect::<Vec<_>>()}));
            let mut extra = Map::new();
            extra.insert("kind".into(), json!(format!("connectors-{fam}")));
            extra.insert("family".into(), json!(fam));
            extra.insert("items".into(), json!(items));
            extra.insert("facets".into(), json!(facets));
            extra.insert(
                "groups".into(),
                json!(groups
                    .iter()
                    .map(|g| json!({"group": g, "label": reg.ui(lang, &format!("cgroup_{g}"))}))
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
                body: String::new(),
            });
        }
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
            extra.insert(
                "text".into(),
                serde_json::to_value(TextOut::from(t)).unwrap_or(Value::Null),
            );
            extra.insert(
                "graph".into(),
                json!(format!("gen/connector-{}-{lang}.svg", c.id)),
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
                description: t.description.clone(),
                template: "gf/connector.html",
                weight: None,
                crumbs: vec![home.clone(), root_crumb.clone(), fam_crumb],
                social: social("connector", &c.id, lang, t.title.clone()),
                extra,
                body: String::new(),
            });
        }
    }
    // Inverse links: every use case and audience page lists the connectors that name it; the
    // home page shows both families with their derived counts.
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
            let d = derive(c, &idx);
            json!({
                "id": c.id, "family": c.family, "group": c.group, "role": c.role,
                "status": d.status,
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
    json!({
        "schema": "grand-finale.connectors/v1",
        "note": "Public, synthetic metadata. Status is derived from the engine's adapter registry; no connector here performs a real external effect.",
        "statuses": STATUSES,
        "connectors": items,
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

/// Pictures and the public inventory.
pub fn write(root: &Path, reg: &Registry, out: &mut crate::util::Out) -> Result<(), String> {
    for c in &reg.connectors {
        for lang in LANGS {
            let t = c.get(lang);
            let label = format!("{}: {}", reg.ui(lang, "cpipeline"), t.pipeline.join(" → "));
            out.write(
                root,
                &format!("site/static/gen/connector-{}-{lang}.svg", c.id),
                &crate::svg::pipeline(&c.family, &t.pipeline, own_stage(c), &label),
            )?;
        }
    }
    let base = format!("{}/", reg.site.base_url.trim_end_matches('/'));
    out.write(
        root,
        "site/static/data/connectors.json",
        &crate::util::json_pretty(&inventory(reg, &base)),
    )
}

/// Writes one card: language, slug, kicker, title, description and an optional portrait.
pub type CardWriter<'a> = dyn FnMut(&str, &str, &str, &str, &str, Option<&crate::portrait::Persona>) -> Result<(), String>
    + 'a;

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
            None,
        )?;
    }
    let idx = proven_index(reg);
    for c in &reg.connectors {
        let d = derive(c, &idx);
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
            None,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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
        assert_eq!(derive(&c, &idx).status, "simulated");
        c.simulated_by.clear();
        assert_eq!(derive(&c, &idx).status, "documented");
        c.adapter = Some("action.encrypted_bundle".into());
        assert_eq!(derive(&c, &idx).status, "proposed");
        c.adapter = None;
        let d = derive(&c, &idx);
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
        assert_eq!(derive(&chain, &proven_index(&reg)).status, "documented");
        reg.exercised.insert("channel.chain.simulated".into());
        assert_eq!(derive(&chain, &proven_index(&reg)).status, "simulated");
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
}
