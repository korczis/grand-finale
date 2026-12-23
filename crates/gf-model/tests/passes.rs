//! `passes` against every route written out one by one: on random acyclic graphs both count the same
//! routes by the same outcomes, and agree which steps no route goes around.

use gf_model::passes::{Routes, ELAPSED, MET, SOS, UNKNOWN};
use gf_model::{Edge, Plan};
use proptest::prelude::*;
use std::collections::BTreeMap;

const JOURNALIST: &str = include_str!("../../../fixtures/plans/journalist.plan.json");
const OUTCOMES: [&str; 5] = ["elapsed", "met", "unknown", "sos", "confirmed"];

fn journalist() -> Plan {
    serde_json::from_str(JOURNALIST).unwrap()
}

/// Every route from `start` as the edges it takes, one entry each, by plain recursion.
fn every_route<'p>(plan: &'p Plan, start: &'p str) -> Vec<Vec<&'p Edge>> {
    let mut all = vec![vec![]];
    for e in plan.edges.iter().filter(|e| e.from == start) {
        if plan.node(&e.to).is_some() {
            for rest in every_route(plan, &e.to) {
                all.push(std::iter::once(e).chain(rest).collect());
            }
        }
    }
    all
}

/// The flags of a route, read from the plan's words and not from the module under test.
fn flags(plan: &Plan, route: &[&Edge]) -> u8 {
    route.iter().fold(0, |f, e| {
        let kind = plan.node(&e.from).unwrap().spec.kind();
        f | match e.on.as_str() {
            "elapsed" if kind == "window" => ELAPSED,
            "met" if kind == "quorum" => MET,
            "sos" if kind == "window" => SOS,
            "unknown" => UNKNOWN,
            _ => 0,
        }
    })
}

proptest! {
    #[test]
    fn the_kernels_and_every_route_agree(
        wires in prop::collection::vec((0usize..12, 1usize..5, 0usize..5), 0..22),
    ) {
        let mut plan = journalist();
        let ids: Vec<String> = plan.nodes.iter().map(|n| n.id.clone()).collect();
        // Every edge leads forward, so the graph is acyclic; an id past the end is no step.
        let name = |i: usize| ids.get(i).cloned().unwrap_or_else(|| format!("no-step-{i}"));
        plan.edges = wires
            .iter()
            .map(|&(a, ahead, on)| Edge {
                from: name(a),
                to: name(a + ahead),
                on: OUTCOMES[on].into(),
            })
            .collect();
        for start in &ids {
            let all = every_route(&plan, start);
            let routes = Routes::from(&plan, start).unwrap();
            for step in &ids {
                let here: Vec<_> = all
                    .iter()
                    .filter(|r| r.last().map_or(start, |e| &e.to) == step)
                    .collect();
                let mut count: BTreeMap<u8, u64> = BTreeMap::new();
                for r in &here {
                    *count.entry(flags(&plan, r)).or_default() += 1;
                }
                let count: Vec<(u8, u64)> = count.into_iter().collect();
                prop_assert_eq!(routes.outcomes(step), &count[..], "{} to {}", start, step);
                for through in &ids {
                    let passed = !here.is_empty()
                        && here.iter().all(|r| {
                            through == start || r.iter().any(|e| &e.to == through)
                        });
                    prop_assert_eq!(
                        routes.all_pass(through, step), passed,
                        "{} to {} through {}", start, step, through
                    );
                }
            }
        }
    }
}

#[test]
fn a_step_that_is_not_there_has_no_route() {
    let plan = journalist();
    assert!(Routes::from(&plan, "no-such-step").is_none());
    let start = &plan.schedule().unwrap().id;
    let routes = Routes::from(&plan, start).unwrap();
    assert!(routes.outcomes("no-such-step").is_empty());
    assert!(!routes.all_pass("no-such-step", start));
    assert!(!routes.all_pass(start, "no-such-step"));
}

/// Sixty forks in a row have 2^60 routes. The count stops at 2^53 - 1 and the flags stay exact, so
/// a plan built to overflow a counter is still judged.
#[test]
fn a_count_past_the_cap_stops_and_keeps_its_flags() {
    let mut plan = journalist();
    let mut step = plan.nodes[0].clone();
    plan.nodes.clear();
    plan.edges.clear();
    for i in 0..=60 {
        step.id = format!("s{i}");
        plan.nodes.push(step.clone());
    }
    for i in 0..60 {
        for on in ["a", "unknown"] {
            plan.edges.push(Edge {
                from: format!("s{i}"),
                to: format!("s{}", i + 1),
                on: on.into(),
            });
        }
    }
    let routes = Routes::from(&plan, "s0").unwrap();
    assert_eq!(routes.outcomes("s60"), [(0, 1), (UNKNOWN, (1 << 53) - 1)]);
    assert!(routes.all_pass("s30", "s60"));
}
