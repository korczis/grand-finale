//! Plan templates from `registry/templates.toml`: one per fixture plan a cycle scenario can replay
//! (a plan only safety sessions run has no simulation page to link, see [`session_only`]), each with a persona and a
//! plain-language text for every node of its plan, in Czech and English. A template names the
//! audience it speaks to and the fixture scenario that replays its plan. The generator refuses a
//! fixture plan with no template entry, a step key the plan lacks, a node with no step text, an
//! empty text, an unknown audience, a scenario that replays another plan or that no use case
//! shows, and a plan with a carrier that is not simulated. It feeds the audience pages and writes
//! `site/static/sim/templates.json` (`grand-finale.templates/v1`) for the editor and the player.

use super::{route, slug, status_label, Ctx, Kind, Texts, LANGS};
use gf_model::Plan;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The contract name of `site/static/sim/templates.json`.
pub const SCHEMA: &str = "grand-finale.templates/v1";
/// Where the templates live.
pub const FILE: &str = "registry/templates.toml";
/// The status every template states. [`problems`] refuses a plan with a carrier that is not
/// simulated, so no template can claim more.
pub const STATUS: &str = "simulated";

/// One text in both languages.
#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub cs: String,
    pub en: String,
}

impl Text {
    pub fn get(&self, lang: &str) -> &str {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

/// One template: a fixture plan, who it speaks to, and the plain text of each of its nodes.
#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub id: String,
    /// The fixture plan, as a path from the repository root.
    pub plan: String,
    /// The fixture scenario that replays the plan; a use case shows its simulation.
    pub scenario: String,
    /// An audience id of `registry/audiences.toml`.
    pub audience: String,
    pub title: Text,
    pub persona: Text,
    /// Plain-language step texts keyed by plan node id: the ids the graph projection draws.
    pub steps: BTreeMap<String, Text>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateFile {
    template: Vec<Template>,
}

pub fn load(root: &Path) -> Result<Vec<Template>, String> {
    super::load::<TemplateFile>(root, FILE).map(|f| f.template)
}

/// Every fixture plan by its path: each `fixtures/plans/*.plan.json`, derived from the folder.
pub fn fixture_plans(root: &Path) -> Result<BTreeMap<String, Plan>, String> {
    let mut plans = BTreeMap::new();
    let dir = root.join("fixtures/plans");
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("fixtures/plans: {e}"))?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(".plan.json") {
            let rel = format!("fixtures/plans/{name}");
            let text = std::fs::read_to_string(e.path()).map_err(|e| format!("{rel}: {e}"))?;
            let plan: Plan = serde_json::from_str(&text).map_err(|e| format!("{rel}: {e}"))?;
            plans.insert(rel, plan);
        }
    }
    Ok(plans)
}

/// The ids of the plans the safety sessions run: `plan.id` of each `fixtures/safety/*.session.json`.
pub fn session_plans(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut ids = BTreeSet::new();
    let entries = std::fs::read_dir(root.join("fixtures/safety"))
        .map_err(|e| format!("fixtures/safety: {e}"))?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(".session.json") {
            let rel = format!("fixtures/safety/{name}");
            let text = std::fs::read_to_string(e.path()).map_err(|e| format!("{rel}: {e}"))?;
            let session: Value = serde_json::from_str(&text).map_err(|e| format!("{rel}: {e}"))?;
            let id = session["plan"]["id"].as_str();
            ids.insert(id.ok_or(format!("{rel}: names no plan.id"))?.to_string());
        }
    }
    Ok(ids)
}

/// Whether only safety sessions run `plan`: a session names it and no cycle scenario replays it.
/// Derived, never listed: the plan needs its template the moment a cycle scenario replays it, and
/// a plan nothing runs is still refused.
pub fn session_only(plan: &Plan, sessions: &BTreeSet<String>, replayed: &BTreeSet<&str>) -> bool {
    sessions.contains(&plan.id) && !replayed.contains(plan.id.as_str())
}

/// What the templates are checked against.
pub struct Known<'a> {
    /// Every fixture plan by its path.
    pub plans: &'a BTreeMap<String, Plan>,
    /// Every fixture scenario and the id of the plan it replays.
    pub scenarios: BTreeMap<&'a str, &'a str>,
    /// The scenarios some use case shows, so they have a simulation page.
    pub shown: BTreeSet<&'a str>,
    pub audiences: BTreeSet<&'a str>,
}

