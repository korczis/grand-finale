//! The graph projection `grand-finale.graph/v1`: a plan as the nodes and labelled edges the
//! site's graph component draws. `cargo xtask gen` writes one file per fixture plan and language
//! under `site/static/gen/graph/`, and the browser engine projects the plan being edited
//! (gf-wasm, op `project`), so a drawing made ahead and one made live cannot differ.
//! It is derived from the typed plan and gf-model's node-kind registry, never written by hand,
//! and carries no layout: the browser lays it out with ELK, and the plan's `ui` positions (which
//! the authorized digest excludes) are not read, so no visual field can reach authorization.

use crate::time::parse_span;
use crate::{CycleResult, Effect, NodeSpec, Plan, NODE_KINDS};
use serde_json::{json, Value};

/// The contract name every projection file carries.
pub const SCHEMA: &str = "grand-finale.graph/v1";

/// The outcomes a reader gets in words (`outcome_<id>`): every outcome of every node kind and the
/// routes the reference policies choose. A route the principal named keeps the principal's name.
pub const WORDED: [&str; 14] = [
    "due",
    "issued",
    "unknown",
    "confirmed",
    "elapsed",
    "sos",
    "duress",
    "contact",
    "collected",
    "met",
    "unmet",
    "escalate",
    "recheck",
    "review",
];

/// One plan projected for one language. `ui` reads the language's strings: `nodename_<kind>` and
/// `node_<kind>` name and describe a kind, `outcome_<id>` words an outcome, `graph_sub_*` and `unit_*` word a node's parameters
/// (see [`sub`]); `source` is the plan file the projection was read from.
pub fn project(plan: &Plan, digest: &str, source: &str, ui: impl Fn(&str) -> String) -> Value {
    let said = |outcome: &str| match WORDED.contains(&outcome) {
        true => ui(&format!("outcome_{outcome}")),
        false => outcome.to_string(),
    };
    let nodes: Vec<Value> = plan
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let kind = n.spec.kind();
            let info = n.spec.info();
            // A terminal action's effect is simulated in this release; every other node is
            // evaluated by the engine itself.
            let status = if kind == "action" {
                "simulated"
            } else {
                "implemented"
            };
            let wired: Vec<&str> = plan
                .edges
                .iter()
                .filter(|e| e.from == n.id)
                .map(|e| e.on.as_str())
                .collect();
            let open: Vec<String> = n
                .spec
                .outcomes()
                .into_iter()
                .filter(|o| !wired.contains(&o.as_str()))
                .collect();
            json!({
                "id": n.id,
                "kind": kind,
                "kind_name": ui(&format!("nodename_{kind}")),
                "kind_text": ui(&format!("node_{kind}")),
                "label": n.label,
                "sub": sub(&n.spec, plan, &ui),
                "status": status,
                "terminal": info.terminal,
                "outcomes": n.spec.outcomes(),
                "outcome_names": n.spec.outcomes().iter().map(|o| said(o)).collect::<Vec<_>>(),
                "unwired": open,
                "source": format!("{source}#/nodes/{i}"),
            })
        })
        .collect();
    let edges: Vec<Value> = plan
        .edges
        .iter()
        .map(|e| {
            // The target in the page's language: its kind's name, never the plan's own label.
            let to_label = plan
                .node(&e.to)
                .map(|n| ui(&format!("nodename_{}", n.spec.kind())))
                .unwrap_or_default();
            json!({"id": edge_id(&e.from, &e.on), "from": e.from, "to": e.to, "outcome": e.on,
                   "outcome_name": said(&e.on), "to_label": to_label})
        })
        .collect();
    json!({
        "schema": SCHEMA,
        "plan": plan.id,
        "revision": plan.revision,
        "title": plan.title,
        "plan_digest": digest,
        "source": source,
        "kinds": NODE_KINDS.iter().map(|k| k.kind).collect::<Vec<_>>(),
        "nodes": nodes,
        "edges": edges,
    })
}

