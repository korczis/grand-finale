//! The bilingual product site, generated from `registry/*.toml`, the reference plan and the native
//! simulation of every use case's fixture scenario.
//!
//! One model, every output derived: Zola content (cs at `/`, en at `/en/`) with its front matter
//! carrying resolved links, inverse relations, breadcrumbs, language counterparts and social
//! cards; `site/config.toml` with the translation strings; the simulation data the browser
//! replays and the plan templates (`site/static/sim/`, `templates`); and the illustrations
//! (`site/static/gen/`). The generator refuses
//! a missing translation, a duplicate id or path, a dangling relation, a missing source, test or
//! ADR, an engine rule id no trace or engine source produces, and a trace rule without a label.

#[path = "about.rs"]
mod about;
#[path = "masthead.rs"]
pub mod masthead;
use masthead::Masthead as _;
#[path = "answers.rs"]
mod answers;
#[path = "api.rs"]
mod api;
#[path = "articles.rs"]
mod articles;
#[path = "cases.rs"]
mod cases;
#[path = "catalog.rs"]
mod catalog;
#[path = "checks.rs"]
mod checks;
#[path = "connectors.rs"]
mod connectors;
#[cfg(test)]
pub use connectors::load as load_connectors;
pub use connectors::Connector;
#[path = "defense.rs"]
mod defense;
#[path = "exceptions.rs"]
mod exceptions;
#[path = "glossary.rs"]
mod glossary;
#[path = "home.rs"]
mod home;
#[path = "lessons.rs"]
mod lessons;
#[path = "lists.rs"]
mod lists;
#[path = "nav.rs"]
mod nav;
#[path = "parts.rs"]
mod parts;
#[path = "proofs.rs"]
mod proofs;
#[cfg(test)]
#[path = "refusals.rs"]
mod refusals;
#[path = "rule_detail.rs"]
mod rule_detail;
#[path = "rule_examples.rs"]
mod rule_examples;
#[path = "runs.rs"]
mod runs;
#[path = "sessions.rs"]
mod sessions;
#[path = "stories.rs"]
mod stories;
#[path = "templates.rs"]
pub mod templates;
#[path = "topics.rs"]
mod topics;
#[path = "topology.rs"]
mod topology;

use crate::presence;
use crate::svg;
use crate::table::{Cell as TableCell, Kind as Column, Table};
use crate::util::{json_pretty, Out};
use gf_engine::eval::{Event, Trace};
use gf_engine::sim::{parse_scenario, run as run_scenario};
use gf_model::time::{format_span, parse_instant, parse_span, DAY, HOUR};
use gf_model::{Plan, NODE_KINDS};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const LANGS: [&str; 2] = ["cs", "en"];

pub use checks::{key as check_key, named as named_checks, place as check_place};

/// Where the verification of this version stands, below the site.
pub fn verification_page(lang: &str) -> String {
    route(Kind::Verification, lang, None)
}
/// The views of an audience page: the story as it reads on screen and its A4 sheet.
const AUDIENCE_VIEWS: [&str; 2] = ["story", "a4"];
/// The switchable views of a scenario page, in order; the first is the default
/// (project.presentation-doctrine, line 2). `gf/use_case.html` renders one panel for each.
const SCENARIO_VIEWS: [&str; 8] = [
    "story",
    "a4",
    "flow",
    "timeline",
    "decisions",
    "audit",
    "legal",
    "developer",
];
/// What a page for no audience in particular declares.
const EVERYONE: &str = "everyone";
/// The audiences that run the software themselves: the architecture and the API are for them.
const OPERATORS: [&str; 2] = ["self-hosters", "maintainers-founders"];
const DESC_MIN: usize = 50;
const DESC_MAX: usize = 170;
const TITLE_MAX: usize = 65;
const SITE_NAME: &str = "Grand Finale";

// ---------------------------------------------------------------------------------------------
// Registry

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lang<T> {
    cs: T,
    en: T,
}

