//! The soonest an effect can happen after a check-in is due: the least time a cycle needs to reach
//! each action, found by AlgoGlyph's Dijkstra kernel (`workflow::search`) over the plan's graph.
//!
//! It is a lower bound, never a forecast: no effect comes sooner, most come later or never. A
//! cycle walks one route, and several edges into a step are alternatives, so the least sum over
//! the routes is the bound. Waiting for several people happens inside one step, whose least time
//! [`least`] states outcome by outcome, as the runtime decides it.
//!
//! The report is derived from the plan and changes nothing in it: it is not part of the digest.

use crate::plan::{NodeSpec, Plan};
use crate::time::{format_span, parse_span, Instant};
use algoglyph_kernels::workflow::digraph::{Digraph, EdgeIn, TypedGraph};
use algoglyph_kernels::workflow::search::search;
use serde::Serialize;

/// One step of the shortest route and the least time it takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leg {
    pub node: String,
    /// The outcome the route leaves by; the action itself has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    pub at_least: String,
}

/// The least time from the moment a check-in is due to one action's effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Soonest {
    pub action: String,
    pub at_least: String,
    pub route: Vec<Leg>,
}

/// One edge of the plan with the least time that passes along it, in seconds: the waiting before the
/// outcome and, into an action, its hold. The list is the input AlgoGlyph's own tools read, so any
/// other implementation can be asked the same question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wait {
    pub from: String,
    pub to: String,
    pub cost: Instant,
}

/// The least time a step takes before it ends with `outcome`. The match names every kind, so a new
/// one does not compile until its least time is decided.
fn least(spec: &NodeSpec, outcome: &str) -> Option<Instant> {
    let span = match (spec, outcome) {
        // Silence is known only after the whole window.
        (NodeSpec::Window { duration, .. }, "elapsed") => duration,
        // The friends' answers are read when the time given to them ends; a policy may shorten it,
        // but never below `min_grace`.
        (
            NodeSpec::Attestation {
                grace: Some(_),
                min_grace,
                ..
            },
            "collected",
        ) => min_grace,
        (NodeSpec::Attestation { duration, .. }, "collected") => duration,
        // An answer, a call for help, a friend's contact or a failure can come at once.
        (
            NodeSpec::Schedule { .. }
            | NodeSpec::Challenge { .. }
            | NodeSpec::Window { .. }
            | NodeSpec::Branch { .. }
            | NodeSpec::Attestation { .. }
            | NodeSpec::Quorum { .. }
            | NodeSpec::Action { .. }
            | NodeSpec::Pause { .. }
            | NodeSpec::Complete { .. },
            _,
        ) => return Some(0),
    };
    parse_span(span).ok()
}

/// How long an action holds before its effect; nothing for any other step.
fn hold(spec: &NodeSpec) -> Option<Instant> {
    match spec {
        NodeSpec::Action { hold, .. } => parse_span(hold).ok(),
        _ => Some(0),
    }
}

/// The plan's edges with their least times; nothing when a step or a span cannot be read.
pub fn waits(plan: &Plan) -> Option<Vec<Wait>> {
    plan.edges
        .iter()
        .map(|e| {
            let (from, to) = (plan.node(&e.from)?, plan.node(&e.to)?);
            Some(Wait {
                from: e.from.clone(),
                to: e.to.clone(),
                cost: least(&from.spec, &e.on)? + hold(&to.spec)?,
            })
        })
        .collect()
}

/// The bound for every action of a valid plan, the soonest first.
pub fn soonest(plan: &Plan) -> Vec<Soonest> {
    let Some(start) = plan.schedule().map(|n| n.id.as_str()) else {
        return Vec::new();
    };
    let cost = |from: &str, on: &str| plan.node(from).and_then(|n| least(&n.spec, on));
    let Some(graph) = waits(plan).and_then(|waits| {
        let edges = waits.into_iter().map(|w| EdgeIn {
            from: w.from,
            to: w.to,
            cost: w.cost as f64,
        });
        Digraph::from_typed(&TypedGraph {
            edges: edges.collect(),
            coordinates: Default::default(),
        })
        .ok()
    }) else {
        return Vec::new();
    };
    let mut all: Vec<(Instant, Soonest)> = plan
        .nodes
        .iter()
        .filter_map(|n| {
            if !matches!(n.spec, NodeSpec::Action { .. }) {
                return None;
            }
            let hold = hold(&n.spec)?;
            let run = search(&graph, graph.index(start)?, graph.index(&n.id)?, &|_| 0.0);
            let total = run.cost? as Instant;
            let mut route: Vec<Leg> = run
                .path
                .windows(2)
                .filter_map(|pair| {
                    let (from, to) = (&graph.vertices[pair[0]], &graph.vertices[pair[1]]);
                    let (least, on) = plan
                        .edges
                        .iter()
                        .filter(|e| &e.from == from && &e.to == to)
                        .filter_map(|e| Some((cost(&e.from, &e.on)?, &e.on)))
                        .min()?;
                    Some(Leg {
                        node: from.clone(),
                        on: Some(on.clone()),
                        at_least: format_span(least),
                    })
                })
                .collect();
            route.push(Leg {
                node: n.id.clone(),
                on: None,
                at_least: format_span(hold),
            });
            Some((
                total,
                Soonest {
                    action: n.id.clone(),
                    at_least: format_span(total),
                    route,
                },
            ))
        })
        .collect();
    all.sort_by(|a, b| (a.0, &a.1.action).cmp(&(b.0, &b.1.action)));
    all.into_iter().map(|(_, s)| s).collect()
}