/// A node's parameters in words, in the language `ui` reads: the drawing's second line. The plan's
/// own `label` is the principal's text in whatever language they wrote it; this line is derived
/// from the typed spec, so both languages say the same thing and it cannot go stale. A template
/// (`graph_sub_<kind>`) names its values in braces; a count takes its noun from `unit_<noun>`
/// (`one|few|many`, the Czech three forms; English repeats its plural).
pub fn sub(spec: &NodeSpec, plan: &Plan, ui: &impl Fn(&str) -> String) -> String {
    let fill = |key: &str, vals: &[(&str, String)]| {
        vals.iter()
            .fold(ui(key), |t, (k, v)| t.replace(&format!("{{{k}}}"), v))
    };
    let span = |s: &str| match parse_span(s) {
        Ok(secs) if secs % 86_400 == 0 => count(secs / 86_400, &ui("unit_day")),
        Ok(secs) if secs % 3_600 == 0 => count(secs / 3_600, &ui("unit_hour")),
        Ok(secs) => count(secs / 60, &ui("unit_minute")),
        Err(_) => s.to_string(),
    };
    match spec {
        NodeSpec::Schedule { every, .. } => fill("graph_sub_schedule", &[("every", span(every))]),
        NodeSpec::Challenge { channels, .. } => fill(
            "graph_sub_challenge",
            &[(
                "channels",
                count(channels.len() as i64, &ui("unit_channel")),
            )],
        ),
        NodeSpec::Window { duration, .. } => {
            fill("graph_sub_window", &[("duration", span(duration))])
        }
        NodeSpec::Branch { .. } => ui("graph_sub_branch"),
        // A `grace` policy replaces the default wait within its bounds, so the bounds are what
        // holds; the default alone would name a time the engine may not keep.
        NodeSpec::Attestation {
            friends,
            duration,
            grace,
            min_grace,
            max_grace,
            ..
        } => fill(
            if grace.is_some() {
                "graph_sub_attestation_policy"
            } else {
                "graph_sub_attestation"
            },
            &[
                ("friends", count(friends.len() as i64, &ui("unit_friend"))),
                ("duration", span(duration)),
                ("min", span(min_grace)),
                ("max", span(max_grace)),
            ],
        ),
        NodeSpec::Quorum {
            attestation,
            threshold,
            raise,
        } => {
            let n = plan
                .node(attestation)
                .map(|a| match &a.spec {
                    NodeSpec::Attestation { friends, .. } => friends.len(),
                    _ => 0,
                })
                .unwrap_or_default();
            fill(
                if raise.is_some() {
                    "graph_sub_quorum_policy"
                } else {
                    "graph_sub_quorum"
                },
                &[("threshold", threshold.to_string()), ("n", n.to_string())],
            )
        }
        NodeSpec::Action { effect, hold, .. } => {
            // Every effect is named here, so a new one does not compile until it says who gets it.
            let recipients = match effect {
                Effect::SimulatedRelease { recipients, .. }
                | Effect::SimulatedNotify { recipients, .. }
                | Effect::SafetyNotice { recipients, .. }
                | Effect::GrantAccess { recipients, .. }
                | Effect::TransferOwnership { recipients, .. } => {
                    count(recipients.len() as i64, &ui("unit_recipient"))
                }
                Effect::SimulatedPublish { .. } | Effect::ChangeState { .. } => {
                    ui("graph_sub_public")
                }
            };
            fill(
                "graph_sub_action",
                &[("hold", span(hold)), ("recipients", recipients)],
            )
        }
        NodeSpec::Pause { .. } => ui("graph_sub_pause"),
        NodeSpec::Complete { result } => ui(match result {
            CycleResult::Confirmed => "graph_sub_complete_confirmed",
            CycleResult::Missed => "graph_sub_complete_missed",
        }),
    }
}

