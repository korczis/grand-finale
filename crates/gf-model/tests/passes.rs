//! `passes` against every route written out one by one: on random acyclic graphs both count the same
//! routes by the same outcomes, and agree which steps no route goes around.

use gf_model::passes::{question, Routes, DURESS, ELAPSED, MET, MET_AFTER_DURESS, SOS, UNKNOWN};
use gf_model::validate::{path_refusal, validate};
use gf_model::{Edge, Effect, NodeSpec, Plan};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

const JOURNALIST: &str = include_str!("../../../fixtures/plans/journalist.plan.json");
/// Its notices ask for an SOS edge, the highest flag, which no release may pass.
const WALK_HOME: &str = include_str!("../../../fixtures/plans/walk-home.plan.json");
const OUTCOMES: [&str; 6] = ["elapsed", "met", "unknown", "sos", "confirmed", "duress"];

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

fn is_duress(plan: &Plan, e: &Edge) -> bool {
    e.on == "duress" && plan.node(&e.from).unwrap().spec.kind() == "window"
}

/// The quorums every one of these routes reaches through a duress reply.
fn behind_duress<'p>(plan: &'p Plan, all: &[Vec<&'p Edge>]) -> BTreeSet<&'p str> {
    let (mut behind, mut around) = (BTreeSet::new(), BTreeSet::new());
    for r in all {
        let mut asked = false;
        for e in r {
            let to = [&mut around, &mut behind][usize::from(asked)];
            to.insert(e.from.as_str());
            asked |= is_duress(plan, e);
        }
    }
    &behind - &around
}

/// The flags of a route, read from the plan's words and not from the module under test.
fn flags(plan: &Plan, behind: &BTreeSet<&str>, route: &[&Edge]) -> u8 {
    route.iter().fold(0, |f, e| {
        let kind = plan.node(&e.from).unwrap().spec.kind();
        f | match e.on.as_str() {
            "elapsed" if kind == "window" => ELAPSED,
            "met" if kind == "quorum" && behind.contains(e.from.as_str()) => MET | MET_AFTER_DURESS,
            "met" if kind == "quorum" => MET,
            "sos" if kind == "window" => SOS,
            "duress" if kind == "window" => DURESS,
            "unknown" => UNKNOWN,
            _ => 0,
        }
    })
}

proptest! {
    #[test]
    fn the_kernels_and_every_route_agree(
        wires in prop::collection::vec((0usize..12, 1usize..5, 0usize..6), 0..22),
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
            let behind = behind_duress(&plan, &all);
            let routes = Routes::from(&plan, start).unwrap();
            for step in &ids {
                let here: Vec<_> = all
                    .iter()
                    .filter(|r| r.last().map_or(start, |e| &e.to) == step)
                    .collect();
                let mut count: BTreeMap<u8, u64> = BTreeMap::new();
                for r in &here {
                    *count.entry(flags(&plan, &behind, r)).or_default() += 1;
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

/// The question another implementation gets holds exactly what the validator decides S1 on: the
/// same routes counted from it, and for each effect the flags the validator refuses nothing for.
#[test]
fn the_question_is_the_one_the_validator_decides() {
    decides(&journalist(), &[0b0011]);
    decides(&serde_json::from_str(WALK_HOME).unwrap(), &[0b1011, 0b0011]);
    // A window that takes a duress reply has one more outcome and one more question, whether the
    // friends met after it: four times the flags.
    let mut plan = journalist();
    for n in &mut plan.nodes {
        if let NodeSpec::Window { duress, .. } = &mut n.spec {
            *duress = true;
        }
    }
    let all = DURESS | ELAPSED | MET | MET_AFTER_DURESS;
    decides(&plan, &[all]);
    let from_window = |on: &str, to: &str| Edge {
        from: "window".into(),
        to: to.into(),
        on: on.into(),
    };
    plan.edges.retain(|e| e.from != "window");
    plan.edges.push(from_window("duress", "friends"));
    decides(&plan, &[all]);
}

/// `highest` is the highest flags each effect may pass, in the plan's order.
fn decides(plan: &Plan, highest: &[u8]) {
    let asked = validate(plan).inferred.routes.unwrap();
    assert_eq!(Some(&asked), question(plan).as_ref());
    let ids: Vec<&String> = plan.nodes.iter().map(|n| &n.id).collect();
    assert_eq!(asked.steps.iter().collect::<Vec<_>>(), ids);
    assert_eq!(asked.steps[asked.source], plan.schedule().unwrap().id);
    assert_eq!(asked.edges.len(), plan.edges.len());
    let routes = every_route(plan, &plan.schedule().unwrap().id);
    let behind = behind_duress(plan, &routes);
    for (e, &(from, to, flag)) in plan.edges.iter().zip(&asked.edges) {
        assert_eq!((&asked.steps[from], &asked.steps[to]), (&e.from, &e.to));
        assert_eq!(flag, flags(plan, &behind, &[e]), "{} on {}", e.from, e.on);
    }
    let actions: Vec<_> = plan
        .nodes
        .iter()
        .filter_map(|n| match &n.spec {
            NodeSpec::Action { effect, .. } => Some((&n.id, effect)),
            _ => None,
        })
        .collect();
    assert_eq!(asked.effects.len(), actions.len());
    let top: Vec<u8> = asked
        .effects
        .iter()
        .map(|e| *e.may_pass.iter().max().unwrap())
        .collect();
    assert_eq!(top, highest);
    for (e, (id, effect)) in asked.effects.iter().zip(actions) {
        assert_eq!(&e.action, id);
        let sorts = [16, 64][usize::from(highest[0] >= DURESS)];
        assert!(e.may_pass.iter().all(|f| *f < sorts));
        for flags in 0..sorts {
            let may = path_refusal(effect, flags).is_none();
            assert_eq!(e.may_pass.contains(&flags), may, "{id} {flags}");
        }
    }
}

/// An unsafe plan still has its question, so its refusal can be checked too. A graph that cannot be
/// walked has none.
#[test]
fn an_unsafe_plan_has_a_question_and_a_broken_one_has_none() {
    let add = |from: &str, to: &str| {
        let mut plan = journalist();
        plan.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            on: "failed".into(),
        });
        plan
    };
    let around = validate(&add("challenge", "release"));
    assert!(around.errors.iter().any(|e| e.code == "unsafe_path"));
    assert!(around.inferred.routes.is_some());
    assert!(validate(&add("release", "schedule"))
        .inferred
        .routes
        .is_none());
    assert!(validate(&add("challenge", "no-such-step"))
        .inferred
        .routes
        .is_none());
    let mut none = journalist();
    none.nodes
        .retain(|n| !matches!(n.spec, NodeSpec::Schedule { .. }));
    none.edges.retain(|e| e.from != "schedule");
    assert!(question(&none).is_none());
}

/// The combinations of outcomes each kind of effect may follow, all sixty-four judged: the same
/// lists as the example at the end of `formal/GrandFinale/GrandFinale/Static.lean` (INV-018).
#[test]
fn every_combination_of_outcomes_is_judged_as_the_proof_says() {
    let effect = |json| serde_json::from_value::<Effect>(json).unwrap();
    let notice = |reason: &str| {
        effect(serde_json::json!({"type": "safety_notice", "reason": reason, "recipients": []}))
    };
    let release = journalist().nodes.into_iter().find_map(|n| match n.spec {
        NodeSpec::Action { effect, .. } => Some(effect),
        _ => None,
    });
    let of =
        |e: &Effect| -> Vec<u8> { (0..64).filter(|f| path_refusal(e, *f).is_none()).collect() };
    assert_eq!(
        [ELAPSED, MET, UNKNOWN, SOS, DURESS, MET_AFTER_DURESS],
        [1, 2, 4, 8, 16, 32],
        "the bits the proof reads"
    );
    assert_eq!(of(&release.unwrap()), [3, 35, 48, 49, 50, 51]);
    let notify = serde_json::json!({"type": "simulated_notify", "message": "m", "recipients": []});
    assert_eq!(of(&effect(notify)), [3, 35, 48, 49, 50, 51]);
    // After a duress reply nothing else is on the list: no publication and no delegated access.
    let publish = serde_json::json!({"type": "simulated_publish", "document": "d"});
    assert_eq!(of(&effect(publish)), [3, 35]);
    let grant = serde_json::json!({"type": "grant_access", "resource": "r", "access": "read",
        "recipients": [], "purpose": "p"});
    let transfer = serde_json::json!({"type": "transfer_ownership", "resource": "r",
        "recipients": [], "purpose": "p"});
    assert_eq!(
        [of(&effect(grant)), of(&effect(transfer))],
        [[3, 35], [3, 35]]
    );
    assert_eq!(of(&notice("duress")), [16, 17, 18, 19, 48, 49, 50, 51]);
    assert_eq!(of(&notice("contact_lost")), [1, 3, 33, 35]);
    assert_eq!(of(&notice("sos")), [8, 9, 10, 11, 40, 41, 42, 43]);
}