/// Every problem of `templates` against the fixtures and the registry; empty when they are sound.
pub fn problems(templates: &[Template], known: &Known) -> Vec<String> {
    let mut probs = Vec::new();
    let mut ids = BTreeSet::new();
    let mut per_plan: BTreeMap<&str, usize> = BTreeMap::new();
    for t in templates {
        let at = format!("{FILE}: template '{}'", t.id);
        if !ids.insert(t.id.as_str()) {
            probs.push(format!("{at}: duplicate id"));
        }
        *per_plan.entry(t.plan.as_str()).or_default() += 1;
        if !known.audiences.contains(t.audience.as_str()) {
            probs.push(format!("{at}: unknown audience '{}'", t.audience));
        }
        let texts = [("title", &t.title), ("persona", &t.persona)]
            .into_iter()
            .chain(t.steps.iter().map(|(k, v)| (k.as_str(), v)));
        for (what, text) in texts {
            for lang in LANGS {
                if text.get(lang).trim().is_empty() {
                    probs.push(format!("{at}: {what} ({lang}) is empty"));
                }
            }
        }
        let Some(plan) = known.plans.get(&t.plan) else {
            probs.push(format!("{at}: plan '{}' is no fixture plan", t.plan));
            continue;
        };
        match known.scenarios.get(t.scenario.as_str()) {
            None => probs.push(format!(
                "{at}: scenario '{}' is no fixture scenario",
                t.scenario
            )),
            Some(p) if *p != plan.id => probs.push(format!(
                "{at}: scenario '{}' replays plan '{p}', not '{}'",
                t.scenario, plan.id
            )),
            Some(_) if !known.shown.contains(t.scenario.as_str()) => probs.push(format!(
                "{at}: scenario '{}' is shown by no use case, so there is no simulation to link",
                t.scenario
            )),
            Some(_) => {}
        }
        let nodes: BTreeSet<&str> = plan.nodes.iter().map(|n| n.id.as_str()).collect();
        for k in t.steps.keys() {
            if !nodes.contains(k.as_str()) {
                probs.push(format!("{at}: step '{k}' names no node of {}", t.plan));
            }
        }
        for n in &nodes {
            if !t.steps.contains_key(*n) {
                probs.push(format!("{at}: node '{n}' of {} has no step text", t.plan));
            }
        }
        for c in &plan.channels {
            if c.carrier != STATUS {
                probs.push(format!(
                    "{at}: channel '{}' has carrier '{}'; a template claims nothing above {STATUS}",
                    c.id, c.carrier
                ));
            }
        }
    }
    for p in known.plans.keys() {
        match per_plan.get(p.as_str()) {
            None => probs.push(format!("{FILE}: fixture plan {p} has no template entry")),
            Some(n) if *n > 1 => probs.push(format!(
                "{FILE}: fixture plan {p} has {n} template entries, want one"
            )),
            Some(_) => {}
        }
    }
    probs
}

/// The fixture plans that need a template: all but those only safety sessions run.
fn template_plans(ctx: &Ctx) -> Result<BTreeMap<String, Plan>, String> {
    let sessions = session_plans(ctx.root)?;
    let replayed: BTreeSet<&str> = ctx.sims.values().map(|s| s.plan.id.as_str()).collect();
    let mut plans = fixture_plans(ctx.root)?;
    plans.retain(|_, p| !session_only(p, &sessions, &replayed));
    Ok(plans)
}

/// The generator's check: the registry's templates against the fixture plans on disk, the
/// simulated scenarios, the use cases and the audiences.
pub(super) fn check(ctx: &mut Ctx) -> Result<(), String> {
    let plans = template_plans(ctx)?;
    let known = Known {
        plans: &plans,
        scenarios: ctx
            .sims
            .iter()
            .map(|(id, s)| (id.as_str(), s.plan.id.as_str()))
            .collect(),
        shown: ctx
            .reg
            .use_cases
            .iter()
            .map(|u| u.scenario.as_str())
            .collect(),
        audiences: ctx.reg.audiences.iter().map(|a| a.id.as_str()).collect(),
    };
    let found = problems(&ctx.reg.templates, &known);
    for p in found {
        ctx.problem(p);
    }
    Ok(())
}

