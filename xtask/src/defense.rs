//! The defensive family (ADR 0019): a use case that carries a `defense` block is one of D01-D20.
//!
//! The block declares what the plan cannot say about itself:
//! - its code and its group in the navigation;
//! - its purpose, one of five separate policies, never steps of one countdown;
//! - the kind of signal that starts it;
//! - its photograph;
//! - the run that must be refused.
//!
//! Everything else is derived from the plan and its runs:
//! - the effect, its class, recipients and document;
//! - whether the run ended in an effect;
//! - the refused run's end;
//! - the adapters a live run would need;
//! - and from those, the honest status.
//!
//! A text never states a status.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::site::Sim;
use gf_model::plan::{EffectClass, NodeSpec, Plan};

/// The codes whose scenario needs what the engine does not build yet, each with the issue that
/// records it: no page shows them, and the codes of the others keep their numbers.
const NOT_BUILT: [(&str, &str); 1] = [("D18", "I0542")];

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Defense {
    /// `D01` to `D20`: unique, and contiguous from `D01` but for what is not built ([`NOT_BUILT`]).
    pub code: String,
    pub group: Group,
    pub purpose: Purpose,
    pub trigger: Trigger,
    /// The asset id of its photograph in registry/images/manifest.toml.
    pub photo: String,
    /// The scenario whose run must end without an effect (a forgery, an unknown, a stand-down).
    pub refused: String,
    /// Further pinned runs of the same plan the page shows as their own rows (an answered
    /// checkpoint): each must run, and none may repeat another run.
    #[serde(default)]
    pub also: Vec<String>,
}

/// The four groups of the navigation. An operational outage is never a sign of a physical attack,
/// so resilience is its own group.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    PersonalProtection,
    Evidence,
    Identity,
    Resilience,
}

/// The purposes of ADR 0019: separate policies. Its fifth, publishing, is not built (I0543).
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    PrivateHelp,
    EvidenceCustody,
    BundleHandover,
    PermissionLimit,
}

/// The kind of signal that starts a defensive plan. None of them is a detection of coercion.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// A pre-agreed duress reply to a one-time challenge.
    DuressReply,
    /// The person's own signed SOS or request for help.
    OwnSignal,
    /// A registered person's signed attestation, with its stated basis.
    Attestation,
    /// A bounded window without a reply, on ways shown to have worked.
    MissedWindow,
    /// A signed revocation of one identity or key.
    Revocation,
    /// The person's explicit approval of one bundle.
    Approval,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct DefenseText {
    /// What starts it, in the reader's words.
    pub trigger: String,
    /// The evidence it needs before anything happens.
    pub evidence: Vec<String>,
    /// What is refused (a forgery, a replay, another cycle) and what that leaves.
    pub refused: String,
    /// What an outage or an unknown state does.
    pub unknown: String,
    /// How it is stopped, and how control comes back.
    pub recovery: String,
    /// What is never disclosed to anyone.
    pub withheld: Vec<String>,
}

const GROUPS: [(Group, &str); 4] = [
    (Group::PersonalProtection, "personal_protection"),
    (Group::Evidence, "evidence"),
    (Group::Identity, "identity"),
    (Group::Resilience, "resilience"),
];

pub fn group_key(g: Group) -> &'static str {
    GROUPS
        .iter()
        .find(|(x, _)| *x == g)
        .map(|(_, k)| *k)
        .unwrap_or("resilience")
}

pub fn purpose_key(p: Purpose) -> &'static str {
    match p {
        Purpose::PrivateHelp => "private_help",
        Purpose::EvidenceCustody => "evidence_custody",
        Purpose::BundleHandover => "bundle_handover",
        Purpose::PermissionLimit => "permission_limit",
    }
}

pub fn trigger_key(t: Trigger) -> &'static str {
    match t {
        Trigger::DuressReply => "duress_reply",
        Trigger::OwnSignal => "own_signal",
        Trigger::Attestation => "attestation",
        Trigger::MissedWindow => "missed_window",
        Trigger::Revocation => "revocation",
        Trigger::Approval => "approval",
    }
}

