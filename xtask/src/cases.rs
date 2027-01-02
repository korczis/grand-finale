//! The situations of the how-it-works page ("what happens when ...") and of the Academy's lessons:
//! an engine run projected for one language as `grand-finale.case/v1`. Nothing is written by
//! hand but a plain name (`case_<scenario>` in registry/site.toml): the steps, the edge that led
//! to each node, the moments of the timeline, what the effect was allowed to do at every step and
//! how the last cycle ended all come from the engine's trace.

use super::{graph_src, offset, sim_summary, steps, Ctx, Registry, Sim};
use gf_engine::eval::{Event, Trace};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The contract name every case file carries.
pub const SCHEMA: &str = "grand-finale.case/v1";

/// How a last cycle can end, in the order the page groups the situations.
const GROUPS: [&str; 4] = ["confirmed", "cancelled", "paused", "effected"];

/// The file a case is written to, under `site/static/`.
pub fn path(scenario: &str, lang: &str) -> String {
    format!("gen/cases/{scenario}.{lang}.json")
}

/// Every scenario that runs the same authorized plan as `reference`, grouped by how it ends and
/// then by length, the reference itself included.
pub fn on_plan_of(ctx: &mut Ctx, reference: &str) -> Vec<String> {
    let digest = ctx.sims[reference].trace.plan_digest.clone();
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    let mut unknown = Vec::new();
    for s in ctx.sims.values().filter(|s| s.trace.plan_digest == digest) {
        let end = ending(&s.trace);
        match GROUPS.iter().position(|g| *g == end) {
            Some(g) => found.push((g, s.trace.events.len(), s.scenario.clone())),
            None => unknown.push(format!(
                "{}: no group for a cycle that ends '{end}'",
                s.scenario
            )),
        }
    }
    for u in unknown {
        ctx.problem(u);
    }
    found.sort();
    found.into_iter().map(|(_, _, s)| s).collect()
}

/// Every scenario a page plays: those on the reference plan and those of the use cases, which the
/// lessons and the guide rehearse and which may run another plan.
pub fn played(ctx: &mut Ctx, reference: &str) -> BTreeSet<String> {
    let mut all: BTreeSet<String> = on_plan_of(ctx, reference).into_iter().collect();
    all.extend(ctx.reg.use_cases.iter().map(|u| u.scenario.clone()));
    // A defensive use case pins its refused run and its further runs: each is played too, so it
    // has its flowchart, its case and its API document (I0402).
    all.extend(pinned(ctx.reg).map(String::from));
    all
}

/// The runs the defensive use cases pin beside their own: each refused run and further run.
pub fn pinned(reg: &Registry) -> impl Iterator<Item = &str> {
    reg.use_cases
        .iter()
        .filter_map(|u| u.defense.as_ref())
        .flat_map(|d| std::iter::once(&d.refused).chain(&d.also))
        .map(String::as_str)
}

/// Where a reader replays a pinned defensive run: the editor, loaded with that run, since it has
/// no page of its own.
pub fn pinned_editor(reg: &Registry, id: &str, lang: &str) -> Option<String> {
    pinned(reg).any(|p| p == id).then(|| {
        format!(
            "{}?template={id}#editor",
            super::route(super::Kind::Simulate, lang, None)
        )
    })
}

/// The distinct graph projections of some case summaries, in their order.
pub fn graphs(cases: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for c in cases {
        if !out.contains(&c["graph"]) {
            out.push(c["graph"].clone());
        }
    }
    out
}

/// The path every cycle of a run took, in the shape of the engine's trace, so the graph marks it
/// as it marks a run in the browser.
pub fn path_taken(t: &Trace) -> Value {
    let cycles: Vec<Value> = t
        .cycles
        .iter()
        .map(|c| {
            let path: Vec<Value> = c
                .path
                .iter()
                .map(|s| json!({"node": s.node, "outcome": s.outcome}))
                .collect();
            json!({ "path": path })
        })
        .collect();
    json!({ "cycles": cycles })
}