/// The templates an audience page shows, in registry order: the persona, every node of the plan
/// in plan order with its kind and plain text, the simulation of the use case that shows the
/// template's scenario, and the plan file itself.
pub(super) fn for_audience(ctx: &Ctx, audience: &str, lang: &str) -> Vec<Value> {
    let reg = ctx.reg;
    reg.templates
        .iter()
        .filter(|t| t.audience == audience)
        .map(|t| {
            let plan = &ctx.sims[&t.scenario].plan;
            let uc = reg
                .use_cases
                .iter()
                .find(|u| u.scenario == t.scenario)
                .expect("checked");
            let steps: Vec<Value> = plan
                .nodes
                .iter()
                .map(|n| {
                    let kind = n.spec.kind();
                    json!({"node": n.id, "kind": kind,
                           "kind_name": reg.ui(lang, &format!("nodename_{kind}")),
                           "text": t.steps[&n.id].get(lang)})
                })
                .collect();
            let sim = route(
                Kind::Simulation,
                lang,
                Some(slug(lang, &uc.slug_cs, &uc.slug_en)),
            );
            json!({"id": t.id, "title": t.title.get(lang), "persona": t.persona.get(lang),
                   "status": STATUS, "status_label": status_label(reg, lang, STATUS),
                   "steps": steps,
                   "sim": {"title": uc.get(lang).title, "path": sim},
                   "editor": format!("{}?template={}#editor", route(Kind::Simulate, lang, None), t.scenario),
                   "plan": {"id": plan.id, "path": t.plan, "url": ctx.gh(&t.plan)}})
        })
        .collect()
}

/// `site/static/sim/templates.json`: every template with its plan id, the simulation file that
/// replays it, its audience, its persona and its step texts keyed by node id.
pub(super) fn emitted(ctx: &Ctx) -> Value {
    let templates: Vec<Value> = ctx
        .reg
        .templates
        .iter()
        .map(|t| {
            json!({"id": t.id, "plan": ctx.sims[&t.scenario].plan.id,
                   "fixture": format!("sim/{}.json", t.scenario),
                   "audience": t.audience, "persona": t.persona, "steps": t.steps})
        })
        .collect();
    json!({"schema": SCHEMA, "templates": templates})
}

#[cfg(test)]
mod tests {
    use super::super::Registry;
    use super::*;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn text(s: &str) -> Text {
        Text {
            cs: format!("{s} (cs)"),
            en: format!("{s} (en)"),
        }
    }

    /// One fixture plan (the reference plan from disk) and one template that covers it.
    fn fixture() -> (BTreeMap<String, Plan>, Template) {
        let path = "fixtures/plans/journalist.plan.json".to_string();
        let plan: Plan =
            serde_json::from_str(&std::fs::read_to_string(root().join(&path)).unwrap()).unwrap();
        let steps = plan
            .nodes
            .iter()
            .map(|n| (n.id.clone(), text(&n.id)))
            .collect();
        let t = Template {
            id: "t".into(),
            plan: path.clone(),
            scenario: "silent-release".into(),
            audience: "journalists".into(),
            title: text("title"),
            persona: text("persona"),
            steps,
        };
        (BTreeMap::from([(path, plan)]), t)
    }