/// A plan's actions, each with its effect's class letter (ADR 0015 decision 4).
fn actions(plan: &Plan) -> Vec<(String, Value, String, &'static str)> {
    let mut out = Vec::new();
    for n in &plan.nodes {
        if let NodeSpec::Action { effect, hold, .. } = &n.spec {
            let class = match effect.class() {
                EffectClass::SafetyNotice => "A",
                EffectClass::PublicDisclosure => "D",
                _ => "C",
            };
            let json = serde_json::to_value(effect).expect("an effect is JSON");
            out.push((n.id.clone(), json, hold.clone(), class));
        }
    }
    out
}

/// The outcomes of a window that may lead to an effect: silence, a duress reply, a call for help.
const WAYS: [&str; 3] = ["elapsed", "duress", "sos"];

/// Which of these outcomes lead to a step: the plan's edges followed back from it.
fn ways(plan: &Plan, node: &str) -> Vec<&'static str> {
    let mut seen = vec![node];
    let mut found = Vec::new();
    let mut next = 0;
    while let Some(to) = seen.get(next).copied() {
        next += 1;
        for e in plan.edges.iter().filter(|e| e.to == to) {
            found.extend(WAYS.iter().copied().filter(|w| *w == e.on));
            if !seen.contains(&e.from.as_str()) {
                seen.push(&e.from);
            }
        }
    }
    WAYS.into_iter().filter(|w| found.contains(w)).collect()
}

/// How many friends' word that they spoke ends a duress reply's track, where the plan asks the
/// friends after the reply: then help comes only to somebody they cannot reach.
fn reach_by(plan: &Plan) -> Option<u32> {
    let asked = |id: &str| plan.edges.iter().any(|e| e.on == "duress" && e.to == id);
    plan.nodes.iter().find_map(|n| match &n.spec {
        NodeSpec::Attestation {
            contact_threshold, ..
        } if asked(&n.id) => Some(*contact_threshold),
        _ => None,
    })
}

/// The effects of a plan as a page tells them: one block for what two ways give alike, and each
/// block names its ways when there is more than one way to an effect.
fn effects(sim: &Sim, ui: &dyn Fn(&str) -> String) -> Vec<Value> {
    let plan = &sim.plan_json;
    let words = |list: &str, id: &str| ui(&label_key(&label(plan, list, id)));
    let mut told: Vec<(Value, Vec<&str>)> = Vec::new();
    for (node, e, hold, c) in actions(&sim.plan) {
        let who: Vec<String> = e["recipients"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str())
            .map(|r| words("recipients", r))
            .collect();
        let doc = e["document"].as_str().map(|d| words("documents", d));
        let block = json!({"class": c, "class_label": ui(&format!("defense_class_{c}")),
                           "recipients": who, "document": doc, "hold": hold});
        let by = ways(&sim.plan, &node);
        match told.iter_mut().find(|(b, _)| *b == block) {
            Some((_, all)) => all.extend(by),
            None => told.push((block, by)),
        }
    }
    let one = told.iter().map(|(_, by)| by.len()).sum::<usize>() < 2;
    let alone = told.len() == 1;
    let name = |by: &[&str]| {
        let said: Vec<String> = by.iter().map(|w| ui(&format!("defense_way_{w}"))).collect();
        let key = ["defense_effect_way", "defense_effect"][usize::from(alone)];
        match one {
            true => ui(key),
            false => format!("{} {}", ui(key), said.join(&ui("defense_way_or"))),
        }
    };
    told.iter()
        .map(|(block, by)| {
            let mut b = block.clone();
            b["ways"] = json!(by);
            b["heading"] = json!(name(by));
            b
        })
        .collect()
}

/// The label of an id in one of the plan's lists (`recipients`, `documents`).
fn label(plan: &Value, list: &str, id: &str) -> String {
    plan[list]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == id)
        .and_then(|x| x["label"].as_str())
        .unwrap_or(id)
        .to_string()
}

/// The registry key that words a plan's label in the reader's language: a plan is written in
/// English, and a page says its recipients and documents in its own language.
pub fn label_key(label: &str) -> String {
    let slug: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let words: Vec<&str> = slug.split('_').filter(|w| !w.is_empty()).collect();
    format!("defense_label_{}", words.join("_"))
}