/// The result of the last cycle the trace holds.
pub fn ending(t: &Trace) -> String {
    // A duress reply's sealed track is what such a run is about (ADR 0019 §3): the principal's own
    // cycle closes as after a confirmation, and the defense block shows that view beside it.
    if let Some(d) = t.duress.last() {
        return d.cycle.result.clone();
    }
    t.cycles
        .last()
        .map(|c| c.result.clone())
        .unwrap_or_default()
}

/// One situation with its steps, for its JSON file.
pub fn project(ctx: &mut Ctx, scenario: &str, lang: &str) -> Value {
    let mut st = steps(ctx, scenario, lang);
    let summary = sim_summary(ctx, scenario, lang);
    let reg = ctx.reg;
    let sim = &ctx.sims[scenario];
    let events = &sim.trace.events;
    // An event on no node (a stand-down closing the cycle, a duplicate) happens while the plan
    // stands where the step before it left it, so the graph keeps that place.
    let (mut node, mut edge) = (String::new(), String::new());
    let run = super::runs::of(ctx, scenario, &st, lang);
    let (mut plan_nodes, mut plan_edges) = (Vec::new(), Vec::new());
    let mut plan_names: Vec<String> = Vec::new();
    for (i, v) in st.iter_mut().enumerate() {
        if let Some(n) = &events[i].node {
            node = n.clone();
            edge = entered_by(&sim.trace, &events[i]);
        }
        let kind = super::node_kind(&sim.plan, Some(&node)).unwrap_or("schedule");
        let gate = gate(sim, i);
        plan_nodes.push(node.clone());
        plan_edges.push(edge.clone());
        v["node"] = json!(run.nodes[i]);
        v["node_kind"] = json!(kind);
        // A step names its place on the drawing it is shown on: the run's here, the plan's below.
        v["node_name"] = json!(run.name(i));
        plan_names.push(reg.ui(lang, &format!("nodename_{kind}")));
        v["edge"] = json!(run.edges[i]);
        v["gate"] = json!(gate);
        let word = match gate {
            "released" if super::worded(sim, "effected") == "notified" => "notified",
            g => g,
        };
        v["gate_label"] = json!(reg.ui(lang, &format!("gate_{word}")));
    }
    let story = reg.use_cases.iter().find(|u| u.scenario == scenario);
    let end = ending(&sim.trace);
    let mut out = json!({
        "schema": SCHEMA,
        "id": scenario,
        "title": reg.ui(lang, &format!("case_{scenario}")),
        "end": end,
        "end_label": reg.ui(lang, &format!("case_end_{}", super::worded(sim, &end))),
        "data": summary["data"],
        // The run's own flowchart; its steps name the nodes and edges of this one.
        "graph": super::runs::src(scenario, lang),
        // The same steps on the graph of the whole plan, for the page that explains the plan.
        "plan": {
            "graph": graph_src(sim, lang), "path": path_taken(&sim.trace),
            "nodes": plan_nodes, "edges": plan_edges, "names": plan_names,
        },
        "plan_digest": summary["plan_digest"],
        "trace_digest": summary["trace_digest"],
        "released": summary["released"],
        "decided": decided(events, &end).map(|i| st[i].clone()),
        "moments": moments(sim, &st),
        "steps": st,
    });
    if let Some(u) = story {
        out["story"] = ctx.link_simulation(u, lang);
    }
    // The page check does not read these files, so a missing string is refused here.
    if out.to_string().contains("[[missing ui.") {
        ctx.problem(format!(
            "{scenario} ({lang}): a case string is missing in registry/site.toml"
        ));
    }
    out
}

/// The step that decided how the last cycle ended: the simulated effect itself, the evidence that
/// confirmed or stopped it, or the last outcome before the pause. Closing the cycle is the
/// consequence, never the reason.
fn decided(events: &[Event], end: &str) -> Option<usize> {
    let kind = match end {
        "effected" => "intent",
        "paused" => "outcome",
        _ => "accepted",
    };
    events.iter().rposition(|e| e.kind == kind)
}

