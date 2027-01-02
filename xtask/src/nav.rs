//! How a visitor finds things, derived from `registry/navigation.toml` and
//! `registry/diagrams.toml` over the entities' own registries: the sidebar, the task groups and
//! the catalogue tree, the bilingual search index, the links from a feature or a connector to the
//! simulation step that shows it (with what that run really covers), and one diagram per feature
//! and per rule. Only names, groups and words are written by hand, each attached by a stable id;
//! a route, a title, a status or a step number never is.

use super::topology::{Topology, Use};
use super::{
    connectors, faq_citing, route, slug, status_label, steps, topology, ArchEdge, ArchNode, Ctx,
    Kind, Page, Registry, Sim, Texts, UseCase, LANGS,
};
use crate::util::Out;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const SEARCH_SCHEMA: &str = "grand-finale.search/v1";
pub const RELATIONS_SCHEMA: &str = "grand-finale.relations/v1";

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Area {
    id: String,
    cs: String,
    en: String,
    items: Vec<String>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Name {
    item: String,
    cs: String,
    en: String,
    #[serde(default)]
    all_cs: String,
    #[serde(default)]
    all_en: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Task {
    section: String,
    id: String,
    slug_cs: String,
    slug_en: String,
    cs: String,
    en: String,
    items: Vec<String>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Label {
    id: String,
    cs: String,
    en: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Synonym {
    words: Vec<String>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Words {
    id: String,
    words: Vec<String>,
}

/// A visitor's own question and the page that answers it: a section or a scenario.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Question {
    cs: String,
    en: String,
    to: String,
    words: Vec<String>,
}

/// What a run must hand over before it counts as this connector at work. The engine knows one
/// simulated release, one kind of attestation and one kind of activity; which document, person or
/// signal it stands for only the plan says.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct StandsFor {
    id: String,
    /// Documents of the fixture plans, each as `<plan>/<document>`, because an id is unique only
    /// inside its plan; empty when no plan holds anything of this kind yet.
    documents: Vec<String>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Moment {
    scenario: String,
    rule: String,
    /// The last record of the rule, not the first: the round after which nothing is left.
    #[serde(default)]
    last: bool,
    cs: String,
    en: String,
}

/// One link of the top bar's reference group: a section of the site, or an address outside it.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Top {
    /// A section of the sidebar; its name is the section's unless `cs` and `en` give another.
    #[serde(default)]
    to: String,
    /// An address outside the site; `{repo}` is the repository of registry/site.toml.
    #[serde(default)]
    url: String,
    #[serde(default)]
    cs: String,
    #[serde(default)]
    en: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct NavFile {
    area: Vec<Area>,
    top: Vec<Top>,
    name: Vec<Name>,
    task: Vec<Task>,
    label: Vec<Label>,
    synonym: Vec<Synonym>,
    words: Vec<Words>,
    question: Vec<Question>,
    /// Small words of a question, per language, which the search does not weigh.
    stop: BTreeMap<String, Vec<String>>,
    stands_for: Vec<StandsFor>,
    moment: Vec<Moment>,
    first: BTreeMap<String, String>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct DiagramFile {
    diagram: Vec<Diagram>,
}

fn implemented() -> String {
    "implemented".into()
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct DiagramNode {
    id: String,
    kind: String,
    cs: String,
    en: String,
    /// The engine rule this part stands for, if the engine decides it.
    #[serde(default)]
    rule: String,
    #[serde(default = "implemented")]
    status: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Diagram {
    /// `feature:<id>` or `rule:<id>`; derived ones are `connector:<id>`, `proof:<id>` and
    /// `guide:<kind>-<id>`.
    pub entity: String,
    pub node: Vec<DiagramNode>,
    pub edge: Vec<ArchEdge>,
}

/// Both files, as loaded.
#[derive(Clone)]
pub struct Navigation {
    nav: NavFile,
    diagrams: Vec<Diagram>,
}

impl Navigation {
    /// The documents of the fixture plans a connector stands for; none when no plan holds
    /// anything of its kind.
    pub fn documents(&self, connector: &str) -> &[String] {
        let said = self.nav.stands_for.iter().find(|s| s.id == connector);
        said.map(|s| s.documents.as_slice()).unwrap_or_default()
    }

    #[cfg(test)]
    pub fn stand_for(&mut self, connector: &str, document: &str) {
        let said = self.nav.stands_for.iter_mut().find(|s| s.id == connector);
        said.unwrap().documents = vec![document.into()];
    }
}

/// A sidebar item: its key, its overview page and the kind of the pages below it.
const SECTIONS: [(&str, Kind, Option<Kind>); 16] = [
    ("how", Kind::How, None),
    ("audiences", Kind::Audiences, Some(Kind::Audience)),
    ("features", Kind::Features, Some(Kind::Feature)),
    (
        "connectors_detection",
        Kind::DetectionConnectors,
        Some(Kind::DetectionConnector),
    ),
    (
        "connectors_release",
        Kind::ReleaseConnectors,
        Some(Kind::ReleaseConnector),
    ),
    ("rules", Kind::Rules, Some(Kind::Rule)),
    ("use_cases", Kind::UseCases, Some(Kind::UseCase)),
    ("simulate", Kind::Simulate, Some(Kind::Simulation)),
    ("academy", Kind::Academy, Some(Kind::AcademyLesson)),
    ("faq", Kind::Faq, None),
    ("topics", Kind::Topics, Some(Kind::Topic)),
    ("architecture", Kind::Architecture, Some(Kind::ArchPage)),
    ("proofs", Kind::Proofs, Some(Kind::Proof)),
    ("verification", Kind::Verification, None),
    ("api", Kind::Api, None),
    ("about", Kind::About, None),
];

/// Sidebar items that are not a section with an overview page: the editor lives on the
/// simulations page, the guide is the set of kinds in registry/catalog/.
const SPECIAL: [&str; 2] = ["editor", "guide"];

/// The sidebar item a page of its own kind stands under: the handover walked with the reader's own
/// keys is found among the simulations.
fn beside(kind: Kind) -> &'static str {
    match kind {
        Kind::OwnKeys => "simulate",
        _ => "",
    }
}

/// The task sections and the sidebar item each belongs to.
const TASK_SECTIONS: [(&str, &str); 3] = [
    ("features", "features"),
    ("detection", "connectors_detection"),
    ("release", "connectors_release"),
];

/// How a page kind is named in the search index, in the order the groups are offered.
fn search_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::DetectionConnector => "input",
        Kind::ReleaseConnector => "output",
        Kind::Feature => "feature",
        Kind::Rule => "rule",
        Kind::UseCase => "scenario",
        Kind::Simulation | Kind::OwnKeys => "simulation",
        Kind::Audience => "audience",
        Kind::AcademyLesson => "lesson",
        Kind::ArchPage | Kind::Proof => "mechanism",
        Kind::CatalogEntry => "guide",
        Kind::DetectionFacet
        | Kind::DetectionFacetValue
        | Kind::ReleaseFacet
        | Kind::ReleaseFacetValue => "filter",
        _ => "page",
    }
}

pub fn load(root: &Path) -> Result<Navigation, String> {
    Ok(Navigation {
        nav: super::load(root, "registry/navigation.toml")?,
        diagrams: super::load::<DiagramFile>(root, "registry/diagrams.toml")?.diagram,
    })
}

fn pick<'a>(lang: &str, cs: &'a str, en: &'a str) -> &'a str {
    slug(lang, cs, en)
}

/// Lower case, no diacritics, words separated by single spaces: what the search compares.
pub fn fold(text: &str) -> String {
    connectors::slugify(text).replace('-', " ")
}

/// The stable ids a task section must cover, each exactly once.
fn section_ids<'a>(reg: &'a Registry, section: &str) -> Vec<&'a str> {
    if section == "features" {
        return reg.features.iter().map(|f| f.id.as_str()).collect();
    }
    reg.connectors
        .iter()
        .filter(|c| c.family == section)
        .map(|c| c.id.as_str())
        .collect()
}

/// Everything wrong with the navigation and the diagrams, judged against the registries and the
/// engine's traces.
pub fn problems(n: &Navigation, reg: &Registry, sims: &BTreeMap<String, Sim>) -> Vec<String> {
    let mut out = Vec::new();
    let file = "registry/navigation.toml";
    // The sidebar names every section once and nothing else.
    let mut seen = BTreeSet::new();
    for a in &n.nav.area {
        for i in &a.items {
            if !SECTIONS.iter().any(|s| s.0 == i) && !SPECIAL.contains(&i.as_str()) {
                out.push(format!("{file}: area '{}': unknown item '{i}'", a.id));
            }
            if !seen.insert(i.as_str()) {
                out.push(format!("{file}: item '{i}' is in the sidebar twice"));
            }
        }
    }
    for (key, _, _) in SECTIONS {
        if !seen.contains(key) {
            out.push(format!("{file}: the section '{key}' is in no area"));
        }
    }
    let mut linked = BTreeSet::new();
    for t in &n.nav.top {
        let at = format!("{file}: top '{}{}'", t.to, t.url);
        if t.to.is_empty() == t.url.is_empty() {
            out.push(format!("{at}: needs either 'to' or 'url'"));
        }
        if !t.to.is_empty() && !SECTIONS.iter().any(|s| s.0 == t.to) {
            out.push(format!("{at}: no such section"));
        }
        if !t.url.is_empty() && !outside(reg, t).starts_with("https://") {
            out.push(format!(
                "{at}: an address outside the site starts with https://"
            ));
        }
        if t.cs.is_empty() != t.en.is_empty() || (t.to.is_empty() && t.en.is_empty()) {
            out.push(format!("{at}: needs a name in both languages"));
        }
        if !linked.insert((&t.to, &t.url)) {
            out.push(format!("{at}: is in the top bar twice"));
        }
    }
    // Every feature and connector is in exactly one task group of its section.
    for (section, _) in TASK_SECTIONS {
        let known = section_ids(reg, section);
        let mut placed = BTreeSet::new();
        for t in n.nav.task.iter().filter(|t| t.section == section) {
            for i in &t.items {
                if !known.contains(&i.as_str()) {
                    out.push(format!("{file}: task '{}': no {section} '{i}'", t.id));
                }
                if !placed.insert(i.as_str()) {
                    out.push(format!("{file}: '{i}' is in two task groups"));
                }
            }
        }
        for k in known.iter().filter(|k| !placed.contains(**k)) {
            out.push(format!("{file}: '{k}' is in no task group of {section}"));
        }
    }
    let mut anchors = BTreeSet::new();
    for t in &n.nav.task {
        if !TASK_SECTIONS.iter().any(|s| s.0 == t.section) {
            out.push(format!(
                "{file}: task '{}': unknown section '{}'",
                t.id, t.section
            ));
        }
        for s in [&t.slug_cs, &t.slug_en] {
            if !anchors.insert((t.section.clone(), s.clone())) || connectors::slugify(s) != **s {
                out.push(format!("{file}: task '{}': '{s}' is no free anchor", t.id));
            }
        }
    }
    let entity = |id: &str| {
        reg.connectors.iter().any(|c| c.id == id)
            || reg.features.iter().any(|f| f.id == id)
            || reg.rules.iter().any(|r| r.id == id)
            || reg.use_cases.iter().any(|u| u.id == id)
    };
    for id in n
        .nav
        .label
        .iter()
        .map(|l| &l.id)
        .chain(n.nav.words.iter().map(|w| &w.id))
    {
        if !entity(id) {
            out.push(format!("{file}: words or a label for unknown '{id}'"));
        }
    }
    for q in &n.nav.question {
        if answer(reg, q, "cs").is_none() {
            out.push(format!(
                "{file}: the question '{}' leads to unknown '{}'",
                q.en, q.to
            ));
        }
    }
    // A connector the engine cannot tell from its siblings says what it stands for.
    for c in &reg.connectors {
        let own: Vec<&String> = c
            .simulated_by
            .iter()
            .filter(|r| !r.starts_with("node."))
            .collect();
        let shared = !own.is_empty() && own.iter().all(|r| shared_element(r));
        let said = n.nav.stands_for.iter().filter(|s| s.id == c.id).count();
        if said != usize::from(shared) {
            out.push(format!(
                "{file}: '{}' needs {} stands_for, has {said}",
                c.id,
                usize::from(shared)
            ));
        }
    }
    for s in &n.nav.stands_for {
        if !reg.connectors.iter().any(|c| c.id == s.id) {
            out.push(format!("{file}: stands_for of unknown '{}'", s.id));
        }
        for d in &s.documents {
            if !sims.values().any(|sim| releases(sim, d)) {
                out.push(format!(
                    "{file}: '{}' stands for '{d}', which no run hands over",
                    s.id
                ));
            }
        }
    }
    // Every scenario has one moment, and its run records it.
    for u in &reg.use_cases {
        let of: Vec<&Moment> = n.nav.moment.iter().filter(|m| m.scenario == u.id).collect();
        match of.as_slice() {
            [m] => {
                // A scenario that is not there is the registry check's to name.
                let run = sims.get(&u.scenario);
                if run.is_some_and(|sim| !records(sim, &m.rule)) {
                    out.push(format!(
                        "{file}: moment of '{}': the run of {} never records '{}'",
                        u.id, u.scenario, m.rule
                    ));
                }
            }
            _ => out.push(format!(
                "{file}: the scenario '{}' needs exactly one moment, has {}",
                u.id,
                of.len()
            )),
        }
    }
    for m in &n.nav.moment {
        if !reg.use_cases.iter().any(|u| u.id == m.scenario) {
            out.push(format!("{file}: moment of unknown '{}'", m.scenario));
        }
    }
    for f in &reg.features {
        let named = |u: &super::UseCase| u.features.contains(&f.id);
        match n.nav.first.get(&f.id) {
            Some(s) if reg.use_cases.iter().any(|u| &u.id == s && named(u)) => {}
            Some(s) => out.push(format!(
                "{file}: first scenario of '{}': '{s}' does not name the feature",
                f.id
            )),
            None => out.push(format!("{file}: '{}' has no first scenario", f.id)),
        }
    }
    for (id, s) in &n.nav.first {
        if reg.features.iter().any(|f| &f.id == id) {
            continue;
        }
        match reg.connectors.iter().find(|c| &c.id == id) {
            Some(c) if c.use_cases.contains(s) => {}
            Some(_) => out.push(format!(
                "{file}: first scenario of '{id}': the connector does not name '{s}'"
            )),
            None => out.push(format!("{file}: first scenario of unknown '{id}'")),
        }
    }
    diagram_problems(n, reg, &mut out);
    out
}

/// Where a visitor's question leads; none when its target is unknown.
fn answer(reg: &Registry, q: &Question, lang: &str) -> Option<String> {
    if let Some((_, kind, _)) = SECTIONS.iter().find(|s| s.0 == q.to) {
        return Some(route(*kind, lang, None));
    }
    reg.use_cases.iter().find(|u| u.id == q.to).map(|u| {
        let slug = slug(lang, &u.slug_cs, &u.slug_en);
        route(Kind::UseCase, lang, Some(slug))
    })
}

/// Whether a run holds a record of an engine rule (a trailing dot names a family of them).
fn records(sim: &Sim, rule: &str) -> bool {
    sim.trace.events.iter().any(|e| is_rule(&e.rule, rule))
}

fn is_rule(engine_rule: &str, named: &str) -> bool {
    engine_rule == named || (named.ends_with('.') && engine_rule.starts_with(named))
}

fn diagram_problems(n: &Navigation, reg: &Registry, out: &mut Vec<String>) {
    let file = "registry/diagrams.toml";
    let mut shapes: BTreeMap<Vec<String>, &str> = BTreeMap::new();
    let want: Vec<String> = reg
        .features
        .iter()
        .map(|f| format!("feature:{}", f.id))
        .chain(reg.rules.iter().map(|r| format!("rule:{}", r.id)))
        .collect();
    for w in &want {
        let have = n.diagrams.iter().filter(|d| &d.entity == w).count();
        if have != 1 {
            out.push(format!("{file}: '{w}' needs one diagram, has {have}"));
        }
    }
    for d in &n.diagrams {
        let mut bad = |m: String| out.push(format!("{file}: {}: {m}", d.entity));
        if !want.contains(&d.entity) {
            bad("no such feature or rule".into());
            continue;
        }
        let ids: BTreeSet<&str> = d.node.iter().map(|x| x.id.as_str()).collect();
        if ids.len() != d.node.len() {
            bad("two parts share an id".into());
        }
        for e in &d.edge {
            for end in [&e.from, &e.to] {
                if !ids.contains(end.as_str()) {
                    bad(format!("an edge names the unknown part '{end}'"));
                }
            }
        }
        for x in &d.node {
            if !d.edge.iter().any(|e| e.from == x.id || e.to == x.id) {
                bad(format!("'{}' is connected to nothing", x.id));
            }
            if !x.rule.is_empty() && reg.label(&x.rule, "en").is_none() && !x.rule.ends_with('.') {
                bad(format!(
                    "'{}' names the unknown engine rule '{}'",
                    x.id, x.rule
                ));
            }
            for key in kind_keys(&x.kind) {
                if LANGS
                    .iter()
                    .any(|l| reg.ui(l, &key).starts_with("[[missing"))
                {
                    bad(format!("'{}': registry/site.toml has no {key}", x.id));
                }
            }
        }
        // A rule's diagram shows every decision the engine files under that rule.
        if let Some(r) = d
            .entity
            .strip_prefix("rule:")
            .and_then(|id| reg.rules.iter().find(|r| r.id == id))
        {
            for e in &r.engine_rules {
                if !d.node.iter().any(|x| &x.rule == e) {
                    bad(format!("leaves out the rule's own decision '{e}'"));
                }
            }
        }
        let mut shape: Vec<String> = d.node.iter().map(|x| x.en.clone()).collect();
        shape.sort();
        if let Some(twin) = shapes.insert(shape, &d.entity) {
            bad(format!("draws the same picture as {twin}"));
        }
    }
}

/// The two texts that name and explain a part's kind: a plan node's kind, else a part of an
/// architecture page.
pub fn kind_keys(kind: &str) -> [String; 2] {
    if gf_model::NODE_KINDS.iter().any(|k| k.kind == kind) {
        [format!("nodename_{kind}"), format!("node_{kind}")]
    } else {
        [format!("archkind_{kind}"), format!("archtext_{kind}")]
    }
}

/// The kind the graph component colours a part by: a diagram names some parts in plainer words
/// (a channel, a check, you) than the component has colours for.
pub fn accent(kind: &str) -> &str {
    match kind {
        "accepted" => "complete",
        "rejected" | "conflict" => "threat",
        "ignored" => "pause",
        "late" | "replies" => "attestation",
        "round" => "component",
        "count" => "quorum",
        "activity" | "you" => "surface",
        "channel" | "stage" => "component",
        "check" | "input" | "theorem" => "branch",
        "assumption" => "window",
        "claim" => "attestation",
        "test" | "run" => "component",
        "backed" => "complete",
        "page" | "own" => "attestation",
        "output" => "complete",
        other => other,
    }
}

// ---------------------------------------------------------------------------------------------
// Which run shows what

/// Whether one recorded step of a run is the work of an engine element a connector names in
/// `simulated_by`. A channel counts only when the step itself names it, so an e-mail connector is
/// never shown as covered by a run in which nobody answered by e-mail.
fn shows(reference: &str, rule: &str, detail: &str) -> bool {
    let word = |w: &str| detail.split(' ').any(|x| x == w);
    if let Some(channel) = reference
        .strip_prefix("channel.")
        .and_then(|r| r.strip_suffix(".simulated"))
    {
        return rule.starts_with("evidence.") && word(&format!("ch.{channel}"));
    }
    match reference {
        "evidence.response" => {
            rule.starts_with("evidence.accepted.") || detail.starts_with("response on ")
        }
        "evidence.activity" => rule.starts_with("evidence.ignored."),
        "evidence.channel_health" | "node.window" => {
            rule == "window.elapsed_healthy" || rule == "window.unknown_observation"
        }
        "evidence.attestation" | "attestation.friends" => {
            rule.starts_with("attestation.contact")
                || rule == "attestation.no_contact"
                || rule == "attestation.conflicting"
        }
        "node.quorum" => rule.starts_with("quorum."),
        "coordination.simulated" | "evidence.ack" => rule.starts_with("coordination."),
        r if r.starts_with("effect.") => rule == r,
        _ => false,
    }
}

/// Whether an engine element is shared by connectors of one kind, so that it alone cannot tell
/// which of them a run uses.
pub fn shared_element(reference: &str) -> bool {
    matches!(
        reference,
        "effect.simulated_release"
            | "evidence.attestation"
            | "evidence.activity"
            | "node.attestation"
    )
}

/// Whether the effect of a run's plan hands over this document (`<plan>/<document>`).
fn releases(sim: &Sim, document: &str) -> bool {
    let Some((plan, id)) = document.split_once('/') else {
        return false;
    };
    plan == super::graph_stem(sim)
        && sim.plan_json["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|n| n["spec"]["effect"]["document"] == json!(id))
}

/// What a scenario's run has to do with an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Coverage {
    /// The run uses the item and the step is its work.
    Direct,
    /// The item is modelled, and this run shows the rule it falls under without using it.
    Explains,
    /// The item is not built; the run shows the decision it would feed or wait for.
    Intended,
}

impl Coverage {
    fn id(self) -> &'static str {
        match self {
            Coverage::Direct => "direct",
            Coverage::Explains => "explains",
            Coverage::Intended => "intended",
        }
    }
}

/// The step (from 1) a connector's link opens on and what the run covers. Every element the
/// connector names must be at work in the run; the step is the one that shows the most of them,
/// the scenario's own moment first, then the earliest.
///
/// A plan's node the connector feeds (`node.quorum`) helps to choose the step and is not required:
/// a friend who reached you closes the cycle before any quorum is counted. `documents` are what
/// the connector stands for when the engine cannot tell it from others of its kind.
fn connector_step(
    sim: &Sim,
    refs: &[&str],
    documents: Option<&[String]>,
    moment: usize,
) -> (usize, Coverage) {
    if refs.is_empty() {
        return (moment, Coverage::Intended);
    }
    if documents.is_some_and(|d| !d.iter().any(|d| releases(sim, d))) {
        return (moment, Coverage::Explains);
    }
    let score = |i: usize| {
        let e = &sim.trace.events[i];
        refs.iter().filter(|r| shows(r, &e.rule, &e.detail)).count()
    };
    let all = refs.iter().filter(|r| !r.starts_with("node.")).all(|r| {
        sim.trace
            .events
            .iter()
            .any(|e| shows(r, &e.rule, &e.detail))
    });
    if !all {
        return (moment, Coverage::Explains);
    }
    let best = (0..sim.trace.events.len())
        .max_by_key(|i| (score(*i), *i + 1 == moment, std::cmp::Reverse(*i)))
        .unwrap_or(0);
    (best + 1, Coverage::Direct)
}

/// The step a feature's link opens on: the scenario's moment when one of the feature's rules
/// decided it, else the first step one of them decided, else the moment.
fn feature_step(
    sim: &Sim,
    engine_rules: &[&str],
    proposed: bool,
    moment: usize,
) -> (usize, Coverage) {
    let mine = |i: usize| {
        engine_rules
            .iter()
            .any(|r| is_rule(&sim.trace.events[i].rule, r))
    };
    let at = if mine(moment - 1) {
        Some(moment)
    } else {
        (0..sim.trace.events.len())
            .find(|i| mine(*i))
            .map(|i| i + 1)
    };
    match (at, proposed) {
        (at, true) => (at.unwrap_or(moment), Coverage::Intended),
        (Some(n), false) => (n, Coverage::Direct),
        (None, false) => (moment, Coverage::Explains),
    }
}

impl Navigation {
    fn moment(&self, scenario: &str) -> &Moment {
        self.nav
            .moment
            .iter()
            .find(|m| m.scenario == scenario)
            .expect("checked: every scenario has a moment")
    }

    fn name(&self, item: &str, lang: &str) -> Option<&str> {
        self.nav
            .name
            .iter()
            .find(|x| x.item == item)
            .map(|x| pick(lang, &x.cs, &x.en))
    }

    fn all(&self, item: &str, lang: &str) -> String {
        self.nav
            .name
            .iter()
            .find(|x| x.item == item)
            .map(|x| pick(lang, &x.all_cs, &x.all_en).to_string())
            .unwrap_or_default()
    }

    fn label(&self, id: &str, lang: &str) -> Option<&str> {
        self.nav
            .label
            .iter()
            .find(|x| x.id == id)
            .map(|x| pick(lang, &x.cs, &x.en))
    }

    /// The task group an item is in.
    fn task_of(&self, section: &str, id: &str) -> &Task {
        self.nav
            .task
            .iter()
            .find(|t| t.section == section && t.items.iter().any(|i| i == id))
            .expect("checked: every item is in a task group")
    }

    fn tasks<'a>(&'a self, section: &'a str) -> impl Iterator<Item = &'a Task> {
        self.nav.task.iter().filter(move |t| t.section == section)
    }

    /// The words an entity answers to beyond its names: its own list, then every synonym of a
    /// word its names or its list contain.
    fn words(&self, id: &str, names: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = self
            .nav
            .words
            .iter()
            .filter(|w| w.id == id)
            .flat_map(|w| w.words.clone())
            .collect();
        let hay = format!(" {} {}", fold(&names.join(" ")), fold(&out.join(" ")));
        for s in &self.nav.synonym {
            if s.words
                .iter()
                .any(|w| hay.contains(&format!(" {}", fold(w))))
            {
                for w in &s.words {
                    if !out.contains(w) {
                        out.push(w.clone());
                    }
                }
            }
        }
        out
    }
}

fn task_path(section: &str, t: &Task, lang: &str) -> String {
    let kind = match section {
        "features" => Kind::Features,
        "detection" => Kind::DetectionConnectors,
        _ => Kind::ReleaseConnectors,
    };
    format!(
        "{}#{}",
        route(kind, lang, None),
        pick(lang, &t.slug_cs, &t.slug_en)
    )
}

/// One link from an item to the step of a simulation, in one language.
struct Walk<'a> {
    use_case: &'a str,
    step: usize,
    coverage: Coverage,
    /// An input feeds a decision, anything else waits for one; the words differ.
    input: bool,
}