/// The adapters a live run of this plan would need, with their registered status: what keeps it
/// from being operational.
fn live_adapters(sim: &Sim) -> Vec<Value> {
    let plan = &sim.plan_json;
    let mut want: Vec<&str> = Vec::new();
    for c in plan["channels"].as_array().into_iter().flatten() {
        let id = match c["kind"].as_str().unwrap_or_default() {
            "email" => "channel.email.smtp",
            "sms" => "channel.sms.gateway",
            "git" => "channel.git.signed",
            other => other,
        };
        if !want.contains(&id) {
            want.push(id);
        }
    }
    if !actions(&sim.plan).is_empty() {
        want.push("action.encrypted_bundle");
    }
    want.iter()
        .map(|id| {
            let status = gf_engine::adapters::REGISTRY
                .iter()
                .find(|a| a.id == *id)
                .map(|a| a.status)
                .unwrap_or("missing");
            json!({"id": id, "status": status})
        })
        .collect()
}

/// The honest status (rule project.honest-status), derived:
/// - `simulated` when the run and its refused run both run in the engine;
/// - `implemented` only when every live adapter it needs runs (none does today);
/// - otherwise `proposed`.
pub fn status(sim: Option<&Sim>, refused: Option<&Sim>) -> &'static str {
    match (sim, refused) {
        (Some(s), Some(_)) => {
            let live = live_adapters(s);
            if live.iter().all(|a| a["status"] == "synthetic") {
                "implemented"
            } else {
                "simulated"
            }
        }
        _ => "proposed",
    }
}

/// What the principal's own device shows at the end of a run: the plan's state, or the result of
/// the cycle it has just closed. A duress reply's sealed track is not part of it (ADR 0019 §3).
pub fn principal_view(sim: &Sim) -> String {
    let t = &sim.trace;
    match (t.status.state.as_str(), t.cycles.last()) {
        ("awaiting", None) => "scheduled".into(),
        ("awaiting", Some(c)) if c.closed_at.is_some() => c.result.clone(),
        (s, _) => s.into(),
    }
}

/// A duress reply's sealed track, when the run opened one: what the principal sees beside where
/// the track ends, each with its words. Honest by construction: both come from the trace.
fn track(sim: &Sim, ui: &dyn Fn(&str) -> String) -> Value {
    match sim.trace.duress.last() {
        None => Value::Null,
        Some(d) => {
            let seen = principal_view(sim);
            let end = crate::site::ended_word(sim);
            json!({
                "principal": seen, "principal_label": ui(&format!("case_end_{seen}")),
                "end": end, "end_label": ui(&format!("case_end_{end}")),
                "result": d.cycle.result,
            })
        }
    }
}

/// One pinned run as a row: its scenario, its title, how it ended, its sealed track, and the
/// address of the plan editor (`editor`) that replays it in the browser with the same engine.
fn row(sim: &Sim, editor: &str, ui: &dyn Fn(&str) -> String) -> Value {
    let end = crate::site::ended_word(sim);
    json!({"scenario": sim.scenario, "title": ui(&format!("case_{}", sim.scenario)),
           "ended": end, "ended_label": ui(&format!("case_end_{end}")), "track": track(sim, ui),
           "open": format!("{editor}?template={}#editor", sim.scenario)})
}

/// What the page shows of the defense: every fact derived, the words from the registry.
pub fn page(
    d: &Defense,
    t: &DefenseText,
    sim: &Sim,
    refused: Option<&Sim>,
    also: &[&Sim],
    editor: &str,
    ui: &dyn Fn(&str) -> String,
) -> Value {
    let st = status(Some(sim), refused);
    json!({
        "code": d.code,
        "group": group_key(d.group),
        "group_label": ui(&format!("defense_group_{}", group_key(d.group))),
        "purpose": purpose_key(d.purpose),
        "purpose_label": ui(&format!("defense_purpose_{}", purpose_key(d.purpose))),
        "trigger_kind": trigger_key(d.trigger),
        "trigger_kind_label": ui(&format!("defense_trigger_{}", trigger_key(d.trigger))),
        "trigger": t.trigger,
        "evidence": t.evidence,
        "refused": t.refused,
        "unknown": t.unknown,
        "recovery": t.recovery,
        "withheld": t.withheld,
        "single_stop": gf_model::validate::validate(&sim.plan)
            .warnings
            .iter()
            .any(|w| w.code == "single_stop_channel"),
        "sos": sim.plan.edges.iter().any(|e| e.on == "sos"),
        "reach_by": reach_by(&sim.plan),
        "reach": reach_by(&sim.plan).map(|n| ui(&format!("defense_reach_{n}"))),
        "effects": effects(sim, ui),
        "status": st,
        "status_label": ui(&format!("status_{st}")),
        "adapters": live_adapters(sim),
        "ended": crate::site::ended_word(sim),
        "ended_label": ui(&format!("case_end_{}", crate::site::ended_word(sim))),
        "track": track(sim, ui),
        "refused_run": refused.map(|r| row(r, editor, ui)),
        "also": also.iter().map(|s| row(s, editor, ui)).collect::<Vec<_>>(),
        "photo": d.photo,
    })
}