/// What the page itself carries of a case: enough to choose it, compare it and know which nodes
/// of the plan it reaches, without its steps.
pub fn summary(case: &Value, lang: &str) -> Value {
    let on_plan = case["plan"]["nodes"].as_array();
    let mut nodes: Vec<&str> = Vec::new();
    for n in on_plan.into_iter().flatten().filter_map(Value::as_str) {
        if !n.is_empty() && !nodes.contains(&n) {
            nodes.push(n);
        }
    }
    json!({
        "id": case["id"], "title": case["title"], "end": case["end"], "end_label": case["end_label"],
        "src": path(case["id"].as_str().unwrap_or_default(), lang),
        "graph": case["graph"], "nodes": nodes, "story": case["story"], "released": case["released"],
        "decided": case["decided"],
    })
}

/// The edge the engine took into the node of this event, as the graph names edges
/// (`<from>:<outcome>`); empty for the first node of a cycle and for an event on no node.
pub fn entered_by(t: &Trace, e: &Event) -> String {
    let (Some(cycle), Some(node)) = (e.cycle, &e.node) else {
        return String::new();
    };
    let Some(c) = t.cycles.iter().find(|c| c.cycle == cycle) else {
        return String::new();
    };
    let at = c.path.iter().position(|s| &s.node == node);
    // A node the cycle stood on without leaving it is not in the path yet: the last one led here.
    let before = match at {
        Some(i) => i.checked_sub(1),
        None => c.path.len().checked_sub(1),
    };
    before
        .map(|i| gf_model::graph::edge_id(&c.path[i].node, &c.path[i].outcome))
        .unwrap_or_default()
}

/// What an effect is allowed to do after step `i`: `shut` (nothing may leave), `waiting` (the
/// action is reached, agreement and the hold are still ahead), `holding` (the servers agreed, the
/// hold runs), `released` (the simulated effect is in the trace) or `stopped` (the cycle closed
/// without it).
fn gate(sim: &Sim, i: usize) -> &'static str {
    let past = super::so_far(&sim.trace.events, i);
    let seen = |f: &dyn Fn(&Event) -> bool| past.iter().any(|x| f(x));
    if seen(&|x| x.kind == "intent" && x.rule.starts_with("effect.")) {
        "released"
    } else if seen(&|x| x.rule.starts_with("cycle.")) || super::paused(&past) {
        "stopped"
    } else if seen(&|x| x.rule == "coordination.agreed") {
        "holding"
    } else if seen(&|x| super::node_kind(&sim.plan, x.node.as_deref()) == Some("action")) {
        "waiting"
    } else {
        "shut"
    }
}

/// How much an event says about the instant it belongs to: an effect, then a decision, then
/// evidence, then a request.
fn weight(kind: &str) -> usize {
    [
        "request", "accepted", "rejected", "status", "outcome", "intent",
    ]
    .iter()
    .position(|k| *k == kind)
    .map_or(0, |i| i + 1)
}

/// The timeline: the steps that share an instant are one moment. A moment says which steps it
/// holds, how long the plan waited for it, whether evidence was refused in it, and is named by what
/// was decided in it (never by a node: its steps can stand on several).
fn moments(sim: &Sim, steps: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut last = sim.opened;
    let mut best = 0;
    for (i, e) in sim.trace.events.iter().enumerate() {
        let n = i + 1;
        let refused = e.kind == "rejected";
        let says = weight(&e.kind);
        if let Some(m) = out.last_mut().filter(|m| m["at"] == json!(e.at)) {
            m["last"] = json!(n);
            m["refused"] = json!(m["refused"] == json!(true) || refused);
            if says >= best {
                m["name"] = steps[i]["label"].clone();
                best = says;
            }
            continue;
        }
        let at = gf_model::time::parse_instant(&e.at).unwrap_or(last);
        out.push(json!({
            "at": e.at, "offset": offset(sim, &e.at), "first": n, "last": n, "refused": refused,
            "waited": if at > last { gf_model::time::format_span(at - last) } else { String::new() },
            "name": steps[i]["label"],
        }));
        best = says;
        last = at;
    }
    out
}