fn walk_json(ctx: &mut Ctx, w: &Walk, lang: &str) -> Value {
    let u = ctx.use_case(w.use_case).expect("checked");
    let (scenario, title) = (u.scenario.clone(), u.get(lang).title.clone());
    let path = route(
        Kind::UseCase,
        lang,
        Some(slug(lang, &u.slug_cs, &u.slug_en)),
    );
    let sim = route(
        Kind::Simulation,
        lang,
        Some(slug(lang, &u.slug_cs, &u.slug_en)),
    );
    let step = steps(ctx, &scenario, lang)[w.step - 1].clone();
    let reg = ctx.reg;
    let m = reg.nav.moment(w.use_case);
    let at_moment = moment_step(&ctx.sims[&scenario], m) == w.step;
    let words = match (w.coverage, w.input) {
        (Coverage::Intended, true) => "walk_intended_input".to_string(),
        (c, _) => format!("walk_{}", c.id()),
    };
    json!({
        "id": w.use_case, "title": title, "path": path, "n": w.step, "sim": sim,
        "step": format!("{sim}?step={0}#s{0}", w.step),
        "offset": step["offset"], "label": step["label"],
        "watch": if at_moment { json!(pick(lang, &m.cs, &m.en)) } else { step["label"].clone() },
        "coverage": w.coverage.id(),
        "coverage_label": reg.ui(lang, &words),
        "coverage_text": reg.ui(lang, &format!("{words}_text")),
    })
}