/// What the build refuses in the defensive family.
pub fn problems(
    family: &[(&str, &str, &Defense, [Option<&DefenseText>; 2])],
    sims: &std::collections::BTreeMap<String, Sim>,
    photo_ready: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut p = Vec::new();
    let mut codes: Vec<&str> = family.iter().map(|(_, _, d, _)| d.code.as_str()).collect();
    codes.sort();
    let gap = |c: &String| NOT_BUILT.iter().any(|(n, _)| n == c);
    let wanted = (1..).map(|i| format!("D{i:02}")).filter(|c| !gap(c));
    if let Some((c, want)) = codes.iter().zip(wanted).find(|(c, want)| *c != want) {
        p.push(format!("defense codes must run from D01 without a gap or a twin: found {c} where {want} belongs"));
    }
    for (id, scenario, d, texts) in family {
        let at = format!("use case '{id}' ({})", d.code);
        for (lang, t) in ["cs", "en"].iter().zip(texts) {
            match t {
                None => p.push(format!("{at}: no {lang}.defense text")),
                Some(t) => {
                    for (what, v) in [
                        ("trigger", &t.trigger),
                        ("refused", &t.refused),
                        ("unknown", &t.unknown),
                        ("recovery", &t.recovery),
                    ] {
                        if v.trim().is_empty() {
                            p.push(format!("{at}: {lang}.defense.{what} is empty"));
                        }
                    }
                    if t.evidence.is_empty() {
                        p.push(format!("{at}: {lang}.defense.evidence lists no evidence"));
                    }
                    if t.withheld.is_empty() {
                        p.push(format!(
                            "{at}: {lang}.defense.withheld says nothing is kept back"
                        ));
                    }
                }
            }
        }
        if let [Some(a), Some(b)] = texts {
            if a.evidence.len() != b.evidence.len() || a.withheld.len() != b.withheld.len() {
                p.push(format!(
                    "{at}: cs and en list a different number of evidence or withheld items"
                ));
            }
        }
        let Some(sim) = sims.get(*scenario) else {
            p.push(format!("{at}: scenario '{scenario}' does not run"));
            continue;
        };
        if sim.plan_json["semantics"] != 2 {
            p.push(format!(
                "{at}: plan '{}' is not under semantics 2 (ADR 0019 §1)",
                sim.plan_json["id"].as_str().unwrap_or("?")
            ));
        }
        let classes: Vec<&str> = actions(&sim.plan).iter().map(|(_, _, _, c)| *c).collect();
        if classes.contains(&"D") {
            p.push(format!(
                "{at}: a class D effect, which no defensive plan may carry (ADR 0019 §5)"
            ));
        }
        match sims.get(&d.refused) {
            None => p.push(format!(
                "{at}: refused scenario '{}' does not run",
                d.refused
            )),
            Some(r) if crate::site::ended_word(r) == "effected" => p.push(format!(
                "{at}: refused scenario '{}' ended in an effect",
                d.refused
            )),
            Some(_) => {}
        }
        if d.refused == *scenario {
            p.push(format!("{at}: the refused run is the run itself"));
        }
        for (i, a) in d.also.iter().enumerate() {
            if !sims.contains_key(a) {
                p.push(format!("{at}: further run '{a}' does not run"));
            }
            if a == *scenario || *a == d.refused || d.also[..i].contains(a) {
                p.push(format!(
                    "{at}: further run '{a}' repeats a run the page already shows"
                ));
            }
        }
        if let Some(why) = photo_ready(&d.photo) {
            p.push(format!("{at}: photograph '{}': {why}", d.photo));
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::Path;

    fn sim(id: &str) -> Sim {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        super::super::simulate(&root, id).unwrap()
    }

    fn ui(key: &str) -> String {
        format!("<{key}>")
    }

    fn block(extra: &str) -> Defense {
        let text = format!(
            "code = \"D01\"\ngroup = \"personal_protection\"\npurpose = \"bundle_handover\"\n\
             trigger = \"duress_reply\"\nphoto = \"defense-blackmail\"\n\
             refused = \"defense-blackmail-refused\"\n{extra}"
        );
        toml::from_str(&text).unwrap()
    }

    fn words() -> DefenseText {
        DefenseText {
            trigger: "t".into(),
            evidence: vec!["e".into()],
            refused: "r".into(),
            unknown: "u".into(),
            recovery: "c".into(),
            withheld: vec!["w".into()],
        }
    }

    /// A plan's English label is worded from the registry in each language, by a key that keeps
    /// only its letters and digits.
    #[test]
    fn a_plan_label_is_worded_by_its_key_in_each_language() {
        assert_eq!(
            label_key("Synthetic instructions for the lawyer (no real content)"),
            "defense_label_synthetic_instructions_for_the_lawyer_no_real_content"
        );
        assert_eq!(label_key("  A--b  "), "defense_label_a_b");
        let site: super::super::SiteFile = toml::from_str(
            &std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../registry/site.toml"),
            )
            .unwrap(),
        )
        .unwrap();
        for f in std::fs::read_dir(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/plans"),
        )
        .unwrap()
        {
            let path = f.unwrap().path();
            if !path.to_string_lossy().contains("/defense-") {
                continue;
            }
            let plan: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            for list in ["recipients", "documents"] {
                for x in plan[list].as_array().into_iter().flatten() {
                    let key = label_key(x["label"].as_str().unwrap());
                    for lang in ["cs", "en"] {
                        let w = site.ui.get(lang).get(&key);
                        assert!(w.is_some_and(|w| !w.trim().is_empty()), "{lang}: {key}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_kind_has_its_key() {
        for g in [
            Group::PersonalProtection,
            Group::Evidence,
            Group::Identity,
            Group::Resilience,
        ] {
            assert!(!group_key(g).is_empty());
        }
        let purposes = [
            (Purpose::PrivateHelp, "private_help"),
            (Purpose::EvidenceCustody, "evidence_custody"),
            (Purpose::BundleHandover, "bundle_handover"),
            (Purpose::PermissionLimit, "permission_limit"),
        ];
        for (p, k) in purposes {
            assert_eq!(purpose_key(p), k);
        }
        let triggers = [
            (Trigger::DuressReply, "duress_reply"),
            (Trigger::OwnSignal, "own_signal"),
            (Trigger::Attestation, "attestation"),
            (Trigger::MissedWindow, "missed_window"),
            (Trigger::Revocation, "revocation"),
            (Trigger::Approval, "approval"),
        ];
        for (t, k) in triggers {
            assert_eq!(trigger_key(t), k);
        }
        let class = |id: &str| actions(&sim(id).plan)[0].3;
        assert_eq!(class("defense-stalking"), "A");
        assert_eq!(class("defense-temporary-delegation"), "C");
    }

    #[test]
    fn a_duress_run_shows_what_the_device_shows_beside_where_its_track_ends() {
        let s = sim("defense-blackmail");
        // The principal's own cycle closes as after a confirmation; the sealed track hands over.
        assert_eq!(principal_view(&s), "confirmed");
        let t = track(&s, &ui);
        assert_eq!(t["principal"], "confirmed");
        assert_eq!(t["principal_label"], "<case_end_confirmed>");
        assert_eq!(t["end"], "effected");
        assert_eq!(t["result"], "effected");
        // A run without a duress reply has no track.
        assert_eq!(track(&sim("defense-blackmail-refused"), &ui), Value::Null);
    }

    #[test]
    fn the_principal_view_names_a_paused_or_unstarted_plan() {
        let refused = sim("defense-blackmail-refused");
        assert_eq!(principal_view(&refused), refused.trace.status.state);
        let mut before = sim("defense-blackmail");
        before.trace.cycles.clear();
        before.trace.status.state = "awaiting".into();
        assert_eq!(principal_view(&before), "scheduled");
    }

    #[test]
    fn the_page_carries_the_refused_run_and_every_further_run_with_its_editor_link() {
        let (s, r) = (
            sim("defense-safe-departure"),
            sim("defense-safe-departure-refused"),
        );
        let also = sim("defense-safe-departure-missed");
        let d = block("also = [\"defense-safe-departure-missed\"]");
        let p = page(&d, &words(), &s, Some(&r), &[&also], "simulace/", &ui);
        assert_eq!(p["code"], "D01");
        assert_eq!(
            p["refused_run"]["scenario"],
            "defense-safe-departure-refused"
        );
        assert_eq!(
            p["refused_run"]["title"],
            "<case_defense-safe-departure-refused>"
        );
        assert_eq!(
            p["refused_run"]["open"],
            "simulace/?template=defense-safe-departure-refused#editor"
        );
        assert_ne!(p["refused_run"]["ended"], "effected");
        assert_eq!(p["also"][0]["scenario"], "defense-safe-departure-missed");
        assert_eq!(
            p["also"][0]["open"],
            "simulace/?template=defense-safe-departure-missed#editor"
        );
        assert_eq!(p["track"], Value::Null);
        assert_eq!(p["effects"][0]["class"], "A");
        assert!(p["adapters"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "action.encrypted_bundle"));
        assert_eq!(p["status"], "simulated");
        // Without a refused run the page names none, and the status is only proposed.
        let p = page(&d, &words(), &s, None, &[], "x/", &ui);
        assert_eq!(p["refused_run"], Value::Null);
        assert_eq!(p["status"], "proposed");
    }

    #[test]
    fn a_further_run_that_does_not_run_or_repeats_a_run_is_refused() {
        let mut sims = BTreeMap::new();
        for id in ["defense-blackmail", "defense-blackmail-refused"] {
            sims.insert(id.to_string(), sim(id));
        }
        let t = words();
        let probs = |d: &Defense| {
            problems(
                &[("blackmail", "defense-blackmail", d, [Some(&t), Some(&t)])],
                &sims,
                &|_| None,
            )
        };
        assert_eq!(probs(&block("")), Vec::<String>::new());
        let p = probs(&block(
            "also = [\"nowhere\", \"defense-blackmail\", \"defense-blackmail-refused\"]",
        ));
        assert!(
            p.iter().any(|x| x.contains("'nowhere' does not run")),
            "{p:?}"
        );
        assert_eq!(
            p.iter().filter(|x| x.contains("repeats a run")).count(),
            2,
            "{p:?}"
        );
        let p = probs(&block("also = [\"nowhere\", \"nowhere\"]"));
        assert!(p.iter().any(|x| x.contains("repeats a run")), "{p:?}");
    }

    #[test]
    fn the_family_refuses_gaps_missing_words_and_a_refused_run_with_an_effect() {
        let mut sims = BTreeMap::new();
        for id in ["defense-blackmail", "defense-blackmail-refused"] {
            sims.insert(id.to_string(), sim(id));
        }
        let mut d = block("");
        d.code = "D02".into();
        let mut empty = words();
        empty.trigger = " ".into();
        empty.evidence.clear();
        empty.withheld.clear();
        let t = words();
        let p = problems(
            &[("blackmail", "defense-blackmail", &d, [Some(&empty), None])],
            &sims,
            &|_| Some("not ready".into()),
        );
        for want in [
            "without a gap",
            "no en.defense",
            "trigger is empty",
            "lists no evidence",
            "nothing is kept back",
            "not ready",
        ] {
            assert!(p.iter().any(|x| x.contains(want)), "{want}: {p:?}");
        }
        let mut uneven = words();
        uneven.evidence.push("more".into());
        let mut d = block("");
        d.refused = "defense-blackmail".into();
        let p = problems(
            &[(
                "blackmail",
                "defense-blackmail",
                &d,
                [Some(&t), Some(&uneven)],
            )],
            &sims,
            &|_| None,
        );
        assert!(p.iter().any(|x| x.contains("different number")), "{p:?}");
        assert!(p.iter().any(|x| x.contains("ended in an effect")), "{p:?}");
        assert!(p.iter().any(|x| x.contains("the run itself")), "{p:?}");
        let p = problems(
            &[("blackmail", "missing", &block(""), [Some(&t), Some(&t)])],
            &sims,
            &|_| None,
        );
        assert!(p.iter().any(|x| x.contains("does not run")), "{p:?}");
        let mut d = block("");
        d.refused = "missing".into();
        let p = problems(
            &[("blackmail", "defense-blackmail", &d, [Some(&t), Some(&t)])],
            &sims,
            &|_| None,
        );
        assert!(
            p.iter()
                .any(|x| x.contains("refused scenario 'missing' does not run")),
            "{p:?}"
        );
    }

    /// The limits a page tells follow its plan: who a call for help and a duress reply leave alone.
    #[test]
    fn the_limits_of_a_call_for_help_are_read_from_the_plan() {
        let of = |id: &str| {
            let p = page(&block(""), &words(), &sim(id), None, &[], "x/", &ui);
            (p["sos"].clone(), p["reach_by"].clone(), p["reach"].clone())
        };
        let reach = |n: u32| {
            (
                json!(false),
                json!(n),
                json!(format!("<defense_reach_{n}>")),
            )
        };
        assert_eq!(of("defense-threatened-witness"), reach(1));
        for id in [
            "blackmail",
            "forced-disable",
            "detention",
            "journalist-under-pressure",
        ] {
            assert_eq!(of(&format!("defense-{id}")), reach(2), "{id}");
        }
        assert_eq!(
            of("defense-duress-reply"),
            (json!(false), Value::Null, Value::Null)
        );
        assert_eq!(
            of("defense-stalking"),
            (json!(true), Value::Null, Value::Null)
        );
    }

    /// Two ways to one effect are one block that names both; two effects are told apart by theirs.
    #[test]
    fn no_panel_tells_two_effects_in_the_same_words() {
        let told = |id: &str| -> Vec<(String, Value)> {
            effects(&sim(id), &ui)
                .iter()
                .map(|e| {
                    (
                        e["heading"].as_str().unwrap().to_string(),
                        e["ways"].clone(),
                    )
                })
                .collect()
        };
        let (silence, duress, sos) = (
            "<defense_way_elapsed>",
            "<defense_way_duress>",
            "<defense_way_sos>",
        );
        let or = "<defense_way_or>";
        assert_eq!(
            told("defense-detention"),
            [(
                format!("<defense_effect> {silence}{or}{duress}"),
                json!(["elapsed", "duress"])
            )]
        );
        assert_eq!(
            told("defense-journalist-under-pressure"),
            [
                (
                    format!("<defense_effect_way> {silence}"),
                    json!(["elapsed"])
                ),
                (format!("<defense_effect_way> {duress}"), json!(["duress"])),
            ]
        );
        for id in ["defense-risky-meeting", "defense-safe-departure"] {
            let all: String = told(id).into_iter().map(|(h, _)| h).collect();
            assert!(all.contains(silence) && all.contains(sos), "{id}: {all}");
        }
        assert_eq!(
            told("defense-blackmail"),
            [("<defense_effect>".to_string(), json!(["duress"]))]
        );
    }

    /// A publication is no defence, and a plan without the rules of semantics 2 is none either.
    #[test]
    fn a_plan_that_publishes_or_lacks_semantics_2_is_refused() {
        let mut s = sim("defense-blackmail");
        for n in &mut s.plan.nodes {
            if let NodeSpec::Action { effect, .. } = &mut n.spec {
                let published =
                    serde_json::json!({"type": "simulated_publish", "document": "doc.x"});
                *effect = serde_json::from_value(published).unwrap();
            }
        }
        s.plan_json["semantics"] = Value::Null;
        let sims = BTreeMap::from([
            ("defense-blackmail".to_string(), s),
            (
                "defense-blackmail-refused".to_string(),
                sim("defense-blackmail-refused"),
            ),
        ]);
        let (d, t) = (block(""), words());
        let of = [("blackmail", "defense-blackmail", &d, [Some(&t), Some(&t)])];
        let p = problems(&of, &sims, &|_| None);
        for want in ["not under semantics 2", "a class D effect"] {
            assert!(p.iter().any(|x| x.contains(want)), "{want}: {p:?}");
        }
    }

    /// A way no adapter stands for is said to be missing, and only a plan that needs no live
    /// adapter would be more than a simulation.
    #[test]
    fn the_status_follows_the_live_adapters_a_plan_needs() {
        let refused = sim("defense-stalking-refused");
        let mut s = sim("defense-stalking");
        s.plan_json["channels"] = serde_json::json!([{"kind": "pigeon"}]);
        let live = live_adapters(&s);
        assert_eq!(live[0]["id"], "pigeon");
        assert_eq!(live[0]["status"], "missing");
        assert_eq!(status(Some(&s), Some(&refused)), "simulated");
        s.plan_json["channels"] = Value::Null;
        s.plan
            .nodes
            .retain(|n| !matches!(n.spec, NodeSpec::Action { .. }));
        assert_eq!(status(Some(&s), Some(&refused)), "implemented");
    }
}