    fn known(plans: &BTreeMap<String, Plan>) -> Known<'_> {
        Known {
            plans,
            scenarios: BTreeMap::from([("silent-release", "journalist"), ("family", "family")]),
            shown: BTreeSet::from(["silent-release", "family"]),
            audiences: BTreeSet::from(["journalists"]),
        }
    }

    fn refusals(plans: &BTreeMap<String, Plan>, t: &[Template]) -> String {
        problems(t, &known(plans)).join("\n")
    }

    #[test]
    fn a_sound_template_passes() {
        let (plans, t) = fixture();
        assert_eq!(problems(&[t], &known(&plans)), Vec::<String>::new());
    }

    #[test]
    fn a_step_key_the_plan_lacks_is_refused() {
        let (plans, mut t) = fixture();
        t.steps.insert("teleport".into(), text("teleport"));
        let all = refusals(&plans, &[t]);
        assert!(all.contains("step 'teleport' names no node of"), "{all}");
    }

    #[test]
    fn a_fixture_plan_with_no_template_entry_is_refused() {
        let (plans, t) = fixture();
        let all = refusals(&plans, &[]);
        assert!(
            all.contains("fixture plan fixtures/plans/journalist.plan.json has no template entry"),
            "{all}"
        );
        let all = refusals(&plans, &[t.clone(), t]);
        assert!(all.contains("has 2 template entries, want one"), "{all}");
        assert!(all.contains("duplicate id"), "{all}");
    }

    /// Only a plan that a session runs and no cycle scenario replays is left out.
    #[test]
    fn a_plan_only_safety_sessions_run_needs_no_template() {
        let sessions = session_plans(&root()).unwrap();
        let plans = fixture_plans(&root()).unwrap();
        let walk = &plans["fixtures/plans/walk-home.plan.json"];
        let journalist = &plans["fixtures/plans/journalist.plan.json"];
        assert!(session_only(walk, &sessions, &BTreeSet::new()));
        assert!(!session_only(
            walk,
            &sessions,
            &BTreeSet::from(["walk-home"])
        ));
        assert!(!session_only(walk, &BTreeSet::new(), &BTreeSet::new()));
        assert!(!session_only(journalist, &sessions, &BTreeSet::new()));
    }

    #[test]
    fn a_node_with_no_step_text_is_refused() {
        let (plans, mut t) = fixture();
        t.steps.remove("quorum");
        let all = refusals(&plans, &[t]);
        assert!(all.contains("node 'quorum' of"), "{all}");
    }

    #[test]
    fn an_empty_text_is_refused_in_either_language() {
        let (plans, mut t) = fixture();
        t.persona.en = " ".into();
        t.steps.get_mut("window").unwrap().cs.clear();
        let all = refusals(&plans, &[t]);
        assert!(all.contains("persona (en) is empty"), "{all}");
        assert!(all.contains("window (cs) is empty"), "{all}");
    }

    #[test]
    fn an_unknown_audience_or_plan_is_refused() {
        let (plans, mut t) = fixture();
        t.audience = "nobody".into();
        t.plan = "fixtures/plans/none.plan.json".into();
        let all = refusals(&plans, &[t]);
        assert!(all.contains("unknown audience 'nobody'"), "{all}");
        assert!(all.contains("is no fixture plan"), "{all}");
    }

    #[test]
    fn a_scenario_must_replay_the_plan_and_be_shown_by_a_use_case() {
        let (plans, mut t) = fixture();
        t.scenario = "missing".into();
        assert!(refusals(&plans, &[t.clone()]).contains("is no fixture scenario"));
        t.scenario = "family".into();
        assert!(refusals(&plans, &[t.clone()]).contains("replays plan 'family', not 'journalist'"));
        let mut k = known(&plans);
        k.shown.remove("silent-release");
        t.scenario = "silent-release".into();
        let all = problems(&[t], &k).join("\n");
        assert!(all.contains("shown by no use case"), "{all}");
    }

    #[test]
    fn a_carrier_above_simulated_is_refused() {
        let (mut plans, t) = fixture();
        plans.values_mut().next().unwrap().channels[0].carrier = "smtp".into();
        let all = refusals(&plans, &[t]);
        assert!(all.contains("has carrier 'smtp'"), "{all}");
    }

    /// The generator's context over the committed registry, with every fixture scenario simulated.
    fn ctx<'a>(reg: &'a Registry, root: &'a Path) -> Ctx<'a> {
        let mut sims = BTreeMap::new();
        for e in std::fs::read_dir(root.join("fixtures/scenarios"))
            .unwrap()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".scenario.json") {
                sims.insert(id.to_string(), super::super::simulate(root, id).unwrap());
            }
        }
        Ctx {
            reg,
            root,
            sims,
            problems: Vec::new(),
            paths: BTreeMap::new(),
        }
    }

    /// The registry as committed: one template per fixture plan, every step a node, and the
    /// emitted file in the shape the editor and the player read.
    #[test]
    fn the_registry_templates_are_sound_and_emitted() {
        let root = root();
        let reg = Registry::load(&root).unwrap();
        let mut ctx = ctx(&reg, &root);
        check(&mut ctx).unwrap();
        assert_eq!(ctx.problems, Vec::<String>::new());
        let out = emitted(&ctx);
        assert_eq!(out["schema"], SCHEMA);
        let plans = template_plans(&ctx).unwrap();
        let all = out["templates"].as_array().unwrap();
        assert_eq!(all.len(), plans.len());
        let m = all
            .iter()
            .find(|t| t["plan"] == "maintainer-founder")
            .expect("the maintainer-founder template");
        assert_eq!(m["audience"], "maintainers-founders");
        assert_eq!(m["fixture"], "sim/maintainer-handover.json");
        assert!(m["steps"]["release"]["cs"].as_str().unwrap().len() > 10);
        // An audience can carry several templates (a defensive scenario joins its own); each is
        // listed with the simulation of its use case.
        let page = for_audience(&ctx, "maintainers-founders", "en");
        let want = reg
            .templates
            .iter()
            .filter(|t| t.audience == "maintainers-founders");
        assert_eq!(page.len(), want.count());
        let own = page
            .iter()
            .find(|t| t["id"] == m["id"])
            .expect("the maintainer-founder template on its audience's page");
        assert!(page.iter().all(|t| t["status"] == STATUS));
        assert_eq!(
            own["sim"]["path"],
            "en/simulate/project-handover-to-successor/"
        );
    }
}