/// The record of a run as its moments (`parts/timeline.html`): when each was, how long nothing had
/// happened before it, who could still step in, and the steps it holds. What did not change since
/// the moment before is not said again (`intervene` is empty), so no reader reads a fact twice.
pub fn by_moment(reg: &Registry, sim: &Sim, steps: &[Value], lang: &str) -> Vec<Value> {
    let ui = |k: &str| reg.ui(lang, k);
    let mut said = String::new();
    let mut before = sim.opened;
    moments(sim, steps)
        .into_iter()
        .map(|mut m| {
            let [first, last] = ["first", "last"].map(|k| m[k].as_u64().unwrap_or(1) as usize);
            let at = m["at"].as_str().unwrap_or_default().to_string();
            let instant = gf_model::time::parse_instant(&at).unwrap_or(before);
            let gap = gf_model::graph::lasting(instant - before, ui);
            before = instant;
            m["gap"] = json!(match gap.as_str() {
                "" => String::new(),
                span => ui("record_gap").replace("{span}", span),
            });
            m["date"] = json!(date(&at, lang));
            let who = steps[last - 1]["intervene"].as_str().unwrap_or_default();
            m["intervene"] = json!(if who == said { "" } else { who });
            said = who.to_string();
            m["steps"] = json!(&steps[first - 1..last]);
            m
        })
        .collect()
}