/// The step (from 1) of a run a scenario's moment names; 1 when the run never records it.
fn moment_step(sim: &Sim, m: &Moment) -> usize {
    let events = &sim.trace.events;
    let named = |e: &super::Event| is_rule(&e.rule, &m.rule);
    let at = if m.last {
        events.iter().rposition(named)
    } else {
        events.iter().position(named)
    };
    at.map_or(1, |i| i + 1)
}

/// Every scenario that names a feature, its first one first.
fn feature_walks<'a>(reg: &'a Registry, sims: &BTreeMap<String, Sim>, id: &str) -> Vec<Walk<'a>> {
    let f = reg.features.iter().find(|f| f.id == id).expect("checked");
    let rules: Vec<&str> = reg
        .rules
        .iter()
        .filter(|r| f.rules.contains(&r.id))
        .flat_map(|r| r.engine_rules.iter().map(String::as_str))
        .collect();
    let mut out: Vec<Walk> = reg
        .use_cases
        .iter()
        .filter(|u| u.features.contains(&f.id))
        .map(|u| {
            let sim = &sims[&u.scenario];
            let moment = moment_step(sim, reg.nav.moment(&u.id));
            let (step, coverage) = feature_step(sim, &rules, f.status == "proposed", moment);
            Walk {
                use_case: &u.id,
                step,
                coverage,
                input: false,
            }
        })
        .collect();
    let first = &reg.nav.nav.first[&f.id];
    out.sort_by_key(|w| w.use_case != first);
    out
}

