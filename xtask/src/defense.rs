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
    GROUPS.iter().find(|(x, _)| *x == g).map(|(_, k)| *k).unwrap_or("resilience")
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

/// What the page shows of the defense: every fact derived, the words from the registry.
pub fn page(
    d: &Defense,
    t: &DefenseText,
    sim: &Sim,
    refused: Option<&Sim>,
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
                .map(|r| label(plan, "recipients", r))
                .collect();
            let doc = e["document"].as_str().map(|d| label(plan, "documents", d));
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
        "refused_run": refused.map(|r| json!({"scenario": r.scenario, "ended": crate::site::ended_word(r)})),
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
                    for (what, v) in [("trigger", &t.trigger), ("refused", &t.refused), ("unknown", &t.unknown), ("recovery", &t.recovery)] {
                        if v.trim().is_empty() {
                            p.push(format!("{at}: {lang}.defense.{what} is empty"));
                        }
                    }
                    if t.evidence.is_empty() {
                        p.push(format!("{at}: {lang}.defense.evidence lists no evidence"));
                    }
                    if t.withheld.is_empty() {
                        p.push(format!("{at}: {lang}.defense.withheld says nothing is kept back"));
                    }
                }
            }
        }
        if let [Some(a), Some(b)] = texts {
            if a.evidence.len() != b.evidence.len() || a.withheld.len() != b.withheld.len() {
                p.push(format!("{at}: cs and en list a different number of evidence or withheld items"));
            }
        }
        let Some(sim) = sims.get(*scenario) else {
            p.push(format!("{at}: scenario '{scenario}' does not run"));
            continue;
        };
        if sim.plan_json["semantics"] != 2 {
            p.push(format!("{at}: plan '{}' is not under semantics 2 (ADR 0019 §1)", sim.plan_json["id"].as_str().unwrap_or("?")));
        }
        let classes: Vec<&str> = actions(&sim.plan_json).iter().map(|(_, e, _)| class(e)).collect();
        if classes.contains(&"D") && d.purpose != Purpose::Publication {
            p.push(format!("{at}: a class D effect in a plan whose purpose is not publication (ADR 0019 §5)"));
        }
        match sims.get(&d.refused) {
            None => p.push(format!("{at}: refused scenario '{}' does not run", d.refused)),
            Some(r) if crate::site::ended_word(r) == "effected" => p.push(format!(
                "{at}: refused scenario '{}' ended in an effect",
                d.refused
            )),
            Some(_) => {}
        }
        if d.refused == *scenario {
            p.push(format!("{at}: the refused run is the run itself"));
        }
        if let Some(why) = photo_ready(&d.photo) {
            p.push(format!("{at}: photograph '{}': {why}", d.photo));
        }
    }
    p
}