/// An instant (`2027-01-04T09:00:00Z`) the way a calendar says it: `4. 1. 2027, 9:00`.
fn date(at: &str, lang: &str) -> String {
    let n = |r: std::ops::Range<usize>| at.get(r).and_then(|x| x.parse::<usize>().ok());
    let (Some(y), Some(m), Some(d), Some(h), Some(min)) =
        (n(0..4), n(5..7), n(8..10), n(11..13), n(14..16))
    else {
        return at.to_string();
    };
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    if lang == "cs" {
        format!("{d}. {m}. {y}, {h}:{min:02}")
    } else {
        format!("{d} {} {y}, {h}:{min:02}", MONTHS[(m - 1) % 12])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn sim(id: &str) -> Sim {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        super::super::simulate(&root, id).unwrap()
    }

    /// The gates of a run, without repeats, in order.
    fn gates(s: &Sim) -> Vec<&'static str> {
        let mut g: Vec<&str> = (0..s.trace.events.len()).map(|i| gate(s, i)).collect();
        g.dedup();
        g
    }

    #[test]
    fn an_effect_is_released_only_after_the_wait_and_a_closed_cycle_stays_closed() {
        assert_eq!(
            gates(&sim("silent-release")),
            ["shut", "waiting", "holding", "released"]
        );
        assert_eq!(
            gates(&sim("partition-recovery")),
            ["shut", "waiting", "holding", "released"]
        );
        assert_eq!(
            gates(&sim("cancel-during-hold")),
            ["shut", "waiting", "holding", "stopped"]
        );
        assert_eq!(gates(&sim("channel-outage")), ["shut", "stopped"]);
        // A stand-down after the effect is recorded and does not rewrite it.
        assert_eq!(
            gates(&sim("cancel-after-effect")),
            ["shut", "waiting", "holding", "released"]
        );
        // The next cycle starts shut again.
        assert_eq!(
            gates(&sim("timely-confirmation")),
            ["shut", "stopped", "shut", "stopped"]
        );
    }

    #[test]
    fn every_entered_edge_is_an_edge_of_the_plan() {
        for id in ["silent-release", "forged-and-replayed", "late-confirmation"] {
            let s = sim(id);
            for e in &s.trace.events {
                let edge = entered_by(&s.trace, e);
                if edge.is_empty() {
                    let first = e.node.is_none() || e.node.as_deref() == Some("schedule");
                    assert!(first, "{id}: {} has no edge", e.rule);
                    continue;
                }
                let known = s.plan.edges.iter().any(|p| {
                    gf_model::graph::edge_id(&p.from, &p.on) == edge
                        && Some(&p.to) == e.node.as_ref()
                });
                assert!(known, "{id}: {edge} does not lead to {:?}", e.node);
            }
        }
    }

    /// Every run a defensive use case pins (its refused run, its further runs) is played, so the
    /// site writes its case and its API document; the reference plan's runs stay played too.
    #[test]
    fn a_defensive_use_case_plays_its_refused_and_further_runs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let reg = Registry::load(&root).unwrap();
        let mut sims = std::collections::BTreeMap::new();
        for e in std::fs::read_dir(root.join("fixtures/scenarios"))
            .unwrap()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".scenario.json") {
                sims.insert(id.to_string(), super::super::simulate(&root, id).unwrap());
            }
        }
        let mut ctx = Ctx {
            reg: &reg,
            root: &root,
            sims,
            problems: Vec::new(),
            paths: std::collections::BTreeMap::new(),
        };
        let all = played(&mut ctx, "silent-release");
        assert!(all.contains("silent-release") && all.contains("timely-confirmation"));
        let pinned: Vec<&String> = reg
            .use_cases
            .iter()
            .filter_map(|u| u.defense.as_ref())
            .flat_map(|d| std::iter::once(&d.refused).chain(&d.also))
            .collect();
        assert!(pinned.len() >= 20, "{pinned:?}");
        assert!(pinned.iter().all(|s| all.contains(*s)), "{pinned:?}");
        assert!(all.contains("defense-safe-departure-missed"));
        assert!(ctx.problems.is_empty(), "{:?}", ctx.problems);
        assert_eq!(
            pinned_editor(&reg, "defense-blackmail-refused", "en").as_deref(),
            Some("en/simulate/?template=defense-blackmail-refused#editor")
        );
        assert_eq!(pinned_editor(&reg, "defense-blackmail", "en"), None);
    }

    #[test]
    fn situations_on_one_plan_take_their_own_paths() {
        let path = |id: &str| path_taken(&sim(id).trace);
        let nodes = |v: &Value| -> Vec<String> {
            v["cycles"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|c| c["path"].as_array().unwrap())
                .map(|s| s["node"].as_str().unwrap().to_string())
                .collect()
        };
        let released = nodes(&path("silent-release"));
        assert!(released.contains(&"quorum".to_string()), "{released:?}");
        let confirmed = nodes(&path("timely-confirmation"));
        assert!(!confirmed.contains(&"quorum".to_string()), "{confirmed:?}");
        assert_ne!(path("channel-outage"), path("timely-confirmation"));
    }

    #[test]
    fn a_graph_shared_by_situations_is_listed_once() {
        let c = |g: &str| json!({ "graph": g });
        assert_eq!(
            graphs(&[c("a"), c("b"), c("a")]),
            vec![json!("a"), json!("b")]
        );
    }

    #[test]
    fn the_deciding_step_is_the_reason_not_the_closing() {
        let rule = |id: &str| {
            let s = sim(id);
            let i = decided(&s.trace.events, &ending(&s.trace)).unwrap();
            s.trace.events[i].rule.clone()
        };
        assert_eq!(rule("cancel-during-hold"), "cancel.stand_down");
        assert_eq!(
            rule("timely-confirmation"),
            "evidence.accepted.deliberate_confirmation"
        );
        assert_eq!(rule("conflicting-attestations"), "quorum.conflict");
        assert_eq!(rule("silent-release"), "effect.simulated_release");
    }

    #[test]
    fn moments_cover_every_step_once_and_flag_refused_evidence() {
        let s = sim("forged-and-replayed");
        let steps: Vec<Value> = s
            .trace
            .events
            .iter()
            .map(|e| json!({"label": e.rule}))
            .collect();
        let m = moments(&s, &steps);
        let mut next = 1;
        for x in &m {
            assert_eq!(x["first"], json!(next));
            next = x["last"].as_u64().unwrap() + 1;
        }
        assert_eq!(next as usize, s.trace.events.len() + 1);
        assert!(m.iter().any(|x| x["refused"] == json!(true)));
        assert_eq!(m[0]["waited"], "");
    }
    /// The record holds every step once, says each gap, and never repeats who could step in.
    #[test]
    fn the_record_says_every_step_once_and_nothing_twice() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let reg = Registry::load(&root).unwrap();
        for id in ["silent-release", "forged-and-replayed", "channel-outage"] {
            let s = sim(id);
            let steps: Vec<Value> = (0..s.trace.events.len())
                .map(|i| json!({"n": i + 1, "label": "x", "intervene": super::super::who_can(&s, i)}))
                .collect();
            for lang in ["cs", "en"] {
                let r = by_moment(&reg, &s, &steps, lang);
                let held: Vec<u64> = r
                    .iter()
                    .flat_map(|m| m["steps"].as_array().unwrap())
                    .map(|x| x["n"].as_u64().unwrap())
                    .collect();
                assert_eq!(held, (1..=steps.len() as u64).collect::<Vec<_>>(), "{id}");
                assert_eq!(r[0]["gap"], "");
                assert!(r[1..].iter().all(|m| m["gap"] != ""), "{id}: a gap is said");
                let who: Vec<&str> = r
                    .iter()
                    .map(|m| m["intervene"].as_str().unwrap())
                    .filter(|w| !w.is_empty())
                    .collect();
                assert!(
                    !who.is_empty() && who.windows(2).all(|w| w[0] != w[1]),
                    "{id}"
                );
            }
        }
        assert_eq!(date("2027-01-04T09:05:00Z", "cs"), "4. 1. 2027, 9:05");
        assert_eq!(date("2027-12-04T19:00:00Z", "en"), "4 Dec 2027, 19:00");
        assert_eq!(date("soon", "en"), "soon");
    }

    #[test]
    fn a_moment_is_named_by_what_was_decided_in_it() {
        let s = sim("silent-release");
        let steps: Vec<Value> = s
            .trace
            .events
            .iter()
            .map(|e| json!({"label": e.rule}))
            .collect();
        let names: Vec<String> = moments(&s, &steps)
            .iter()
            .map(|m| m["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names.first().unwrap(), "challenge.issued");
        assert!(names.contains(&"window.elapsed_healthy".to_string()));
        assert!(names.contains(&"coordination.agreed".to_string()));
        assert_eq!(names.last().unwrap(), "effect.simulated_release");
    }

    #[test]
    fn nobody_is_offered_what_can_no_longer_work() {
        for id in [
            "silent-release",
            "partition-recovery",
            "cancel-after-effect",
            "cancel-during-hold",
            "early-stand-down",
            "no-agreement",
            "channel-outage",
            "timely-confirmation",
            "late-confirmation",
            "friends-disagree",
            "conflicting-attestations",
            "malformed-and-duplicates",
            "forged-and-replayed",
            "automated-activity",
        ] {
            let s = sim(id);
            for i in 0..s.trace.events.len() {
                let (g, who) = (gate(&s, i), super::super::who_can(&s, i));
                let name = format!("{id} step {}: {who} while {g}", i + 1);
                match g {
                    "released" => assert_eq!(who, "after_effected", "{name}"),
                    "stopped" => assert!(who == "complete" || who == "after_paused", "{name}"),
                    "holding" => assert_eq!(who, "hold", "{name}"),
                    _ => assert!(!who.starts_with("after_") && who != "complete", "{name}"),
                }
                // Steps of one instant of one cycle never contradict each other.
                let next = s.trace.events.get(i + 1);
                if next.is_some_and(|n| {
                    (&n.at, n.cycle) == (&s.trace.events[i].at, s.trace.events[i].cycle)
                }) {
                    assert_eq!(who, super::super::who_can(&s, i + 1), "{name}");
                }
            }
            let last = s.trace.events.len() - 1;
            assert_ne!(gate(&s, last), "waiting", "{id} ends waiting");
        }
        let s = sim("silent-release");
        let agreed = s
            .trace
            .events
            .iter()
            .position(|e| e.rule == "coordination.agreed")
            .unwrap();
        assert_eq!(super::super::who_can(&s, agreed), "hold");
    }
}
