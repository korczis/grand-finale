//! `routes` against a walk written here: on random graphs, with loops, loose ends and a step left
//! out, both give the same answer for every pair of steps.

use gf_model::routes::{leads, reaches_without};
use gf_model::{Edge, Plan};
use proptest::prelude::*;
use std::collections::BTreeSet;

const JOURNALIST: &str = include_str!("../../../fixtures/plans/journalist.plan.json");

/// Every step that can be reached from `start` without `skipped`, by walking the edges.
fn walk<'p>(plan: &'p Plan, start: &'p str, skipped: Option<&str>) -> BTreeSet<&'p str> {
    let (mut seen, mut open) = (BTreeSet::new(), vec![start]);
    while let Some(id) = open.pop() {
        if Some(id) != skipped && plan.node(id).is_some() && seen.insert(id) {
            open.extend(plan.edges.iter().filter(|e| e.from == id).map(|e| &*e.to));
        }
    }
    seen
}

proptest! {
    #[test]
    fn the_kernel_and_a_walk_agree(
        wires in prop::collection::vec((0usize..12, 0usize..12, any::<bool>()), 0..40),
        left_out in prop::option::of(0usize..12),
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
        let skipped = left_out.map(name);
        for a in &ids {
            let reached = walk(&plan, a, skipped.as_deref());
            let after: BTreeSet<&str> = plan
                .edges
                .iter()
                .filter(|e| &e.from == a && e.on == "met")
                .flat_map(|e| walk(&plan, &e.to, None))
                .collect();
            for b in &ids {
                prop_assert_eq!(
                    reaches_without(&plan, a, b, skipped.as_deref()),
                    reached.contains(b.as_str()),
                    "{} to {} without {:?}", a, b, skipped
                );
                prop_assert_eq!(leads(&plan, a, "met", b), after.contains(b.as_str()), "{} met {}", a, b);
            }
        }
    }
}