/// A length of time in words, largest unit first, units of zero left out: `1 day 18 hours`.
/// `ui` reads `unit_day`, `unit_hour` and `unit_minute`.
pub fn lasting(secs: i64, ui: impl Fn(&str) -> String) -> String {
    let parts = [
        (secs / 86_400, "unit_day"),
        (secs % 86_400 / 3_600, "unit_hour"),
        (secs % 3_600 / 60, "unit_minute"),
    ];
    parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| count(*n, &ui(unit)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `n` with its noun: `forms` is `one|few|many` (1; 2 to 4; anything else).
pub(crate) fn count(n: i64, forms: &str) -> String {
    let f: Vec<&str> = forms.split('|').collect();
    let pick = match n {
        1 => 0,
        2..=4 => 1,
        _ => 2,
    };
    format!(
        "{n} {}",
        f.get(pick).or(f.last()).copied().unwrap_or_default()
    )
}

/// An edge is named by where it starts and the outcome that takes it. A valid plan has one edge per
/// (node, outcome), so there this is unique and stable across revisions that keep the wiring; in a
/// plan the validator refuses, two edges may share it, and the drawing shows the first.
pub fn edge_id(from: &str, outcome: &str) -> String {
    format!("{from}:{outcome}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Edge;
    use proptest::prelude::*;
    use std::collections::BTreeSet;

    fn reference() -> Plan {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn a_length_of_time_is_said_in_its_units() {
        let ui = |k: &str| match k {
            "unit_day" => "den|dny|dní".to_string(),
            "unit_hour" => "hodina|hodiny|hodin".to_string(),
            _ => "minuta|minuty|minut".to_string(),
        };
        assert_eq!(lasting(7 * 86_400, ui), "7 dní");
        assert_eq!(lasting(86_400 + 18 * 3_600, ui), "1 den 18 hodin");
        assert_eq!(lasting(3_600 + 120, ui), "1 hodina 2 minuty");
        assert_eq!(lasting(0, ui), "");
    }

    /// A reader never meets an engine id for an outcome the engine itself defines; a route the
    /// principal named is theirs and stays as they wrote it.
    #[test]
    fn outcomes_are_worded_and_a_plan_s_own_route_keeps_its_name() {
        let mut plan = reference();
        let words = |k: &str| format!("w:{k}");
        let g = project(&plan, "d", "s", words);
        for (n, node) in g["nodes"].as_array().unwrap().iter().zip(&plan.nodes) {
            let ids = node.spec.outcomes();
            let named: Vec<String> = ids.iter().map(|o| format!("w:outcome_{o}")).collect();
            assert_eq!(n["outcome_names"], json!(named), "{}", node.id);
        }
        for e in g["edges"].as_array().unwrap() {
            let id = e["outcome"].as_str().unwrap();
            assert_eq!(e["outcome_name"], format!("w:outcome_{id}"));
        }
        plan.edges[0].on = "my-route".into();
        assert_eq!(
            project(&plan, "d", "s", words)["edges"][0]["outcome_name"],
            "my-route"
        );
    }

    #[test]
    fn every_node_and_edge_is_projected_with_unique_ids_and_no_layout() {
        let plan = reference();
        let g = project(&plan, "d", "fixtures/plans/journalist.plan.json", |k| {
            format!("N {k}")
        });
        assert_eq!(g["schema"], SCHEMA);
        assert_eq!(g["nodes"].as_array().unwrap().len(), plan.nodes.len());
        assert_eq!(g["edges"].as_array().unwrap().len(), plan.edges.len());
        let mut ids: Vec<&str> = g["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), plan.edges.len(), "edge ids are unique");
        let text = g.to_string();
        assert!(
            !text.contains("\"ui\""),
            "no layout field reaches the projection"
        );
        let action = g["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["kind"] == "action")
            .unwrap();
        assert_eq!(action["status"], "simulated");
        assert_eq!(action["kind_name"], "N nodename_action");
        assert_eq!(action["kind_text"], "N node_action");
        assert!(action["source"].as_str().unwrap().contains("#/nodes/"));
    }

    /// A message counts whom it reaches, and a count of friends nobody asked is of none.
    #[test]
    fn a_message_counts_its_recipients_and_a_lost_attestation_counts_nobody() {
        let mut plan = reference();
        let ui = |k: &str| match k {
            "graph_sub_action" => "{recipients}".to_string(),
            "graph_sub_quorum" | "graph_sub_quorum_policy" => "{threshold}/{n}".to_string(),
            other => other.to_string(),
        };
        for n in &mut plan.nodes {
            match &mut n.spec {
                NodeSpec::Action { effect, .. } => {
                    *effect = Effect::SimulatedNotify {
                        recipients: vec!["rcpt.editor".into()],
                        message: "x".into(),
                    }
                }
                NodeSpec::Quorum { attestation, .. } => *attestation = "review".into(),
                _ => {}
            }
        }
        let line = |kind: &str| {
            let n = plan.nodes.iter().find(|n| n.spec.kind() == kind).unwrap();
            sub(&n.spec, &plan, &ui)
        };
        assert!(line("action").starts_with('1'), "{}", line("action"));
        assert_eq!(line("quorum"), "2/0");
    }

    /// A public effect names no recipients, so the drawing says who gets it instead of "0".
    #[test]
    fn a_public_effect_says_it_is_public_and_a_notice_counts_its_recipients() {
        let mut plan = reference();
        let mut line = |to: Effect| {
            let i = plan
                .nodes
                .iter()
                .position(|n| n.spec.kind() == "action")
                .unwrap();
            if let NodeSpec::Action { effect, .. } = &mut plan.nodes[i].spec {
                *effect = to;
            }
            sub(&plan.nodes[i].spec, &plan, &|k: &str| match k {
                "graph_sub_action" => "{recipients}".to_string(),
                other => other.to_string(),
            })
        };
        let public = Effect::SimulatedPublish {
            document: "d".into(),
        };
        assert_eq!(line(public), "graph_sub_public");
        let notice = Effect::SafetyNotice {
            recipients: vec!["a".into(), "b".into()],
            reason: crate::plan::NoticeReason::Sos,
        };
        assert!(line(notice).starts_with("2 "));
    }

    /// The Czech and English words the site uses, for every node kind of every fixture plan.
    fn words(lang: &str) -> impl Fn(&str) -> String {
        let cs = lang == "cs";
        move |k: &str| {
            match (k, cs) {
                ("graph_sub_schedule", true) => "jednou za {every}",
                ("graph_sub_schedule", false) => "once every {every}",
                ("graph_sub_challenge", true) => "na {channels}",
                ("graph_sub_window", true) => "{duration} na odpověď",
                ("graph_sub_attestation", true) => "{friends}, {duration}",
                ("graph_sub_attestation_policy", true) => {
                    "{friends}, {min} až {max} podle politiky"
                }
                ("graph_sub_quorum", true) => "aspoň {threshold} z {n}",
                ("graph_sub_quorum_policy", true) => "aspoň {threshold} z {n}, i víc",
                ("graph_sub_action", true) => "lhůta {hold}, {recipients}",
                ("unit_day", true) => "den|dny|dní",
                ("unit_day", false) => "day|days|days",
                ("unit_hour", true) => "hodina|hodiny|hodin",
                ("unit_minute", true) => "minuta|minuty|minut",
                ("unit_channel", true) => "kanál|kanály|kanálů",
                ("unit_friend", true) => "přítel|přátelé|přátel",
                ("unit_recipient", true) => "příjemce|příjemci|příjemců",
                (other, _) => other,
            }
            .to_string()
        }
    }

    #[test]
    fn the_second_line_is_worded_from_the_spec_in_each_language() {
        let plan = reference();
        let cs = project(&plan, "d", "s", words("cs"));
        let en = project(&plan, "d", "s", words("en"));
        let sub = |g: &Value, id: &str| {
            g["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == id)
                .unwrap()["sub"]
                .as_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(sub(&cs, "schedule"), "jednou za 14 dní");
        assert_eq!(sub(&en, "schedule"), "once every 14 days");
        assert_eq!(sub(&cs, "window"), "7 dní na odpověď");
        let challenge = sub(&cs, "challenge");
        assert!(challenge.starts_with("na "), "{challenge}");
        for g in [&cs, &en] {
            for n in g["nodes"].as_array().unwrap() {
                let s = n["sub"].as_str().unwrap();
                assert!(!s.is_empty() && !s.contains('{'), "{}: {s}", n["id"]);
            }
        }
    }

    /// Where a policy may move a value, the drawing says so instead of naming the default alone.
    #[test]
    fn a_value_a_policy_may_move_is_drawn_as_its_bounds() {
        let mut plan = reference();
        let line = |plan: &Plan, kind: &str| {
            let n = plan.nodes.iter().find(|n| n.spec.kind() == kind).unwrap();
            sub(&n.spec, plan, &words("cs"))
        };
        assert_eq!(
            line(&plan, "attestation"),
            "3 přátelé, 1 den až 7 dní podle politiky"
        );
        assert_eq!(line(&plan, "quorum"), "aspoň 2 z 3, i víc");
        for n in &mut plan.nodes {
            match &mut n.spec {
                NodeSpec::Attestation { grace, .. } => *grace = None,
                NodeSpec::Quorum { raise, .. } => *raise = None,
                _ => {}
            }
        }
        assert_eq!(line(&plan, "attestation"), "3 přátelé, 3 dny");
        assert_eq!(line(&plan, "quorum"), "aspoň 2 z 3");
    }

    #[test]
    fn counts_take_their_form_and_spans_their_unit() {
        let forms = "den|dny|dní";
        assert_eq!(count(1, forms), "1 den");
        assert_eq!(count(3, forms), "3 dny");
        assert_eq!(count(5, forms), "5 dní");
        assert_eq!(count(0, forms), "0 dní");
        assert_eq!(count(2, "day|days|days"), "2 days");
        assert_eq!(
            count(7, "only"),
            "7 only",
            "a missing form falls back to the last one"
        );
        let plan = reference();
        let w = words("cs");
        let mut spec = plan.nodes[0].spec.clone();
        for (every, want) in [
            ("6h", "jednou za 6 hodin"),
            ("90m", "jednou za 90 minut"),
            ("nonsense", "jednou za nonsense"),
        ] {
            if let NodeSpec::Schedule { every: e, .. } = &mut spec {
                *e = every.to_string();
            }
            assert_eq!(sub(&spec, &plan, &w), want);
        }
    }

    #[test]
    fn reader_text_names_the_threshold_in_words() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registry");
        for file in ["site.toml", "rules.toml"] {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            let words: Vec<&str> = text
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .collect();
            for pair in words.windows(2) {
                let broken = pair[0] == "k" && ["různých", "distinct"].contains(&pair[1]);
                assert!(!broken, "{file}: `{pair:?}` reads as a broken template");
            }
        }
    }

    #[test]
    fn a_plan_without_steps_is_projected_empty() {
        let mut plan = reference();
        plan.nodes.clear();
        let g = project(&plan, "d", "s", |k| k.to_string());
        assert_eq!(g["nodes"], json!([]));
        assert_eq!(g["edges"].as_array().unwrap().len(), plan.edges.len());
    }

    /// Every plan the repository ships, the starting points of the plans below.
    fn fixtures() -> Vec<Plan> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans");
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| p.to_string_lossy().ends_with(".plan.json"))
            .collect();
        files.sort();
        files
            .iter()
            .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
            .collect()
    }

    /// A plan as somebody in the middle of editing may have it: steps missing, reordered and
    /// renamed, two steps under one name, connections cut, doubled, led elsewhere (also to a step
    /// that is gone) and given an outcome of the principal's own, branches with other routes. Most
    /// of them are not valid plans, and the editor draws them too.
    fn edited() -> impl Strategy<Value = Plan> {
        let plans = fixtures();
        assert!(plans.len() > 1, "the plans were not found");
        (
            proptest::sample::select(plans),
            any::<[u64; 5]>(),
            "[a-z][a-z0-9._-]{0,12}",
            "\\PC{0,24}",
        )
            .prop_map(|(mut plan, [drop, cut, lead, turn, twice], word, label)| {
                let bit = |mask: u64, i: usize| mask >> (i % 64) & 1 == 1;
                let names: Vec<String> = plan.nodes.iter().map(|n| n.id.clone()).collect();
                let mut i = 0;
                plan.nodes.retain(|_| {
                    i += 1;
                    !bit(drop, i) || !bit(cut, i)
                });
                let by = turn as usize % plan.nodes.len().max(1);
                plan.nodes.rotate_left(by);
                if let Some(n) = plan.nodes.first_mut() {
                    let old = std::mem::replace(&mut n.id, format!("{word}-renamed"));
                    n.label = label;
                    for e in &mut plan.edges {
                        for end in [&mut e.from, &mut e.to] {
                            if *end == old {
                                *end = n.id.clone();
                            }
                        }
                    }
                }
                let mut i = 0;
                plan.edges.retain(|_| {
                    i += 1;
                    !bit(cut, i)
                });
                for (i, e) in plan.edges.iter_mut().enumerate() {
                    if bit(lead, i) {
                        e.to = names[(turn as usize).wrapping_add(i) % names.len()].clone();
                    }
                    if bit(lead, i + 32) {
                        e.on = format!("{word}-{i}");
                    }
                }
                for n in &mut plan.nodes {
                    if let NodeSpec::Branch { routes, .. } = &mut n.spec {
                        let by = turn as usize % routes.len().max(1);
                        routes.rotate_left(by);
                        routes.push(format!("{word}-route"));
                    }
                }
                if bit(twice, 0) && plan.nodes.len() > 1 {
                    plan.nodes[1].id = plan.nodes[0].id.clone();
                }
                if let Some(e) = plan.edges.first().cloned().filter(|_| bit(twice, 1)) {
                    plan.edges.push(Edge {
                        to: names[0].clone(),
                        ..e
                    });
                }
                plan
            })
    }

    proptest! {
        /// The drawing shows the plan and nothing else: every step and connection once, in the
        /// plan's order, under the ids the engine uses, and an outcome that leads nowhere is
        /// listed as such instead of being drawn.
        #[test]
        fn the_projection_adds_nothing_and_keeps_every_id(plan in edited()) {
            let g = project(&plan, "d", "plan.json", |k| k.to_string());
            let text = |v: &Value| v.as_str().unwrap().to_string();
            let list = |v: &Value| v.as_array().unwrap().iter().map(text).collect::<Vec<_>>();

            let nodes = g["nodes"].as_array().unwrap();
            prop_assert_eq!(nodes.len(), plan.nodes.len());
            let file = serde_json::to_value(&plan).unwrap();
            for (drawn, n) in nodes.iter().zip(&plan.nodes) {
                prop_assert_eq!(text(&drawn["id"]), n.id.clone());
                prop_assert_eq!(text(&drawn["kind"]), n.spec.kind());
                prop_assert_eq!(list(&drawn["outcomes"]), n.spec.outcomes());
                let led: BTreeSet<&str> = plan.edges.iter()
                    .filter(|e| e.from == n.id).map(|e| e.on.as_str()).collect();
                let open: Vec<String> = n.spec.outcomes().into_iter()
                    .filter(|o| !led.contains(o.as_str())).collect();
                prop_assert_eq!(list(&drawn["unwired"]), open);
                // The place it names in the plan's file is this very step.
                let source = text(&drawn["source"]);
                let at = source.strip_prefix("plan.json#").unwrap();
                prop_assert_eq!(text(&file.pointer(at).unwrap()["id"]), n.id.clone());
            }

            let drawn: Vec<[String; 3]> = g["edges"].as_array().unwrap().iter()
                .map(|e| [text(&e["from"]), text(&e["outcome"]), text(&e["to"])]).collect();
            let wired: Vec<[String; 3]> = plan.edges.iter()
                .map(|e| [e.from.clone(), e.on.clone(), e.to.clone()]).collect();
            prop_assert_eq!(drawn, wired);
            for (e, of) in g["edges"].as_array().unwrap().iter().zip(&plan.edges) {
                prop_assert_eq!(text(&e["id"]), edge_id(&of.from, &of.on));
            }
            // Two connections share a name only where the plan itself leads one outcome twice.
            let ids: BTreeSet<String> = plan.edges.iter().map(|e| edge_id(&e.from, &e.on)).collect();
            let led: BTreeSet<(&str, &str)> = plan.edges.iter()
                .map(|e| (e.from.as_str(), e.on.as_str())).collect();
            prop_assert_eq!(ids.len(), led.len());
        }

        /// Neither the language nor the place of a box in the editor changes what is drawn.
        #[test]
        fn words_and_layout_change_no_id_and_no_connection(plan in edited(), word in "\\PC{0,12}", x in any::<i32>()) {
            let bare = |g: &Value| {
                let pick = |list: &str, keys: &[&str]| g[list].as_array().unwrap().iter()
                    .map(|v| keys.iter().map(|k| v[*k].clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
                (pick("nodes", &["id", "kind", "outcomes", "unwired", "status", "terminal"]),
                 pick("edges", &["id", "from", "to", "outcome"]))
            };
            let plain = project(&plan, "d", "s", |k| k.to_string());
            let other = project(&plan, "d", "s", |_| word.clone());
            prop_assert_eq!(bare(&plain), bare(&other));
            let mut moved = plan.clone();
            for n in &mut moved.nodes {
                n.ui = serde_json::from_value(json!({"x": x, "y": -(x / 2)})).unwrap();
            }
            prop_assert_eq!(project(&moved, "d", "s", |k| k.to_string()), plain);
        }
    }
}