/// Every scenario a connector names: the one the navigation puts first, then the runs that really
/// use it, its demo first among equals.
fn connector_walks<'a>(
    reg: &'a Registry,
    sims: &BTreeMap<String, Sim>,
    c: &'a connectors::Connector,
    simulated: bool,
) -> Vec<Walk<'a>> {
    let refs: Vec<&str> = if simulated {
        c.simulated_by.iter().map(String::as_str).collect()
    } else {
        Vec::new()
    };
    let documents = reg
        .nav
        .nav
        .stands_for
        .iter()
        .find(|s| s.id == c.id)
        .map(|s| s.documents.as_slice());
    let mut out: Vec<Walk> = c
        .use_cases
        .iter()
        .map(|id| {
            let u = reg.use_cases.iter().find(|u| &u.id == id).expect("checked");
            let sim = &sims[&u.scenario];
            let moment = moment_step(sim, reg.nav.moment(id));
            let (step, coverage) = connector_step(sim, &refs, documents, moment);
            Walk {
                use_case: &u.id,
                step,
                coverage,
                input: c.family == "detection",
            }
        })
        .collect();
    let first = reg.nav.nav.first.get(&c.id).map(String::as_str);
    out.sort_by_key(|w| (Some(w.use_case) != first, w.coverage, w.use_case != c.demo));
    out
}

// ---------------------------------------------------------------------------------------------
// Pages

/// Adds to the built pages what the navigation knows: the task group, the links to a step, the
/// page's own diagram, the tree of a catalogue.
pub fn enrich(ctx: &mut Ctx, pages: &mut [Page]) {
    let reg = ctx.reg;
    let statuses = connectors::statuses(reg);
    for p in pages.iter_mut() {
        let lang = p.lang.clone();
        let id = p
            .extra
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let walks = match p.kind {
            Kind::Feature => feature_walks(reg, &ctx.sims, &id),
            Kind::DetectionConnector | Kind::ReleaseConnector => {
                let c = reg.connectors.iter().find(|c| c.id == id).expect("checked");
                connector_walks(reg, &ctx.sims, c, statuses[id.as_str()] == "simulated")
            }
            _ => Vec::new(),
        };
        if !walks.is_empty() {
            let list: Vec<Value> = walks.iter().map(|w| walk_json(ctx, w, &lang)).collect();
            p.extra.insert("walks".into(), json!(list));
        }
        match p.kind {
            Kind::Feature | Kind::Rule => {
                let what = if p.kind == Kind::Feature {
                    "feature"
                } else {
                    "rule"
                };
                p.extra.insert(
                    "graph_src".into(),
                    json!(topology::src(&format!("{what}-{id}"), &lang)),
                );
                // A feature opens on the part the engine decides; a rule shows all of its own.
                let focus = reg
                    .nav
                    .diagrams
                    .iter()
                    .filter(|_| p.kind == Kind::Feature)
                    .find(|d| d.entity == format!("feature:{id}"))
                    .and_then(|d| d.node.iter().find(|n| !n.rule.is_empty()))
                    .map_or("", |n| n.id.as_str());
                p.extra.insert("graph_focus".into(), json!(focus));
                p.extra.insert(
                    "graph_alt".into(),
                    json!(format!(
                        "{}: {}",
                        reg.ui(&lang, &format!("diagram_{what}")),
                        p.title
                    )),
                );
                if p.kind == Kind::Feature {
                    insert_task(reg, p, "features", &id, &lang);
                }
            }
            Kind::DetectionConnector | Kind::ReleaseConnector => {
                let family = p.extra["family"].as_str().unwrap_or_default().to_string();
                insert_task(reg, p, &family, &id, &lang);
                p.extra.insert(
                    "graph_src".into(),
                    json!(topology::src(&format!("connector-{id}"), &lang)),
                );
                let mut cmp = vec![id.clone()];
                for r in p.extra["related"].as_array().into_iter().flatten() {
                    if r["family"] == json!(family) && cmp.len() < 4 {
                        cmp.push(r["id"].as_str().unwrap_or_default().to_string());
                    }
                }
                if cmp.len() > 1 {
                    let base = route(p.kind_overview(), &lang, None);
                    p.extra.insert(
                        "compare".into(),
                        json!(format!("{base}?cmp={}", cmp.join(","))),
                    );
                }
            }
            Kind::CatalogEntry => {
                let key = p.extra["catalog_key"].as_str().unwrap_or_default();
                p.extra.insert(
                    "graph_src".into(),
                    json!(topology::src(&format!("guide-{key}-{id}"), &lang)),
                );
                p.extra.insert(
                    "graph_alt".into(),
                    json!(format!("{}: {}", reg.ui(&lang, "diagram_moment"), p.title)),
                );
            }
            Kind::Features => {
                let items = p.extra["items"].clone();
                let groups: Vec<Value> = reg
                    .nav
                    .tasks("features")
                    .map(|t| {
                        let of: Vec<&Value> = t
                            .items
                            .iter()
                            .filter_map(|id| {
                                let path = ctx.link_feature(id, &lang)["path"].clone();
                                items.as_array()?.iter().find(|i| i["path"] == path)
                            })
                            .collect();
                        json!({"id": pick(&lang, &t.slug_cs, &t.slug_en),
                               "alt": pick(&lang, &t.slug_en, &t.slug_cs),
                               "title": pick(&lang, &t.cs, &t.en), "items": of})
                    })
                    .collect();
                p.extra.insert("groups".into(), json!(groups));
            }
            Kind::DetectionConnectors | Kind::ReleaseConnectors => {
                family_page(reg, p, &lang);
            }
            Kind::UseCase => {
                // Which of the connectors that name this scenario its run really uses.
                for family in ["connectors_detection", "connectors_release"] {
                    let mut none = Vec::new();
                    let named = p.extra.get_mut(family).and_then(Value::as_array_mut);
                    let items = named.unwrap_or(&mut none);
                    for it in items.iter_mut() {
                        let cid = it["id"].as_str().unwrap_or_default().to_string();
                        let c = reg
                            .connectors
                            .iter()
                            .find(|c| c.id == cid)
                            .expect("checked");
                        let walks = connector_walks(
                            reg,
                            &ctx.sims,
                            c,
                            statuses[cid.as_str()] == "simulated",
                        );
                        let w = walks.iter().find(|w| w.use_case == id).expect("named");
                        it["coverage"] = json!(w.coverage.id());
                        it["coverage_label"] =
                            json!(reg.ui(&lang, &format!("walk_{}", w.coverage.id())));
                    }
                    items.sort_by_key(|i| i["coverage"] != json!("direct"));
                }
            }
            _ => {}
        }
    }
}

fn insert_task(reg: &Registry, p: &mut Page, section: &str, id: &str, lang: &str) {
    let t = reg.nav.task_of(section, id);
    p.extra.insert(
        "task".into(),
        json!({"title": pick(lang, &t.cs, &t.en), "path": task_path(section, t, lang)}),
    );
}