impl<T> Lang<T> {
    fn get(&self, lang: &str) -> &T {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SiteFile {
    base_url: String,
    /// Where the site was served before; production checks that each sends a reader to
    /// `base_url` (scripts/pages-address.mjs), and the author's snapshot may still list one.
    #[serde(default)]
    former: Vec<String>,
    repo: String,
    home: Lang<HomeText>,
    how: Lang<HowText>,
    own_keys: Lang<HowText>,
    sections: Lang<BTreeMap<String, String>>,
    ui: Lang<BTreeMap<String, String>>,
    faq: Vec<Faq>,
    /// The promises every plan keeps, in the order the home page shows them.
    promise: Vec<Promise>,
    /// The home page's first decision (I0432): the demonstration, the needs, the runs that show
    /// control, the questions of trust and the pilot request (`home`).
    demo: home::Demo,
    need: Vec<home::Need>,
    control: home::Control,
    trust: home::Trust,
    pilot: home::Pilot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HomeText {
    title: String,
    h1: String,
    lead: String,
    description: String,
    cta_primary: String,
    cta_secondary: String,
    timeline_title: String,
    audiences_title: String,
    status_note: String,
    not_death: String,
    /// One line under the actions: what the product is today.
    today: String,
    /// The heading over the promises every plan keeps (`SiteFile::promise`).
    promises_title: String,
    connectors_title: String,
    connectors_lead: String,
    demo_title: String,
    demo_lead: String,
    demo_note: String,
    needs_title: String,
    needs_lead: String,
    control_title: String,
    control_lead: String,
    trust_title: String,
    pilot_title: String,
    pilot_text: String,
    pilot_cta: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HowText {
    title: String,
    description: String,
    intro: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Faq {
    id: String,
    /// The rules and features that answer the question: the answer links them, and their pages
    /// link the question back.
    #[serde(default)]
    rules: Vec<String>,
    #[serde(default)]
    features: Vec<String>,
    /// An answer about the law: it links its source in each language.
    #[serde(default)]
    legal: bool,
    cs: Qa,
    en: Qa,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Qa {
    q: String,
    a: String,
}

/// A promise every plan keeps, shown as a card on the home page. The card leads to the one rule
/// or feature whose page explains it, so a reader who doubts the promise can check it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Promise {
    id: String,
    #[serde(default)]
    rule: Option<String>,
    #[serde(default)]
    feature: Option<String>,
    cs: PromiseText,
    en: PromiseText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PromiseText {
    title: String,
    text: String,
}

/// Why a promise cannot be shown: it must name exactly one rule or feature that exists, and say
/// itself in every language. `has(kind, id)` answers whether the registry holds that entity.
fn promise_problems(p: &Promise, has: impl Fn(&str, &str) -> bool) -> Vec<String> {
    let mut probs = Vec::new();
    match (&p.rule, &p.feature) {
        (Some(r), None) if !has("rule", r) => {
            probs.push(format!("promise '{}': unknown rule '{r}'", p.id))
        }
        (None, Some(f)) if !has("feature", f) => {
            probs.push(format!("promise '{}': unknown feature '{f}'", p.id))
        }
        (Some(_), None) | (None, Some(_)) => {}
        _ => probs.push(format!(
            "promise '{}': names no single rule or feature, so its card on the home page leads nowhere",
            p.id
        )),
    }
    for lang in LANGS {
        let t = p.get(lang);
        if t.title.trim().is_empty() || t.text.trim().is_empty() {
            probs.push(format!(
                "promise '{}' ({lang}): incomplete translation",
                p.id
            ));
        }
    }
    probs
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudienceFile {
    audience: Vec<Audience>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Audience {
    id: String,
    slug_cs: String,
    slug_en: String,
    use_case: String,
    /// The view of that use case this audience starts with; `view_problems` refuses one the
    /// scenario page does not have.
    default_view: String,
    /// The connector groups this audience's situation uses; the atlas refuses a connector tagged
    /// with the audience outside them.
    connector_groups: Vec<String>,
    also: Vec<String>,
    rules: Vec<String>,
    features: Vec<String>,
    motif: String,
    /// People whose safety could depend on the plan: their page warns that this release
    /// protects no one yet.
    #[serde(default)]
    at_risk: bool,
    /// The people the project looks for as design partners first (ADR 0013): their page carries
    /// the call.
    #[serde(default)]
    partner: bool,
    /// The story's made-up character, named on the hub's card beside the persona.
    name: String,
    cs: AudienceText,
    en: AudienceText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudienceText {
    title: String,
    description: String,
    /// The story as a sentence and as a lead; the situation is its paragraph.
    sentence: String,
    perex: String,
    situation: String,
    helps: String,
    steps: Vec<String>,
    decision: String,
    on_confirm: String,
    on_unknown: String,
    on_effect: String,
    cta: String,
    /// Who the character is, in a word or two: the hub card's label before the name.
    persona: String,
    /// The hub card's one line: "Tohle jsi ty, pokud..." / "This is you if...".
    you_if: String,
    /// What Grand Finale does not do for this person; `limit_problems` refuses a missing or short
    /// one. The page opens its "not yet" section with it.
    #[serde(default)]
    limit: String,
}

impl Audience {
    /// The story this page tells: its sheet is composed from the fields the page already has.
    fn told<'a>(&'a self, lang: &'a str) -> stories::Told<'a> {
        let t = self.get(lang);
        let part = |key, title, text| stories::Part { key, title, text };
        let one = std::slice::from_ref::<String>;
        stories::Told {
            at: format!("registry/audiences.toml: {} ({lang})", self.id),
            lang,
            name: &self.name,
            sentence: &t.sentence,
            perex: &t.perex,
            paragraph: &t.situation,
            parts: vec![
                part("stakes", "stakes", one(&t.situation)),
                part("setup", "helps", one(&t.helps)),
                part("course", "steps", &t.steps),
                part("decision", "decision", one(&t.decision)),
                part("limit", "limit", one(&t.limit)),
            ],
            also: vec![&t.on_confirm, &t.on_unknown, &t.on_effect],
        }
    }
}

/// The fewest words an audience's `limit` may have in each language.
const LIMIT_MIN_WORDS: usize = 8;

/// An audience's story long enough to hold a situation and the moment that decides it (I0147).
fn story_problems(a: &Audience) -> Vec<String> {
    let mut probs = Vec::new();
    for l in LANGS {
        let t = a.get(l);
        if t.situation.split_whitespace().count() < 25 {
            probs.push(format!(
                "audience '{}' ({l}): the story's situation is under 25 words",
                a.id
            ));
        }
        if t.decision.split_whitespace().count() < 12 {
            probs.push(format!(
                "audience '{}' ({l}): the deciding moment is under 12 words",
                a.id
            ));
        }
    }
    probs
}

/// An audience whose page would not say what Grand Finale does not do for its person: a `limit`
/// missing, or under `LIMIT_MIN_WORDS` words, in either language.
fn limit_problems(a: &Audience) -> Vec<String> {
    LANGS
        .iter()
        .filter(|l| a.get(l).limit.split_whitespace().count() < LIMIT_MIN_WORDS)
        .map(|l| {
            format!(
                "audience '{}' ({l}): the limit (what Grand Finale does not do for this person) is missing or under {LIMIT_MIN_WORDS} words",
                a.id
            )
        })
        .collect()
}

fn view_problems(a: &Audience) -> Vec<String> {
    if SCENARIO_VIEWS.contains(&a.default_view.as_str()) {
        return Vec::new();
    }
    vec![format!(
        "audience '{}': default_view '{}' is no view of a scenario ({})",
        a.id,
        a.default_view,
        SCENARIO_VIEWS.join(", ")
    )]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UseCaseFile {
    use_case: Vec<UseCase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UseCase {
    id: String,
    slug_cs: String,
    slug_en: String,
    scenario: String,
    rules: Vec<String>,
    features: Vec<String>,
    /// One of the defensive family D01-D20 (ADR 0019, xtask/src/defense.rs).
    #[serde(default)]
    defense: Option<defense::Defense>,
    cs: UseCaseText,
    en: UseCaseText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UseCaseText {
    title: String,
    description: String,
    situation: String,
    outcome: String,
    actors: Vec<String>,
    inputs: Vec<String>,
    /// The rows of the decision table: an id shared by both languages, the condition, the result.
    exceptions: Vec<[String; 3]>,
    recipients: String,
    /// The defensive family's words: present exactly when the use case has a `defense` block.
    #[serde(default)]
    defense: Option<defense::DefenseText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureFile {
    feature: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feature {
    id: String,
    slug_cs: String,
    slug_en: String,
    status: String,
    config: String,
    rules: Vec<String>,
    cs: FeatureText,
    en: FeatureText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureText {
    title: String,
    description: String,
    body: String,
    limits: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    /// The rule page's own words (rule_examples.rs), kept here beside the rules they explain.
    words: rule_examples::Words,
    rule: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    slug_cs: String,
    slug_en: String,
    status: String,
    engine_rules: Vec<String>,
    source: String,
    tests: Vec<String>,
    /// The fn of `source` that enforces it; required from `implemented` on (rule_examples.rs).
    function: Option<String>,
    /// A #[test] of one of `tests` that exercises it, as `<file>::<fn>`.
    test: Option<String>,
    /// What it accepts and what it refuses, each an engine run (none for a proposed rule).
    accepts: Option<rule_examples::Example>,
    refuses: Option<rule_examples::Example>,
    adr: String,
    cs: RuleText,
    en: RuleText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleText {
    title: String,
    description: String,
    trigger: String,
    conditions: String,
    authority: String,
    deadline: String,
    result: String,
    exceptions: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchFile {
    page: Vec<Arch>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arch {
    id: String,
    slug_cs: String,
    slug_en: String,
    status: String,
    sources: Vec<String>,
    adr: String,
    cs: ArchText,
    en: ArchText,
    /// The page's own topology (I0073): the parts this mechanism is made of and how they meet.
    /// Projected to `site/static/gen/graph/arch-<id>.<lang>.json` in the shape the graph
    /// renderer reads (I0070), so no two architecture pages share one picture.
    node: Vec<ArchNode>,
    edge: Vec<ArchEdge>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ArchNode {
    id: String,
    kind: String,
    status: String,
    /// A repository path that must exist, or empty for a proposed part with no source yet.
    #[serde(default)]
    source: String,
    /// The AlgoGlyph package whose algorithm this part runs or asks for (I0228), or empty. The part
    /// links to its interactive page, and a test holds the package to its proof, tests and texts.
    #[serde(default)]
    algorithm: String,
    cs: String,
    en: String,
}

/// Where AlgoGlyph shows an algorithm: its picture, code, proof and text.
fn algorithm_url(id: &str) -> String {
    format!("https://korczis.github.io/algoglyph/#/p/{id}")
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ArchEdge {
    from: String,
    to: String,
    cs: String,
    en: String,
}

impl Arch {
    /// The algorithms its parts use, each with those parts: what its lessons teach (I0510).
    fn taught(&self, lang: &str) -> Vec<Value> {
        let mut by: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for n in self.node.iter().filter(|n| !n.algorithm.is_empty()) {
            let label = if lang == "en" { &n.en } else { &n.cs };
            let parts = by.entry(&n.algorithm).or_default();
            parts.push(json!({"id": n.id, "label": label}));
        }
        by.into_iter()
            .map(|(a, parts)| json!({"algorithm": a, "parts": parts}))
            .collect()
    }

    /// The page's topology as the graph component reads it (grand-finale.graph/v1, like a plan's
    /// projection): `ui` words a part's kind (`archkind_<kind>`, `archtext_<kind>`), `gh` links
    /// its source and `label` words its status. Edges with the same words leave one port.
    fn graph(
        &self,
        lang: &str,
        ui: impl Fn(&str) -> String,
        gh: impl Fn(&str) -> String,
        label: impl Fn(&str) -> String,
    ) -> Value {
        let plan = format!("arch-{}", self.id);
        topology(&plan, &self.node, &self.edge, lang, ui, gh, label)
    }
}

/// Parts and edges as the graph component reads them (grand-finale.graph/v1): an architecture
/// page's topology and the diagrams of features and rules. Edges with the same words leave one
/// port of their part.
fn topology(
    plan: &str,
    nodes: &[ArchNode],
    edges: &[ArchEdge],
    lang: &str,
    ui: impl Fn(&str) -> String,
    gh: impl Fn(&str) -> String,
    label: impl Fn(&str) -> String,
) -> Value {
    let pick = |cs: &str, en: &str| if lang == "en" { en } else { cs }.to_string();
    let end = |id: &str| {
        nodes
            .iter()
            .find(|n| n.id == id)
            .map(|n| pick(&n.cs, &n.en))
            .unwrap_or_default()
    };
    let drawn: Vec<Value> = nodes
        .iter()
        .map(|n| {
            let mut outcomes: Vec<String> = Vec::new();
            for e in edges.iter().filter(|e| e.from == n.id) {
                let words = pick(&e.cs, &e.en);
                if !outcomes.contains(&words) {
                    outcomes.push(words);
                }
            }
            let text = pick(&n.cs, &n.en);
            let [name, about] = nav::kind_keys(&n.kind);
            let mut part = json!({
                "id": n.id,
                "kind": nav::accent(&n.kind),
                "kind_name": ui(&name),
                "kind_text": ui(&about),
                "label": text,
                "sub": text,
                "status": n.status,
                "status_label": label(&n.status),
                "terminal": outcomes.is_empty(),
                "outcomes": outcomes,
                "unwired": [],
                "source": n.source,
                "source_url": if n.source.is_empty() { String::new() } else { gh(&n.source) },
            });
            // Only a part that uses an algorithm names one, so no other graph carries the fields.
            if !n.algorithm.is_empty() {
                part["algorithm"] = json!(n.algorithm);
                part["algorithm_url"] = json!(algorithm_url(&n.algorithm));
            }
            part
        })
        .collect();
    let wires: Vec<Value> = edges
        .iter()
        .map(|e| {
            json!({
                "id": format!("{}->{}", e.from, e.to), "from": e.from, "to": e.to,
                "outcome": pick(&e.cs, &e.en),
                "from_label": end(&e.from), "to_label": end(&e.to),
            })
        })
        .collect();
    json!({
        "schema": "grand-finale.graph/v1",
        "plan": plan,
        "lang": lang,
        "nodes": drawn,
        "edges": wires,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchText {
    title: String,
    description: String,
    question: String,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraceFile {
    label: Vec<TraceLabel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraceLabel {
    id: String,
    #[serde(rename = "match", default)]
    matching: Option<String>,
    cs: String,
    en: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AcademyFile {
    schema: String,
    lesson: Vec<Lesson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lesson {
    id: String,
    slug_cs: String,
    slug_en: String,
    minutes: u32,
    use_cases: Vec<String>,
    rules: Vec<String>,
    features: Vec<String>,
    audiences: Vec<String>,
    connectors: Vec<String>,
    choice: Vec<lessons::Choice>,
    proof: lessons::Proof,
    cs: LessonText,
    en: LessonText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LessonText {
    title: String,
    description: String,
    body: String,
    prompt: String,
}

struct Registry {
    site: SiteFile,
    about: about::AboutFile,
    academy: AcademyFile,
    audiences: Vec<Audience>,
    /// The long texts of the page families in registry/articles/skeletons.toml.
    articles: articles::Articles,
    use_cases: Vec<UseCase>,
    exceptions: Vec<exceptions::Run>,
    stories: Vec<stories::Story>,
    features: Vec<Feature>,
    rules: Vec<Rule>,
    rule_words: rule_examples::Words,
    arch: Vec<Arch>,
    proofs: Vec<proofs::Invariant>,
    labels: Vec<TraceLabel>,
    terms: Vec<glossary::Term>,
    /// The site's tags: every page inherits them from the rules and features it links to.
    topics: Vec<topics::Topic>,
    connectors: Vec<connectors::Connector>,
    /// The connectors' settings, rules and cases (modules/connectors/).
    modules: crate::modules::Modules,
    /// The guide: every kind and entry of registry/catalog/.
    catalog: catalog::Catalog,
    /// The sidebar, the task groups, the search words, the moments and the diagrams.
    nav: nav::Navigation,
    /// The engine capabilities the fixture corpus runs (I0054): a connector is `simulated` only
    /// when one of these runs what it names.
    exercised: std::collections::BTreeSet<String>,
    /// The public tools, the kinds the API publishes and the page about them.
    tools: api::ToolsFile,
    /// What the engine writes into an answer, in words (`registry/answers.toml`).
    answers: answers::File,
    /// One plan template per fixture plan (`registry/templates.toml`), steps keyed by node id.
    pub templates: Vec<templates::Template>,
    /// The safety sessions a page shows minute by minute, replayed (`registry/sessions.toml`).
    sessions: Vec<sessions::Session>,
}

fn load<T: for<'de> Deserialize<'de>>(root: &Path, file: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
    toml::from_str(&text).map_err(|e| format!("{file}: {e}"))
}

impl Registry {
    fn load(root: &Path) -> Result<Self, String> {
        let rule_file = load::<RuleFile>(root, "registry/rules.toml")?;
        Ok(Registry {
            site: load(root, "registry/site.toml")?,
            about: about::load(root)?,
            academy: load(root, "registry/academy.toml")?,
            audiences: load::<AudienceFile>(root, "registry/audiences.toml")?.audience,
            articles: articles::load(root)?,
            use_cases: load::<UseCaseFile>(root, "registry/use_cases.toml")?.use_case,
            exceptions: load::<exceptions::RunFile>(root, "registry/exceptions.toml")?.run,
            stories: load::<stories::StoryFile>(root, "registry/stories.toml")?.story,
            features: load::<FeatureFile>(root, "registry/features.toml")?.feature,
            rules: rule_file.rule,
            rule_words: rule_file.words,
            arch: load::<ArchFile>(root, "registry/architecture.toml")?.page,
            proofs: proofs::read(root)?,
            labels: load::<TraceFile>(root, "registry/trace.toml")?.label,
            terms: load::<glossary::GlossaryFile>(root, "registry/glossary.toml")?.term,
            topics: load::<topics::TopicFile>(root, "registry/topics.toml")?.topic,
            connectors: connectors::load(root)?,
            modules: crate::modules::load(root)?,
            catalog: catalog::Catalog::load(root)?,
            nav: nav::load(root)?,
            exercised: connectors::exercised(root)?,
            templates: templates::load(root)?,
            sessions: sessions::load(root)?,
            tools: api::load(root)?,
            answers: load(root, answers::FILE)?,
        })
    }

    fn ui(&self, lang: &str, key: &str) -> String {
        self.site
            .ui
            .get(lang)
            .get(key)
            .cloned()
            .unwrap_or_else(|| format!("[[missing ui.{key}]]"))
    }

    fn label(&self, rule: &str, lang: &str) -> Option<String> {
        let exact = self
            .labels
            .iter()
            .find(|l| l.matching.is_none() && l.id == rule);
        let prefix = || {
            self.labels
                .iter()
                .filter(|l| l.matching.as_deref() == Some("prefix") && rule.starts_with(&l.id))
                .max_by_key(|l| l.id.len())
        };
        // A policy's id ends with what it was asked for, whatever the policy is called.
        let suffix = || {
            self.labels
                .iter()
                .find(|l| l.matching.as_deref() == Some("suffix") && rule.ends_with(&l.id))
        };
        exact.or_else(suffix).or_else(prefix).map(|l| {
            if lang == "cs" {
                l.cs.clone()
            } else {
                l.en.clone()
            }
        })
    }

    /// The registry rule that explains an engine rule id: an exact entry, else a prefix entry
    /// (one ending in `.`).
    /// Whether an engine rule is one of `ids`, the ids registry/trace.toml names records by: an
    /// id that labels a family of rules covers each of them.
    fn names(&self, engine_rule: &str, ids: &BTreeSet<String>) -> bool {
        ids.contains(engine_rule)
            || self.labels.iter().any(|l| {
                ids.contains(&l.id)
                    && match l.matching.as_deref() {
                        Some("prefix") => engine_rule.starts_with(&l.id),
                        Some("suffix") => engine_rule.ends_with(&l.id),
                        _ => false,
                    }
            })
    }

    fn rule_for(&self, engine_rule: &str) -> Option<&Rule> {
        self.rules
            .iter()
            .find(|r| r.engine_rules.iter().any(|e| e == engine_rule))
            .or_else(|| {
                self.rules.iter().find(|r| {
                    r.engine_rules
                        .iter()
                        .any(|e| e.ends_with('.') && engine_rule.starts_with(e.as_str()))
                })
            })
    }
}

// ---------------------------------------------------------------------------------------------
// Routes: one function per kind, never a typed URL elsewhere.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Home,
    Academy,
    AcademyLesson,
    How,
    Audiences,
    Audience,
    UseCases,
    UseCase,
    Features,
    Feature,
    Rules,
    Rule,
    Simulate,
    Simulation,
    /// One path run with keys the reader's browser makes, below the simulations.
    OwnKeys,
    Architecture,
    ArchPage,
    /// The invariants of formal/invariants.toml: what is proven, what is exercised, what is open.
    Proofs,
    Proof,
    /// What the verification of this very version found (ADR 0023).
    Verification,
    Faq,
    Glossary,
    Connectors,
    DetectionConnectors,
    DetectionConnector,
    /// A facet of the detection family (a section: its values with their counts).
    DetectionFacet,
    /// One value of a detection facet (a page: its connectors), below its facet.
    DetectionFacetValue,
    ReleaseConnectors,
    ReleaseConnector,
    ReleaseFacet,
    ReleaseFacetValue,
    /// The topics every page is tagged with, and one page per topic.
    Topics,
    Topic,
    /// The project at five lengths, and its longest one, the paper, below it.
    About,
    Paper,
    /// Who writes the project, below About: the handle, public links and other projects.
    Author,
    /// The JSON API and the tools, explained and tried.
    Api,
    /// A list and an entry of the guide: their routes come from registry/catalog/.
    Catalog,
    CatalogEntry,
}

/// The scenario whose plan a reader can run with keys of their own (`Kind::OwnKeys`).
const OWN_KEYS_RUN: &str = "maintainer-handover";

/// Where that run can stand, as `stage()` in site/static/js/gf-keys.js names it.
const OWN_KEYS_STAGES: [&str; 9] = [
    "window",
    "attestation",
    "round",
    "hold",
    "confirmed",
    "cancelled",
    "paused",
    "conflict",
    "effected",
];

/// A text with the numbers of the plan it speaks about, so none is typed beside the plan.
fn with_plan_numbers(text: &str, plan: &Value) -> String {
    let nodes = plan["nodes"].as_array().expect("a plan has nodes");
    let spec = |kind: &str| {
        let of_kind = |n: &&Value| n["spec"]["type"] == kind;
        &nodes.iter().find(of_kind).expect("the plan has the step")["spec"]
    };
    let span = |v: &Value| parse_span(v.as_str().expect("a span")).expect("validated");
    let count = |v: &Value| v.as_array().expect("a list").len().to_string();
    let round = &spec("action")["coordination"];
    let filled = text
        .replace(
            "{days}",
            &(span(&spec("window")["duration"]) / DAY).to_string(),
        )
        .replace("{quorum}", &spec("quorum")["threshold"].to_string())
        .replace("{friends}", &count(&spec("attestation")["friends"]))
        .replace("{acks}", &round["threshold"].to_string())
        .replace("{nodes}", &count(&round["coordinators"]))
        .replace(
            "{hold}",
            &(span(&spec("action")["hold"]) / HOUR).to_string(),
        );
    assert!(
        !filled.contains('{'),
        "no number of the plan fills '{filled}'"
    );
    filled
}

fn section_path(kind: Kind, lang: &str) -> &'static str {
    let cs = lang == "cs";
    match kind {
        Kind::Home => {
            if cs {
                ""
            } else {
                "en/"
            }
        }
        Kind::Academy | Kind::AcademyLesson => {
            if cs {
                "akademie/"
            } else {
                "en/academy/"
            }
        }
        Kind::How => {
            if cs {
                "jak-to-funguje/"
            } else {
                "en/how-it-works/"
            }
        }
        Kind::Audiences | Kind::Audience => {
            if cs {
                "pro-koho/"
            } else {
                "en/for/"
            }
        }
        Kind::UseCases | Kind::UseCase => {
            if cs {
                "scenare/"
            } else {
                "en/use-cases/"
            }
        }
        Kind::Features | Kind::Feature => {
            if cs {
                "funkce/"
            } else {
                "en/features/"
            }
        }
        Kind::Rules | Kind::Rule => {
            if cs {
                "pravidla/"
            } else {
                "en/rules/"
            }
        }
        Kind::Simulate | Kind::Simulation => {
            if cs {
                "simulace/"
            } else {
                "en/simulate/"
            }
        }
        Kind::OwnKeys => {
            if cs {
                "simulace/vlastni-klice/"
            } else {
                "en/simulate/own-keys/"
            }
        }
        Kind::Architecture | Kind::ArchPage => {
            if cs {
                "architektura/"
            } else {
                "en/architecture/"
            }
        }
        Kind::Proofs | Kind::Proof => {
            if cs {
                "dukazy/"
            } else {
                "en/proofs/"
            }
        }
        Kind::Verification => {
            if cs {
                "overeni/"
            } else {
                "en/verification/"
            }
        }
        Kind::About => {
            if cs {
                "o-projektu/"
            } else {
                "en/about/"
            }
        }
        Kind::Paper => {
            if cs {
                "o-projektu/clanek/"
            } else {
                "en/about/paper/"
            }
        }
        Kind::Author => {
            if cs {
                "o-projektu/autor/"
            } else {
                "en/about/author/"
            }
        }
        Kind::Api => {
            if cs {
                "api/"
            } else {
                "en/api/"
            }
        }
        Kind::Faq => {
            if cs {
                "otazky/"
            } else {
                "en/faq/"
            }
        }
        Kind::Glossary => {
            if cs {
                "slovnik/"
            } else {
                "en/glossary/"
            }
        }
        Kind::Connectors => {
            if cs {
                "konektory/"
            } else {
                "en/connectors/"
            }
        }
        Kind::DetectionConnectors
        | Kind::DetectionConnector
        | Kind::DetectionFacet
        | Kind::DetectionFacetValue => {
            if cs {
                "konektory/detekce/"
            } else {
                "en/connectors/detection/"
            }
        }
        Kind::ReleaseConnectors
        | Kind::ReleaseConnector
        | Kind::ReleaseFacet
        | Kind::ReleaseFacetValue => {
            if cs {
                "konektory/predani/"
            } else {
                "en/connectors/release/"
            }
        }
        Kind::Topics | Kind::Topic => {
            if cs {
                "temata/"
            } else {
                "en/topics/"
            }
        }
        Kind::Catalog | Kind::CatalogEntry => "",
    }
}

fn route(kind: Kind, lang: &str, slug: Option<&str>) -> String {
    match slug {
        Some(s) => format!("{}{s}/", section_path(kind, lang)),
        None => section_path(kind, lang).to_string(),
    }
}

/// The content file a route renders from: a section's `_index`, else a page file named by the
/// route's last segment; English files carry `.en` and drop the `en/` prefix.
fn content_file(kind: Kind, path: &str, lang: &str) -> String {
    let rel = path
        .strip_prefix("en/")
        .unwrap_or(path)
        .trim_end_matches('/');
    let suffix = if lang == "cs" { "" } else { ".en" };
    let is_section = matches!(
        kind,
        Kind::Home
            | Kind::Academy
            | Kind::Audiences
            | Kind::UseCases
            | Kind::Features
            | Kind::Rules
            | Kind::Simulate
            | Kind::Architecture
            | Kind::Proofs
            | Kind::Connectors
            | Kind::DetectionConnectors
            | Kind::ReleaseConnectors
            | Kind::DetectionFacet
            | Kind::ReleaseFacet
            | Kind::About
            | Kind::Topics
            | Kind::Catalog
    );
    if is_section {
        if rel.is_empty() {
            format!("site/content/_index{suffix}.md")
        } else {
            format!("site/content/{rel}/_index{suffix}.md")
        }
    } else {
        format!("site/content/{rel}{suffix}.md")
    }
}

fn slug<'a>(lang: &str, cs: &'a str, en: &'a str) -> &'a str {
    if lang == "cs" {
        cs
    } else {
        en
    }
}

fn other(lang: &str) -> &'static str {
    if lang == "cs" {
        "en"
    } else {
        "cs"
    }
}

// ---------------------------------------------------------------------------------------------
// Simulations

pub struct Sim {
    pub scenario: String,
    pub plan: Plan,
    pub plan_json: Value,
    pub scenario_json: Value,
    pub trace: Trace,
    pub opened: i64,
}

/// How a run ended, in the engine's one word: what every page, card and picture says about it.
pub fn ended_word(sim: &Sim) -> String {
    ended(sim)
}

fn ended(sim: &Sim) -> String {
    gf_engine::sim::ending(&sim.plan, &sim.trace)
}

/// Every word [`gf_engine::sim::ending`] has for how a run ended. The site needs each of them in
/// both languages, because a reader who changes a run in the browser can reach any of them.
pub const ENDINGS: [&str; 9] = [
    "effected",
    "notified",
    "confirmed",
    "cancelled",
    "missed",
    "awaiting",
    "scheduled",
    "paused",
    "invalid",
];

/// The word key for how a run ended: an effect that only told people something (a safety notice)
/// is `notified`, because nothing was handed over; every other state keeps its name.
fn worded<'a>(sim: &Sim, state: &'a str) -> &'a str {
    if state == "effected" && gf_engine::sim::only_warns(&sim.plan) {
        "notified"
    } else {
        state
    }
}

/// The intents that leave the plan for a person: everything but a challenge to the principal and
/// the question to the friends.
fn leaves(kind: &str) -> bool {
    !["simulated_challenge", "simulated_escalation_notice"].contains(&kind)
}

/// The graph projection (grand-finale.graph/v1) of a simulation's plan in one language: what the
/// editor and the pages about the plan draw. A simulation's own flowchart is `runs::src`.
fn graph_src(sim: &Sim, lang: &str) -> String {
    topology::src(&graph_stem(sim), lang)
}

/// The fixture plan a simulation replays, by file stem: the name of its graph projection.
fn graph_stem(sim: &Sim) -> String {
    sim.scenario_json["plan"]
        .as_str()
        .unwrap_or(&sim.plan.id)
        .to_string()
}

fn simulate(root: &Path, scenario: &str) -> Result<Sim, String> {
    let file = format!("fixtures/scenarios/{scenario}.scenario.json");
    let text = std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
    let s = parse_scenario(&text).map_err(|e| format!("{file}: {e}"))?;
    let plan_file = format!("fixtures/plans/{}.plan.json", s.plan);
    let plan_text =
        std::fs::read_to_string(root.join(&plan_file)).map_err(|e| format!("{plan_file}: {e}"))?;
    let plan: Plan = serde_json::from_str(&plan_text).map_err(|e| format!("{plan_file}: {e}"))?;
    let r = run_scenario(&plan, &s);
    if !r.failures.is_empty() {
        return Err(format!("{file}: expectation failed: {:?}", r.failures));
    }
    let opened = r
        .trace
        .cycles
        .first()
        .and_then(|c| parse_instant(&c.opened_at).ok())
        .unwrap_or(0);
    Ok(Sim {
        scenario: scenario.into(),
        plan_json: serde_json::from_str(&plan_text).map_err(|e| e.to_string())?,
        scenario_json: serde_json::from_str(&text).map_err(|e| e.to_string())?,
        plan,
        trace: r.trace,
        opened,
    })
}

fn offset(sim: &Sim, at: &str) -> String {
    let t = parse_instant(at).unwrap_or(sim.opened);
    format!("+{}", format_span(t - sim.opened))
}

fn node_kind<'a>(plan: &'a Plan, node: Option<&str>) -> Option<&'a str> {
    let id = node?;
    plan.nodes
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.spec.kind())
}

// ---------------------------------------------------------------------------------------------
// Pages

struct Ctx<'a> {
    reg: &'a Registry,
    root: &'a Path,
    sims: BTreeMap<String, Sim>,
    problems: Vec<String>,
    paths: BTreeMap<String, String>,
}

impl Ctx<'_> {
    fn problem(&mut self, p: impl Into<String>) {
        self.problems.push(p.into());
    }

    fn exists(&self, rel: &str) -> bool {
        self.root.join(rel).exists()
    }

    /// Whether the ADR numbered `n` is tagged `engine`: a rule or a mechanism page cites an
    /// engine decision, never a product one (the two shared one numbering until 2026-12-18).
    fn adr_is_engine(&self, n: &str) -> bool {
        self.adr_file(n)
            .and_then(|f| std::fs::read_to_string(self.root.join(f)).ok())
            .is_some_and(|s| {
                s.split("\n---")
                    .next()
                    .unwrap_or("")
                    .lines()
                    .any(|l| l.trim() == "- engine")
            })
    }

    fn adr_file(&self, n: &str) -> Option<String> {
        let dir = self.root.join(".ai/repo/adrs");
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|f| f.starts_with(&format!("{n}-")) && f.ends_with(".md"))
            .collect();
        names.sort();
        names.first().map(|f| format!(".ai/repo/adrs/{f}"))
    }

    fn gh(&self, rel: &str) -> String {
        format!("{}/blob/main/{rel}", self.reg.site.repo)
    }

    fn audience(&self, id: &str) -> Option<&Audience> {
        self.reg.audiences.iter().find(|a| a.id == id)
    }
    fn use_case(&self, id: &str) -> Option<&UseCase> {
        self.reg.use_cases.iter().find(|a| a.id == id)
    }
    /// The use case's story: `check_registry` refuses one without it.
    fn story(&self, id: &str) -> &stories::Story {
        let told = self.reg.stories.iter().find(|s| s.use_case == id);
        told.expect("checked")
    }
    fn feature(&self, id: &str) -> Option<&Feature> {
        self.reg.features.iter().find(|a| a.id == id)
    }
    fn rule(&self, id: &str) -> Option<&Rule> {
        self.reg.rules.iter().find(|a| a.id == id)
    }

    fn link_use_case(&self, id: &str, lang: &str) -> Value {
        let u = self.use_case(id).expect("checked");
        json!({"id": u.id, "title": u.get(lang).title, "description": self.story(id).get(lang).sentence,
               "path": route(Kind::UseCase, lang, Some(slug(lang, &u.slug_cs, &u.slug_en))),
               "sim": route(Kind::Simulation, lang, Some(slug(lang, &u.slug_cs, &u.slug_en)))})
    }
    fn link_feature(&self, id: &str, lang: &str) -> Value {
        let f = self.feature(id).expect("checked");
        json!({"id": f.id, "title": f.get(lang).title, "description": f.get(lang).description,
               "status": f.status, "path": route(Kind::Feature, lang, Some(slug(lang, &f.slug_cs, &f.slug_en)))})
    }
    /// A use case's simulation page: its title, how the run ended and where it is.
    fn link_simulation(&self, u: &UseCase, lang: &str) -> Value {
        let sim = &self.sims[&u.scenario];
        let state = &sim.trace.status.state;
        json!({"title": u.get(lang).title, "state": state,
               "state_label": self.reg.ui(lang, &format!("story_{}_title", ended(sim))),
               "path": route(Kind::Simulation, lang, Some(slug(lang, &u.slug_cs, &u.slug_en)))})
    }
    fn link_rule(&self, id: &str, lang: &str) -> Value {
        let r = self.rule(id).expect("checked");
        json!({"id": r.id, "title": r.get(lang).title, "description": r.get(lang).description,
               "status": r.status, "path": route(Kind::Rule, lang, Some(slug(lang, &r.slug_cs, &r.slug_en)))})
    }
    fn link_audience(&self, id: &str, lang: &str) -> Value {
        let a = self.audience(id).expect("checked");
        json!({"id": a.id, "title": a.get(lang).title, "description": a.get(lang).sentence,
               "path": route(Kind::Audience, lang, Some(slug(lang, &a.slug_cs, &a.slug_en))),
               "image": format!("gen/audience-{}.svg", a.motif)})
    }
}

impl Ctx<'_> {
    /// The scenario of an audience, opened in the view that audience starts with.
    fn opens(&self, a: &Audience, lang: &str) -> Value {
        let scenario = self.link_use_case(&a.use_case, lang);
        let path = scenario["path"].as_str().expect("a use case has a page");
        json!({"view": a.default_view, "title": scenario["title"],
               "label": self.reg.ui(lang, &format!("view_{}", a.default_view)),
               "path": format!("{path}?view={}", a.default_view)})
    }
}

/// The words by which a text says that Grand Finale or a plan is a will or takes a will's place.
/// Neither is ever true (ADR 0013). A denial ("není závěť", "is not a will"), a question and a plain
/// "where the will is" are no such claim.
fn claims_a_will(text: &str) -> Option<String> {
    const SUBJECTS: [&str; 3] = ["grand finale", "plán", "plan"];
    const CLAIMS: [&str; 12] = [
        "je závěť",
        "je závětí",
        "je tvoje závěť",
        "je digitální závěť",
        "nahrazuje závěť",
        "nahradí závěť",
        "is a will",
        "is your will",
        "is a digital will",
        "replaces a will",
        "replaces your will",
        "is a legal instrument",
    ];
    let low = text.to_lowercase();
    SUBJECTS
        .iter()
        .flat_map(|who| CLAIMS.iter().map(move |claim| format!("{who} {claim}")))
        .find(|said| {
            low.match_indices(said).any(|(at, _)| {
                let after = low[at + said.len()..].chars().next();
                !after.is_some_and(char::is_alphabetic)
            })
        })
}

/// The FAQ entries whose answer cites an entity, as links to their anchors on the FAQ page: the
/// inverse of `Faq::rules` and `Faq::features`.
fn faq_citing(reg: &Registry, lang: &str, cites: impl Fn(&Faq) -> bool) -> Vec<Value> {
    reg.site.faq
        .iter()
        .filter(|q| cites(q))
        .map(|q| json!({"title": q.get(lang).q, "path": format!("{}#{}", route(Kind::Faq, lang, None), q.id)}))
        .collect()
}

/// The moments a reader can choose in a list of cases: a case may offer several.
fn moments(cases: &[Value]) -> usize {
    let offered = cases.iter().filter_map(|c| c["hits"].as_array());
    offered.map(Vec::len).sum()
}

/// The tests of a feature: those its rules name, each once.
fn feature_tests(reg: &Registry, f: &Feature) -> Vec<String> {
    let rules = reg.rules.iter().filter(|r| f.rules.contains(&r.id));
    let tests: BTreeSet<&String> = rules.flat_map(|r| &r.tests).collect();
    tests.into_iter().cloned().collect()
}

/// The features as the wiki lists them, read back from their English pages.
fn feature_rows(reg: &Registry, pages: &[Page]) -> Vec<presence::Row> {
    let base = &reg.site.base_url;
    let page = |id: &str| {
        pages
            .iter()
            .find(|p| p.kind == Kind::Feature && p.lang == "en" && p.extra["id"] == id)
            .expect("every feature has its page")
    };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    reg.features
        .iter()
        .map(|f| {
            let p = page(&f.id);
            let list = |key: &str| p.extra[key].as_array().cloned().unwrap_or_default();
            presence::Row {
                id: f.id.clone(),
                title: p.title.clone(),
                description: p.description.clone(),
                limits: f.en.limits.clone(),
                status: f.status.clone(),
                url: format!("{base}{}", p.path),
                rules: list("rules")
                    .iter()
                    .map(|r| (text(&r["title"]), format!("{base}{}", text(&r["path"]))))
                    .collect(),
                tests: feature_tests(reg, f),
                cells: presence::SURFACES
                    .iter()
                    .zip(list("presence"))
                    .map(|((surface, _), c)| presence::Cell {
                        surface,
                        count: c["count"].as_u64().unwrap_or(0) as usize,
                        href: text(&c["href"]),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// What an architecture page explains, derived from the registry: the rules whose source file it
/// lists or whose ADR it shares, and the features built on those rules (registry order both).
fn arch_relations(reg: &Registry, a: &Arch) -> (Vec<String>, Vec<String>) {
    let rules: Vec<String> = reg
        .rules
        .iter()
        .filter(|r| a.sources.contains(&r.source) || r.adr == a.adr)
        .map(|r| r.id.clone())
        .collect();
    let features = reg
        .features
        .iter()
        .filter(|f| f.rules.iter().any(|r| rules.contains(r)))
        .map(|f| f.id.clone())
        .collect();
    (rules, features)
}

/// The audiences most like `a`, derived from what they share (use cases, rules, features), each
/// with the shared items named: at most three, most shared first, registry order on ties. The
/// registry check refuses an audience that shares nothing with any other, so none is a dead end.
fn related_audiences(ctx: &Ctx, reg: &Registry, a: &Audience, lang: &str) -> Vec<Value> {
    let mut ranked: Vec<(usize, usize, Vec<String>, &Audience)> = Vec::new();
    for (i, b) in reg.audiences.iter().enumerate() {
        if b.id == a.id {
            continue;
        }
        let mut shared = Vec::new();
        let ucs_a: Vec<&String> = std::iter::once(&a.use_case).chain(&a.also).collect();
        for u in std::iter::once(&b.use_case).chain(&b.also) {
            if ucs_a.contains(&u) {
                shared.push(
                    ctx.link_use_case(u, lang)["title"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                );
            }
        }
        for r in b.rules.iter().filter(|r| a.rules.contains(r)) {
            shared.push(
                ctx.link_rule(r, lang)["title"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        for f in b.features.iter().filter(|f| a.features.contains(f)) {
            shared.push(
                ctx.link_feature(f, lang)["title"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        if !shared.is_empty() {
            ranked.push((shared.len(), i, shared, b));
        }
    }
    ranked.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
    ranked
        .into_iter()
        .take(3)
        .map(|(_, _, shared, b)| {
            let mut link = ctx.link_audience(&b.id, lang);
            link["description"] = json!(format!(
                "{}: {}",
                reg.ui(lang, "shares"),
                shared.join(" · ")
            ));
            link
        })
        .collect()
}

trait Texts {
    type T;
    fn get(&self, lang: &str) -> &Self::T;
}
macro_rules! texts {
    ($($s:ty => $t:ty),*) => {$(impl Texts for $s {
        type T = $t;
        fn get(&self, lang: &str) -> &$t { if lang == "cs" { &self.cs } else { &self.en } }
    })*};
}
texts!(Audience => AudienceText, UseCase => UseCaseText, Feature => FeatureText,
       Rule => RuleText, Arch => ArchText, Faq => Qa, Lesson => LessonText,
       Promise => PromiseText);

/// One generated page: its route, the counterpart's route, and its front matter.
struct Page {
    kind: Kind,
    lang: String,
    path: String,
    alt: String,
    title: String,
    description: String,
    template: &'static str,
    weight: Option<i64>,
    crumbs: Vec<(String, String)>,
    social: Option<(String, String)>,
    extra: Map<String, Value>,
    /// The picture of the page's head, or None: every page says which (masthead.rs).
    masthead: Option<masthead::Picture>,
    body: String,
}

impl Page {
    /// The view this page is, in the words of the scenario views. A page that is no scenario can
    /// also be an `overview`, a list that leads further, or a `reference` to look things up in. A
    /// new kind of page has to decide here.
    fn view(&self) -> &'static str {
        match self.kind {
            Kind::Home
            | Kind::Academy
            | Kind::AcademyLesson
            | Kind::Audience
            | Kind::UseCase
            | Kind::About
            | Kind::Author => "story",
            Kind::How | Kind::Simulation | Kind::OwnKeys => "flow",
            Kind::Rule => "decisions",
            Kind::Architecture
            | Kind::ArchPage
            | Kind::Proofs
            | Kind::Proof
            | Kind::Verification
            | Kind::Api => "developer",
            Kind::Feature
            | Kind::Faq
            | Kind::Glossary
            | Kind::Paper
            | Kind::DetectionConnector
            | Kind::ReleaseConnector
            | Kind::CatalogEntry => "reference",
            Kind::Audiences
            | Kind::UseCases
            | Kind::Features
            | Kind::Rules
            | Kind::Simulate
            | Kind::Connectors
            | Kind::DetectionConnectors
            | Kind::DetectionFacet
            | Kind::DetectionFacetValue
            | Kind::ReleaseConnectors
            | Kind::ReleaseFacet
            | Kind::ReleaseFacetValue
            | Kind::Topics
            | Kind::Topic
            | Kind::Catalog => "overview",
        }
    }

    /// Whom this page is for (`readers`): the audience it tells about, else the audiences it is linked with,
    /// else everyone. How the software is built and its API are for those who run it. The home page
    /// lists every audience and is for everyone.
    fn audience(&self) -> Vec<String> {
        let id = |v: &Value| v["id"].as_str().map(String::from);
        let named: Vec<String> = match self.kind {
            Kind::Home => vec![],
            Kind::Audience => self.extra["id"]
                .as_str()
                .map(String::from)
                .into_iter()
                .collect(),
            Kind::Simulation => id(&self.extra["story"]["audience"]).into_iter().collect(),
            _ => self
                .extra
                .get("audiences")
                .and_then(Value::as_array)
                .map(|all| all.iter().filter_map(id).collect())
                .unwrap_or_default(),
        };
        if !named.is_empty() {
            return named;
        }
        match self.kind {
            Kind::Architecture
            | Kind::ArchPage
            | Kind::Proofs
            | Kind::Proof
            | Kind::Verification
            | Kind::Api => OPERATORS.map(String::from).to_vec(),
            _ => vec![EVERYONE.into()],
        }
    }

    /// The overview a detail page belongs to.
    fn kind_overview(&self) -> Kind {
        match self.kind {
            Kind::DetectionConnector => Kind::DetectionConnectors,
            Kind::ReleaseConnector => Kind::ReleaseConnectors,
            other => other,
        }
    }
}

/// TOML has no null: an absent optional value is left out of the front matter (a template
/// tests it with `is defined`).
fn drop_nulls(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.into_iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k, drop_nulls(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(drop_nulls).collect()),
        v => v,
    }
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

impl Page {
    fn front_matter(&self, reg: &Registry) -> Result<String, String> {
        let mut extra = self.extra.clone();
        if let Some(m) = &self.masthead {
            extra.insert("masthead".into(), json!(m));
        }
        extra.insert("lang".into(), json!(self.lang));
        extra.insert("path".into(), json!(self.path));
        extra.insert("readers".into(), json!(self.audience()));
        extra.insert("view".into(), json!(self.view()));
        extra.insert("alt".into(), json!(self.alt));
        extra.insert("alt_lang".into(), json!(other(&self.lang)));
        // The page loads the table's script only when it draws one (parts/table.html).
        if self.extra.values().any(crate::table::is_table) {
            extra.insert("tables".into(), json!(true));
        }
        let tag = if chars(&self.title) + chars(SITE_NAME) + 3 <= TITLE_MAX
            && !self.title.contains(SITE_NAME)
        {
            format!("{} · {SITE_NAME}", self.title)
        } else {
            self.title.clone()
        };
        extra.insert("title_tag".into(), json!(tag));
        let crumbs: Vec<Value> = self
            .crumbs
            .iter()
            .map(|(l, p)| json!({"label": l, "path": p}))
            .collect();
        extra.insert("crumbs".into(), json!(crumbs));
        // Every page names its own card (`social`); the home card stands in only for a page that
        // forgot, and tests/e2e/social.spec.mjs refuses two pages sharing one.
        let (card, card_alt) = self.social.clone().unwrap_or_else(|| {
            (
                format!("social/{}/page-home.png", self.lang),
                self.title.clone(),
            )
        });
        extra.insert("og_image".into(), json!(card));
        // The card's alt text names the card, the people on it and what the page says, derived from
        // the page's own unique description, so no two pages share it and a short section title
        // ("Otázky") still reads as a sentence to a screen reader.
        extra.insert(
            "og_alt".into(),
            json!(card_alt_text(
                &format!("{card_alt} – {}", reg.ui(&self.lang, "og_alt")),
                &self.description
            )),
        );
        let mut fm = Map::new();
        fm.insert("title".into(), json!(self.title));
        fm.insert("description".into(), json!(self.description));
        fm.insert("template".into(), json!(self.template));
        if let Some(w) = self.weight {
            fm.insert("weight".into(), json!(w));
        }
        fm.insert("extra".into(), Value::Object(extra));
        let tv = toml::Value::try_from(drop_nulls(Value::Object(fm))).map_err(|e| e.to_string())?;
        let text = toml::to_string(&tv).map_err(|e| e.to_string())?;
        let header = "# Generated by `cargo xtask gen` from registry/*.toml; edit the registry, not this file.";
        Ok(format!("+++\n{header}\n{text}+++\n{}", self.body))
    }
}

fn status_label(reg: &Registry, lang: &str, status: &str) -> String {
    reg.ui(lang, &format!("status_{status}"))
}

/// What has happened in the cycle of step `i` once everything at its instant has: the one reading
/// that both the gate and who can intervene are derived from, so steps that share an instant share
/// the answer and the two never contradict each other. An event that names no cycle (a duplicate)
/// belongs to the cycle the plan stands in.
pub fn so_far(events: &[Event], i: usize) -> Vec<&Event> {
    let cycle = events[..=i].iter().rev().find_map(|x| x.cycle);
    events
        .iter()
        .enumerate()
        .filter(|(j, x)| {
            (*j <= i || x.at == events[i].at) && (x.cycle.is_none() || x.cycle == cycle)
        })
        .map(|(_, x)| x)
        .collect()
}

/// Who can still change the outcome after step `i`, as the key of its `intervene_*` text. It is
/// read from where the cycle then stands, never from the step's own node: after an effect, a closed
/// cycle or a safe pause nobody is offered something that can no longer work.
fn who_can(sim: &Sim, i: usize) -> String {
    let past = so_far(&sim.trace.events, i);
    let seen = |f: &dyn Fn(&Event) -> bool| past.iter().any(|x| f(x));
    if seen(&|x| x.kind == "intent" && x.rule.starts_with("effect.")) {
        return "after_effected".into();
    }
    if paused(&past) {
        return "after_paused".into();
    }
    if seen(&|x| x.rule.starts_with("cycle.")) {
        return "complete".into();
    }
    if seen(&|x| x.rule == "coordination.agreed") {
        return "hold".into();
    }
    past.iter()
        .rev()
        .find_map(|x| node_kind(&sim.plan, x.node.as_deref()))
        .unwrap_or("schedule")
        .into()
}

/// Whether the cycle of `past` has safely paused by then.
pub fn paused(past: &[&Event]) -> bool {
    past.iter()
        .any(|x| x.rule.starts_with("pause.") || x.rule == "coordination.pause")
}

/// Steps of a simulation as shown on its page: label, offset, kind, node, rule link, who can
/// intervene and what comes next, all derived from the trace.
fn steps(ctx: &mut Ctx, sim_id: &str, lang: &str) -> Vec<Value> {
    let reg = ctx.reg;
    let sim = &ctx.sims[sim_id];
    let events: &Vec<Event> = &sim.trace.events;
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for (i, e) in events.iter().enumerate() {
        let label = match reg.label(&e.rule, lang) {
            Some(l) => l,
            None => {
                missing.push(format!(
                    "registry/trace.toml: no label for rule '{}' ({sim_id})",
                    e.rule
                ));
                e.rule.clone()
            }
        };
        // Two friends who say the same thing are two people: the step names who spoke.
        let said = label.clone();
        let label = match speaker(&e.detail) {
            Some(id) => format!("{label} ({})", who_label(reg, lang, id)),
            None => label,
        };
        let rule = reg.rule_for(&e.rule).map(|r| {
            json!({"title": r.get(lang).title,
                   "path": route(Kind::Rule, lang, Some(slug(lang, &r.slug_cs, &r.slug_en)))})
        });
        let kind = node_kind(&sim.plan, e.node.as_deref()).unwrap_or("schedule");
        let next = events[i + 1..]
            .iter()
            .find(|n| n.at != e.at || n.cycle != e.cycle);
        let waiting = match next {
            Some(n) => format!(
                "{} ({})",
                reg.label(&n.rule, lang).unwrap_or_else(|| n.rule.clone()),
                offset(sim, &n.at)
            ),
            None => reg.ui(lang, &format!("state_{}", sim.trace.status.state)),
        };
        let intervene = reg.ui(lang, &format!("intervene_{}", who_can(sim, i)));
        let mut v = json!({
            "n": i + 1,
            "at": e.at,
            "offset": offset(sim, &e.at),
            "cycle": e.cycle.unwrap_or(0),
            "node": e.node.clone().unwrap_or_default(),
            "node_kind": kind,
            "kind": e.kind,
            "kind_label": reg.ui(lang, &format!("ev_{}", e.kind)),
            "engine_rule": e.rule,
            "label": label,
            "said": said,
            "detail": e.detail,
            "waiting": waiting,
            "intervene": intervene,
        });
        if let Some(r) = rule {
            v["rule"] = r;
        }
        out.push(v);
    }
    // What comes next: the following step's label, or the outcome after the last one.
    let end = reg.ui(lang, &format!("state_{}", sim.trace.status.state));
    let labels: Vec<String> = out
        .iter()
        .map(|v| v["label"].as_str().unwrap_or_default().to_string())
        .collect();
    for (i, v) in out.iter_mut().enumerate() {
        v["then"] = json!(labels.get(i + 1).cloned().unwrap_or_else(|| end.clone()));
    }
    for m in missing {
        ctx.problem(m);
    }
    out
}

/// The friend or server a step's detail names, when there is one: `friend.ana attests contact`.
fn speaker(detail: &str) -> Option<&str> {
    detail
        .split(|c: char| !(c.is_alphanumeric() || "._-".contains(c)))
        .find(|w| w.starts_with("friend.") || w.starts_with("coord."))
}

/// A plan party in plain words: the principal is "you", a friend by first name, a recipient by
/// its translated role.
fn who_label(reg: &Registry, lang: &str, id: &str) -> String {
    match id.split_once('.') {
        Some(("key", "principal")) => reg.ui(lang, "who_principal"),
        Some(("friend", name)) => {
            let mut c = name.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
        Some(("rcpt", role)) => reg.ui(lang, &format!("rcpt_{role}")),
        Some(("coord", id)) => reg
            .ui(lang, "who_server")
            .replace("{id}", &id.to_uppercase()),
        _ => id.to_string(),
    }
}

/// What a home card tells about the run of an audience's scenario: how many steps, how long it
/// lasted, how it ended, how many cycles and rules it went through, and one mark per step, so the
/// card says the run's shape before anyone opens it.
fn home_run(ctx: &mut Ctx, use_case: &str, lang: &str) -> Value {
    let scenario = ctx.use_case(use_case).expect("checked").scenario.clone();
    let all = steps(ctx, &scenario, lang);
    let summary = sim_summary(ctx, &scenario, lang);
    let path = ctx.link_use_case(use_case, lang)["path"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let rules: std::collections::BTreeSet<&str> = all
        .iter()
        .filter_map(|s| s["engine_rule"].as_str())
        .filter(|r| !r.is_empty())
        .collect();
    json!({
        "steps": all.len(),
        "span": all.last().map(|s| s["offset"].clone()).unwrap_or_default(),
        "state": summary["worded"],
        "state_label": summary["state_label"],
        "cycles": summary["cycles"],
        "rules": rules.len(),
        "released": summary["released"].as_array().map_or(0, Vec::len),
        "flow": format!("{path}?view=flow"),
        "marks": all.iter().map(|s| json!({"n": s["n"], "kind": s["kind"], "label": s["label"], "offset": s["offset"]})).collect::<Vec<_>>(),
    })
}

fn sim_summary(ctx: &Ctx, sim_id: &str, lang: &str) -> Value {
    let reg = ctx.reg;
    let sim = &ctx.sims[sim_id];
    let st = &sim.trace.status;
    let intents: Vec<Value> = sim
        .trace
        .intents
        .iter()
        .map(|i| {
            let who: Vec<String> = i
                .recipients
                .iter()
                .map(|r| who_label(reg, lang, r))
                .collect();
            json!({"effect_id": i.effect_id, "kind": i.kind, "at": i.at, "offset": offset(sim, &i.at),
                   "kind_label": reg.ui(lang, &format!("intent_{}", i.kind)),
                   "recipients": i.recipients, "recipient_labels": who, "reason": i.reason})
        })
        .collect();
    json!({
        "scenario": sim.scenario,
        "state": st.state,
        "state_label": reg.ui(lang, &format!("state_{}", ended(sim))),
        "worded": ended(sim),
        "reason": st.reason,
        "now": sim.trace.now,
        "trace_digest": sim.trace.trace_digest,
        "plan_digest": sim.trace.plan_digest,
        "plan": sim.plan.id,
        "data": format!("sim/{}.json", sim.scenario),
        "graph": runs::src(&sim.scenario, lang),
        "released": intents.iter().filter(|i| i["kind"].as_str().is_some_and(leaves)).cloned().collect::<Vec<_>>(),
        "intents": intents,
        "cycles": sim.trace.cycles.len(),
    })
}

/// The prefixes of the strings `gen/words.<lang>.json` carries to the plan editor.
const EDITOR_WORDS: [&str; 15] = [
    "nodename_",
    "node_",
    "graph_sub_",
    "outcome_",
    "unit_",
    "field_",
    "issue_",
    "harm_",
    "fix_",
    "story_",
    "state_",
    "result_",
    "wire_",
    "say_",
    "way_",
];

/// The photograph the home page opens with, and its social card shows.
const HERO: &str = "img/continuity-hero.webp";

/// Where the editorial photograph of an invented person is, if there is one.
fn photograph(id: &str) -> String {
    format!("img/persona-{id}.webp")
}

/// The head of an audience's page shows its person's photograph: every audience has one, and the
/// generator refuses a page whose photograph is missing (masthead::measure).
impl masthead::Masthead for Audience {
    fn masthead(&self) -> masthead::Picture {
        masthead::Picture::new(photograph(&self.id), None, masthead::Focus::Center, true)
    }
}

fn crumb_home(reg: &Registry, lang: &str) -> (String, String) {
    (reg.ui(lang, "home"), route(Kind::Home, lang, None))
}

fn crumb_section(reg: &Registry, lang: &str, kind: Kind, key: &str) -> (String, String) {
    (
        reg.site
            .sections
            .get(lang)
            .get(key)
            .cloned()
            .unwrap_or_default(),
        route(kind, lang, None),
    )
}

/// `"<alt>: <description>"`, cut at a word boundary to at most `OG_ALT_MAX` characters.
fn card_alt_text(alt: &str, description: &str) -> String {
    let full = format!("{alt}: {description}");
    if chars(&full) <= OG_ALT_MAX {
        return full;
    }
    let mut out = String::new();
    for w in full.split(' ') {
        if chars(&out) + chars(w) + 2 > OG_ALT_MAX {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out.trim_end_matches([',', ';', ':', '.']).to_string() + "…"
}

/// The longest social card alt text site/front-matter.schema.json accepts.
const OG_ALT_MAX: usize = 200;

#[cfg(test)]
mod card_alt_tests {
    use super::*;

    #[test]
    fn a_short_alt_reads_as_a_sentence_and_a_long_one_is_cut_at_a_word() {
        assert_eq!(card_alt_text("Otázky", "Odpovědi."), "Otázky: Odpovědi.");
        let long = "slovo ".repeat(60);
        let cut = card_alt_text("Titul", long.trim());
        assert!(chars(&cut) <= OG_ALT_MAX, "{}", chars(&cut));
        assert!(cut.ends_with("slovo…"), "{cut}");
    }
}

fn social(kind: &str, id: &str, lang: &str, alt: String) -> Option<(String, String)> {
    Some((format!("social/{lang}/{kind}-{id}.png"), alt))
}

fn link_lesson(lesson: &Lesson, lang: &str) -> Value {
    let t = lesson.get(lang);
    json!({"title": t.title, "description": t.description, "id": lesson.id,
           "minutes": lesson.minutes,
           "path": route(Kind::AcademyLesson, lang, Some(slug(lang, &lesson.slug_cs, &lesson.slug_en)))})
}

fn build_pages(ctx: &mut Ctx) -> Vec<Page> {
    let reg = ctx.reg;
    let mut pages = Vec::new();
    // Inverse relations, derived once.
    let mut uc_audiences: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for a in &reg.audiences {
        uc_audiences
            .entry(a.use_case.as_str())
            .or_default()
            .push(&a.id);
        for u in &a.also {
            uc_audiences.entry(u.as_str()).or_default().push(&a.id);
        }
    }
    let feature_use_cases = |f: &str| -> Vec<&str> {
        reg.use_cases
            .iter()
            .filter(|u| u.features.iter().any(|x| x == f))
            .map(|u| u.id.as_str())
            .collect()
    };
    let feature_audiences = |f: &str| -> Vec<&str> {
        reg.audiences
            .iter()
            .filter(|a| a.features.iter().any(|x| x == f))
            .map(|a| a.id.as_str())
            .collect()
    };
    let rule_use_cases = |r: &str| -> Vec<&str> {
        reg.use_cases
            .iter()
            .filter(|u| u.rules.iter().any(|x| x == r))
            .map(|u| u.id.as_str())
            .collect()
    };
    let rule_features = |r: &str| -> Vec<&str> {
        reg.features
            .iter()
            .filter(|f| f.rules.iter().any(|x| x == r))
            .map(|f| f.id.as_str())
            .collect()
    };
    let rule_audiences = |r: &str| -> Vec<&str> {
        reg.audiences
            .iter()
            .filter(|a| a.rules.iter().any(|x| x == r))
            .map(|a| a.id.as_str())
            .collect()
    };

    // Every exception of every decision table is replayed once, before any page shows its end.
    let tables: Vec<exceptions::Table> = reg
        .use_cases
        .iter()
        .map(|u| exceptions::Table {
            id: &u.id,
            scenario: &u.scenario,
            rows: u.en.exceptions.iter().map(|e| e[0].as_str()).collect(),
        })
        .collect();
    let (ends, unproved) = exceptions::replay(ctx.root, &reg.exceptions, &tables);
    for p in unproved {
        ctx.problem(p);
    }
    for u in &reg.use_cases {
        let ids = |t: &UseCaseText| {
            t.exceptions
                .iter()
                .map(|e| e[0].clone())
                .collect::<Vec<_>>()
        };
        if ids(&u.cs) != ids(&u.en) {
            ctx.problem(format!("{}: the languages list different exceptions", u.id));
        }
    }
    for lang in LANGS {
        let ui = |k: &str| reg.ui(lang, k);
        let sec = |k: &str| {
            reg.site
                .sections
                .get(lang)
                .get(k)
                .cloned()
                .unwrap_or_default()
        };
        let home = crumb_home(reg, lang);

        // Home.
        let h = reg.site.home.get(lang);
        // The run it explains is a use case's, so the chart and the link beside it are one run.
        let explained = home::explained(reg.use_cases.iter().map(|u| {
            (
                u,
                ctx.sims[&u.scenario]
                    .trace
                    .events
                    .iter()
                    .map(|e| e.rule.as_str())
                    .collect(),
            )
        }))
        .expect("a use case takes every deciding step");
        let run = explained.scenario.as_str();
        let timeline: Vec<Value> = steps(ctx, run, lang)
            .into_iter()
            .filter(|s| home::DECIDING.contains(&s["engine_rule"].as_str().unwrap_or("")))
            .collect();
        let mut audiences: Vec<Value> = Vec::new();
        for a in &reg.audiences {
            let mut l = ctx.link_audience(&a.id, lang);
            l["situation"] = json!(a.get(lang).situation);
            l["image_alt"] = json!(ui(&format!("alt_{}", a.motif)));
            l["portrait"] = json!(photograph(&a.id));
            l["opens"] = ctx.opens(a, lang);
            l["run"] = home_run(ctx, &a.use_case, lang);
            // The need the audience answers, by which the stories are narrowed (`home::problems`
            // gives every audience exactly one).
            l["need"] = json!(reg
                .site
                .need
                .iter()
                .find(|n| n.audiences.contains(&a.id))
                .map(|n| n.id.as_str())
                .unwrap_or_default());
            audiences.push(l);
        }
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("home"));
        extra.insert("h1".into(), json!(h.h1));
        extra.insert("lead".into(), json!(h.lead));
        // The first decision (I0432): the hero plays one prepared run of the demonstration, and
        // its second button leads to the needs a visitor starts from.
        let s = &reg.site;
        let use_case = |u: &str| reg.use_cases.iter().find(|x| x.id == u).expect("checked");
        let played = |u: &str| -> Value {
            let uc = use_case(u);
            let path = route(
                Kind::Simulation,
                lang,
                Some(slug(lang, &uc.slug_cs, &uc.slug_en)),
            );
            json!(format!("{path}?play=1"))
        };
        let home_path = route(Kind::Home, lang, None);
        extra.insert(
            "cta_primary".into(),
            json!({"label": h.cta_primary, "path": played(&s.demo.play)}),
        );
        extra.insert(
            "cta_secondary".into(),
            json!({"label": h.cta_secondary, "path": format!("{home_path}#needs")}),
        );
        let variants: Vec<Value> = s
            .demo
            .variant
            .iter()
            .map(|v| {
                let uc = use_case(&v.use_case);
                let mut l = ctx.link_use_case(&v.use_case, lang);
                l["choice"] = json!(v.get(lang).choice);
                l["outcome"] = json!(uc.get(lang).outcome);
                l["play"] = played(&v.use_case);
                l["run"] = home_run(ctx, &v.use_case, lang);
                l
            })
            .collect();
        extra.insert(
            "demo".into(),
            json!({"title": home::counted(&h.demo_title, variants.len(), lang), "lead": h.demo_lead, "note": h.demo_note,
                   "path": route(Kind::Simulate, lang, None), "play": s.demo.play,
                   "variants": variants}),
        );
        let needs: Vec<Value> = s
            .need
            .iter()
            .map(|n| {
                let people: Vec<Value> = n
                    .audiences
                    .iter()
                    .map(|id| {
                        let a = reg.audiences.iter().find(|x| &x.id == id).expect("checked");
                        let mut l = ctx.link_audience(id, lang);
                        l["persona"] = json!(a.get(lang).persona);
                        l["name"] = json!(a.name);
                        l
                    })
                    .collect();
                json!({"id": n.id, "title": n.get(lang).title, "text": n.get(lang).text,
                       "path": format!("{home_path}?need={}#stories", n.id), "people": people})
            })
            .collect();
        extra.insert("needs_title".into(), json!(h.needs_title));
        extra.insert(
            "needs_lead".into(),
            json!(home::counted(&h.needs_lead, s.need.len(), lang)),
        );
        extra.insert("needs".into(), json!(needs));
        let control: Vec<Value> = s
            .control
            .use_cases
            .iter()
            .map(|u| {
                let uc = use_case(u);
                let mut l = ctx.link_use_case(u, lang);
                l["outcome"] = json!(uc.get(lang).outcome);
                l["play"] = played(u);
                l["run"] = home_run(ctx, u, lang);
                l
            })
            .collect();
        extra.insert(
            "control".into(),
            json!({"title": h.control_title, "lead": h.control_lead, "runs": control}),
        );
        let faq_path = route(Kind::Faq, lang, None);
        let questions: Vec<Value> = s
            .trust
            .faq
            .iter()
            .filter_map(|id| s.faq.iter().find(|q| &q.id == id))
            .map(|q| {
                let t = if lang == "cs" { &q.cs } else { &q.en };
                json!({"id": q.id, "q": t.q, "a": t.a, "path": format!("{faq_path}#{}", q.id)})
            })
            .collect();
        let about = reg.about.about.get(lang);
        extra.insert(
            "trust".into(),
            json!({"title": h.trust_title, "questions": questions,
                   "about": {"title": about.title,
                             "text": if about.sentence.contains("{{") { &about.description } else { &about.sentence },
                             "path": route(Kind::About, lang, None)}}),
        );
        extra.insert(
            "pilot".into(),
            json!({"title": h.pilot_title, "text": h.pilot_text, "cta": h.pilot_cta,
                   "url": format!("{}/issues/new?template={}", reg.site.repo, s.pilot.get(lang).form)}),
        );
        extra.insert("timeline_title".into(), json!(h.timeline_title));
        extra.insert("timeline".into(), json!(timeline));
        // The whole run, for the timeline chart beside the highlighted steps.
        extra.insert("run_steps".into(), json!(steps(ctx, run, lang)));
        extra.insert("run".into(), json!(format!("sim/{run}.json")));
        extra.insert(
            "timeline_sim".into(),
            json!(route(
                Kind::Simulation,
                lang,
                Some(slug(lang, &explained.slug_cs, &explained.slug_en))
            )),
        );
        extra.insert(
            "academy_lessons".into(),
            json!(reg
                .academy
                .lesson
                .iter()
                .take(3)
                .map(|lesson| link_lesson(lesson, lang))
                .collect::<Vec<_>>()),
        );
        // What the live band counts, from the registry the build read.
        extra.insert(
            "live_counts".into(),
            json!([
                reg.use_cases.len(),
                reg.rules.len(),
                reg.features.len(),
                reg.academy.lesson.len()
            ]),
        );
        // The ways a run of the stories ends, each once, in the order the stories meet them.
        let mut outcomes: Vec<Value> = Vec::new();
        for a in &audiences {
            let state = &a["run"]["state"];
            if let Some(o) = outcomes.iter_mut().find(|o| &o["state"] == state) {
                o["count"] = json!(o["count"].as_u64().unwrap_or(0) + 1);
            } else {
                outcomes
                    .push(json!({"state": state, "label": a["run"]["state_label"], "count": 1}));
            }
        }
        extra.insert("outcomes".into(), json!(outcomes));
        extra.insert("audiences_title".into(), json!(h.audiences_title));
        extra.insert("audiences".into(), json!(audiences));
        extra.insert("status_note".into(), json!(h.status_note));
        extra.insert("not_death".into(), json!(h.not_death));
        extra.insert("today".into(), json!(h.today));
        extra.insert("promises_title".into(), json!(h.promises_title));
        extra.insert(
            "promises".into(),
            json!(reg
                .site
                .promise
                .iter()
                .map(|p| {
                    let t = p.get(lang);
                    let link = match (&p.rule, &p.feature) {
                        (Some(r), _) => ctx.link_rule(r, lang),
                        (_, Some(f)) => ctx.link_feature(f, lang),
                        _ => unreachable!("checked: promise '{}' names its page", p.id),
                    };
                    let mut card =
                        json!({"id": p.id, "title": t.title, "text": t.text, "link": link});
                    // A promise that rests on a feature says how far that feature is (I0052).
                    if p.feature.is_some() {
                        let status = link["status"].as_str().expect("every feature has one");
                        card["status_label"] = json!(ui(&format!("status_{status}")));
                    }
                    card
                })
                .collect::<Vec<_>>()),
        );
        extra.insert("connectors_title".into(), json!(h.connectors_title));
        extra.insert("connectors_lead".into(), json!(h.connectors_lead));
        extra.insert("hero".into(), json!("gen/hero.svg"));
        extra.insert("hero_alt".into(), json!(ui("hero_alt")));
        let sections: Vec<Value> = [
            (Kind::How, "how"),
            (Kind::Academy, "academy"),
            (Kind::UseCases, "use_cases"),
            (Kind::Features, "features"),
            (Kind::Rules, "rules"),
            (Kind::Simulate, "simulate"),
            (Kind::Architecture, "architecture"),
            (Kind::Faq, "faq"),
            (Kind::About, "about"),
        ]
        .iter()
        .map(|(k, key)| {
            let (how, about) = (reg.site.how.get(lang), reg.about.about.get(lang));
            let (title, desc) = match *key {
                "how" => (how.title.clone(), how.description.clone()),
                "about" => (about.title.clone(), about.description.clone()),
                _ => (sec(key), sec(&format!("{key}_desc"))),
            };
            // How many pages the section holds, counted from the registry, never typed.
            let count = match *key {
                "academy" => reg.academy.lesson.len(),
                "use_cases" => reg.use_cases.len(),
                "features" => reg.features.len(),
                "rules" => reg.rules.len(),
                // Set by `count_listed` once every page exists: the simulations the section
                // lists, not the runs the engine replays (some runs have no page of their own).
                "simulate" => 0,
                "faq" => reg.site.faq.len(),
                _ => 0,
            };
            json!({"title": title, "description": desc, "path": route(*k, lang, None), "count": count})
        })
        .chain(reg.catalog.tiles(lang))
        .collect();
        extra.insert("sections".into(), json!(sections));
        pages.push(Page {
            kind: Kind::Home,
            lang: lang.into(),
            path: route(Kind::Home, lang, None),
            alt: route(Kind::Home, other(lang), None),
            title: h.title.clone(),
            description: h.description.clone(),
            template: "gf/home.html",
            weight: None,
            crumbs: vec![],
            social: social("page", "home", lang, reg.site.home.get(lang).h1.clone()),
            extra,
            masthead: None,
            body: String::new(),
        });

        // How it works.
        let hw = reg.site.how.get(lang);
        // The run whose plan carries every situation of the how-it-works page.
        let reference = "silent-release";
        // Each node kind lists the reference simulation's steps its nodes produced, so a card
        // leads to where that kind acts in the timeline below it.
        let timeline = steps(ctx, reference, lang);
        let nodes: Vec<Value> = NODE_KINDS
            .iter()
            .map(|k| {
                let own: Vec<Value> = timeline
                    .iter()
                    .filter(|t| t["node_kind"] == k.kind)
                    .map(|t| json!({"n": t["n"], "label": t["label"]}))
                    .collect();
                json!({"kind": k.kind, "outcomes": k.outcomes,
                       "name": ui(&format!("nodename_{}", k.kind)),
                       "text": ui(&format!("node_{}", k.kind)),
                       "steps": own})
            })
            .collect();
        let plan = &ctx.sims[reference].plan;
        let mut order = Vec::new();
        for n in &plan.nodes {
            order.push(json!({"id": n.id, "kind": n.spec.kind(), "label": n.label}));
        }
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("how"));
        extra.insert("intro".into(), json!(hw.intro));
        extra.insert("kinds_table".into(), kinds_table(&nodes, ui));
        extra.insert("node_kinds".into(), json!(nodes));
        extra.insert("plan_nodes".into(), json!(order));
        extra.insert("graph".into(), json!("gen/plan.svg"));
        extra.insert(
            "graph_src".into(),
            json!(graph_src(&ctx.sims[reference], lang)),
        );
        extra.insert(
            "moments".into(),
            json!(cases::by_moment(reg, &ctx.sims[reference], &timeline, lang)),
        );
        extra.insert("steps".into(), json!(timeline));
        extra.insert("sim".into(), sim_summary(ctx, reference, lang));
        // "What happens when ...": every engine run on the same plan, chosen in place.
        let cases: Vec<Value> = cases::on_plan_of(ctx, reference)
            .iter()
            .map(|s| {
                let case = cases::project(ctx, s, lang);
                cases::summary(&case, lang)
            })
            .collect();
        // Here the plan is the subject: every situation lights its own path through one drawing.
        extra.insert(
            "graphs".into(),
            json!([graph_src(&ctx.sims[reference], lang)]),
        );
        extra.insert("compare_table".into(), compare_table(&cases, ui));
        extra.insert("cases".into(), json!(cases));
        extra.insert("reference".into(), json!(reference));
        extra.insert(
            "model_path".into(),
            json!(route(
                Kind::ArchPage,
                lang,
                Some(slug(lang, "model-planu", "plan-model"))
            )),
        );
        extra.insert("rules_path".into(), json!(route(Kind::Rules, lang, None)));
        pages.push(Page {
            kind: Kind::How,
            lang: lang.into(),
            path: route(Kind::How, lang, None),
            alt: route(Kind::How, other(lang), None),
            title: hw.title.clone(),
            description: hw.description.clone(),
            template: "gf/how.html",
            weight: Some(1),
            crumbs: vec![home.clone()],
            social: social("page", "how", lang, hw.title.clone()),
            extra,
            masthead: None,
            body: String::new(),
        });

        // Audiences.
        let mut items = Vec::new();
        for (w, a) in reg.audiences.iter().enumerate() {
            let t = a.get(lang);
            let played = reg.use_cases.iter().find(|u| u.id == a.use_case);
            let uc = played.expect("checked");
            let s = slug(lang, &a.slug_cs, &a.slug_en);
            let path = route(Kind::Audience, lang, Some(s));
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("audience"));
            extra.insert("id".into(), json!(a.id));
            extra.insert("portrait".into(), json!(photograph(&a.id)));
            extra.insert(
                "templates".into(),
                json!(templates::for_audience(ctx, &a.id, lang)),
            );
            extra.insert("at_risk".into(), json!(a.at_risk));
            // The groups its connectors come from; they bound what its long text may link.
            extra.insert("connector_groups".into(), json!(a.connector_groups));
            if let Some(session) = sessions::for_audience(ctx, &a.id, lang) {
                extra.insert("session".into(), session);
            }
            let st = steps(ctx, &uc.scenario, lang);
            let told = a.told(lang);
            let mut sheet = told.sheet(&st, ui);
            sheet["source"] = json!(ui("sheet_source_times"));
            sheet["else_title"] = json!(ui("consequences"));
            sheet["else"] = json!([
                {"when": ui("after_confirm"), "then": t.on_confirm},
                {"when": ui("when_unknown"), "then": t.on_unknown},
                {"when": ui("when_effect"), "then": t.on_effect},
            ]);
            let digest = &ctx.sims[&uc.scenario].trace.trace_digest;
            sheet["run"] = json!({"scenario": uc.scenario, "digest": digest});
            extra.insert("story".into(), told.page());
            extra.insert("sheet".into(), sheet);
            extra.insert("views".into(), json!(AUDIENCE_VIEWS));
            extra.insert("helps".into(), json!(t.helps));
            extra.insert("steps".into(), json!(t.steps));
            extra.insert("decision".into(), json!(t.decision));
            extra.insert(
                "consequences".into(),
                json!([
                    {"key": "confirm", "label": ui("after_confirm"), "text": t.on_confirm},
                    {"key": "unknown", "label": ui("when_unknown"), "text": t.on_unknown},
                    {"key": "effect", "label": ui("when_effect"), "text": t.on_effect},
                ]),
            );
            extra.insert(
                "cta".into(),
                json!({"label": t.cta,
                "path": route(Kind::Simulation, lang, Some(slug(lang, &uc.slug_cs, &uc.slug_en)))}),
            );
            extra.insert("use_case".into(), ctx.link_use_case(&a.use_case, lang));
            extra.insert("opens".into(), ctx.opens(a, lang));
            extra.insert(
                "also".into(),
                json!(a
                    .also
                    .iter()
                    .map(|u| ctx.link_use_case(u, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "rules".into(),
                json!(a
                    .rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "features".into(),
                json!(a
                    .features
                    .iter()
                    .map(|f| ctx.link_feature(f, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "limits".into(),
                json!(a
                    .features
                    .iter()
                    .filter_map(|id| ctx.feature(id))
                    .map(|f| json!({"title": f.get(lang).title, "text": f.get(lang).limits,
                                    "path": route(Kind::Feature, lang, Some(slug(lang, &f.slug_cs, &f.slug_en)))}))
                    .collect::<Vec<_>>()),
            );
            extra.insert("limit".into(), json!(t.limit));
            if a.partner {
                extra.insert("partner".into(), json!(true));
            }
            extra.insert(
                "related_audiences".into(),
                json!(related_audiences(ctx, reg, a, lang)),
            );
            extra.insert(
                "image".into(),
                json!(format!("gen/audience-{}.svg", a.motif)),
            );
            extra.insert("image_alt".into(), json!(ui(&format!("alt_{}", a.motif))));
            items.push(
                json!({"title": t.title, "description": t.sentence, "path": path,
                              "image": format!("gen/audience-{}.svg", a.motif),
                              "persona": format!("{} · {}", t.persona, a.name),
                              "fiction": ui("fictional"), "you_if": t.you_if}),
            );
            pages.push(Page {
                kind: Kind::Audience,
                lang: lang.into(),
                path,
                alt: route(
                    Kind::Audience,
                    other(lang),
                    Some(slug(other(lang), &a.slug_cs, &a.slug_en)),
                ),
                title: t.title.clone(),
                description: t.description.clone(),
                template: "gf/audience.html",
                weight: Some(w as i64 + 1),
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::Audiences, "audiences"),
                ],
                social: social("audience", &a.id, lang, t.title.clone()),
                extra,
                masthead: Some(a.masthead()),
                body: String::new(),
            });
        }
        // The hub opens with the owner's intro and, above the fold, the simulation-only note.
        let mut hub = list_page(reg, lang, Kind::Audiences, "audiences", items, home.clone());
        hub.extra
            .insert("intro".into(), json!(sec("audiences_intro")));
        hub.extra.insert("notice".into(), json!(h.status_note));
        pages.push(hub);

        // Use cases and their simulations.
        let mut items = Vec::new();
        let mut sim_items = Vec::new();
        // The editor's branches: every simulation, and the further pinned runs of a defensive use
        // case (its refused run and the rows it adds), so a link opens each in the browser engine.
        let mut branches = Vec::new();
        for (w, u) in reg.use_cases.iter().enumerate() {
            let t = u.get(lang);
            let s = slug(lang, &u.slug_cs, &u.slug_en);
            let path = route(Kind::UseCase, lang, Some(s));
            let sim_path = route(Kind::Simulation, lang, Some(s));
            let st = steps(ctx, &u.scenario, lang);
            let summary = sim_summary(ctx, &u.scenario, lang);
            let drawn = runs::of(ctx, &u.scenario, &st, lang);
            // What both pages need to play and check the same run.
            let mut run = Map::new();
            let fixture = format!("fixtures/scenarios/{}.scenario.json", u.scenario);
            run.insert(
                "cli".into(),
                json!(format!("grand-finale simulate {fixture} --json")),
            );
            // The editor opens this page's plan as a template: one route, derived.
            run.insert("editor".into(), json!(route(Kind::Simulate, lang, None)));
            run.insert(
                "player".into(),
                json!({"nodes": drawn.nodes, "edges": drawn.edges,
                       "offsets": st.iter().map(|v| v["offset"].clone()).collect::<Vec<_>>()}),
            );
            // The last column is the end the engine reached: in the scenario itself, and in the
            // run that proves each exception.
            // A story is about someone else, so a stopped cycle is not "stopped by you" here.
            let end = |e: &str| match e {
                "cancelled" => ui("view_end_cancelled"),
                _ => ui(&format!("case_end_{}", worded(&ctx.sims[&u.scenario], e))),
            };
            let normal = cases::ending(&ctx.sims[&u.scenario].trace);
            let mut table = vec![json!([
                ui("normal_course"),
                t.situation,
                t.outcome,
                [end(&normal)]
            ])];
            for ex in &t.exceptions {
                let reached = ends.get(&(u.id.clone(), ex[0].clone()));
                let reached: Vec<String> = reached.into_iter().flatten().map(|e| end(e)).collect();
                table.push(json!([ui("exception"), ex[1], ex[2], reached]));
            }
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("use_case"));
            extra.insert("id".into(), json!(u.id));
            let told = ctx.story(&u.id).told(lang);
            let mut sheet = told.sheet(&st, ui);
            let rows = t.exceptions.iter();
            sheet["source"] = json!(ui("sheet_source"));
            sheet["else_title"] = json!(ui("sheet_else"));
            sheet["else"] = rows.map(|e| json!({"when": e[1], "then": e[2]})).collect();
            sheet["run"] = json!({"scenario": u.scenario, "digest": summary["trace_digest"]});
            extra.insert("story".into(), told.page());
            extra.insert("sheet".into(), sheet);
            extra.insert("situation".into(), json!(t.situation));
            extra.insert("outcome".into(), json!(t.outcome));
            extra.insert("actors".into(), json!(t.actors));
            extra.insert("inputs".into(), json!(t.inputs));
            extra.insert("decision_table".into(), decision_table(&table, ui));
            extra.insert("recipients".into(), json!(t.recipients));
            if let (Some(d), Some(dt)) = (&u.defense, &t.defense) {
                let refused = ctx.sims.get(&d.refused);
                let sim = &ctx.sims[&u.scenario];
                let also: Vec<&Sim> = d.also.iter().filter_map(|a| ctx.sims.get(a)).collect();
                // Each further run opens in the plan editor, which replays it with the same engine.
                let editor = route(Kind::Simulate, lang, None);
                let block = defense::page(d, dt, sim, refused, &also, &editor, &ui);
                extra.insert("defense".into(), block);
            }
            extra.insert(
                "moments".into(),
                json!(cases::by_moment(reg, &ctx.sims[&u.scenario], &st, lang)),
            );
            extra.insert("steps".into(), json!(st));
            extra.insert("sim".into(), summary.clone());
            extra.insert("sim_path".into(), json!(sim_path));
            extra.insert("views".into(), json!(SCENARIO_VIEWS));
            extra.extend(run.clone());
            extra.insert(
                "rules".into(),
                json!(u
                    .rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "features".into(),
                json!(u
                    .features
                    .iter()
                    .map(|f| ctx.link_feature(f, lang))
                    .collect::<Vec<_>>()),
            );
            let auds: Vec<Value> = uc_audiences
                .get(u.id.as_str())
                .map(|v| v.iter().map(|a| ctx.link_audience(a, lang)).collect())
                .unwrap_or_default();
            extra.insert("audiences".into(), json!(auds));
            extra.insert(
                "timeline_alt".into(),
                json!(format!("{}: {}", ui("timeline"), t.title)),
            );
            items.push(
                json!({"title": t.title, "description": told.sentence, "path": path,
                              "state": summary["state"], "state_label": summary["state_label"]}),
            );
            sim_items.push(
                json!({"title": t.title, "description": t.description, "path": sim_path,
                                  "scenario": u.scenario, "plan": summary["plan"], "state": summary["state"],
                                  "state_label": summary["state_label"]}),
            );
            branches.push(sim_items[sim_items.len() - 1].clone());
            for extra in u
                .defense
                .iter()
                .flat_map(|d| std::iter::once(&d.refused).chain(&d.also))
            {
                if let Some(x) = ctx.sims.get(extra) {
                    branches.push(json!({"title": ui(&format!("case_{extra}")), "path": path,
                                         "scenario": extra, "plan": x.plan.id}));
                }
            }
            pages.push(Page {
                kind: Kind::UseCase,
                lang: lang.into(),
                path: path.clone(),
                alt: route(
                    Kind::UseCase,
                    other(lang),
                    Some(slug(other(lang), &u.slug_cs, &u.slug_en)),
                ),
                title: t.title.clone(),
                description: t.description.clone(),
                template: "gf/use_case.html",
                weight: Some(w as i64 + 1),
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::UseCases, "use_cases"),
                ],
                social: social("use-case", &u.id, lang, t.title.clone()),
                extra,
                masthead: None,
                body: String::new(),
            });
            // Simulation of the same use case: a story first, the engine's proof last.
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("simulation"));
            extra.insert("id".into(), json!(u.id));
            extra.insert("use_case".into(), ctx.link_use_case(&u.id, lang));
            extra.insert(
                "story".into(),
                json!({"situation": t.situation, "outcome": t.outcome,
                       "audience": auds.first().cloned()}),
            );
            let sim_link = |v: &UseCase| ctx.link_simulation(v, lang);
            let plan_id = &ctx.sims[&u.scenario].plan.id;
            let state = &ctx.sims[&u.scenario].trace.status.state;
            let counter: Vec<Value> = reg
                .use_cases
                .iter()
                .filter(|v| {
                    let o = &ctx.sims[&v.scenario];
                    v.id != u.id && &o.plan.id == plan_id && &o.trace.status.state != state
                })
                .map(sim_link)
                .collect();
            extra.insert("counter".into(), json!(counter));
            let n = reg.use_cases.len();
            extra.insert("prev".into(), sim_link(&reg.use_cases[(w + n - 1) % n]));
            extra.insert("next".into(), sim_link(&reg.use_cases[(w + 1) % n]));
            extra.extend(run.clone());
            extra.insert(
                "moments".into(),
                json!(cases::by_moment(reg, &ctx.sims[&u.scenario], &st, lang)),
            );
            extra.insert("steps".into(), json!(st));
            let ended = summary["worded"].as_str().unwrap_or_default().to_string();
            extra.insert("sim".into(), summary);
            extra.insert(
                "rules".into(),
                json!(u
                    .rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "timeline_alt".into(),
                json!(format!("{}: {}", ui("timeline"), t.title)),
            );
            if u.scenario == OWN_KEYS_RUN {
                let own = reg.site.own_keys.get(lang);
                extra.insert(
                    "own".into(),
                    json!({"title": own.title, "path": route(Kind::OwnKeys, lang, None)}),
                );
            }
            let title = format!("{}: {}", sec("simulate"), t.title);
            // Its own description and card, derived from what the engine returned: the use case's
            // title, the number of steps and the outcome (unique per simulation, never the use
            // case's description again).
            let description = ui("sim_page_desc")
                .replace("{title}", &t.title)
                .replace("{n}", &st.len().to_string())
                .replace("{state}", &ui(&format!("state_short_{ended}")));
            pages.push(Page {
                kind: Kind::Simulation,
                lang: lang.into(),
                path: sim_path,
                alt: route(
                    Kind::Simulation,
                    other(lang),
                    Some(slug(other(lang), &u.slug_cs, &u.slug_en)),
                ),
                title,
                description,
                template: "gf/simulation.html",
                weight: Some(w as i64 + 1),
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::Simulate, "simulate"),
                ],
                social: social("simulation", &u.id, lang, t.title.clone()),
                extra,
                masthead: uc_audiences
                    .get(u.id.as_str())
                    .and_then(|ids| ids.first())
                    .and_then(|id| ctx.audience(id))
                    .map(|a| masthead::Scene(a).masthead()),
                body: String::new(),
            });
        }
        pages.push(list_page(
            reg,
            lang,
            Kind::UseCases,
            "use_cases",
            items,
            home.clone(),
        ));
        {
            let mut p = list_page(
                reg,
                lang,
                Kind::Simulate,
                "simulate",
                sim_items,
                home.clone(),
            );
            p.template = "gf/simulate.html";
            p.extra.insert("branches".into(), json!(branches));
            // The editor's drawing before the engine loads: the reference plan it opens with.
            p.extra.insert(
                "graph_src".into(),
                json!(graph_src(&ctx.sims["silent-release"], lang)),
            );
            p.extra.insert("plan".into(), json!("sim/plan.json"));
            p.extra.insert("wasm".into(), json!("wasm/gf_wasm.wasm"));
            let own = reg.site.own_keys.get(lang);
            let own_path = route(Kind::OwnKeys, lang, None);
            p.extra.insert(
                "own".into(),
                json!({"title": own.title, "description": own.description, "path": own_path}),
            );
            pages.push(p);

            // The same plan as the maintainer's simulation, with keys made in the browser.
            let sim = &ctx.sims[OWN_KEYS_RUN];
            let played = reg.use_cases.iter().find(|u| u.scenario == OWN_KEYS_RUN);
            let played = played.expect("a story plays the maintainer's handover");
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("own_keys"));
            extra.insert("intro".into(), json!(own.intro));
            extra.insert("graph_src".into(), json!(graph_src(sim, lang)));
            extra.insert("run".into(), json!(format!("sim/{OWN_KEYS_RUN}.json")));
            let says: Vec<Value> = OWN_KEYS_STAGES
                .iter()
                .map(|s| {
                    json!({"stage": s, "title": ui(&format!("own_{s}_h")),
                           "text": with_plan_numbers(&ui(&format!("own_{s}")), &sim.plan_json)})
                })
                .collect();
            extra.insert("says".into(), json!(says));
            let silence = with_plan_numbers(&ui("own_silence"), &sim.plan_json);
            extra.insert("silence".into(), json!(silence));
            let example = slug(lang, &played.slug_cs, &played.slug_en);
            extra.insert(
                "example".into(),
                json!(route(Kind::Simulation, lang, Some(example))),
            );
            pages.push(Page {
                kind: Kind::OwnKeys,
                lang: lang.into(),
                path: own_path,
                alt: route(Kind::OwnKeys, other(lang), None),
                title: own.title.clone(),
                description: own.description.clone(),
                template: "gf/own_keys.html",
                weight: None,
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::Simulate, "simulate"),
                ],
                social: social("page", "own-keys", lang, own.title.clone()),
                extra,
                masthead: None,
                body: String::new(),
            });
        }

        // Features.
        let mut items = Vec::new();
        // Each feature's row of the matrix: title, path, status and its surfaces.
        let mut matrix = Vec::new();
        for (w, f) in reg.features.iter().enumerate() {
            let t = f.get(lang);
            let path = route(
                Kind::Feature,
                lang,
                Some(slug(lang, &f.slug_cs, &f.slug_en)),
            );
            let config = ctx.sims[reference].plan_json.pointer(&f.config).cloned();
            let highlight = f
                .config
                .strip_prefix("/nodes/")
                .and_then(|r| r.split('/').next())
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| ctx.sims[reference].plan.nodes.get(i).map(|n| n.id.clone()));
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("feature"));
            extra.insert("id".into(), json!(f.id));
            extra.insert(
                "questions".into(),
                json!(faq_citing(reg, lang, |q| q.features.contains(&f.id))),
            );
            extra.insert("status".into(), json!(f.status));
            extra.insert(
                "status_label".into(),
                json!(status_label(reg, lang, &f.status)),
            );
            extra.insert("limits".into(), json!(t.limits));
            extra.insert("config_pointer".into(), json!(f.config));
            extra.insert(
                "config".into(),
                json!(config.map(|c| json_pretty(&c)).unwrap_or_default()),
            );
            extra.insert(
                "graph_src".into(),
                json!(graph_src(&ctx.sims[reference], lang)),
            );
            extra.insert(
                "graph_focus".into(),
                json!(highlight.clone().unwrap_or_default()),
            );
            extra.insert(
                "graph".into(),
                json!(match &highlight {
                    Some(n) => format!("gen/plan-{n}.svg"),
                    None => "gen/plan.svg".into(),
                }),
            );
            extra.insert(
                "rules".into(),
                json!(f
                    .rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "use_cases".into(),
                json!(feature_use_cases(&f.id)
                    .iter()
                    .map(|u| ctx.link_use_case(u, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "audiences".into(),
                json!(feature_audiences(&f.id)
                    .iter()
                    .map(|a| ctx.link_audience(a, lang))
                    .collect::<Vec<_>>()),
            );
            // The feature plays the moments its rules decided.
            let all: Vec<String> = reg.use_cases.iter().map(|u| u.id.clone()).collect();
            let engine: Vec<String> = reg
                .rules
                .iter()
                .filter(|r| f.rules.contains(&r.id))
                .flat_map(|r| r.engine_rules.clone())
                .collect();
            let cases = catalog::playing(ctx, &all, lang, |e| topics::covers(&engine, e));
            if cases.is_empty() {
                ctx.problem(format!("feature '{}': no situation shows it", f.id));
            }
            let tests = feature_tests(reg, f);
            let counts = BTreeMap::from([
                ("moments", moments(&cases)),
                ("situations", feature_use_cases(&f.id).len()),
                ("rules", f.rules.len()),
                ("tests", tests.len()),
                ("audiences", feature_audiences(&f.id).len()),
                ("data", 1),
                ("docs", 1),
            ]);
            let cells = presence::cells(&path, &f.id, lang, &counts);
            for gap in presence::gaps(&f.id, &cells) {
                ctx.problem(gap);
            }
            extra.insert("presence".into(), presence::json(&cells));
            let label = status_label(reg, lang, &f.status);
            let own = presence::Feature {
                title: &t.title,
                path: &path,
                status: &label,
                cells: &cells,
            };
            extra.insert(
                "presence_table".into(),
                presence::table(&ui("presence"), ui, &[own]),
            );
            extra.insert(
                "tests".into(),
                json!(tests
                    .iter()
                    .map(|t| json!({"path": t, "url": ctx.gh(t)}))
                    .collect::<Vec<_>>()),
            );
            extra.insert("graphs".into(), json!(cases::graphs(&cases)));
            extra.insert("cases".into(), json!(cases));
            extra.insert(
                "graph_alt".into(),
                json!(format!("{}: {}", ui("graph_alt"), t.title)),
            );
            items.push(
                json!({"title": t.title, "description": t.description, "path": path,
                              "presence": presence::json(&cells),
                              "status": f.status, "status_label": label}),
            );
            matrix.push((t.title.clone(), path.clone(), label, cells));
            pages.push(Page {
                kind: Kind::Feature,
                lang: lang.into(),
                path,
                alt: route(
                    Kind::Feature,
                    other(lang),
                    Some(slug(other(lang), &f.slug_cs, &f.slug_en)),
                ),
                title: t.title.clone(),
                description: t.description.clone(),
                template: "gf/feature.html",
                weight: Some(w as i64 + 1),
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::Features, "features"),
                ],
                social: social("feature", &f.id, lang, t.title.clone()),
                extra,
                masthead: None,
                body: t.body.clone() + "\n",
            });
        }
        let mut list = list_page(reg, lang, Kind::Features, "features", items, home.clone());
        let rows: Vec<presence::Feature> = matrix
            .iter()
            .map(|(title, path, status, cells)| presence::Feature {
                title,
                path,
                status,
                cells,
            })
            .collect();
        list.extra.insert(
            "presence_table".into(),
            presence::table(&ui("presence_all"), ui, &rows),
        );
        pages.push(list);

        // Rules.
        let mut items = Vec::new();
        for (w, r) in reg.rules.iter().enumerate() {
            let t = r.get(lang);
            let path = route(Kind::Rule, lang, Some(slug(lang, &r.slug_cs, &r.slug_en)));
            // Every simulation step this rule decided, derived from the traces.
            let mut applied = Vec::new();
            for u in &reg.use_cases {
                let st = steps(ctx, &u.scenario, lang);
                let hits: Vec<Value> = st
                    .iter()
                    .filter(|s| {
                        topics::covers(&r.engine_rules, s["engine_rule"].as_str().unwrap_or(""))
                    })
                    .map(|s| json!({"n": s["n"], "label": s["label"], "offset": s["offset"]}))
                    .collect();
                if !hits.is_empty() {
                    let mut l = ctx.link_use_case(&u.id, lang);
                    l["steps"] = json!(hits);
                    applied.push(l);
                }
            }
            let adr = ctx.adr_file(&r.adr);
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("rule"));
            extra.insert("id".into(), json!(r.id));
            extra.insert(
                "questions".into(),
                json!(faq_citing(reg, lang, |q| q.rules.contains(&r.id))),
            );
            extra.insert("status".into(), json!(r.status));
            extra.insert(
                "status_label".into(),
                json!(status_label(reg, lang, &r.status)),
            );
            extra.insert(
                "table".into(),
                json!([
                    {"key": "trigger", "label": ui("trigger"), "text": t.trigger},
                    {"key": "conditions", "label": ui("conditions"), "text": t.conditions},
                    {"key": "authority", "label": ui("authority"), "text": t.authority},
                    {"key": "deadline", "label": ui("deadline"), "text": t.deadline},
                    {"key": "result", "label": ui("rule_result"), "text": t.result},
                    {"key": "exceptions", "label": ui("exceptions"), "text": t.exceptions},
                ]),
            );
            extra.insert("engine_rules".into(), json!(r.engine_rules));
            extra.insert(
                "source".into(),
                json!({"path": r.source, "url": ctx.gh(&r.source)}),
            );
            extra.insert(
                "tests".into(),
                json!(r
                    .tests
                    .iter()
                    .map(|t| json!({"path": t, "url": ctx.gh(t)}))
                    .collect::<Vec<_>>()),
            );
            extra.insert("adr".into(), json!({"id": r.adr, "path": adr.clone().unwrap_or_default(), "url": adr.map(|a| ctx.gh(&a)).unwrap_or_default()}));
            rule_examples::extend(ctx, r, lang, &mut extra);
            rule_detail::extend(ctx, r, lang, &mut extra);
            // The rule plays where it decided; its own diagram stands above either way.
            let all: Vec<String> = reg.use_cases.iter().map(|u| u.id.clone()).collect();
            let cases = catalog::playing(ctx, &all, lang, |e| topics::covers(&r.engine_rules, e));
            if !cases.is_empty() {
                extra.insert("graphs".into(), json!(cases::graphs(&cases)));
                extra.insert("cases".into(), json!(cases));
            }
            extra.insert("applied".into(), json!(applied));
            extra.insert(
                "features".into(),
                json!(rule_features(&r.id)
                    .iter()
                    .map(|f| ctx.link_feature(f, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "audiences".into(),
                json!(rule_audiences(&r.id)
                    .iter()
                    .map(|a| ctx.link_audience(a, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "use_cases".into(),
                json!(rule_use_cases(&r.id)
                    .iter()
                    .map(|u| ctx.link_use_case(u, lang))
                    .collect::<Vec<_>>()),
            );
            let detail = rule_detail::card(ctx, r, lang, extra.get("enforced"));
            items.push(json!({"title": t.title, "description": t.description, "path": path,
                              "status": r.status, "status_label": status_label(reg, lang, &r.status),
                              "detail": detail}));
            pages.push(Page {
                kind: Kind::Rule,
                lang: lang.into(),
                path,
                alt: route(
                    Kind::Rule,
                    other(lang),
                    Some(slug(other(lang), &r.slug_cs, &r.slug_en)),
                ),
                title: t.title.clone(),
                description: t.description.clone(),
                template: "gf/rule.html",
                weight: Some(w as i64 + 1),
                crumbs: vec![home.clone(), crumb_section(reg, lang, Kind::Rules, "rules")],
                social: social("rule", &r.id, lang, t.title.clone()),
                extra,
                masthead: None,
                body: String::new(),
            });
        }
        pages.push(list_page(
            reg,
            lang,
            Kind::Rules,
            "rules",
            items,
            home.clone(),
        ));

        // Architecture.
        let mut items = Vec::new();
        for (w, a) in reg.arch.iter().enumerate() {
            let t = a.get(lang);
            let path = route(
                Kind::ArchPage,
                lang,
                Some(slug(lang, &a.slug_cs, &a.slug_en)),
            );
            let adr = ctx.adr_file(&a.adr);
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("architecture"));
            extra.insert("id".into(), json!(a.id));
            extra.insert("status".into(), json!(a.status));
            extra.insert(
                "status_label".into(),
                json!(status_label(reg, lang, &a.status)),
            );
            extra.insert("question".into(), json!(t.question));
            extra.insert(
                "sources".into(),
                json!(a
                    .sources
                    .iter()
                    .map(|s| json!({"path": s, "url": ctx.gh(s)}))
                    .collect::<Vec<_>>()),
            );
            extra.insert("adr".into(), json!({"id": a.adr, "path": adr.clone().unwrap_or_default(), "url": adr.map(|x| ctx.gh(&x)).unwrap_or_default()}));
            let (arch_rules, arch_features) = arch_relations(reg, a);
            extra.insert(
                "arch_rules".into(),
                json!(arch_rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "arch_features".into(),
                json!(arch_features
                    .iter()
                    .map(|f| ctx.link_feature(f, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "arch_more".into(),
                json!(reg
                    .arch
                    .iter()
                    .filter(|b| b.id != a.id)
                    .map(|b| json!({"title": b.get(lang).question, "description": b.get(lang).title,
                                    "path": route(Kind::ArchPage, lang, Some(slug(lang, &b.slug_cs, &b.slug_en)))}))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "graph_src".into(),
                json!(topology::src(&format!("arch-{}", a.id), lang)),
            );
            let taught = a.taught(lang);
            if !taught.is_empty() {
                extra.insert("taught".into(), json!(taught));
            }
            extra.insert(
                "graph_alt".into(),
                json!(format!("{}: {}", ui("graph_alt"), t.title)),
            );
            items.push(json!({"title": t.title, "description": t.description, "path": path,
                              "status": a.status, "status_label": status_label(reg, lang, &a.status)}));
            pages.push(Page {
                kind: Kind::ArchPage,
                lang: lang.into(),
                path,
                alt: route(
                    Kind::ArchPage,
                    other(lang),
                    Some(slug(other(lang), &a.slug_cs, &a.slug_en)),
                ),
                title: t.title.clone(),
                description: t.description.clone(),
                template: "gf/architecture.html",
                weight: Some(w as i64 + 1),
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::Architecture, "architecture"),
                ],
                social: social("architecture", &a.id, lang, t.title.clone()),
                extra,
                masthead: None,
                body: t.body.trim().to_string() + "\n",
            });
        }
        pages.push(list_page(
            reg,
            lang,
            Kind::Architecture,
            "architecture",
            items,
            home.clone(),
        ));

        // Academy: a localized learning path with lessons and linked engine-backed practice.
        let lesson_link = |l: &Lesson| link_lesson(l, lang);
        let lessons = &reg.academy.lesson;
        let items: Vec<Value> = lessons.iter().map(&lesson_link).collect();
        let mut index = list_page(reg, lang, Kind::Academy, "academy", items, home.clone());
        index.template = "gf/academy-index.html";
        index.extra.insert(
            "total_minutes".into(),
            json!(lessons.iter().map(|l| l.minutes).sum::<u32>()),
        );
        pages.push(index);
        for (i, lesson) in lessons.iter().enumerate() {
            let t = lesson.get(lang);
            let mut extra = Map::new();
            extra.insert("kind".into(), json!("academy-lesson"));
            extra.insert("id".into(), json!(lesson.id));
            extra.insert("minutes".into(), json!(lesson.minutes));
            extra.insert("prompt".into(), json!(t.prompt));
            // The question's answers, and the recorded step that decides it.
            let proof = reg
                .use_cases
                .iter()
                .find(|u| u.id == lesson.proof.use_case)
                .expect("checked");
            let n = lessons::deciding_step(&lesson.proof, &ctx.sims[&proof.scenario].trace.events)
                .expect("checked");
            let link = ctx.link_use_case(&proof.id, lang);
            let step = steps(ctx, &proof.scenario, lang).swap_remove(n - 1);
            extra.insert(
                "choices".into(),
                json!(lesson
                    .choice
                    .iter()
                    .map(|c| json!({"text": c.get(lang).text, "why": c.get(lang).why, "right": c.right}))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "proof".into(),
                json!({"title": link["title"], "path": format!("{}?step={n}#s{n}", link["sim"].as_str().unwrap_or_default()),
                       "offset": step["offset"], "label": step["label"],
                       "steps": steps(ctx, &proof.scenario, lang),
                       "run": format!("sim/{}.json", proof.scenario),
                       "alt": format!("{}: {}", reg.ui(lang, "timeline"), link["title"].as_str().unwrap_or_default())}),
            );
            // Each rehearsed situation is played on the page itself, from its own engine run.
            let mut cases: Vec<Value> = Vec::new();
            for id in &lesson.use_cases {
                let scenario = ctx.use_case(id).expect("checked").scenario.clone();
                let mut case = cases::summary(&cases::project(ctx, &scenario, lang), lang);
                case["use_case"] = ctx.link_use_case(id, lang);
                cases.push(case);
            }
            extra.insert("graphs".into(), json!(cases::graphs(&cases)));
            extra.insert("cases".into(), json!(cases));
            extra.insert(
                "rules".into(),
                json!(lesson
                    .rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "features".into(),
                json!(lesson
                    .features
                    .iter()
                    .map(|f| ctx.link_feature(f, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "audiences".into(),
                json!(lesson
                    .audiences
                    .iter()
                    .map(|a| ctx.link_audience(a, lang))
                    .collect::<Vec<_>>()),
            );
            extra.insert(
                "connectors".into(),
                json!(lesson.connectors.iter().map(|id| {
                    let c = reg.connectors.iter().find(|c| &c.id == id).expect("checked");
                    let t = c.get(lang);
                    json!({"id": c.id, "title": t.title, "description": t.description, "path": c.path(lang)})
                }).collect::<Vec<_>>()),
            );
            extra.insert(
                "lessons".into(),
                json!(lessons
                    .iter()
                    .filter(|l| l.id != lesson.id)
                    .map(&lesson_link)
                    .collect::<Vec<_>>()),
            );
            if let Some(p) = i.checked_sub(1).and_then(|j| lessons.get(j)) {
                extra.insert("previous".into(), lesson_link(p));
            }
            if let Some(n) = lessons.get(i + 1) {
                extra.insert("next".into(), lesson_link(n));
            }
            pages.push(Page {
                kind: Kind::AcademyLesson,
                lang: lang.into(),
                path: route(
                    Kind::AcademyLesson,
                    lang,
                    Some(slug(lang, &lesson.slug_cs, &lesson.slug_en)),
                ),
                alt: route(
                    Kind::AcademyLesson,
                    other(lang),
                    Some(slug(other(lang), &lesson.slug_cs, &lesson.slug_en)),
                ),
                title: t.title.clone(),
                description: t.description.clone(),
                template: "gf/academy.html",
                weight: Some(i as i64 + 1),
                crumbs: vec![
                    home.clone(),
                    crumb_section(reg, lang, Kind::Academy, "academy"),
                ],
                social: social("lesson", &lesson.id, lang, t.title.clone()),
                extra,
                masthead: None,
                body: t.body.trim().to_string() + "\n",
            });
        }

        // FAQ.
        let qa: Vec<Value> = reg
            .site
            .faq
            .iter()
            .map(|f| {
                let links: Vec<Value> = f
                    .rules
                    .iter()
                    .map(|r| ctx.link_rule(r, lang))
                    .chain(f.features.iter().map(|x| ctx.link_feature(x, lang)))
                    .collect();
                json!({"id": f.id, "q": f.get(lang).q, "a": articles::sourced(&reg.articles, &f.get(lang).a).0,
                       "links": links})
            })
            .collect();
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("faq"));
        extra.insert("faq".into(), json!(qa));
        let about = reg.about.about.get(lang);
        extra.insert(
            "more".into(),
            json!([{"title": about.title, "description": about.description,
                    "path": route(Kind::About, lang, None)}]),
        );
        pages.push(Page {
            kind: Kind::Faq,
            lang: lang.into(),
            path: route(Kind::Faq, lang, None),
            alt: route(Kind::Faq, other(lang), None),
            title: sec("faq"),
            description: sec("faq_desc"),
            template: "gf/faq.html",
            weight: Some(9),
            crumbs: vec![home.clone()],
            social: social("page", "faq", lang, sec("faq")),
            extra,
            masthead: None,
            body: String::new(),
        });
    }
    count_listed(&mut pages);
    pages
}

/// The simulate card's count on each home page: the pages one level below the section's path in
/// that language, so the card says exactly what the section lists.
fn count_listed(pages: &mut [Page]) {
    let below = |lang: &str, parent: &str| {
        pages
            .iter()
            .filter(|p| p.lang == lang)
            .filter_map(|p| p.path.strip_prefix(parent))
            .filter(|rest| {
                let rest = rest.trim_end_matches('/');
                !rest.is_empty() && !rest.contains('/')
            })
            .count()
    };
    let homes: Vec<(usize, String, usize)> = (pages.iter().enumerate())
        .filter(|(_, p)| p.kind == Kind::Home)
        .map(|(i, p)| {
            let path = route(Kind::Simulate, &p.lang, None);
            let n = below(&p.lang, &path);
            (i, path, n)
        })
        .collect();
    for (i, path, n) in homes {
        if let Some(Value::Array(sections)) = pages[i].extra.get_mut("sections") {
            for s in sections.iter_mut().filter(|s| s["path"] == json!(path)) {
                s["count"] = json!(n);
            }
        }
    }
}

/// Links each term at its first use on every technical page, then adds the glossary, where each
/// term names the pages that use it.
fn link_terms(ctx: &mut Ctx, pages: &mut Vec<Page>) {
    let reg = ctx.reg;
    for lang in LANGS {
        let home = route(Kind::Glossary, lang, None);
        let mut uses: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for page in pages.iter_mut().filter(|p| p.lang == lang) {
            // The fields each template prints as Markdown, in the order a reader meets them.
            let (fields, body): (&[&str], bool) = match page.kind {
                Kind::How => (&["/intro"], false),
                Kind::Rule => (&["/table/*/text"], false),
                Kind::Feature => (&["/limits"], true),
                Kind::ArchPage => (&[], true),
                Kind::UseCase => (&["/inputs/*", "/outcome"], false),
                Kind::Faq => (&["/faq/*/a"], false),
                _ => (&[], false),
            };
            let long: &[&str] = if page.extra.contains_key("article") {
                &["/article/sections/*/body", "/article/questions/*/a"]
            } else {
                &[]
            };
            let mut linker = glossary::Linker::new(&reg.terms, lang, &reg.site.base_url, &home);
            if body {
                page.body = linker.link(&page.body);
            }
            for field in fields.iter().chain(long) {
                let mut parts = field.trim_start_matches('/').split('/');
                if let Some(value) = parts.next().and_then(|k| page.extra.get_mut(k)) {
                    linker.link_value(value, &parts.collect::<Vec<_>>());
                }
            }
            for id in linker.used {
                uses.entry(id.to_string())
                    .or_default()
                    .push(json!({"title": page.title, "path": page.path}));
            }
        }
        let used = uses.keys().cloned().collect();
        for p in glossary::unused(&reg.terms, lang, &used) {
            ctx.problem(p);
        }
        let mut groups: Vec<&str> = Vec::new();
        for t in &reg.terms {
            if !groups.contains(&t.group.as_str()) {
                groups.push(&t.group);
            }
        }
        let groups: Vec<Value> = groups
            .iter()
            .map(|g| {
                let terms: Vec<Value> = reg
                    .terms
                    .iter()
                    .filter(|t| t.group == *g)
                    .map(|t| {
                        json!({"id": t.id, "name": t.get(lang).name, "other": t.get(other(lang)).name,
                               "definition": t.get(lang).definition,
                               "uses": uses.get(&t.id).cloned().unwrap_or_default()})
                    })
                    .collect();
                json!({"id": g, "title": reg.ui(lang, &format!("glossary_{g}")), "terms": terms})
            })
            .collect();
        let sections = reg.site.sections.get(lang);
        let section = |key: &str| sections.get(key).cloned().unwrap_or_default();
        let mut extra = Map::new();
        extra.insert("kind".into(), json!("glossary"));
        extra.insert("groups".into(), json!(groups));
        pages.push(Page {
            kind: Kind::Glossary,
            lang: lang.into(),
            path: home,
            alt: route(Kind::Glossary, other(lang), None),
            title: section("glossary"),
            description: section("glossary_desc"),
            template: "gf/glossary.html",
            weight: Some(10),
            crumbs: vec![
                crumb_home(reg, lang),
                crumb_section(reg, lang, Kind::Faq, "faq"),
            ],
            social: social("page", "glossary", lang, section("glossary")),
            extra,
            masthead: None,
            body: String::new(),
        });
    }
}

/// The node kinds of the plan for engineers: each kind's id, leading to its card, and the
/// outcomes its node can report (rule project.tables-are-one-component).
fn kinds_table(nodes: &[Value], ui: impl Fn(&str) -> String) -> Value {
    let mut t = Table::new("kinds", ui("node_kinds"))
        .column("node", ui("node"), Column::Code)
        .column("outcomes", ui("outcomes"), Column::Code);
    for n in nodes {
        let kind = n["kind"].as_str().unwrap_or_default();
        let outcomes: Vec<&str> = n["outcomes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        t.row(
            vec![
                TableCell::link(kind, format!("#kind-{kind}")),
                TableCell::text(outcomes.join(", ")),
            ],
            None,
        );
    }
    t.json()
}

/// "What happens when ...": every situation the engine plays on one plan, with how it ended,
/// what decided it, when, and who was told (`cases::summary`).
fn compare_table(cases: &[Value], ui: impl Fn(&str) -> String) -> Value {
    let mut t = Table::new("compare", ui("how_table"))
        .column("case", ui("how_case_pick"), Column::Link)
        .column("end", ui("how_col_end"), Column::Text)
        .column("decided", ui("how_col_decided"), Column::Text)
        .column("when", ui("how_col_when"), Column::Code)
        .column("left", ui("how_col_left"), Column::Text);
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    for c in cases {
        let title = text(&c["title"]);
        let name = match c["story"]["path"].as_str() {
            Some(path) => TableCell::link(title, path),
            None => TableCell::text(title),
        };
        let told: Vec<String> = c["released"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                let who = r["recipient_labels"].as_array().into_iter().flatten();
                who.filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
            })
            .collect();
        let left = if told.is_empty() {
            ui("how_nothing")
        } else {
            told.join("; ")
        };
        t.row(
            vec![
                name,
                TableCell::text(text(&c["end_label"])),
                TableCell::text(text(&c["decided"]["label"])),
                TableCell::text(text(&c["decided"]["offset"])),
                TableCell::text(left),
            ],
            Some(("compare-row", text(&c["id"]))),
        );
    }
    t.json()
}

/// A use case's decision table: the normal course, then every exception, each with the end the
/// engine reached in its own run (`rows`: label, condition, result, ends).
fn decision_table(rows: &[Value], ui: impl Fn(&str) -> String) -> Value {
    let mut t = Table::new("decisions", ui("view_decisions"))
        .column("case", ui("decision_case"), Column::Text)
        .column("condition", ui("condition"), Column::Text)
        .column("result", ui("result"), Column::Text)
        .column("end", ui("view_decisions_end"), Column::Text);
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    for r in rows {
        let ends: Vec<&str> = r[3]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        t.row(
            vec![
                TableCell::text(text(&r[0])),
                TableCell::text(text(&r[1])),
                TableCell::text(text(&r[2])),
                TableCell::text(ends.join(" / ")).data("engine-end", ""),
            ],
            Some(("row", String::new())),
        );
    }
    t.json()
}

fn list_page(
    reg: &Registry,
    lang: &str,
    kind: Kind,
    key: &str,
    items: Vec<Value>,
    home: (String, String),
) -> Page {
    let sec = reg.site.sections.get(lang);
    let title = sec.get(key).cloned().unwrap_or_default();
    let mut extra = Map::new();
    extra.insert("kind".into(), json!(format!("list-{key}")));
    extra.insert("items".into(), json!(items));
    if kind == Kind::Architecture {
        let p = reg.about.paper.get(lang);
        extra.insert(
            "more".into(),
            json!([{"title": p.title, "description": p.description,
                    "path": route(Kind::Paper, lang, None)}]),
        );
        extra.insert("more_title".into(), json!(reg.ui(lang, "paper_more")));
    }
    if kind == Kind::Rules {
        // The rules bind the engine, not the person who runs it (I0053).
        let limit = reg
            .site
            .faq
            .iter()
            .find(|q| q.id == "operator")
            .expect("checked");
        extra.insert(
            "more".into(),
            json!([{"title": limit.get(lang).q, "description": limit.get(lang).a,
                    "path": format!("{}#{}", route(Kind::Faq, lang, None), limit.id)}]),
        );
        extra.insert("more_title".into(), json!(reg.ui(lang, "rules_more")));
    }
    Page {
        kind,
        lang: lang.into(),
        path: route(kind, lang, None),
        alt: route(kind, other(lang), None),
        title: title.clone(),
        description: sec.get(&format!("{key}_desc")).cloned().unwrap_or_default(),
        template: "gf/list.html",
        weight: None,
        crumbs: vec![home],
        social: social("page", key, lang, title),
        extra,
        masthead: None,
        body: String::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// Checks

/// What is wrong with the sources of an answer: an answer about the law that links none, and a link
/// `registry/articles/outside.toml` does not declare.
fn source_problems(q: &Faq, all: &articles::Articles) -> Vec<String> {
    let mut out = Vec::new();
    for lang in LANGS {
        let (_, found, unknown) = articles::sourced(all, &q.get(lang).a);
        if q.legal && found == 0 {
            out.push(format!(
                "faq '{}' ({lang}): speaks of the law and links no source",
                q.id
            ));
        }
        let wrong = |to| format!("faq '{}' ({lang}): links unknown '{to}'", q.id);
        out.extend(unknown.into_iter().map(wrong));
    }
    out
}

/// The photographs of registry/images/manifest.toml; none without one.
fn photographs(root: &Path) -> Value {
    std::fs::read_to_string(root.join("registry/images/manifest.toml"))
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
        .and_then(|v| serde_json::to_value(v).ok())
        .unwrap_or(Value::Null)
}

/// The social crop of every ready photograph, by asset id: the file under site/static a card lays
/// on its right half.
fn social_photos(manifest: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for a in manifest["asset"].as_array().into_iter().flatten() {
        if a["status"] != "ready" {
            continue;
        }
        let social = a["variant"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|v| v["slot"] == "social");
        if let (Some(id), Some(path)) = (
            a["asset_id"].as_str(),
            social.and_then(|v| v["path"].as_str()),
        ) {
            out.insert(
                id.to_string(),
                path.trim_start_matches("site/static/").to_string(),
            );
        }
    }
    out
}

/// Whether a photograph is ready to show: `None` when it is, or why not. Without a manifest nothing
/// is ready.
fn images_ready(manifest: Value) -> impl Fn(&str) -> Option<String> {
    move |id: &str| {
        let all = manifest["asset"].as_array().cloned().unwrap_or_default();
        match all.iter().find(|a| a["asset_id"] == id) {
            None => Some("not in registry/images/manifest.toml".into()),
            Some(a) if a["status"] != "ready" => {
                Some(format!("status {} is not ready", a["status"]))
            }
            Some(_) => None,
        }
    }
}

fn check_registry(ctx: &mut Ctx) {
    let reg = ctx.reg;
    let mut probs = Vec::new();
    let mut ids = BTreeSet::new();
    let mut slugs = BTreeSet::new();
    let all: Vec<(&str, &str, &str, &str)> = reg
        .audiences
        .iter()
        .map(|x| {
            (
                "audience",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        })
        .chain(reg.use_cases.iter().map(|x| {
            (
                "use_case",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .chain(reg.features.iter().map(|x| {
            (
                "feature",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .chain(reg.rules.iter().map(|x| {
            (
                "rule",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .chain(reg.connectors.iter().map(|x| {
            (
                "connector",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .chain(reg.academy.lesson.iter().map(|x| {
            (
                "lesson",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .chain(reg.arch.iter().map(|x| {
            (
                "architecture",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .chain(reg.proofs.iter().map(|x| {
            (
                "proof",
                x.id.as_str(),
                x.slug_cs.as_str(),
                x.slug_en.as_str(),
            )
        }))
        .collect();
    for (kind, id, cs, en) in &all {
        if !ids.insert((*kind, *id)) {
            probs.push(format!("duplicate {kind} id '{id}'"));
        }
        for (lang, s) in [("cs", cs), ("en", en)] {
            if !slugs.insert((*kind, lang, *s)) {
                probs.push(format!("duplicate {kind} slug '{s}'"));
            }
            if s.is_empty()
                || !s
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                probs.push(format!(
                    "{kind} '{id}': slug '{s}' is not lowercase ASCII with hyphens"
                ));
            }
        }
    }
    let has = |k: &str, id: &str| ids.contains(&(k, id));
    if reg.academy.schema != "grand-finale.academy/v1" {
        probs.push(format!(
            "academy: unsupported schema '{}'",
            reg.academy.schema
        ));
    }
    if reg.academy.lesson.is_empty() {
        probs.push("academy: at least one lesson is required".into());
    }
    for lesson in &reg.academy.lesson {
        if lesson.minutes == 0 || lesson.use_cases.is_empty() {
            probs.push(format!(
                "lesson '{}': positive duration and a practice scenario required",
                lesson.id
            ));
        }
        for (kind, targets) in [
            ("use_case", &lesson.use_cases),
            ("rule", &lesson.rules),
            ("feature", &lesson.features),
            ("audience", &lesson.audiences),
            ("connector", &lesson.connectors),
        ] {
            for id in targets {
                if !has(kind, id) {
                    probs.push(format!("lesson '{}': unknown {kind} '{id}'", lesson.id));
                }
            }
        }
        let events = reg
            .use_cases
            .iter()
            .find(|u| u.id == lesson.proof.use_case)
            .and_then(|u| ctx.sims.get(&u.scenario))
            .map(|s| s.trace.events.as_slice());
        for p in lessons::problems(&lesson.choice, &lesson.proof, events) {
            probs.push(format!("lesson '{}': {p}", lesson.id));
        }
        for lang in LANGS {
            let t = lesson.get(lang);
            if [&t.title, &t.description, &t.body, &t.prompt]
                .iter()
                .any(|text| text.trim().is_empty())
            {
                probs.push(format!(
                    "lesson '{}' ({lang}): incomplete translation",
                    lesson.id
                ));
            }
        }
    }
    if !reg.site.faq.iter().any(|q| q.id == "operator") {
        probs.push(
            "registry/site.toml: the rules index links the question 'operator', and there is none"
                .into(),
        );
    }
    for p in &reg.site.promise {
        probs.extend(promise_problems(p, |kind, id| has(kind, id)));
    }
    {
        let use_cases: Vec<&str> = reg.use_cases.iter().map(|u| u.id.as_str()).collect();
        let audiences: Vec<&str> = reg.audiences.iter().map(|a| a.id.as_str()).collect();
        let faq: Vec<&str> = reg.site.faq.iter().map(|q| q.id.as_str()).collect();
        let sims = &ctx.sims;
        let plan_of = |u: &str| {
            reg.use_cases
                .iter()
                .find(|x| x.id == u)
                .and_then(|x| sims.get(&x.scenario))
                .map(|s| s.plan.id.clone())
        };
        let answer = |q: &str, lang: &str| {
            reg.site.faq.iter().find(|x| x.id == q).map(|x| {
                if lang == "cs" {
                    x.cs.a.clone()
                } else {
                    x.en.a.clone()
                }
            })
        };
        let known = home::Known {
            use_cases: &use_cases,
            audiences: &audiences,
            faq: &faq,
            plan_of: &plan_of,
            answer: &answer,
        };
        let s = &reg.site;
        probs.extend(home::problems(
            &s.demo, &s.need, &s.control, &s.trust, &known,
        ));
    }
    for q in &reg.site.faq {
        if q.rules.is_empty() && q.features.is_empty() {
            probs.push(format!(
                "faq '{}': cites no rule or feature, so its answer leads nowhere",
                q.id
            ));
        }
        for r in &q.rules {
            if !has("rule", r) {
                probs.push(format!("faq '{}': unknown rule '{r}'", q.id));
            }
        }
        for f in &q.features {
            if !has("feature", f) {
                probs.push(format!("faq '{}': unknown feature '{f}'", q.id));
            }
        }
    }
    for q in &reg.site.faq {
        probs.extend(source_problems(q, &reg.articles));
    }
    for a in &reg.audiences {
        let shares = |b: &Audience| {
            let ucs: Vec<&String> = std::iter::once(&a.use_case).chain(&a.also).collect();
            std::iter::once(&b.use_case)
                .chain(&b.also)
                .any(|u| ucs.contains(&u))
                || b.rules.iter().any(|r| a.rules.contains(r))
                || b.features.iter().any(|f| a.features.contains(f))
        };
        if !reg.audiences.iter().any(|b| b.id != a.id && shares(b)) {
            probs.push(format!(
                "audience '{}': shares no use case, rule or feature with any other audience, so its page links to no similar situation",
                a.id
            ));
        }
        if a.rules.len() < 2 || a.features.is_empty() {
            probs.push(format!(
                "audience '{}': wants at least 2 rules and 1 feature",
                a.id
            ));
        }
        probs.extend(story_problems(a));
        probs.extend(limit_problems(a));
        probs.extend(view_problems(a));
        for u in std::iter::once(&a.use_case).chain(&a.also) {
            if !has("use_case", u) {
                probs.push(format!("audience '{}': unknown use case '{u}'", a.id));
            }
        }
        for r in &a.rules {
            if !has("rule", r) {
                probs.push(format!("audience '{}': unknown rule '{r}'", a.id));
            }
        }
        for f in &a.features {
            if !has("feature", f) {
                probs.push(format!("audience '{}': unknown feature '{f}'", a.id));
            }
        }
        for l in LANGS {
            let n = a.get(l).steps.len();
            if !(3..=4).contains(&n) {
                probs.push(format!("audience '{}' ({l}): {n} steps, want 3 to 4", a.id));
            }
        }
    }
    for u in &reg.use_cases {
        let told: Vec<&stories::Story> =
            (reg.stories.iter().filter(|s| s.use_case == u.id)).collect();
        match (told.as_slice(), ctx.sims.get(&u.scenario)) {
            ([one], Some(sim)) => {
                let truth = stories::Truth::of(&sim.plan, &sim.scenario_json, &sim.trace.events);
                let said = LANGS.map(|l| stories::problems(&one.told(l), &truth));
                probs.extend(said.concat());
                // An audience tells its own story of the same run.
                for a in reg.audiences.iter().filter(|a| a.use_case == u.id) {
                    let said = LANGS.map(|l| stories::problems(&a.told(l), &truth));
                    probs.extend(said.concat());
                }
            }
            (all, _) => probs.push(format!(
                "registry/stories.toml: {} has {} stories, not one",
                u.id,
                all.len()
            )),
        }
    }
    // The defensive family (ADR 0019): codes, texts in both languages, semantics 2, a refused run
    // that ends without an effect, no publication outside its purpose, a photograph that is ready.
    let family: Vec<_> = reg
        .use_cases
        .iter()
        .filter_map(|u| {
            u.defense.as_ref().map(|d| {
                (
                    u.id.as_str(),
                    u.scenario.as_str(),
                    d,
                    [u.cs.defense.as_ref(), u.en.defense.as_ref()],
                )
            })
        })
        .collect();
    let photos = images_ready(photographs(ctx.root));
    probs.extend(defense::problems(&family, &ctx.sims, &|id| photos(id)));
    for u in &reg.use_cases {
        if u.defense.is_none() && (u.cs.defense.is_some() || u.en.defense.is_some()) {
            probs.push(format!(
                "use case '{}': defense text without a defense block",
                u.id
            ));
        }
    }
    for s in &reg.stories {
        if !reg.use_cases.iter().any(|u| u.id == s.use_case) {
            probs.push(format!(
                "registry/stories.toml: no use case '{}'",
                s.use_case
            ));
        }
    }
    for u in &reg.use_cases {
        for r in &u.rules {
            if !has("rule", r) {
                probs.push(format!("use case '{}': unknown rule '{r}'", u.id));
            }
        }
        for f in &u.features {
            if !has("feature", f) {
                probs.push(format!("use case '{}': unknown feature '{f}'", u.id));
            }
        }
        if !ctx.exists(&format!("fixtures/scenarios/{}.scenario.json", u.scenario)) {
            probs.push(format!(
                "use case '{}': no fixture scenario '{}'",
                u.id, u.scenario
            ));
        }
    }
    for f in &reg.features {
        for r in &f.rules {
            if !has("rule", r) {
                probs.push(format!("feature '{}': unknown rule '{r}'", f.id));
            }
        }
    }
    // The five labels of project.honest-status (`verified` reads "operationally verified").
    let statuses = [
        "proposed",
        "illustrated",
        "simulated",
        "implemented",
        "verified",
    ];
    for (k, id, st) in reg
        .features
        .iter()
        .map(|x| ("feature", &x.id, &x.status))
        .chain(reg.rules.iter().map(|x| ("rule", &x.id, &x.status)))
        .chain(reg.arch.iter().map(|x| ("architecture", &x.id, &x.status)))
    {
        if !statuses.contains(&st.as_str()) {
            probs.push(format!(
                "{k} '{id}': status '{st}' is not one of {statuses:?}"
            ));
        }
    }
    // Sources, tests and ADRs exist.
    let engine_src = [
        "crates/gf-engine/src/eval.rs",
        "crates/gf-engine/src/policy.rs",
    ]
    .iter()
    .filter_map(|p| std::fs::read_to_string(ctx.root.join(p)).ok())
    .collect::<String>();
    for r in &reg.rules {
        for p in std::iter::once(&r.source).chain(&r.tests) {
            if !ctx.exists(p) {
                probs.push(format!("rule '{}': {p} does not exist", r.id));
            }
        }
        if ctx.adr_file(&r.adr).is_none() {
            probs.push(format!("rule '{}': no .ai/repo/adrs/{}-*.md", r.id, r.adr));
        } else if !ctx.adr_is_engine(&r.adr) {
            probs.push(format!(
                "rule '{}': ADR {} is not an engine decision",
                r.id, r.adr
            ));
        }
        for e in &r.engine_rules {
            let in_trace = ctx.sims.values().any(|s| {
                s.trace.events.iter().any(|ev| {
                    &ev.rule == e || (e.ends_with('.') && ev.rule.starts_with(e.as_str()))
                })
            });
            let in_source = engine_src.contains(&format!("\"{e}"))
                || engine_src.contains(&format!("\"{}", e.trim_end_matches('.')));
            if !in_trace && !in_source {
                probs.push(format!(
                    "rule '{}': engine rule '{e}' appears in no fixture trace and no engine source",
                    r.id
                ));
            }
        }
    }
    let mut shapes: BTreeMap<Vec<&str>, &str> = BTreeMap::new();
    for a in &reg.arch {
        let ids: BTreeSet<&str> = a.node.iter().map(|n| n.id.as_str()).collect();
        if a.node.len() < 3 || a.edge.len() < 2 {
            probs.push(format!(
                "architecture '{}': its graph needs at least 3 nodes and 2 edges, has {} and {}",
                a.id,
                a.node.len(),
                a.edge.len()
            ));
        }
        if ids.len() != a.node.len() {
            probs.push(format!("architecture '{}': duplicate node id", a.id));
        }
        for n in &a.node {
            for key in [
                format!("archkind_{}", n.kind),
                format!("archtext_{}", n.kind),
            ] {
                if LANGS
                    .iter()
                    .any(|l| reg.ui(l, &key).starts_with("[[missing"))
                {
                    probs.push(format!(
                        "architecture '{}': registry/site.toml has no {key}",
                        a.id
                    ));
                }
            }
            if !statuses.contains(&n.status.as_str()) {
                probs.push(format!(
                    "architecture '{}': node '{}' status '{}' is not one of {statuses:?}",
                    a.id, n.id, n.status
                ));
            }
            if n.source.is_empty() && n.status != "proposed" {
                probs.push(format!(
                    "architecture '{}': node '{}' is {} but names no source",
                    a.id, n.id, n.status
                ));
            }
            if !n.source.is_empty() && !ctx.exists(&n.source) {
                probs.push(format!(
                    "architecture '{}': node '{}': {} does not exist",
                    a.id, n.id, n.source
                ));
            }
            if !a.edge.iter().any(|e| e.from == n.id || e.to == n.id) {
                probs.push(format!(
                    "architecture '{}': node '{}' has no edge",
                    a.id, n.id
                ));
            }
        }
        for e in &a.edge {
            for end in [&e.from, &e.to] {
                if !ids.contains(end.as_str()) {
                    probs.push(format!(
                        "architecture '{}': edge {}->{} names unknown node '{end}'",
                        a.id, e.from, e.to
                    ));
                }
            }
        }
        if let Some(prev) = shapes.insert(ids.into_iter().collect(), &a.id) {
            probs.push(format!(
                "architecture '{}': the same graph as '{prev}'; each page draws its own",
                a.id
            ));
        }
        for p in &a.sources {
            if !ctx.exists(p) {
                probs.push(format!("architecture '{}': {p} does not exist", a.id));
            }
        }
        if ctx.adr_file(&a.adr).is_none() {
            probs.push(format!(
                "architecture '{}': no .ai/repo/adrs/{}-*.md",
                a.id, a.adr
            ));
        } else if !ctx.adr_is_engine(&a.adr) {
            probs.push(format!(
                "architecture '{}': ADR {} is not an engine decision",
                a.id, a.adr
            ));
        }
    }
    // No question is asked twice.
    let mut asked = BTreeSet::new();
    for f in &reg.site.faq {
        for key in [&f.id, &f.cs.q, &f.en.q] {
            if !asked.insert(key.as_str()) {
                probs.push(format!("faq '{}': '{key}' is used twice", f.id));
            }
        }
    }
    probs.extend(glossary::problems(&reg.terms));
    probs.extend(topics::problems(
        &reg.topics,
        &reg.rules.iter().map(|r| r.id.as_str()).collect(),
        &reg.features.iter().map(|f| f.id.as_str()).collect(),
    ));
    // Translations: the same keys in both languages.
    for (what, m) in [("ui", &reg.site.ui), ("sections", &reg.site.sections)] {
        let cs: BTreeSet<_> = m.cs.keys().collect();
        let en: BTreeSet<_> = m.en.keys().collect();
        for k in cs.symmetric_difference(&en) {
            probs.push(format!(
                "registry/site.toml: {what}.{k} is not translated into both languages"
            ));
        }
    }
    for p in probs {
        ctx.problem(p);
    }
}

fn check_pages(ctx: &mut Ctx, pages: &[Page], rendered: &BTreeMap<String, String>) {
    let mut probs = Vec::new();
    let paths: BTreeSet<&str> = pages.iter().map(|p| p.path.as_str()).collect();
    if paths.len() != pages.len() {
        probs.push("two pages share a route".to_string());
    }
    let mut titles = BTreeMap::new();
    let mut descs = BTreeMap::new();
    for p in pages {
        if !paths.contains(p.alt.as_str()) {
            probs.push(format!(
                "{}: language counterpart {} is not generated",
                p.path, p.alt
            ));
        }
        let n = chars(&p.description);
        if !(DESC_MIN..=DESC_MAX).contains(&n) {
            probs.push(format!(
                "{}: description is {n} characters, want {DESC_MIN}..{DESC_MAX}",
                p.path
            ));
        }
        if chars(&p.title) > TITLE_MAX {
            probs.push(format!(
                "{}: title is {} characters, want at most {TITLE_MAX}",
                p.path,
                chars(&p.title)
            ));
        }
        if let Some(prev) = titles.insert(p.title.clone(), p.path.clone()) {
            probs.push(format!(
                "{} and {prev}: the same title '{}'",
                p.path, p.title
            ));
        }
        if let Some(prev) = descs.insert(p.description.clone(), p.path.clone()) {
            probs.push(format!("{} and {prev}: the same description", p.path));
        }
    }
    // Every internal path a page names resolves to a generated page (anchors are checked on the
    // built HTML by the site's link gate).
    for (file, text) in rendered {
        for (i, _) in text.match_indices("path = \"") {
            let rest = &text[i + 8..];
            let target = &rest[..rest.find('"').unwrap_or(0)];
            let bare = target.split('#').next().unwrap_or("");
            let page_like = bare.is_empty() || bare.ends_with('/');
            if page_like && !paths.contains(bare) && !bare.starts_with("en/docs/") {
                probs.push(format!(
                    "{file}: link to '{target}' resolves to no generated page"
                ));
            }
        }
        if text.contains("[[missing ") {
            let k: Vec<&str> = text
                .match_indices("[[missing ")
                .map(|(i, _)| {
                    let r = &text[i + 10..];
                    &r[..r.find("]]").unwrap_or(0)]
                })
                .collect();
            probs.push(format!("{file}: missing translation keys {k:?}"));
        }
    }
    for p in probs {
        ctx.problem(p);
    }
}

/// Every audience motif of the registry, for the tests of the drawings.
#[cfg(test)]
pub fn motifs() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let file = load::<AudienceFile>(&root, "registry/audiences.toml").unwrap();
    file.audience.into_iter().map(|a| a.motif).collect()
}

// ---------------------------------------------------------------------------------------------
// Config: the Zola configuration with the translation strings, derived.

// Only page titles and routes go into the shell. The same localized pages also power the hubs.
// The use cases declare features and the connectors declare use cases. Project both
// directions once; the templates resolve each id against its localized title and route.
fn atlas_links(reg: &Registry, pages: &[Page]) -> BTreeMap<String, Value> {
    let ids = |ids: Vec<&str>| json!(ids);
    let mut atlas = BTreeMap::new();
    let mut case_features = Map::new();
    let mut case_connectors = Map::new();
    for case in &reg.use_cases {
        case_features.insert(case.id.clone(), json!(case.features));
        case_connectors.insert(
            case.id.clone(),
            ids(reg
                .connectors
                .iter()
                .filter(|c| c.use_cases.contains(&case.id))
                .map(|c| c.id.as_str())
                .collect()),
        );
    }
    let shares_case = |feature: &Feature, connector: &connectors::Connector| {
        reg.use_cases
            .iter()
            .any(|u| u.features.contains(&feature.id) && connector.use_cases.contains(&u.id))
    };
    let feature_connectors = reg
        .features
        .iter()
        .map(|f| {
            let targets = reg
                .connectors
                .iter()
                .filter(|c| shares_case(f, c))
                .map(|c| c.id.as_str())
                .collect();
            (f.id.clone(), ids(targets))
        })
        .collect();
    let connector_features = reg
        .connectors
        .iter()
        .map(|c| {
            let targets = reg
                .features
                .iter()
                .filter(|f| shares_case(f, c))
                .map(|f| f.id.as_str())
                .collect();
            (c.id.clone(), ids(targets))
        })
        .collect();
    atlas.insert("case_features".into(), Value::Object(case_features));
    atlas.insert("case_connectors".into(), Value::Object(case_connectors));
    atlas.insert(
        "feature_connectors".into(),
        Value::Object(feature_connectors),
    );
    atlas.insert(
        "connector_features".into(),
        Value::Object(connector_features),
    );
    for lang in LANGS {
        for (key, kinds) in [
            ("features", &[Kind::Feature][..]),
            (
                "connectors",
                &[Kind::DetectionConnector, Kind::ReleaseConnector][..],
            ),
        ] {
            let links = pages
                .iter()
                .filter(|p| p.lang == lang && kinds.contains(&p.kind))
                .map(|p| {
                    (
                        p.extra["id"].as_str().expect("atlas page id").to_string(),
                        json!({"title": p.title, "path": p.path}),
                    )
                })
                .collect();
            atlas.insert(format!("{lang}_{key}"), Value::Object(links));
        }
    }
    atlas
}

fn config(reg: &Registry, pages: &[Page]) -> String {
    let mut s = String::new();
    s.push_str("# Generated by `cargo xtask gen` from registry/site.toml; edit the registry, not this file.\n");
    s.push_str(
        "# Czech at /, English at /en/. scripts/site-build.mjs passes the Pages base URL.\n",
    );
    let base = reg.site.base_url.trim_end_matches('/');
    let esc = |v: &str| toml::Value::String(v.to_string()).to_string();
    s.push_str(&format!("base_url = {}\n", esc(base)));
    s.push_str(&format!("title = {}\n", esc(SITE_NAME)));
    s.push_str(&format!(
        "description = {}\n",
        esc(&reg.site.home.cs.description)
    ));
    s.push_str("default_language = \"cs\"\n");
    s.push_str("compile_sass = false\nminify_html = false\ngenerate_feeds = false\n");
    s.push_str("generate_sitemap = true\ngenerate_robots_txt = true\nbuild_search_index = true\n");
    s.push_str("ignored_static = [\"**/README.md\"]\n\n");
    s.push_str("[markdown]\ninsert_anchor_links = \"heading\"\ngithub_alerts = true\nrender_emoji = false\n");
    s.push_str(
        "external_links_no_referrer = true\nsmart_punctuation = false\nbottom_footnotes = true\n\n",
    );
    s.push_str("[markdown.highlighting]\ntheme = \"github-dark-default\"\nerror_on_missing_language = false\n\n");
    s.push_str("[search]\nindex_format = \"fuse_json\"\ninclude_title = true\ninclude_description = true\n");
    s.push_str("include_path = true\ninclude_content = true\ntruncate_content_length = 400\n\n");
    s.push_str("[link_checker]\ninternal_level = \"error\"\nexternal_level = \"warn\"\n\n");
    s.push_str(&format!(
        "[extra]\nrepo_url = {}\nbranch = \"main\"\nsite_name = {}\n\n",
        esc(&reg.site.repo),
        esc(SITE_NAME)
    ));
    // The kind of API document a page of each kind has.
    s.push_str("[extra.api]\n");
    for (page, kind) in api::page_kinds(reg, pages).expect("checked by api::fill") {
        s.push_str(&format!("{page} = {}\n", esc(&kind)));
    }
    s.push('\n');
    for (name, links) in atlas_links(reg, pages) {
        s.push_str(&format!("[extra.atlas.{name}]\n"));
        let entries = toml::Value::try_from(links).expect("atlas links are TOML");
        for (key, value) in entries.as_table().expect("atlas links are a table") {
            s.push_str(&format!("{key} = {value}\n"));
        }
        s.push('\n');
    }
    let nav = |lang: &str| -> Vec<(String, String)> {
        let sec = reg.site.sections.get(lang);
        let mut v = vec![("how".to_string(), reg.site.how.get(lang).title.clone())];
        for k in [
            "audiences",
            "use_cases",
            "academy",
            "features",
            "connectors",
            "rules",
            "simulate",
            "architecture",
            "faq",
        ] {
            v.push((k.to_string(), sec.get(k).cloned().unwrap_or_default()));
        }
        v.push(("about".into(), reg.about.about.get(lang).title.clone()));
        v.push(("api".into(), reg.tools.page.get(lang).nav.clone()));
        v
    };
    let paths = |lang: &str| -> Vec<(String, String)> {
        [
            ("home", Kind::Home),
            ("how", Kind::How),
            ("audiences", Kind::Audiences),
            ("academy", Kind::Academy),
            ("use_cases", Kind::UseCases),
            ("features", Kind::Features),
            ("connectors", Kind::Connectors),
            ("connectors_detection", Kind::DetectionConnectors),
            ("connectors_release", Kind::ReleaseConnectors),
            ("rules", Kind::Rules),
            ("simulate", Kind::Simulate),
            ("architecture", Kind::Architecture),
            ("faq", Kind::Faq),
            ("about", Kind::About),
            ("glossary", Kind::Glossary),
            ("topics", Kind::Topics),
            ("proofs", Kind::Proofs),
            ("verification", Kind::Verification),
            ("api", Kind::Api),
        ]
        .iter()
        .map(|(k, kind)| (format!("path_{k}"), route(*kind, lang, None)))
        .collect()
    };
    for lang in LANGS {
        if lang == "cs" {
            s.push_str("[translations]\n");
        } else {
            s.push_str("[languages.en]\n");
            s.push_str(&format!("title = {}\n", esc(SITE_NAME)));
            s.push_str(&format!(
                "description = {}\n",
                esc(&reg.site.home.en.description)
            ));
            s.push_str("generate_feeds = false\nbuild_search_index = true\n\n");
            s.push_str(
                "[languages.en.search]\nindex_format = \"fuse_json\"\ninclude_title = true\n",
            );
            s.push_str("include_description = true\ninclude_path = true\ninclude_content = true\n");
            s.push_str("truncate_content_length = 400\n\n");
            s.push_str("[languages.en.translations]\n");
        }
        let mut all: BTreeMap<String, String> = reg.site.ui.get(lang).clone();
        for (k, v) in reg.site.sections.get(lang) {
            all.insert(format!("section_{k}"), v.clone());
        }
        for (k, v) in nav(lang) {
            all.insert(format!("nav_{k}"), v);
        }
        for (k, v) in paths(lang) {
            all.insert(k, v);
        }
        // The guide's kinds are a navigation group of their own, in their order.
        let guide = reg.catalog.nav(lang);
        for (k, name, path, icon) in &guide {
            all.insert(format!("nav_{k}"), name.clone());
            all.insert(format!("path_{k}"), path.clone());
            all.insert(format!("icon_{k}"), icon.clone());
        }
        let keys: Vec<&str> = guide.iter().map(|g| g.0.as_str()).collect();
        all.insert("guide_order".into(), keys.join(" "));
        all.insert(
            "nav_order".into(),
            "how audiences use_cases academy features connectors rules simulate architecture faq about"
                .into(),
        );
        for (k, v) in &all {
            s.push_str(&format!("{k} = {}\n", esc(v)));
        }
        s.push('\n');
    }
    s.truncate(s.trim_end().len());
    s.push('\n');
    s
}

// ---------------------------------------------------------------------------------------------
// Entry points

/// The checked registry's runs and every page, before anything is written.
fn assemble<'a>(root: &'a Path, reg: &'a Registry) -> Result<(Ctx<'a>, Vec<Page>), String> {
    // Every fixture scenario is simulated: the use cases show some, the rule checks read all.
    let mut scenarios: BTreeSet<String> = BTreeSet::new();
    let dir = root.join("fixtures/scenarios");
    for e in std::fs::read_dir(&dir)
        .map_err(|e| format!("fixtures/scenarios: {e}"))?
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".scenario.json") {
            scenarios.insert(id.to_string());
        }
    }
    let mut sims = BTreeMap::new();
    for s in &scenarios {
        sims.insert(s.clone(), simulate(root, s)?);
    }
    let mut ctx = Ctx {
        reg,
        root,
        sims,
        problems: Vec::new(),
        paths: BTreeMap::new(),
    };
    check_registry(&mut ctx);
    rule_examples::check(&mut ctx);
    for p in rule_examples::word_problems(&reg.rule_words) {
        ctx.problem(p);
    }
    connectors::check(&mut ctx);
    catalog::check(&mut ctx);
    templates::check(&mut ctx)?;
    sessions::check(&mut ctx);
    for p in nav::problems(&reg.nav, reg, &ctx.sims) {
        ctx.problem(p);
    }
    if !ctx.problems.is_empty() {
        return Err(format!("site registry:\n  {}", ctx.problems.join("\n  ")));
    }
    let mut pages = build_pages(&mut ctx);
    connectors::pages(&mut ctx, &mut pages);
    about::pages(&mut ctx, &mut pages)?;
    proofs::pages(&mut ctx, &mut pages);
    checks::pages(&mut ctx, &mut pages);
    pages.extend(catalog::pages(&mut ctx));
    nav::enrich(&mut ctx, &mut pages);
    catalog::backlinks(&ctx, &mut pages);
    // The size of every picture in a page's head, read from its file.
    let root = ctx.root;
    for page in &mut pages {
        let found = page.masthead.as_mut().map(|m| masthead::measure(root, m));
        for p in found.unwrap_or_default() {
            ctx.problem(format!("{}: {p}", page.path));
        }
    }
    // Reverse the typed Academy links into the source entities, including their simulations.
    for page in &mut pages {
        let Some(id) = page.extra.get("id").and_then(Value::as_str) else {
            continue;
        };
        let lang = page.lang.as_str();
        let lessons: Vec<Value> = reg.academy.lesson.iter().filter(|l| {
            let ids = match page.kind {
                Kind::Audience => &l.audiences,
                Kind::UseCase | Kind::Simulation => &l.use_cases,
                Kind::Rule => &l.rules,
                Kind::Feature => &l.features,
                Kind::DetectionConnector | Kind::ReleaseConnector => &l.connectors,
                _ => return false,
            };
            ids.iter().any(|target| target == id)
        }).map(|l| {
            let t = l.get(lang);
            json!({"title": t.title, "description": t.description, "id": l.id,
                   "path": route(Kind::AcademyLesson, lang, Some(slug(lang, &l.slug_cs, &l.slug_en)))})
        }).collect();
        if !lessons.is_empty() {
            page.extra.insert("academy_links".into(), json!(lessons));
        }
    }
    articles::place(&ctx, &mut pages);
    link_terms(&mut ctx, &mut pages);
    articles::place(&ctx, &mut pages);
    articles::judge(&mut ctx, &pages);
    for p in &pages {
        let said = json!([p.title, p.description, p.body, p.extra]).to_string();
        if let Some(claim) = claims_a_will(&said) {
            ctx.problem(format!(
                "{}: '{claim}': Grand Finale is no will and replaces none (ADR 0013)",
                p.path
            ));
        }
    }
    api::pages(&mut ctx, &mut pages)?;
    topics::pages(&mut ctx, &mut pages);
    articles::backlinks(&mut pages);
    // Last: the kinds and the tools are derived from every page above.
    api::fill(&mut ctx, &mut pages)?;
    lists::place(&ctx, &mut pages);
    Ok((ctx, pages))
}

/// The static JSON API (`site/static/api/`, ignored), from the pages the site is rendered from.
/// `base_url` is where the site will be served from, when that is not the registry's address.
pub fn api(root: &Path, base_url: Option<&str>) -> Result<usize, String> {
    api_into(root, base_url, root)
}

/// [`api`] written below `site`, a root of its own in a test.
fn api_into(root: &Path, base_url: Option<&str>, site: &Path) -> Result<usize, String> {
    let mut reg = Registry::load(root)?;
    if let Some(url) = base_url {
        reg.site.base_url = url.to_string();
    }
    let (mut ctx, pages) = assemble(root, &reg)?;
    let docs = api::documents(&mut ctx, &pages)?;
    api::write(site, &docs)
}

/// Every capability on every surface, for the wiki's page of the tools.
pub fn capability_matrix(root: &Path) -> Result<String, String> {
    api::matrix_table(root)
}

/// `cargo xtask connectors`: every built connector by its parts, or the verdict on them.
pub fn parts(root: &Path, args: &[String]) -> Result<String, String> {
    parts::run(root, args)
}

/// What is wrong with the articles named (all of them when none is), without writing anything: an
/// author's quick check of registry/articles/.
pub fn articles(root: &Path, ids: &[String]) -> Result<(), String> {
    let reg = Registry::load(root)?;
    let (ctx, _) = assemble(root, &reg)?;
    let mine = |p: &&String| {
        let named = |id: &String| p.contains(&format!("registry/articles/{id}"));
        ids.is_empty() || ids.iter().any(named)
    };
    let said: Vec<&String> = ctx.problems.iter().filter(mine).collect();
    if said.is_empty() {
        return Ok(());
    }
    let said: Vec<&str> = said.into_iter().map(String::as_str).collect();
    Err(format!("articles:\n  {}", said.join("\n  ")))
}

/// Notes the page a file is written for, and says so when another page was written there.
fn written_twice(paths: &mut BTreeMap<String, String>, file: &str, page: &str) -> Option<String> {
    let prev = paths.insert(file.into(), page.into())?;
    Some(format!("{file}: written by {prev} and {page}"))
}

pub fn run(root: &Path, out: &mut Out) -> Result<(), String> {
    let reg = Registry::load(root)?;
    let (mut ctx, pages) = assemble(root, &reg)?;
    let mut rendered = BTreeMap::new();
    for p in &pages {
        let file = content_file(p.kind, &p.path, &p.lang);
        let text = p.front_matter(&reg)?;
        let twice = written_twice(&mut ctx.paths, &file, &p.path);
        ctx.problems.extend(twice);
        rendered.insert(file, text);
    }
    check_pages(&mut ctx, &pages, &rendered);
    // Every simulation's own flowchart, judged before anything is written.
    let mut graphs: BTreeMap<&str, Vec<(String, Value)>> = BTreeMap::new();
    for scenario in cases::played(&mut ctx, "silent-release") {
        for lang in LANGS {
            let st = steps(&mut ctx, &scenario, lang);
            let run = runs::of(&ctx, &scenario, &st, lang);
            let drawn = graphs.entry(lang).or_default();
            drawn.push((scenario.clone(), run.graph));
        }
    }
    for drawn in graphs.values() {
        ctx.problems.extend(runs::problems(drawn));
    }
    let plans = LANGS
        .iter()
        .flat_map(|l| ctx.sims.values().map(|s| graph_src(s, l)))
        .collect();
    ctx.problems.extend(runs::repeated(&pages, &plans));
    if !ctx.problems.is_empty() {
        return Err(format!("site pages:\n  {}", ctx.problems.join("\n  ")));
    }
    // Content, config, simulation data and illustrations.
    let mut expected: BTreeSet<String> = BTreeSet::new();
    for (file, text) in &rendered {
        out.write(root, file, text)?;
        expected.insert(file.clone());
    }
    out.write(root, "site/config.toml", &config(&reg, &pages))?;
    // The pilot request's issue forms offer the needs the home page starts from (I0432).
    for lang in LANGS {
        let p = reg.site.pilot.get(lang);
        let needs: Vec<&str> = reg
            .site
            .need
            .iter()
            .map(|n| n.get(lang).title.as_str())
            .collect();
        let uc = reg
            .use_cases
            .iter()
            .find(|u| u.id == reg.site.demo.play)
            .expect("checked");
        let demo = format!(
            "{}{}",
            reg.site.base_url,
            route(
                Kind::Simulation,
                lang,
                Some(slug(lang, &uc.slug_cs, &uc.slug_en))
            )
        );
        out.write(
            root,
            &format!(".github/ISSUE_TEMPLATE/{}", p.form),
            &home::issue_form(p, &needs, &demo),
        )?;
    }
    nav::write(&mut ctx, root, &pages, out)?;
    let contract = articles::contract(&reg.articles, &pages);
    out.write(root, articles::CONTRACT, &json_pretty(&contract))?;
    for chart in runs::charts(&graphs) {
        topology::write(&chart, &ctx, root, out)?;
    }
    for scenario in cases::played(&mut ctx, "silent-release") {
        for lang in LANGS {
            let case = cases::project(&mut ctx, &scenario, lang);
            out.write(
                root,
                &format!("site/static/{}", cases::path(&scenario, lang)),
                &json_pretty(&case),
            )?;
        }
    }
    let doc = "docs/cs/slovnik.md";
    let text = std::fs::read_to_string(root.join(doc)).map_err(|e| format!("{doc}: {e}"))?;
    out.write(root, doc, &glossary::document(&text, &reg.terms)?)?;
    out.write(
        root,
        presence::DOC,
        &presence::document(&reg.site.base_url, &feature_rows(&reg, &pages)),
    )?;
    let reference = &ctx.sims["silent-release"];
    out.write(
        root,
        "site/static/sim/plan.json",
        &json_pretty(&reference.plan_json),
    )?;
    for sim in ctx.sims.values() {
        let data = json!({
            "schema": "grand-finale.site-sim/v1",
            "scenario": sim.scenario_json,
            "plan": sim.plan_json,
            "expect": {"trace_digest": sim.trace.trace_digest, "state": sim.trace.status.state},
        });
        out.write(
            root,
            &format!("site/static/sim/{}.json", sim.scenario),
            &json_pretty(&data),
        )?;
    }
    for r in &reg.rules {
        if let Some(d) = rule_examples::data(&ctx, r) {
            let file = format!("site/static/{}", rule_examples::data_path(&r.id));
            out.write(root, &file, &json_pretty(&d))?;
        }
    }
    // One projection per plan, however many runs replay it.
    let mut projected: BTreeSet<String> = BTreeSet::new();
    for sim in ctx.sims.values() {
        if projected.insert(graph_stem(sim)) {
            topology::write(sim, &ctx, root, out)?;
        }
    }
    // The strings the plan editor needs in the browser: how the projection words a node, a
    // field's name and what a validator code means.
    for lang in ["cs", "en"] {
        let words: BTreeMap<&String, &String> = reg
            .site
            .ui
            .get(lang)
            .iter()
            .filter(|(k, _)| EDITOR_WORDS.iter().any(|p| k.starts_with(p)))
            .collect();
        out.write(
            root,
            &format!("site/static/gen/words.{lang}.json"),
            &json_pretty(&json!(words)),
        )?;
        out.write(
            root,
            &format!("site/static/gen/answers.{lang}.json"),
            &json_pretty(&api::words(&reg, lang)),
        )?;
    }
    out.write(
        root,
        "site/static/sim/templates.json",
        &json_pretty(&templates::emitted(&ctx)),
    )?;
    for (file, data) in sessions::emitted(&ctx) {
        out.write(root, &file, &json_pretty(&data))?;
    }
    for a in &reg.arch {
        topology::write(a, &ctx, root, out)?;
    }
    out.write(
        root,
        "site/static/gen/plan.svg",
        &svg::plan_graph(&reference.plan, None),
    )?;
    for n in &reference.plan.nodes {
        out.write(
            root,
            &format!("site/static/gen/plan-{}.svg", n.id),
            &svg::plan_graph(&reference.plan, Some(&n.id)),
        )?;
    }
    out.write(root, "site/static/gen/hero.svg", &svg::hero())?;
    for (file, text) in api::tracked(&mut ctx, &pages)? {
        out.write(root, &file, &text)?;
    }
    connectors::write(root, &reg, out)?;
    for a in &reg.audiences {
        out.write(
            root,
            &format!("site/static/gen/audience-{}.svg", a.motif),
            &svg::motif(&a.motif)?,
        )?;
        out.write(
            root,
            &format!("site/static/gen/audience-{}-dark.svg", a.motif),
            &svg::dark(&svg::motif(&a.motif)?),
        )?;
    }
    // A stale generated page (its registry entry removed) is an error in --check and deleted
    // otherwise; the README tree under content/docs belongs to scripts/readme-index.mjs.
    let content = root.join("site/content");
    let mut stack = vec![content.clone()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel == "site/content/docs" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if rel.ends_with(".md")
                && !rel.ends_with("README.md")
                && !expected.contains(&rel)
            {
                out.remove(root, &rel)?;
            }
        }
    }
    Ok(())
}

/// Social cards (SVG, 1200x630) for every page, written into site/static/social/ (ignored);
/// scripts/site-build.mjs rasterizes them to PNG. Every card shows the people its page is for,
/// derived from the registry, never chosen per card: an audience's own person; the audiences a
/// lesson names; the audiences that cite a use case, rule, feature or connector, or share a rule
/// with an architecture page. A page that concerns everyone (the home page, a section) shows a
/// group of three, rotated through the audiences so neighbouring cards differ. The people of a
/// card are the page's, never the language's: both languages of a page show the same people.
pub fn cards(root: &Path) -> Result<usize, String> {
    cards_into(root, &root.join("site/static/social"))
}

/// [`cards`] written into `dir`, one folder per language. Returns how many.
fn cards_into(root: &Path, dir: &Path) -> Result<usize, String> {
    let reg = Registry::load(root)?;
    // The outcome on each simulation card is what the engine returns for its scenario.
    let mut sims = BTreeMap::new();
    for u in &reg.use_cases {
        sims.insert(u.scenario.clone(), simulate(root, &u.scenario)?);
    }
    let people: Vec<(String, crate::portrait::Persona)> = reg
        .audiences
        .iter()
        .map(|a| Ok((a.id.clone(), crate::portrait::persona(&a.motif)?)))
        .collect::<Result<_, String>>()?;
    if people.is_empty() {
        return Err("registry/audiences.toml: no audience, so no card can show anyone".into());
    }
    let guide = catalog::people(&reg)?;
    let guide_photos = catalog::photographs(root, &reg);
    let mut n = 0;
    // A defensive use case's cards show its own editorial photograph, in the manifest's social
    // crop (registry/images/style.toml: 600x630, laid at data-left=600).
    let socials = social_photos(&photographs(root));
    let own_photo: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    // Where each card stands among the pages. Every page is named once per language and its first
    // naming gives its place, so the rotation shows a page the same people in Czech and in English
    // (a count of the cards written ran on through the second language and gave it others).
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    let mut write = |lang: &str,
                     name: &str,
                     kicker: &str,
                     title: &str,
                     sub: &str,
                     who: &[&str]|
     -> Result<(), String> {
        let mut shown: Vec<&crate::portrait::Persona> = Vec::new();
        // The photograph of the person in front; the home page shares the one it opens with.
        let mut front = who.first().copied();
        for id in who {
            let Some((_, p)) = people.iter().chain(&guide).find(|(a, _)| a == id) else {
                return Err(format!("card {lang}/{name}: unknown person '{id}'"));
            };
            if shown.len() < 3 {
                shown.push(p);
            }
        }
        let next = places.len();
        let place = *places.entry(name.to_string()).or_insert(next);
        if shown.is_empty() {
            front = Some(&people[place % people.len()].0);
            shown = (0..3.min(people.len()))
                .map(|i| &people[(place + i) % people.len()].1)
                .collect();
        }
        let d = dir.join(lang);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let own = own_photo.borrow_mut().take();
        let photo = if let Some(file) = own {
            Some(svg::Photo { file, left: 600 })
        } else if name == "page-home" {
            Some(svg::Photo {
                file: HERO.into(),
                left: 0,
            })
        } else {
            front
                .map(|id| {
                    let own = guide_photos.get(id).cloned();
                    own.unwrap_or_else(|| photograph(id))
                })
                .map(|file| svg::Photo { file, left: 600 })
        }
        .filter(|p| root.join("site/static").join(&p.file).exists());
        std::fs::write(
            d.join(format!("{name}.svg")),
            svg::card_with(
                &reg.site.base_url,
                kicker,
                title,
                sub,
                lang,
                &shown,
                photo.as_ref(),
            ),
        )
        .map_err(|e| e.to_string())?;
        n += 1;
        Ok(())
    };
    let cites = |pick: &dyn Fn(&Audience) -> bool| -> Vec<&str> {
        reg.audiences
            .iter()
            .filter(|a| pick(a))
            .map(|a| a.id.as_str())
            .collect()
    };
    for lang in LANGS {
        let sec = reg.site.sections.get(lang);
        let h = reg.site.home.get(lang);
        write(lang, "page-home", SITE_NAME, &h.h1, &h.lead, &[])?;
        let how = reg.site.how.get(lang);
        write(
            lang,
            "page-how",
            SITE_NAME,
            &how.title,
            &how.description,
            &[],
        )?;
        let (about, paper) = (reg.about.about.get(lang), reg.about.paper.get(lang));
        let author = reg.about.author.get(lang);
        let own = reg.site.own_keys.get(lang);
        let api = reg.tools.page.get(lang);
        let project = [
            ("page-own-keys", &own.title, &own.description),
            ("page-about", &about.title, &about.description),
            ("page-paper", &paper.title, &paper.description),
            ("page-author", &author.title, &author.description),
            ("page-api", &api.title, &api.description),
        ];
        for (name, title, sub) in project {
            write(lang, name, SITE_NAME, title, sub, &[])?;
        }
        for key in [
            "audiences",
            "use_cases",
            "academy",
            "features",
            "rules",
            "simulate",
            "architecture",
            "faq",
            "glossary",
            "topics",
            "proofs",
            "verification",
        ] {
            let t = sec.get(key).cloned().unwrap_or_default();
            let d = sec.get(&format!("{key}_desc")).cloned().unwrap_or_default();
            write(lang, &format!("page-{key}"), SITE_NAME, &t, &d, &[])?;
        }
        let k = |key: &str| sec.get(key).cloned().unwrap_or_default();
        for lesson in &reg.academy.lesson {
            let who: Vec<&str> = lesson.audiences.iter().map(String::as_str).collect();
            write(
                lang,
                &format!("lesson-{}", lesson.id),
                &k("academy"),
                &lesson.get(lang).title,
                &lesson.get(lang).description,
                &who,
            )?;
        }
        for a in &reg.audiences {
            write(
                lang,
                &format!("audience-{}", a.id),
                &k("audiences"),
                &a.get(lang).title,
                &a.get(lang).description,
                &[a.id.as_str()],
            )?;
        }
        // A use case and its simulation each get their own card with the people whose
        // story it is (the same portraits as their audience cards), so every story preview shows
        // people, not only text. The simulation card names its outcome.
        for u in &reg.use_cases {
            let mut who = cites(&|a| a.use_case == u.id);
            who.extend(cites(&|a| {
                a.use_case != u.id
                    && (a.also.contains(&u.id)
                        || a.rules.iter().filter(|r| u.rules.contains(r)).count() >= 2)
            }));
            let t = u.get(lang);
            let shot = u
                .defense
                .as_ref()
                .and_then(|d| socials.get(&d.photo).cloned());
            *own_photo.borrow_mut() = shot.clone();
            write(
                lang,
                &format!("use-case-{}", u.id),
                &k("use_cases"),
                &t.title,
                &t.description,
                &who,
            )?;
            let state = sims.get(&u.scenario).map(ended).unwrap_or_default();
            *own_photo.borrow_mut() = shot;
            write(
                lang,
                &format!("simulation-{}", u.id),
                &format!(
                    "{} · {}",
                    k("simulate"),
                    reg.ui(lang, &format!("state_short_{state}"))
                ),
                &t.title,
                &reg.ui(lang, "sim_card_sub"),
                &who,
            )?;
        }
        for f in &reg.features {
            let kicker = format!(
                "{} · {}",
                k("features"),
                reg.ui(lang, &format!("status_{}", f.status))
            );
            write(
                lang,
                &format!("feature-{}", f.id),
                &kicker,
                &f.get(lang).title,
                &f.get(lang).description,
                &cites(&|a| a.features.contains(&f.id)),
            )?;
        }
        for r in &reg.rules {
            write(
                lang,
                &format!("rule-{}", r.id),
                &k("rules"),
                &r.get(lang).title,
                &r.get(lang).description,
                &cites(&|a| a.rules.contains(&r.id)),
            )?;
        }
        for t in &reg.topics {
            write(
                lang,
                &format!("topic-{}", t.id),
                &k("topics"),
                &t.get(lang).name,
                &t.get(lang).description,
                &cites(&|a| {
                    a.rules.iter().any(|r| t.rules.contains(r))
                        || a.features.iter().any(|f| t.features.contains(f))
                }),
            )?;
        }
        for a in &reg.arch {
            let (rules, _) = arch_relations(&reg, a);
            write(
                lang,
                &format!("architecture-{}", a.id),
                &k("architecture"),
                &a.get(lang).title,
                &a.get(lang).description,
                &cites(&|x| x.rules.iter().any(|r| rules.contains(r))),
            )?;
        }
        proofs::cards(&reg, lang, &mut write)?;
        connectors::cards(&reg, lang, &mut write)?;
        catalog::cards(&reg, lang, &mut write)?;
    }
    Ok(n)
}

#[cfg(test)]
mod card_people_tests {
    use super::*;

    /// A card without its words (its label and every line of text): what is left is its people,
    /// their photograph or the drawn group, and the frame every card shares.
    fn people_of(card: &str) -> String {
        card.lines()
            .filter(|l| !l.starts_with("<text"))
            .map(|l| match l.split_once(" aria-label=\"") {
                Some((head, rest)) => {
                    format!(
                        "{head}{}",
                        rest.split_once('"').map_or("", |(_, tail)| tail)
                    )
                }
                None => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn both_languages_of_a_page_show_the_same_people_and_neighbours_differ() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let dir = std::env::temp_dir().join(format!("gf-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let written = cards_into(root, &dir).unwrap();
        let names = |lang: &str| -> BTreeSet<String> {
            std::fs::read_dir(dir.join(lang))
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        };
        let (cs, en) = (names("cs"), names("en"));
        assert_eq!(cs, en, "every page has its card in both languages");
        assert_eq!(written, cs.len() + en.len());
        let read =
            |lang: &str, name: &str| std::fs::read_to_string(dir.join(lang).join(name)).unwrap();
        let mut photos = BTreeSet::new();
        for name in &cs {
            let (c, e) = (read("cs", name), read("en", name));
            assert_ne!(c, e, "{name}: each language has its own words");
            assert_eq!(
                people_of(&c),
                people_of(&e),
                "{name}: one page, one set of people"
            );
            if let Some((_, rest)) = c.split_once("data-photo=\"") {
                photos.insert(rest.split_once('"').unwrap().0.to_string());
            }
        }
        // The sections concern everyone and show the audiences in turn: two neighbours differ.
        let section = |name: &str| people_of(&read("cs", name));
        assert_ne!(section("page-audiences.svg"), section("page-use_cases.svg"));
        assert!(photos.len() > 10, "{photos:?}");
        // The words are stripped and nothing else: the label goes, the photograph stays.
        let card = r#"<svg data-photo="img/a.webp" aria-label="Lidé" font-family="x">"#;
        assert_eq!(
            people_of(card),
            r#"<svg data-photo="img/a.webp" font-family="x">"#
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_at(kind: Kind, lang: &str, path: String, extra: Map<String, Value>) -> Page {
        Page {
            kind,
            lang: lang.into(),
            alt: path.clone(),
            path,
            title: String::new(),
            description: String::new(),
            template: "gf/list.html",
            weight: None,
            crumbs: Vec::new(),
            social: None,
            masthead: None,
            extra,
            body: String::new(),
        }
    }

    /// The simulate card counts the pages one level below the section in its own language: not
    /// the section itself, not a deeper page, not the other language's pages, and no other card.
    #[test]
    fn the_simulate_card_counts_what_the_section_lists() {
        let mut pages = Vec::new();
        for lang in ["cs", "en"] {
            let sim = route(Kind::Simulate, lang, None);
            let other = route(Kind::Rules, lang, None);
            let mut extra = Map::new();
            extra.insert(
                "sections".into(),
                json!([{"path": sim, "count": 0}, {"path": other, "count": 7}]),
            );
            pages.push(page_at(
                Kind::Home,
                lang,
                route(Kind::Home, lang, None),
                extra,
            ));
            pages.push(page_at(Kind::Simulate, lang, sim.clone(), Map::new()));
            pages.push(page_at(
                Kind::Simulation,
                lang,
                format!("{sim}a/"),
                Map::new(),
            ));
            pages.push(page_at(
                Kind::Simulation,
                lang,
                format!("{sim}a/deeper/"),
                Map::new(),
            ));
        }
        let sim = route(Kind::Simulate, "en", None);
        pages.push(page_at(
            Kind::Simulation,
            "en",
            format!("{sim}b/"),
            Map::new(),
        ));
        count_listed(&mut pages);
        let counts = |i: usize| pages[i].extra["sections"].clone();
        assert_eq!(
            counts(0),
            json!([{"path": route(Kind::Simulate, "cs", None), "count": 1},
                                     {"path": route(Kind::Rules, "cs", None), "count": 7}])
        );
        assert_eq!(
            counts(4),
            json!([{"path": sim, "count": 2},
                                     {"path": route(Kind::Rules, "en", None), "count": 7}])
        );
    }

    #[test]
    fn a_ready_photograph_lends_its_social_crop_and_a_missing_manifest_lends_none() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let all = social_photos(&photographs(&root));
        assert_eq!(
            all["defense-blackmail"],
            "img/defense-blackmail-social-600.webp"
        );
        // Every defensive scenario has its crop; other photographs (the guide's roles) may too.
        let defense = all.keys().filter(|k| k.starts_with("defense-")).count();
        assert_eq!(defense, 20, "{all:?}");
        assert!(social_photos(&photographs(Path::new("/nonexistent"))).is_empty());
    }

    /// Every source file that mentions `word`, below the folders of the crates.
    fn files_with(root: &Path, dir: &Path, word: &str, out: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files_with(root, &path, word, out);
            } else if path.extension().is_some_and(|x| x == "rs")
                && std::fs::read_to_string(&path).unwrap().contains(word)
            {
                let rel = path.strip_prefix(root).unwrap();
                out.insert(rel.to_string_lossy().into_owned());
            }
        }
    }

    /// ADR 0010: the ecosystem page shows every use of AlgoGlyph, each as a part with the file that
    /// makes it, and no use that is not there. A file that starts calling a kernel fails here until
    /// the page says so; a use that is taken out takes its part with it.
    #[test]
    fn every_use_of_algoglyph_is_a_part_of_its_page() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let reg = Registry::load(&root).unwrap();
        let page = reg.arch.iter().find(|a| a.id == "ecosystem").unwrap();
        let source = |id: &str| &page.node.iter().find(|n| n.id == id).unwrap().source;
        let shown: BTreeSet<String> = page
            .edge
            .iter()
            .filter(|e| e.from == "algoglyph")
            .map(|e| source(&e.to).clone())
            .collect();
        let mut used = BTreeSet::new();
        // Shipped code only: a test that compares with a kernel is not a use of it.
        for krate in std::fs::read_dir(root.join("crates")).unwrap() {
            let src = krate.unwrap().path().join("src");
            if src.is_dir() {
                files_with(&root, &src, "use algoglyph_kernels::", &mut used);
            }
        }
        assert!(used.len() > 2, "{used:?}");
        assert_eq!(shown, used);
        // Each of them names the algorithm it uses, so its page is one step away.
        for n in page.node.iter().filter(|n| used.contains(&n.source)) {
            assert!(!n.algorithm.is_empty(), "{} names no algorithm", n.id);
        }
        // A second opinion calls no kernel: its file holds the question for AlgoGlyph's server.
        for (node, tool) in [
            ("second-opinion", "algoglyph_graph_dijkstra"),
            ("routes-opinion", "algoglyph_dag-path-labels"),
        ] {
            let asked = std::fs::read_to_string(root.join(source(node))).unwrap();
            assert!(asked.contains(tool), "{node}");
        }
        // The page names the revision that is compiled.
        let cargo = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let rev = cargo.split("korczis/algoglyph\", rev = \"").nth(1).unwrap();
        for text in [&page.cs.body, &page.en.body] {
            assert!(text.contains(&rev[..8]), "{}", &rev[..8]);
        }
    }

    /// Where cargo keeps the AlgoGlyph revision that is compiled: the whole repository at the pin.
    /// Asked for this machine's platform only: a clean machine has downloaded no other platform's
    /// packages, and the question stays offline.
    fn algoglyph(root: &Path) -> std::path::PathBuf {
        let rustc = std::process::Command::new("rustc")
            .arg("-vV")
            .current_dir(root)
            .output()
            .unwrap();
        let version = String::from_utf8(rustc.stdout).unwrap();
        let host = version
            .lines()
            .find_map(|l| l.strip_prefix("host: "))
            .unwrap();
        let out = std::process::Command::new(env!("CARGO"))
            .args(["metadata", "--format-version", "1", "--locked", "--offline"])
            .args(["--filter-platform", host])
            .current_dir(root)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{said}");
        let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
        let kernels = meta["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "algoglyph-kernels")
            .unwrap();
        let manifest = Path::new(kernels["manifest_path"].as_str().unwrap());
        manifest.ancestors().nth(3).unwrap().to_path_buf()
    }

    /// What a package needs to count as a full implementation, and does not have.
    fn missing(package: &Path) -> Vec<&'static str> {
        const PARTS: [&str; 7] = [
            "README.md",
            "algorithm.rhai",
            "algorithm.lean",
            "cases.json",
            "contract.json",
            "i18n/cs.md",
            "i18n/en.md",
        ];
        let mut out: Vec<&str> = PARTS
            .into_iter()
            .filter(|p| {
                std::fs::read_to_string(package.join(p)).map_or(true, |t| t.trim().is_empty())
            })
            .collect();
        if std::fs::read_dir(package.join("tests")).map_or(true, |d| d.count() == 0) {
            out.push("tests");
        }
        out
    }

    /// Rule `project.algorithms-live-in-algoglyph`: an algorithm this project uses is, in the very
    /// revision it compiles, a package with its code, proof, reference cases, contract, tests and a
    /// text in both languages.
    #[test]
    fn every_algorithm_in_use_is_a_whole_package_of_algoglyph() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let reg = Registry::load(&root).unwrap();
        let home = algoglyph(&root);
        let ids: BTreeSet<&str> = reg
            .arch
            .iter()
            .flat_map(|a| &a.node)
            .map(|n| n.algorithm.as_str())
            .filter(|id| !id.is_empty())
            .collect();
        assert!(ids.len() > 2, "{ids:?}");
        let gaps: Vec<String> = ids
            .iter()
            .map(|id| (id, missing(&home.join("algorithms").join(id))))
            .filter(|(_, gone)| !gone.is_empty())
            .map(|(id, gone)| format!("{id}: {}", gone.join(", ")))
            .collect();
        assert!(
            gaps.is_empty(),
            "not whole at the pinned revision: {gaps:#?}"
        );
        // The lessons the page shows are of these algorithms at this revision (I0510); what they say
        // is held to the pinned packages by `scripts/algoglyph-lessons.mjs --check`.
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let learn: Value = serde_json::from_str(&read("site/static/algorithms.json")).unwrap();
        let taught: BTreeSet<&str> = learn["algorithms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap())
            .collect();
        assert_eq!(taught, ids, "run node scripts/algoglyph-lessons.mjs");
        let pinned = format!("rev = \"{}\"", learn["revision"].as_str().unwrap());
        assert!(read("Cargo.toml").contains(&pinned), "{pinned}");
        // The check refuses what it must: a package that is not there lacks every part.
        assert_eq!(missing(&home.join("algorithms/no-such-algorithm")).len(), 8);
    }

    /// The editor explains every code the validator can report and names every field it lets a
    /// reader change, in both languages: a new code or field without its words fails here.
    #[test]
    fn no_public_text_promises_a_safeguard_nobody_gets_past() {
        // M009: what the engine checks is said as a check. An absolute promise needs a theorem, and
        // none covers every safeguard; saying that the plan CAN be bypassed stays allowed.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let text = [
            "registry/features.toml",
            "registry/rules.toml",
            "registry/site.toml",
        ]
        .map(|f| {
            std::fs::read_to_string(root.join(f))
                .unwrap()
                .to_lowercase()
        })
        .join("\n");
        for promise in [
            "žádné pravidlo neobejde",
            "nikdo neobejde",
            "nejde obejít",
            "out of any rule's reach",
            "nobody can bypass",
            "cannot be bypassed",
        ] {
            assert!(!text.contains(promise), "{promise}");
        }
    }

    #[test]
    fn the_editor_has_words_for_every_code_and_field() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let site: SiteFile = toml::from_str(&read("registry/site.toml")).unwrap();
        let validator = read("crates/gf-model/src/validate.rs");
        // A code is named where the issue is raised, or in the `(code, message)` pair passed to it.
        let mut keys: BTreeSet<String> = validator
            .split("issue(")
            .skip(1)
            .chain(validator.split("((").skip(1))
            .filter_map(|s| s.trim_start().strip_prefix('"')?.split('"').next())
            .flat_map(|code| [format!("issue_{code}"), format!("fix_{code}")])
            .collect();
        // An error without a consequence of its own says the one every error has; a warning leaves
        // the plan running, so it has to say what happens then.
        keys.insert("harm_error".into());
        let warnings: Vec<String> = validator
            .split("warnings.push(issue(")
            .skip(1)
            .filter_map(|s| s.trim_start().strip_prefix('"')?.split('"').next())
            .map(|code| format!("harm_{code}"))
            .collect();
        assert!(warnings.len() > 3, "{warnings:?}");
        keys.extend(warnings);
        assert!(keys.len() > 40, "the codes are read from the validator");
        // Every outcome a kind of step declares; a policy's own routes keep the names they have.
        keys.extend(
            gf_model::NODE_KINDS
                .iter()
                .flat_map(|k| k.outcomes)
                .map(|o| format!("wire_{o}")),
        );
        // The fields the editor leaves out, read from the editor itself.
        let script = read("site/static/js/gf-sim.js");
        let skip = script
            .split("const SKIP = new Set([")
            .nth(1)
            .and_then(|s| s.split("])").next())
            .expect("gf-sim.js names the fields it leaves out");
        let hidden: Vec<&str> = skip
            .split(',')
            .map(|s| s.trim().trim_matches('\''))
            .collect();
        assert!(hidden.contains(&"type"), "{hidden:?}");
        for f in std::fs::read_dir(root.join("fixtures/plans")).unwrap() {
            let path = f.unwrap().path();
            if !path.to_string_lossy().ends_with(".plan.json") {
                continue;
            }
            let plan: Value =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            for n in plan["nodes"].as_array().unwrap() {
                for (k, v) in n["spec"].as_object().unwrap() {
                    let text_list = v
                        .as_array()
                        .is_some_and(|a| a.iter().all(|x| x.is_string()));
                    if (v.is_string() || v.is_number() || text_list) && !hidden.contains(&&**k) {
                        keys.insert(format!("field_{k}"));
                    }
                }
            }
        }
        for lang in ["cs", "en"] {
            let ui = site.ui.get(lang);
            let missing: Vec<&String> = keys
                .iter()
                .filter(|k| ui.get(*k).is_none_or(|w| w.trim().is_empty()))
                .collect();
            assert!(missing.is_empty(), "{lang}: {missing:?}");
        }
    }

    #[test]
    fn only_a_ready_photograph_is_shown_and_laid_on_a_card() {
        let crop = json!([{"slot": "social", "path": "site/static/img/a.webp"}]);
        let photo =
            |id: &str, status: &str| json!({"asset_id": id, "status": status, "variant": crop});
        let manifest = json!({"asset": [photo("a", "ready"), photo("b", "draft")]});
        let cards = social_photos(&manifest);
        assert_eq!(cards, BTreeMap::from([("a".into(), "img/a.webp".into())]));
        let why = images_ready(manifest);
        assert_eq!(why("a"), None);
        assert_eq!(why("b").unwrap(), "status \"draft\" is not ready");
        assert_eq!(why("c").unwrap(), "not in registry/images/manifest.toml");
    }

    #[test]
    fn every_ending_of_a_run_has_its_words_in_both_languages() {
        let site: SiteFile = load(&root(), "registry/site.toml").unwrap();
        for lang in LANGS {
            let ui = site.ui.get(lang);
            for end in ENDINGS {
                let story = ["title", "line", "who"].map(|part| format!("story_{end}_{part}"));
                for key in story.into_iter().chain(
                    ["state", "state_short", "case_end"].map(|group| format!("{group}_{end}")),
                ) {
                    assert!(
                        ui.get(&key).is_some_and(|w| !w.trim().is_empty()),
                        "{lang}: {key}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_run_that_only_warns_people_is_not_called_a_handover() {
        let sim = |id: &str| simulate(&root(), id).unwrap();
        let walk = sim("evening-walk-missed");
        assert_eq!(walk.trace.status.state, "effected");
        assert_eq!(worded(&walk, "effected"), "notified");
        assert_eq!(worded(&walk, "paused"), "paused");
        assert_eq!(worded(&sim("silent-release"), "effected"), "effected");
        let left: Vec<&str> = walk
            .trace
            .intents
            .iter()
            .map(|i| i.kind.as_str())
            .filter(|k| leaves(k))
            .collect();
        assert_eq!(left, ["simulated_safety_notice"]);
    }

    /// The home page's "reach me" need promises what its stories' runs do: where a run asks friends,
    /// the text says they are asked; where it only gives a safety notice, that people are told.
    #[test]
    fn the_reach_me_need_says_what_the_runs_of_its_stories_do() {
        let reg = Registry::load(&root()).unwrap();
        let need = reg.site.need.iter().find(|n| n.id == "reach-me").unwrap();
        let (mut asks, mut tells) = (0, 0);
        for a in reg
            .audiences
            .iter()
            .filter(|a| need.audiences.contains(&a.id))
        {
            let case = reg.use_cases.iter().find(|u| u.id == a.use_case).unwrap();
            let trace = simulate(&root(), &case.scenario).unwrap().trace;
            asks += usize::from(
                trace
                    .events
                    .iter()
                    .any(|e| e.rule == "attestation.escalated"),
            );
            tells += usize::from(
                trace
                    .intents
                    .iter()
                    .any(|i| i.kind == "simulated_safety_notice"),
            );
        }
        assert!(asks > 0 && tells > 0, "{asks} ask, {tells} tell");
        for (lang, ask, tell) in [
            ("cs", "požádá", "upozornění"),
            ("en", "asks them", "notice"),
        ] {
            let text = &need.get(lang).text;
            assert!(text.contains(ask) && text.contains(tell), "{lang}: {text}");
        }
    }

    fn audiences_toml() -> String {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        std::fs::read_to_string(root.join("registry/audiences.toml")).expect("audiences.toml")
    }

    fn audiences(text: &str) -> Vec<Audience> {
        toml::from_str::<AudienceFile>(text)
            .expect("parses")
            .audience
    }

    #[test]
    fn every_registered_audience_says_what_it_does_not_do() {
        for a in audiences(&audiences_toml()) {
            assert_eq!(limit_problems(&a), Vec::<String>::new(), "{}", a.id);
        }
    }

    #[test]
    fn a_limit_left_out_of_the_registry_is_refused_in_its_language() {
        let without: String = audiences_toml()
            .lines()
            .filter(|l| !l.starts_with("cs.limit = "))
            .map(|l| format!("{l}\n"))
            .collect();
        let all = audiences(&without);
        assert!(!all.is_empty());
        for a in &all {
            assert_eq!(
                limit_problems(a),
                vec![format!(
                    "audience '{}' (cs): the limit (what Grand Finale does not do for this person) is missing or under {LIMIT_MIN_WORDS} words",
                    a.id
                )]
            );
        }
    }

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn promises() -> Vec<Promise> {
        load::<SiteFile>(&root(), "registry/site.toml")
            .expect("site.toml")
            .promise
    }

    #[test]
    fn every_registered_promise_leads_to_a_page_that_exists() {
        let reg = Registry::load(&root()).expect("registry");
        let has = |kind: &str, id: &str| {
            kind == "rule" && reg.rules.iter().any(|r| r.id == id)
                || kind == "feature" && reg.features.iter().any(|f| f.id == id)
        };
        let all = promises();
        assert!(!all.is_empty());
        for p in &all {
            assert_eq!(promise_problems(p, has), Vec::<String>::new(), "{}", p.id);
        }
    }

    #[test]
    fn a_promise_that_names_no_page_is_refused() {
        let mut p = promises().remove(0);
        p.rule = None;
        p.feature = None;
        assert_eq!(
            promise_problems(&p, |_, _| true),
            vec![format!(
                "promise '{}': names no single rule or feature, so its card on the home page leads nowhere",
                p.id
            )]
        );
    }

    #[test]
    fn a_promise_that_names_two_pages_is_refused() {
        let mut p = promises().remove(0);
        p.rule = Some("hold-and-stand-down".into());
        p.feature = Some("simulator".into());
        let problems = promise_problems(&p, |_, _| true);
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].contains("names no single rule or feature"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_promise_that_names_a_missing_rule_or_feature_is_refused() {
        let mut p = promises().remove(0);
        p.rule = Some("no-such-rule".into());
        p.feature = None;
        assert_eq!(
            promise_problems(&p, |_, _| false),
            vec![format!("promise '{}': unknown rule 'no-such-rule'", p.id)]
        );
        p.rule = None;
        p.feature = Some("no-such-feature".into());
        assert_eq!(
            promise_problems(&p, |_, _| false),
            vec![format!(
                "promise '{}': unknown feature 'no-such-feature'",
                p.id
            )]
        );
    }

    #[test]
    fn a_promise_missing_a_translation_is_refused_in_its_language() {
        let mut p = promises().remove(0);
        p.en.text = " ".into();
        assert_eq!(
            promise_problems(&p, |_, _| true),
            vec![format!("promise '{}' (en): incomplete translation", p.id)]
        );
    }

    #[test]
    fn an_audience_story_is_judged_like_any_other_and_named_by_its_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let sim = simulate(root, "family-archive-handover").unwrap();
        let truth = stories::Truth::of(&sim.plan, &sim.scenario_json, &sim.trace.events);
        let mut a = audiences(&audiences_toml())
            .into_iter()
            .find(|a| a.id == "digital-legacy")
            .unwrap();
        for l in LANGS {
            assert_eq!(stories::problems(&a.told(l), &truth), Vec::<String>::new());
        }
        a.cs.perex = "Jana čeká 5 dní.".into();
        let p = stories::problems(&a.told("cs"), &truth).join("\n");
        assert!(
            p.contains("registry/audiences.toml: digital-legacy (cs): the perex has 4 words")
                && p.contains("says '5 dní'"),
            "{p}"
        );
        // What can happen is printed on the same sheet, so it is judged too.
        a.en.on_effect = "After one of three friends signs, the brother gets it.".into();
        let p = stories::problems(&a.told("en"), &truth).join("\n");
        assert!(p.contains("says 'one of three friends'"), "{p}");
    }

    #[test]
    fn a_story_too_short_to_hold_a_situation_is_refused() {
        let mut a = audiences(&audiences_toml()).remove(0);
        assert_eq!(story_problems(&a), Vec::<String>::new());
        a.en.situation = "She is in the hills.".into();
        a.cs.decision = "Rozhodne kvorum.".into();
        let found = story_problems(&a).join("\n");
        assert!(found.contains("(en): the story's situation is under 25 words"));
        assert!(found.contains("(cs): the deciding moment is under 12 words"));
        assert_eq!(found.lines().count(), 2, "{found}");
    }

    /// The story says the letter goes to nobody, because its plan's one effect is the archive
    /// (I0150): a plan that released the letter too would make the page untrue.
    #[test]
    fn the_family_plan_hands_over_the_archive_and_never_the_letter() {
        let raw = std::fs::read_to_string(root().join("fixtures/plans/family-legacy.plan.json"));
        let plan: Plan = serde_json::from_str(&raw.unwrap()).unwrap();
        assert!(plan.documents.iter().any(|d| d.id == "doc.letter"));
        let effects: Vec<Value> = plan
            .nodes
            .iter()
            .filter_map(|n| {
                serde_json::to_value(&n.spec)
                    .unwrap()
                    .get("effect")
                    .cloned()
            })
            .collect();
        assert_eq!(effects.len(), 1, "{effects:?}");
        assert_eq!(effects[0]["document"], "doc.archive");
        assert!(!effects[0].to_string().contains("doc.letter"));
        let all = audiences(&audiences_toml());
        let story = all.iter().find(|a| a.id == "digital-legacy").unwrap();
        assert!(story.en.on_effect.contains("hands the letter to nobody"));
        assert!(story.cs.on_effect.contains("nepředá nikomu"));
    }

    #[test]
    fn an_audience_starting_with_a_view_no_scenario_has_is_refused() {
        let reg = Registry::load(&crate::root()).expect("the registry parses");
        for mut a in reg.audiences {
            assert_eq!(view_problems(&a), Vec::<String>::new(), "{}", a.id);
            a.default_view = "overview".into();
            let problems = view_problems(&a);
            assert_eq!(problems.len(), 1);
            assert!(
                problems[0].contains(&a.id) && problems[0].contains("'overview'"),
                "{problems:?}"
            );
        }
    }

    #[test]
    fn an_answer_about_the_law_links_a_declared_source_in_each_language() {
        let reg = Registry::load(&root()).expect("registry");
        let legal: Vec<&Faq> = reg.site.faq.iter().filter(|q| q.legal).collect();
        assert!(legal.len() >= 3);
        let mut q = legal[0].clone();
        assert_eq!(source_problems(&q, &reg.articles), Vec::<String>::new());
        let (text, found, _) = articles::sourced(&reg.articles, &q.cs.a);
        assert!(found > 0 && text.contains("](https://") && !text.contains("out:"));
        q.cs.a = "Ne.".into();
        q.en.a += " [More](out:nowhere).";
        assert_eq!(
            source_problems(&q, &reg.articles),
            [
                "faq 'will' (cs): speaks of the law and links no source",
                "faq 'will' (en): links unknown 'out:nowhere'"
            ]
        );
        q.legal = false;
        assert_eq!(source_problems(&q, &reg.articles).len(), 1);
    }

    #[test]
    fn no_text_may_call_a_plan_a_will() {
        for wrong in [
            "Grand Finale je závěť.",
            "Podepsaný plán nahrazuje závěť",
            "Grand Finale is a digital will for you.",
            "This plan replaces your will.",
        ] {
            assert!(claims_a_will(wrong).is_some(), "{wrong}");
        }
        for right in [
            "Je Grand Finale závěť? Ne.",
            "Grand Finale není závěť.",
            "Plán připomene, kde je závěť uložená.",
            "Plán nenahrazuje závěť.",
            "Is Grand Finale a will? The plan is a willing helper.",
            "Grand Finale is not a will.",
        ] {
            assert_eq!(claims_a_will(right), None, "{right}");
        }
    }

    #[test]
    fn a_limit_under_eight_words_is_refused() {
        let mut a = audiences(&audiences_toml()).remove(0);
        a.en.limit = "It does not do this for you.".into();
        let problems = limit_problems(&a);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("(en)"), "{problems:?}");
    }
}
