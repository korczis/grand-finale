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

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Defense {
    /// `D01` to `D20`: unique, and contiguous from `D01`.
    pub code: String,
    pub group: Group,
    pub purpose: Purpose,
    pub trigger: Trigger,
    /// The asset id of its photograph in registry/images/manifest.toml.
    pub photo: String,
    /// The scenario whose run must end without an effect (a forgery, an unknown, a stand-down).
    pub refused: String,
    /// Further pinned runs of the same plan the page shows as their own rows (an answered
    /// checkpoint, an unclear delivery): each must run, and none may repeat another run.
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

/// The five purposes of ADR 0019: separate policies.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    PrivateHelp,
    EvidenceCustody,
    BundleHandover,
    PermissionLimit,
    Publication,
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
    /// A recorded outage or an unclear delivery.
    Outage,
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
        Purpose::Publication => "publication",
    }
}

pub fn trigger_key(t: Trigger) -> &'static str {
    match t {
        Trigger::DuressReply => "duress_reply",
        Trigger::OwnSignal => "own_signal",
        Trigger::Attestation => "attestation",
        Trigger::MissedWindow => "missed_window",
        Trigger::Revocation => "revocation",
        Trigger::Outage => "outage",
        Trigger::Approval => "approval",
    }
}

/// The plan's actions: `[node id, effect json, hold]`.
fn actions(plan: &Value) -> Vec<(String, Value, String)> {
    plan["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["spec"]["type"] == "action")
        .map(|n| {
            let id = n["id"].as_str().unwrap_or_default().to_string();
            let hold = n["spec"]["hold"].as_str().unwrap_or_default().to_string();
            (id, n["spec"]["effect"].clone(), hold)
        })
        .collect()
}

/// The effect class letter of an effect json (ADR 0015 decision 4; the engine's `Effect::class`).
fn class(effect: &Value) -> &'static str {
    match effect["type"].as_str().unwrap_or_default() {
        "safety_notice" => "A",
        "simulated_release" => "C",
        "simulated_publish" => "D",
        "simulated_notify" => "C",
        _ => "?",
    }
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
fn live_adapters(plan: &Value) -> Vec<Value> {
    let mut want: Vec<&str> = Vec::new();
    for c in plan["channels"].as_array().into_iter().flatten() {
        let id = match c["kind"].as_str().unwrap_or_default() {
            "email" => "channel.email.smtp",
            "sms" => "channel.sms.gateway",
            "git" => "channel.git.signed",
            "social" => "channel.social",
            _ => "channel.chain",
        };
        if !want.contains(&id) {
            want.push(id);
        }
    }
    if !actions(plan).is_empty() {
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
            let live = live_adapters(&s.plan_json);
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
    match &sim.trace.duress {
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
    let plan = &sim.plan_json;
    let effects: Vec<Value> = actions(plan)
        .into_iter()
        .map(|(node, e, hold)| {
            let who: Vec<String> = e["recipients"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|r| r.as_str())
                .map(|r| ui(&label_key(&label(plan, "recipients", r))))
                .collect();
            let doc = e["document"]
                .as_str()
                .map(|d| ui(&label_key(&label(plan, "documents", d))));
            let c = class(&e);
            json!({"node": node, "class": c, "class_label": ui(&format!("defense_class_{c}")),
                   "recipients": who, "document": doc, "hold": hold})
        })
        .collect();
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
        "effects": effects,
        "status": st,
        "status_label": ui(&format!("status_{st}")),
        "adapters": live_adapters(plan),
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
    for (i, c) in codes.iter().enumerate() {
        let want = format!("D{:02}", i + 1);
        if *c != want {
            p.push(format!("defense codes must run D01..D{:02} without a gap or a twin: found {c} where {want} belongs", codes.len()));
            break;
        }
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
        let classes: Vec<&str> = actions(&sim.plan_json)
            .iter()
            .map(|(_, e, _)| class(e))
            .collect();
        if classes.contains(&"D") && d.purpose != Purpose::Publication {
            p.push(format!(
                "{at}: a class D effect in a plan whose purpose is not publication (ADR 0019 §5)"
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
            (Purpose::Publication, "publication"),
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
            (Trigger::Outage, "outage"),
            (Trigger::Approval, "approval"),
        ];
        for (t, k) in triggers {
            assert_eq!(trigger_key(t), k);
        }
        assert_eq!(class(&json!({"type": "safety_notice"})), "A");
        assert_eq!(class(&json!({"type": "simulated_publish"})), "D");
        assert_eq!(class(&json!({"type": "simulated_notify"})), "C");
        assert_eq!(class(&json!({"type": "other"})), "?");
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
            sim("defense-provider-blocked"),
            sim("defense-provider-blocked-refused"),
        );
        let also = sim("defense-provider-blocked-unclear");
        let d = block("also = [\"defense-provider-blocked-unclear\"]");
        let p = page(&d, &words(), &s, Some(&r), &[&also], "simulace/", &ui);
        assert_eq!(p["code"], "D01");
        assert_eq!(
            p["refused_run"]["scenario"],
            "defense-provider-blocked-refused"
        );
        assert_eq!(
            p["refused_run"]["title"],
            "<case_defense-provider-blocked-refused>"
        );
        assert_eq!(
            p["refused_run"]["open"],
            "simulace/?template=defense-provider-blocked-refused#editor"
        );
        assert_ne!(p["refused_run"]["ended"], "effected");
        assert_eq!(p["also"][0]["scenario"], "defense-provider-blocked-unclear");
        assert_eq!(
            p["also"][0]["open"],
            "simulace/?template=defense-provider-blocked-unclear#editor"
        );
        assert_eq!(p["track"], Value::Null);
        assert_eq!(p["effects"][0]["class"], "C");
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
}