/// A catalogue page: the tree of its task groups, the name the sidebar uses for it and, per
/// connector, the words the filter understands and the facts the comparison shows.
fn family_page(reg: &Registry, p: &mut Page, lang: &str) {
    let family = p.extra["family"].as_str().unwrap_or_default().to_string();
    let item = format!("connectors_{family}");
    let items = p.extra["items"].as_array().cloned().unwrap_or_default();
    let tree: Vec<Value> = reg
        .nav
        .tasks(&family)
        .map(|t| {
            let leaves: Vec<Value> = t
                .items
                .iter()
                .filter_map(|id| items.iter().find(|i| i["id"] == json!(id)))
                .map(|i| {
                    let id = i["id"].as_str().unwrap_or_default();
                    json!({"id": id, "path": i["path"], "role": i["role_label"],
                           "title": reg.nav.label(id, lang).map_or(i["title"].clone(), |l| json!(l))})
                })
                .collect();
            json!({"id": pick(lang, &t.slug_cs, &t.slug_en), "title": pick(lang, &t.cs, &t.en),
                   "alt": pick(lang, &t.slug_en, &t.slug_cs), "ids": t.items, "items": leaves})
        })
        .collect();
    for i in p
        .extra
        .get_mut("items")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        let id = i["id"].as_str().unwrap_or_default().to_string();
        let c = reg.connectors.iter().find(|c| c.id == id).expect("checked");
        // The catalogue answers to every name the finder answers to.
        let names = LANGS.map(|l| c.get(l).name.as_str()).join(" ");
        let place = format!("connectors_{family}");
        let task = reg.nav.task_of(&family, &id);
        i["words"] = json!(format!(
            "{names} {} {} {}",
            connector_words(reg, c),
            reg.nav.name(&place, lang).unwrap_or_default(),
            pick(lang, &task.cs, &task.en),
        ));
        i["who"] = json!(c.get(lang).who);
        i["valid"] = json!(c.get(lang).valid);
    }
    p.extra.insert("tree".into(), json!(tree));
    p.extra.insert(
        "nav_name".into(),
        json!(reg.nav.name(&item, lang).unwrap_or_default()),
    );
}

/// Every word a connector answers to: its names in both languages, then its aliases.
fn connector_words(reg: &Registry, c: &connectors::Connector) -> String {
    let mut names: Vec<&str> = Vec::new();
    for l in LANGS {
        names.push(&c.get(l).name);
        names.push(&c.get(l).title);
        names.extend(reg.nav.label(&c.id, l));
    }
    let mut all: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    all.extend(reg.nav.words(&c.id, &names));
    all.join(" · ")
}

// ---------------------------------------------------------------------------------------------
// Files

/// A section's name in the navigation: the visitor's word for it, else the page's own title.
fn item_title(reg: &Registry, key: &str, lang: &str) -> String {
    let sec = reg.site.sections.get(lang);
    reg.nav
        .name(key, lang)
        .map(str::to_string)
        .unwrap_or(match key {
            "how" => reg.site.how.get(lang).title.clone(),
            "about" => reg.about.about.get(lang).title.clone(),
            "api" => reg.tools.page.get(lang).nav.clone(),
            _ => sec.get(key).cloned().unwrap_or_default(),
        })
}

/// The address outside the site a top link leads to.
fn outside(reg: &Registry, t: &Top) -> String {
    t.url.replace("{repo}", &reg.site.repo)
}

/// The top bar's reference group of one language: each link's name and its page or address.
fn top(reg: &Registry, lang: &str) -> Value {
    let one = |t: &Top| {
        let own = pick(lang, &t.cs, &t.en);
        let title = if own.is_empty() {
            item_title(reg, &t.to, lang)
        } else {
            own.to_string()
        };
        match SECTIONS.iter().find(|s| s.0 == t.to) {
            Some((_, kind, _)) => json!({"title": title, "path": route(*kind, lang, None)}),
            None => json!({"title": title, "url": outside(reg, t)}),
        }
    };
    json!(reg.nav.nav.top.iter().map(one).collect::<Vec<_>>())
}

/// The sidebar of one language: the areas, each with its items; an item with task groups or with
/// plain children, and the link to the whole overview.
fn sidebar(reg: &Registry, pages: &[Page], lang: &str) -> Value {
    let title = |key: &str| item_title(reg, key, lang);
    let leaf = |p: &Page| {
        let id = p
            .extra
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let name = reg
            .nav
            .label(id, lang)
            .map(str::to_string)
            .or_else(|| {
                reg.connectors
                    .iter()
                    .find(|c| {
                        c.id == id
                            && matches!(p.kind, Kind::DetectionConnector | Kind::ReleaseConnector)
                    })
                    .map(|c| c.get(lang).name.clone())
            })
            // Under "Simulations" a simulation needs only its scenario's name.
            .or_else(|| {
                let at = |u: &&UseCase| {
                    p.path == route(p.kind, lang, Some(slug(lang, &u.slug_cs, &u.slug_en)))
                };
                let mut all = reg.use_cases.iter();
                let u = (p.kind == Kind::Simulation).then(|| all.find(at))??;
                Some(u.get(lang).title.clone())
            })
            .unwrap_or_else(|| p.title.clone());
        json!({"title": name, "path": p.path})
    };
    let item = |key: &str| -> Value {
        if key == "editor" {
            return json!({"key": key, "title": title(key),
                          "path": format!("{}#editor", route(Kind::Simulate, lang, None))});
        }
        if key == "guide" {
            let kids: Vec<Value> = reg
                .catalog
                .nav(lang)
                .into_iter()
                .map(|(k, name, path, icon)| json!({"key": k, "title": name, "path": path, "icon": icon}))
                .collect();
            return json!({"key": key, "title": title(key), "children": kids});
        }
        let (_, overview, below) = *SECTIONS.iter().find(|s| s.0 == key).expect("checked");
        let mut v = json!({"key": key, "title": title(key), "path": route(overview, lang, None)});
        let of: Vec<&Page> = pages
            .iter()
            .filter(|p| p.lang == lang && (Some(p.kind) == below || key == beside(p.kind)))
            .collect();
        if let Some((section, _)) = TASK_SECTIONS.iter().find(|t| t.1 == key) {
            v["all"] = json!(reg.nav.all(key, lang));
            v["groups"] = json!(reg
                .nav
                .tasks(section)
                .map(|t| {
                    let kids: Vec<Value> = t
                        .items
                        .iter()
                        .filter_map(|id| of.iter().find(|p| p.extra["id"] == json!(id)))
                        .map(|p| leaf(p))
                        .collect();
                    json!({"id": format!("{section}-{}", t.id), "title": pick(lang, &t.cs, &t.en),
                           "path": task_path(section, t, lang), "items": kids})
                })
                .collect::<Vec<_>>());
        } else if !of.is_empty() {
            v["children"] = json!(of.iter().map(|p| leaf(p)).collect::<Vec<_>>());
        }
        v
    };
    json!(reg
        .nav
        .nav
        .area
        .iter()
        .map(|a| json!({"id": a.id, "title": pick(lang, &a.cs, &a.en),
                        "items": a.items.iter().map(|i| item(i)).collect::<Vec<_>>()}))
        .collect::<Vec<_>>())
}

/// The search index of one language: every page and every question, with the names it has in both
/// languages, the words it answers to, where it sits and what tells it from its neighbours.
fn search(reg: &Registry, pages: &[Page], lang: &str) -> Value {
    let by_path: BTreeMap<&str, &Page> = pages.iter().map(|p| (p.path.as_str(), p)).collect();
    let mut entries: Vec<Value> = Vec::new();
    for p in pages.iter().filter(|p| p.lang == lang) {
        let kind = search_kind(p.kind);
        let id = p
            .extra
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let twin = by_path.get(p.alt.as_str()).map(|t| t.title.as_str());
        let connector = matches!(kind, "input" | "output")
            .then(|| reg.connectors.iter().find(|c| c.id == id))
            .flatten();
        let mut names: Vec<&str> = twin.into_iter().collect();
        if let Some(c) = connector {
            for l in LANGS {
                names.push(&c.get(l).name);
                names.extend(reg.nav.label(id, l));
            }
        }
        let mut seen = names.clone();
        seen.push(&p.title);
        let words = reg.nav.words(id, &seen);
        let title = connector.map_or(p.title.clone(), |c| c.get(lang).name.clone());
        let mut trail: Vec<String> = Vec::new();
        for (section, item) in TASK_SECTIONS {
            let here = match section {
                "features" => kind == "feature",
                "detection" => kind == "input",
                _ => kind == "output",
            };
            if here {
                let t = reg.nav.task_of(section, id);
                trail.push(reg.nav.name(item, lang).unwrap_or_default().to_string());
                trail.push(pick(lang, &t.cs, &t.en).to_string());
            }
        }
        if trail.is_empty() {
            trail.extend(p.crumbs.iter().skip(1).map(|c| c.0.clone()));
        }
        let mut e = Map::new();
        e.insert("t".into(), json!(kind));
        e.insert("title".into(), json!(title));
        e.insert("path".into(), json!(p.path));
        e.insert("text".into(), json!(p.description));
        for (key, v) in [
            ("names", names.join(" · ")),
            ("words", words.join(" · ")),
            ("trail", trail.join(" › ")),
            (
                "note",
                p.extra
                    .get("role_label")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            ),
            (
                "status",
                p.extra
                    .get("status_label")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            ),
        ] {
            if !v.is_empty() {
                e.insert(key.into(), json!(v));
            }
        }
        entries.push(Value::Object(e));
    }
    for q in &reg.nav.nav.question {
        entries.push(json!({
            "t": "question", "title": pick(lang, &q.cs, &q.en), "text": "",
            "path": answer(reg, q, lang).expect("checked"),
            "names": pick(lang, &q.en, &q.cs), "words": q.words.join(" · "),
        }));
    }
    let faq = reg.site.sections.get(lang).get("faq").cloned();
    for q in faq_citing(reg, lang, |_| true) {
        entries.push(
            json!({"t": "question", "title": q["title"], "path": q["path"],
                            "text": "", "trail": faq}),
        );
    }
    json!({"schema": SEARCH_SCHEMA, "lang": lang, "stop": reg.nav.nav.stop.get(lang), "entries": entries})
}

