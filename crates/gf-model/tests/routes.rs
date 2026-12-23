//! `routes` against a walk written here: on random graphs, with loops and loose ends, both
//! give the same answer for every pair of steps.

use gf_model::routes::{leads, reaches};
use gf_model::{Edge, Plan};
use proptest::prelude::*;
use std::collections::BTreeSet;

const JOURNALIST: &str = include_str!("../../../fixtures/plans/journalist.plan.json");

/// Every step that can be reached from `start`, by walking the edges.
fn walk<'p>(plan: &'p Plan, start: &'p str) -> BTreeSet<&'p str> {
    let (mut seen, mut open) = (BTreeSet::new(), vec![start]);
    while let Some(id) = open.pop() {
        if plan.node(id).is_some() && seen.insert(id) {
            open.extend(plan.edges.iter().filter(|e| e.from == id).map(|e| &*e.to));
        }
    }
    seen
}

proptest! {
    #[test]
    fn the_kernel_and_a_walk_agree(
        wires in prop::collection::vec((0usize..12, 0usize..12, any::<bool>()), 0..40),
    ) {
        let mut plan: Plan = serde_json::from_str(JOURNALIST).unwrap();
        // Two ids past the end of the plan stand for an edge to a step that is not there.
        let ids: Vec<String> = plan.nodes.iter().map(|n| n.id.clone()).collect();
        let name = |i: usize| ids.get(i).cloned().unwrap_or_else(|| format!("no-step-{i}"));
        plan.edges = wires
            .iter()
            .map(|(a, b, met)| Edge {
                from: name(*a),
                to: name(*b),
                on: if *met { "met" } else { "unmet" }.into(),
            })
            .collect();
        for a in &ids {
            let reached = walk(&plan, a);
            let after: BTreeSet<&str> = plan
                .edges
                .iter()
                .filter(|e| &e.from == a && e.on == "met")
                .flat_map(|e| walk(&plan, &e.to))
                .collect();
            for b in &ids {
                prop_assert_eq!(
                    reaches(&plan, a, b),
                    reached.contains(b.as_str()),
                    "{} to {}", a, b
                );
                prop_assert_eq!(leads(&plan, a, "met", b), after.contains(b.as_str()), "{} met {}", a, b);
            }
        }
    }
}
