//! Whether one step of a plan leads to another, asked of AlgoGlyph's Dijkstra kernel
//! (`workflow::search`): with every edge free, a route exists exactly when its cost is known.
//!
//! The steps are named by their place in the plan, so an id the kernel would refuse as a name
//! changes no answer. An edge with an end that is not in the plan leads nowhere.

use crate::plan::{NodeSpec, Plan, StandDown};
use algoglyph_kernels::workflow::digraph::{Digraph, EdgeIn, TypedGraph};
use algoglyph_kernels::workflow::search::search;

/// Whether a route leads from `start` to `goal`. A step leads to itself.
pub fn reaches(plan: &Plan, start: &str, goal: &str) -> bool {
    if start == goal {
        return true;
    }
    let name = |id: &str| {
        let at = plan.nodes.iter().position(|n| n.id == id)?;
        Some(at.to_string())
    };
    let edges: Vec<EdgeIn> = plan
        .edges
        .iter()
        .filter_map(|e| {
            Some(EdgeIn {
                from: name(&e.from)?,
                to: name(&e.to)?,
                cost: 0.0,
            })
        })
        .collect();
    let found = || {
        let graph = Digraph::from_typed(&TypedGraph {
            edges,
            coordinates: Default::default(),
        })
        .ok()?;
        let (from, to) = (graph.index(&name(start)?)?, graph.index(&name(goal)?)?);
        search(&graph, from, to, &|_| 0.0).cost
    };
    found().is_some()
}

/// Whether a plan can reach `goal` once `node` ends with the outcome `on`.
pub fn leads(plan: &Plan, node: &str, on: &str, goal: &str) -> bool {
    plan.edges
        .iter()
        .filter(|e| e.from == node && e.on == on)
        .any(|e| reaches(plan, &e.to, goal))
}

/// The most friends any action `node` leads to needs to corroborate a stand-down; 0 when none asks.
pub fn corroboration_after(plan: &Plan, node: &str) -> u32 {
    let needs = plan.nodes.iter().filter_map(|n| match &n.spec {
        NodeSpec::Action {
            stand_down: Some(StandDown::Corroborated { threshold, .. }),
            ..
        } if reaches(plan, node, &n.id) => Some(*threshold),
        _ => None,
    });
    needs.max().unwrap_or(0)
}