/// Every link from an item to a step, as records: both ids, what the run covers and where each
/// part of the record comes from.
fn relations(reg: &Registry, sims: &BTreeMap<String, Sim>) -> Value {
    let statuses = connectors::statuses(reg);
    let mut out = Vec::new();
    let mut add = |kind: &str, id: &str, source: &str, walks: Vec<Walk>| {
        for w in walks {
            let u = reg
                .use_cases
                .iter()
                .find(|u| u.id == w.use_case)
                .expect("checked");
            out.push(json!({
                "from": format!("{kind}:{id}"), "relation": "seen-in",
                "to": format!("use_case:{}", w.use_case), "coverage": w.coverage.id(),
                "step": w.step, "rule": sims[&u.scenario].trace.events[w.step - 1].rule,
                "source": {"named_in": source,
                           "fixture": format!("fixtures/scenarios/{}.scenario.json", u.scenario)},
            }));
        }
    };
    for f in &reg.features {
        add(
            "feature",
            &f.id,
            "registry/use_cases.toml",
            feature_walks(reg, sims, &f.id),
        );
    }
    for c in &reg.connectors {
        let file = super::connectors::source(&c.id);
        let walks = connector_walks(reg, sims, c, statuses[c.id.as_str()] == "simulated");
        add("connector", &c.id, &file, walks);
    }
    json!({"schema": RELATIONS_SCHEMA, "relations": out})
}

/// A feature's, a rule's, a connector's or a moment's diagram: what it is made of, on its page.
impl Topology for Diagram {
    fn stem(&self) -> String {
        self.entity.replace(':', "-")
    }

    fn project(&self, ctx: &Ctx, lang: &str) -> Value {
        diagram(ctx.reg, self, lang, |p| ctx.gh(p))
    }

    fn role(&self) -> Use {
        Use::Explains
    }
}

/// A diagram in the shape the graph component reads.
fn diagram(reg: &Registry, d: &Diagram, lang: &str, gh: impl Fn(&str) -> String) -> Value {
    let nodes: Vec<ArchNode> = d
        .node
        .iter()
        .map(|n| ArchNode {
            id: n.id.clone(),
            kind: n.kind.clone(),
            status: n.status.clone(),
            source: reg
                .rule_for(&n.rule)
                .map(|r| r.source.clone())
                .unwrap_or_default(),
            algorithm: String::new(),
            cs: n.cs.clone(),
            en: n.en.clone(),
        })
        .collect();
    topology(
        &d.entity.replace(':', "-"),
        &nodes,
        &d.edge,
        lang,
        |k| reg.ui(lang, k),
        gh,
        |s| status_label(reg, lang, s),
    )
}

/// A part of a derived diagram: its words are already in the page's language.
pub fn part(id: String, kind: &str, text: &str, status: &str) -> DiagramNode {
    DiagramNode {
        id,
        kind: kind.into(),
        cs: text.into(),
        en: text.into(),
        rule: String::new(),
        status: status.into(),
    }
}

pub fn wire(from: &str, to: &str, words: &str) -> ArchEdge {
    ArchEdge {
        from: from.into(),
        to: to.into(),
        cs: words.into(),
        en: words.into(),
    }
}

/// A connector's own diagram, from its registry entry: what comes in, the five stages of its path
/// with the one it does itself, and what comes out. Inputs enter an input connector right behind
/// their source and an output connector at its delivery; the last thing an output connector leaves
/// is its record, the rest comes from the delivery itself.
fn connector_diagram(
    reg: &Registry,
    c: &connectors::Connector,
    simulated: bool,
    lang: &str,
) -> Diagram {
    let t = c.get(lang);
    let status = if simulated { "simulated" } else { "proposed" };
    let own = connectors::own_stage(c);
    let input = c.family == "detection";
    let (into, from) = if input { (1, 3) } else { (own, own) };
    let say = |k: &str| reg.ui(lang, &format!("diagram_{k}"));
    let mut node = Vec::new();
    let mut edge = Vec::new();
    for (i, s) in t.pipeline.iter().enumerate() {
        let kind = if i == own { "own" } else { "stage" };
        node.push(part(format!("stage-{i}"), kind, s, status));
        if i > 0 {
            edge.push(wire(
                &format!("stage-{}", i - 1),
                &format!("stage-{i}"),
                &say("then"),
            ));
        }
    }
    for (i, s) in t.inputs.iter().enumerate() {
        node.push(part(format!("in-{i}"), "input", s, status));
        edge.push(wire(
            &format!("in-{i}"),
            &format!("stage-{into}"),
            &say("in"),
        ));
    }
    for (i, s) in t.outputs.iter().enumerate() {
        let record = !input && i > 0 && i + 1 == t.outputs.len();
        let at = if record { t.pipeline.len() - 1 } else { from };
        node.push(part(format!("out-{i}"), "output", s, status));
        edge.push(wire(
            &format!("stage-{at}"),
            &format!("out-{i}"),
            &say("out"),
        ));
    }
    Diagram {
        entity: format!("connector:{}", c.id),
        node,
        edge,
    }
}

/// How many recorded decisions a guide page shows before and after its own moment.
const BEFORE: usize = 2;
const AFTER: usize = 3;

/// A guide page's own diagram, read from the runs of its situations: what came before its moment,
/// the moment, what followed and how the situation ends. Situations that share a decision meet in
/// it, so two endings of one moment read as a fork.
fn moment_diagram(ctx: &mut Ctx, p: &Page) -> Diagram {
    let reg = ctx.reg;
    let lang = p.lang.as_str();
    let title = p.title.split(':').next().unwrap_or(&p.title).trim();
    let mut d = Diagram {
        entity: format!(
            "guide:{}-{}",
            p.extra["catalog_key"].as_str().unwrap_or_default(),
            p.extra["id"].as_str().unwrap_or_default()
        ),
        node: vec![part("page".into(), "page", title, "implemented")],
        edge: Vec::new(),
    };
    let link = |d: &mut Diagram, from: &str, to: &str, words: &str| {
        if from != to && !d.edge.iter().any(|e| e.from == from && e.to == to) {
            d.edge.push(wire(from, to, words));
        }
    };
    for case in p.extra["cases"].as_array().into_iter().flatten() {
        let scenario = case["id"].as_str().unwrap_or_default();
        let all = steps(ctx, scenario, lang);
        // One record per decision: a repeated or purely procedural one adds nothing to a picture.
        let mut path: Vec<&Value> = Vec::new();
        for s in &all {
            if path
                .last()
                .is_none_or(|l| l["engine_rule"] != s["engine_rule"])
            {
                path.push(s);
            }
        }
        let start = case["start"].as_u64();
        let at = (0..path.len())
            .filter(|i| path[*i]["n"].as_u64() <= start)
            .max_by_key(|i| path[*i]["n"].as_u64())
            .unwrap_or(0);
        let shown = &path[at.saturating_sub(BEFORE)..path.len().min(at + AFTER + 1)];
        let mut last = String::new();
        for s in shown {
            let rule = s["engine_rule"].as_str().unwrap_or_default();
            let id = format!("step-{}", connectors::slugify(rule));
            if !d.node.iter().any(|n| n.id == id) {
                let kind = s["node_kind"].as_str().unwrap_or_default();
                let label = s["label"].as_str().unwrap_or_default();
                let mut n = part(id.clone(), kind, label, "implemented");
                n.rule = rule.into();
                d.node.push(n);
            }
            if !last.is_empty() {
                link(&mut d, &last, &id, s["offset"].as_str().unwrap_or_default());
            }
            if s["n"] == path[at]["n"] {
                link(&mut d, "page", &id, &reg.ui(lang, "diagram_here"));
            }
            last = id;
        }
        let end = case["end"].as_str().unwrap_or_default();
        let id = format!("end-{end}");
        if !d.node.iter().any(|n| n.id == id) {
            let (kind, status) = match end {
                "effected" => ("effect", "simulated"),
                "paused" => ("pause", "implemented"),
                _ => ("complete", "implemented"),
            };
            let label = case["end_label"].as_str().unwrap_or_default();
            d.node.push(part(id.clone(), kind, label, status));
        }
        link(&mut d, &last, &id, &reg.ui(lang, "diagram_end"));
    }
    d
}

/// The diagrams derived for single pages in one language, by file stem.
fn page_diagrams(ctx: &mut Ctx, pages: &[Page], lang: &str) -> Vec<Diagram> {
    let reg = ctx.reg;
    let statuses = connectors::statuses(reg);
    let mut out: Vec<Diagram> = reg
        .connectors
        .iter()
        .map(|c| connector_diagram(reg, c, statuses[c.id.as_str()] == "simulated", lang))
        .collect();
    out.extend(super::proofs::diagrams(reg, lang));
    for p in pages
        .iter()
        .filter(|p| p.kind == Kind::CatalogEntry && p.lang == lang)
    {
        out.push(moment_diagram(ctx, p));
    }
    out
}

/// The entries of a navigation file without a name a reader could see or hear.
fn nameless(v: &Value) -> Vec<String> {
    let mut found = Vec::new();
    match v {
        Value::Object(o) => {
            let name = o.get("title").and_then(Value::as_str);
            if o.contains_key("title") && name.is_none_or(|t| t.trim().is_empty()) {
                let at = o.get("path").or(o.get("key")).unwrap_or(v);
                found.push(format!("the navigation entry {at} has no name"));
            }
            found.extend(o.values().flat_map(nameless));
        }
        Value::Array(a) => found.extend(a.iter().flat_map(nameless)),
        _ => {}
    }
    found
}

pub fn write(ctx: &mut Ctx, root: &Path, pages: &[Page], out: &mut Out) -> Result<(), String> {
    let reg = ctx.reg;
    for lang in LANGS {
        let mut found = nameless(&sidebar(reg, pages, lang));
        found.extend(nameless(&top(reg, lang)));
        found.extend(nameless(&search(reg, pages, lang)));
        if !found.is_empty() {
            return Err(format!("{lang}: {}", found.join("\n  ")));
        }
    }
    // One line per entry keeps the files small; they are data, not reading matter.
    let put = |out: &mut Out, file: String, v: &Value| out.write(root, &file, &format!("{v}\n"));
    for lang in LANGS {
        put(
            out,
            format!("site/static/gen/nav/sidebar.{lang}.json"),
            &sidebar(reg, pages, lang),
        )?;
        put(
            out,
            format!("site/static/gen/nav/top.{lang}.json"),
            &top(reg, lang),
        )?;
        let questions: Vec<Value> = reg
            .nav
            .nav
            .question
            .iter()
            .map(|q| json!({"title": pick(lang, &q.cs, &q.en), "path": answer(reg, q, lang)}))
            .collect();
        put(
            out,
            format!("site/static/gen/nav/questions.{lang}.json"),
            &json!(questions),
        )?;
        put(
            out,
            format!("site/static/gen/nav/search.{lang}.json"),
            &search(reg, pages, lang),
        )?;
        let derived = page_diagrams(ctx, pages, lang);
        for d in reg.nav.diagrams.iter().chain(&derived) {
            topology::write_in(d, ctx, lang, root, out)?;
        }
    }
    put(
        out,
        "site/static/gen/nav/relations.json".into(),
        &relations(reg, &ctx.sims),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn real() -> (Registry, BTreeMap<String, Sim>) {
        let root = root();
        let reg = Registry::load(&root).expect("the registry loads");
        let sims = reg
            .use_cases
            .iter()
            .map(|u| {
                let sim = super::super::simulate(&root, &u.scenario).expect("the fixture runs");
                (u.scenario.clone(), sim)
            })
            .collect();
        (reg, sims)
    }

    /// Breaks the real navigation one way and returns what the check says.
    fn broken(change: impl FnOnce(&mut Navigation)) -> String {
        let (reg, sims) = real();
        let mut n = reg.nav.clone();
        change(&mut n);
        problems(&n, &reg, &sims).join("\n")
    }

    #[test]
    fn an_entry_without_a_name_is_refused() {
        let named = json!([{"title": "API", "path": "api/", "children": [{"title": "A"}]}]);
        assert_eq!(nameless(&named), Vec::<String>::new());
        let bare = json!({"items": [{"title": " ", "path": "api/"}, {"key": "k", "title": null}]});
        assert_eq!(
            nameless(&bare),
            [
                "the navigation entry \"api/\" has no name",
                "the navigation entry \"k\" has no name"
            ]
        );
    }

    #[test]
    fn every_sidebar_item_has_its_icon() {
        let file = root().join("site/templates/partials/sidebar.html");
        let template = std::fs::read_to_string(file).expect("the sidebar's template");
        let icons = template.split("set icons = {").nth(1).expect("the icons");
        let icons = icons.split('}').next().expect("the end of the icons");
        let items = SECTIONS.iter().map(|(key, ..)| *key).chain(SPECIAL);
        let bare: Vec<&str> = items
            .filter(|key| !icons.contains(&format!("\"{key}\": \"")))
            .collect();
        assert!(bare.is_empty(), "no icon in sidebar.html for {bare:?}");
    }

    #[test]
    fn the_real_navigation_has_no_problem() {
        assert_eq!(broken(|_| {}), "");
    }

    #[test]
    fn a_top_link_without_one_target_or_a_name_is_refused() {
        let with = |to: &str, url: &str, cs: &str, en: &str| {
            broken(|n| {
                n.nav.top = vec![Top {
                    to: to.into(),
                    url: url.into(),
                    cs: cs.into(),
                    en: en.into(),
                }]
            })
        };
        assert_eq!(with("api", "", "", ""), "");
        assert_eq!(with("", "{repo}/wiki", "Wiki", "Wiki"), "");
        for (said, want) in [
            (with("", "", "a", "a"), "needs either 'to' or 'url'"),
            (with("api", "{repo}", "", ""), "needs either 'to' or 'url'"),
            (with("cellar", "", "", ""), "no such section"),
            (with("", "http://x", "a", "a"), "starts with https://"),
            (with("", "{repo}", "", ""), "a name in both languages"),
            (with("api", "", "a", ""), "a name in both languages"),
            (
                broken(|n| n.nav.top.push(n.nav.top[0].clone())),
                "is in the top bar twice",
            ),
        ] {
            assert!(said.contains(want), "{want} in {said}");
        }
    }

    #[test]
    fn a_forgotten_doubled_or_unknown_entry_is_refused() {
        let lost = broken(|n| {
            n.nav.task[4].items.remove(0);
        });
        assert!(lost.contains("'email-check-in' is in no task group of detection"));
        let twice = broken(|n| n.nav.task[5].items.push("email-check-in".into()));
        assert!(twice.contains("'email-check-in' is in two task groups"));
        let unknown = broken(|n| n.nav.task[0].items.push("teleport".into()));
        assert!(unknown.contains("no features 'teleport'"));
        let section = broken(|n| n.nav.task[0].section = "cellar".into());
        assert!(section.contains("unknown section 'cellar'"));
        let anchor = broken(|n| n.nav.task[1].slug_cs = n.nav.task[0].slug_cs.clone());
        assert!(anchor.contains("is no free anchor"));
        let area = broken(|n| n.nav.area[0].items = vec!["how".into(), "how".into(), "x".into()]);
        for part in [
            "unknown item 'x'",
            "'how' is in the sidebar twice",
            "section 'audiences' is in no area",
        ] {
            assert!(area.contains(part), "{part} in {area}");
        }
        let words = broken(|n| n.nav.words[0].id = "ghost".into());
        assert!(words.contains("unknown 'ghost'"));
    }

    #[test]
    fn a_connector_must_say_what_it_stands_for() {
        let said = broken(|n| {
            n.nav.stands_for.retain(|s| s.id != "personal-letters");
            n.nav.stands_for[0].documents = vec!["doc.ghost".into()];
            let mut extra = n.nav.stands_for[1].clone();
            extra.id = "email-check-in".into();
            n.nav.stands_for.push(extra.clone());
            extra.id = "ghost".into();
            n.nav.stands_for.push(extra);
        });
        for part in [
            "'personal-letters' needs 1 stands_for, has 0",
            "stands for 'doc.ghost', which no run hands over",
            "'email-check-in' needs 0 stands_for, has 1",
            "stands_for of unknown 'ghost'",
        ] {
            assert!(said.contains(part), "{part} in {said}");
        }
    }

    #[test]
    fn a_question_and_a_first_scenario_lead_somewhere() {
        let said = broken(|n| {
            n.nav.question[0].to = "nowhere".into();
            n.nav
                .first
                .insert("email-check-in".into(), "archive-handover".into());
        });
        assert!(said.contains("leads to unknown 'nowhere'"), "{said}");
        assert!(
            said.contains("the connector does not name 'archive-handover'"),
            "{said}"
        );
        let (reg, _) = real();
        let q = reg.nav.nav.question.last().expect("a question");
        assert_eq!(
            answer(&reg, q, "en").as_deref(),
            Some("en/use-cases/contact-outage/")
        );
    }

    #[test]
    fn a_guide_page_shows_the_pause_after_the_rounds_that_failed() {
        let (reg, sims) = real();
        let root = root();
        let mut ctx = Ctx {
            reg: &reg,
            root: &root,
            sims,
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let mut pages = Vec::new();
        connectors::pages(&mut ctx, &mut pages);
        let mut p = pages.remove(0);
        p.extra.insert("catalog_key".into(), json!("feedback"));
        p.extra.insert("id".into(), json!("example"));
        p.extra.insert(
            "cases".into(),
            json!([{"id": "no-agreement", "start": 17, "end": "paused", "end_label": "x"},
                   {"id": "family-archive-handover", "start": 16, "end": "effected", "end_label": "y"},
                   {"id": "timely-confirmation", "start": 3, "end": "confirmed", "end_label": "z"}]),
        );
        let d = moment_diagram(&mut ctx, &p);
        let leads = |from: &str, to: &str| d.edge.iter().any(|e| e.from == from && e.to == to);
        assert!(leads(
            "step-coordination-round-failed",
            "step-coordination-pause"
        ));
        assert!(leads("step-coordination-pause", "end-paused"));
        assert!(leads("page", "step-coordination-round-failed"));
        let kind = |id: &str| d.node.iter().find(|n| n.id == id).map(|n| n.kind.as_str());
        assert_eq!(kind("end-effected"), Some("effect"));
        assert_eq!(kind("end-confirmed"), Some("complete"));
    }

    #[test]
    fn a_connector_draws_its_own_path_and_names_its_work() {
        let (reg, _) = real();
        let c = |id: &str| reg.connectors.iter().find(|c| c.id == id).expect(id);
        let d = connector_diagram(&reg, c("email-check-in"), true, "en");
        assert_eq!(d.node.iter().filter(|n| n.kind == "own").count(), 1);
        assert!(d.edge.iter().any(|e| e.from == "in-0" && e.to == "stage-1"));
        assert!(d
            .edge
            .iter()
            .any(|e| e.from == "stage-3" && e.to == "out-1"));
        let d = connector_diagram(&reg, c("encrypted-archive"), false, "cs");
        assert!(d.node.iter().all(|n| n.status == "proposed"));
        assert!(d
            .edge
            .iter()
            .any(|e| e.from == "stage-3" && e.to == "out-0"));
        assert!(d
            .edge
            .iter()
            .any(|e| e.from == "stage-4" && e.to == "out-1"));
    }

    #[test]
    fn a_moment_no_run_records_is_refused() {
        let rule = broken(|n| n.nav.moment[0].rule = "cancel.after_effect".into());
        assert!(rule.contains("never records 'cancel.after_effect'"));
        let missing = broken(|n| n.nav.moment[0].scenario = "nowhere".into());
        assert!(missing.contains("needs exactly one moment, has 0"));
        assert!(missing.contains("moment of unknown 'nowhere'"));
        let first = broken(|n| {
            n.nav.first.insert("simulator".into(), "late-reply".into());
            n.nav.first.remove("visual-editor");
            n.nav.first.insert("ghost".into(), "late-reply".into());
        });
        for part in [
            "'late-reply' does not name the feature",
            "'visual-editor' has no first scenario",
            "first scenario of unknown 'ghost'",
        ] {
            assert!(first.contains(part), "{part} in {first}");
        }
    }

    #[test]
    fn a_wrong_diagram_is_refused() {
        let said = broken(|n| {
            let twin = n.diagrams[1].clone();
            n.diagrams[0].node = twin.node.clone();
            n.diagrams[0].edge = twin.edge.clone();
            n.diagrams[2].node[1].rule = "evidence.imagined".into();
            n.diagrams[3].edge[0].to = "nowhere".into();
            n.diagrams[4].node[1].kind = "cloud".into();
            let id = n.diagrams[5].node[0].id.clone();
            n.diagrams[5].node[1].id = id;
            n.diagrams[6].entity = "rule:ghost".into();
            n.diagrams[7].edge.retain(|e| e.to != "after");
        });
        for part in [
            "draws the same picture as",
            "names the unknown engine rule 'evidence.imagined'",
            "leaves out the rule's own decision 'evidence.duplicate'",
            "an edge names the unknown part 'nowhere'",
            "is connected to nothing",
            "registry/site.toml has no archkind_cloud",
            "two parts share an id",
            "rule:ghost: no such feature or rule",
            "'rule:node-agreement' needs one diagram, has 0",
        ] {
            assert!(said.contains(part), "{part} in {said}");
        }
    }

    #[test]
    fn a_run_covers_a_connector_only_when_it_uses_it() {
        let (reg, sims) = real();
        let of = |id: &str, scenario: &str| {
            let c = reg.connectors.iter().find(|c| c.id == id).expect(id);
            let simulated = connectors::statuses(&reg)[id] == "simulated";
            let w = connector_walks(&reg, &sims, c, simulated)
                .into_iter()
                .find(|w| w.use_case == scenario)
                .expect(scenario);
            (w.coverage, w.step)
        };
        // In the regular check-in the answers come by Git and by SMS, never by e-mail.
        assert_eq!(
            of("git-signed-commit", "regular-check-in"),
            (Coverage::Direct, 3)
        );
        assert_eq!(
            of("sms-check-in", "regular-check-in"),
            (Coverage::Direct, 8)
        );
        assert_eq!(
            of("email-check-in", "regular-check-in"),
            (Coverage::Explains, 3)
        );
        assert_eq!(
            of("email-check-in", "forged-replies"),
            (Coverage::Direct, 11)
        );
        assert_eq!(
            of("private-document-handover", "archive-handover"),
            (Coverage::Direct, 16)
        );
        // The run hands one document over, so only a connector that stands for it is used. The
        // runbook is handed over by another run; what no run hands over is not built yet.
        assert_eq!(
            of("infrastructure-runbook", "archive-handover"),
            (Coverage::Explains, 16)
        );
        for (id, scenario) in [
            ("encrypted-archive", "archive-handover"),
            ("personal-letters", "archive-handover"),
            ("source-archive", "maintainer-handover"),
        ] {
            assert_eq!(of(id, scenario), (Coverage::Intended, 16), "{id}");
        }
        assert_eq!(
            of("infrastructure-runbook", "maintainer-handover"),
            (Coverage::Direct, 16)
        );
        // Ana is a friend, neither a witness nor an emergency contact.
        assert_eq!(
            of("trusted-friend-attestation", "friend-confirmation"),
            (Coverage::Direct, 8)
        );
        assert_eq!(
            of("emergency-contact", "friend-confirmation").0,
            Coverage::Intended
        );
        assert_eq!(
            of("encrypted-archive", "confidential-bundle").0,
            Coverage::Intended
        );
        assert_eq!(
            of("passkey-webauthn", "forged-replies").0,
            Coverage::Intended
        );
        assert_eq!(
            of("provider-health-observer", "contact-outage"),
            (Coverage::Direct, 3)
        );
        assert_eq!(
            of("scheduled-heartbeat", "activity-not-proof"),
            (Coverage::Intended, 4)
        );
        assert_eq!(
            of("trusted-friend-attestation", "archive-handover"),
            (Coverage::Direct, 7)
        );
        assert_eq!(
            of("distributed-node-observation", "no-node-agreement"),
            (Coverage::Direct, 17)
        );
        assert!(!shows(
            "channel.email.simulated",
            "window.confirmed",
            "on ch.email"
        ));
        assert!(!shows("adapter.unknown", "window.confirmed", ""));
    }

    #[test]
    fn a_feature_opens_where_one_of_its_rules_decided() {
        let (reg, sims) = real();
        let first = |id: &str| {
            let w = feature_walks(&reg, &sims, id);
            (w[0].use_case.to_string(), w[0].step, w[0].coverage)
        };
        assert_eq!(
            first("regular-challenges"),
            ("regular-check-in".into(), 3, Coverage::Direct)
        );
        assert_eq!(
            first("escalation-grace"),
            ("late-reply".into(), 8, Coverage::Direct)
        );
        // Proposed features never claim a run covers them.
        assert_eq!(first("self-hosting").2, Coverage::Intended);
        // No rule of the editor decides a step of the cautious run.
        assert_eq!(first("visual-editor").2, Coverage::Explains);
        // The scenario's moment is the release; the feature's own rule decided an earlier step.
        let release = &sims["family-archive-handover"];
        assert_eq!(
            feature_step(release, &["quorum."], false, 16),
            (11, Coverage::Direct)
        );
    }

    #[test]
    fn words_carry_their_synonyms_and_folding_drops_diacritics() {
        let (reg, _) = real();
        assert_eq!(
            fold("E-mailová Zpráva: ochranná LHŮTA"),
            "e mailova zprava ochranna lhuta"
        );
        let w = reg
            .nav
            .words("git-signed-commit", &["Podepsaný Git commit"]);
        assert!(w.contains(&"GitHub".to_string()) && w.contains(&"podpis".to_string()));
        // `hold` is a word of its own, not the end of `threshold`.
        assert!(reg.nav.words("x", &["A threshold"]).is_empty());
    }

    /// Adding a connector is a registry entry and one line in a task group: the sidebar, the
    /// catalogue tree and the search index follow without any other change.
    #[test]
    fn a_new_connector_reaches_every_surface_from_the_registry_alone() {
        let (mut reg, sims) = real();
        let mut c = reg.connectors[0].clone();
        assert_eq!(c.family, "detection");
        c.id = "carrier-pigeon".into();
        c.slug_cs = "postovni-holub".into();
        c.slug_en = "carrier-pigeon".into();
        c.cs.name = "Poštovní holub".into();
        c.en.name = "Carrier pigeon".into();
        reg.connectors.push(c);
        let forgotten = problems(&reg.nav, &reg, &sims).join("\n");
        assert!(forgotten.contains("'carrier-pigeon' is in no task group of detection"));
        let mut nav = reg.nav.clone();
        let group = nav
            .nav
            .task
            .iter_mut()
            .find(|t| t.id == "answer")
            .expect("the group");
        group.items.push("carrier-pigeon".into());
        reg.nav = nav;
        assert_eq!(problems(&reg.nav, &reg, &sims), Vec::<String>::new());

        let root = root();
        let mut ctx = Ctx {
            reg: &reg,
            root: &root,
            sims,
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let mut pages = Vec::new();
        connectors::pages(&mut ctx, &mut pages);
        enrich(&mut ctx, &mut pages);
        let path = "konektory/detekce/postovni-holub/";
        assert!(sidebar(&reg, &pages, "cs").to_string().contains(path));
        assert!(search(&reg, &pages, "cs")
            .to_string()
            .contains("Carrier pigeon"));
        let family = pages
            .iter()
            .find(|p| p.lang == "cs" && p.kind == Kind::DetectionConnectors)
            .expect("the catalogue");
        assert!(family.extra["tree"].to_string().contains("Poštovní holub"));
    }
}
