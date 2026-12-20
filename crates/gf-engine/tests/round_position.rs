//! The evidence position a coordination round announces counts the entries received before the
//! second in which it opened (I0493): nothing that comes later in that second changes it, so a
//! coordinator that acknowledges the announced position is never judged to disagree afterwards.

use std::collections::BTreeMap;

use gf_engine::eval::{evaluate, Request};
use gf_engine::sim::{parse_scenario, run, SimResult};
use gf_model::evidence::Evidence;
use gf_model::time::{format_instant, parse_instant};
use gf_model::validate::parse_and_validate;
use gf_model::{LogEntry, Plan};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn ran(id: &str) -> (Plan, SimResult) {
    let read = |path: String| std::fs::read_to_string(format!("{FIXTURES}/{path}")).unwrap();
    let s = parse_scenario(&read(format!("scenarios/{id}.scenario.json"))).unwrap();
    let p = parse_and_validate(&read(format!("plans/{}.plan.json", s.plan)))
        .0
        .unwrap();
    let r = run(&p, &s);
    (p, r)
}

type Round = (u32, String, u32);

/// What each round of a trace announced: its evidence position and when it opened.
fn rounds(requests: &[Request]) -> BTreeMap<Round, (u64, String)> {
    let announced = requests.iter().filter_map(|q| match q {
        Request::Round {
            cycle,
            action,
            round,
            opened_at,
            evidence_position,
            ..
        } => Some((
            (*cycle, action.clone(), *round),
            (*evidence_position, opened_at.clone()),
        )),
        _ => None,
    });
    announced.collect()
}

/// The log in the order its entries came, numbered so.
fn in_order(mut log: Vec<LogEntry>) -> Vec<LogEntry> {
    log.sort_by_key(|e| parse_instant(&e.at).unwrap());
    for (i, e) in log.iter_mut().enumerate() {
        e.seq = i as u64;
    }
    log
}

#[test]
fn a_round_announces_the_same_position_whatever_comes_later_in_its_second() {
    let (p, r) = ran("silent-release");
    let opened = r.trace.requests.iter().find_map(|q| match q {
        Request::Round {
            round: 0,
            opened_at,
            ..
        } => Some(parse_instant(opened_at).unwrap()),
        _ => None,
    });
    let opened = opened.expect("round 0 opens");
    let c = r.log.iter().find(|e| match &e.evidence {
        Evidence::Ack {
            coordinator,
            round: 0,
            ..
        } => coordinator == "coord.c",
        _ => false,
    });
    let c = c.expect("coord.c acknowledges round 0");
    assert!(parse_instant(&c.at).unwrap() > opened);
    // The host's log at the moment the round opened: every entry up to that second, but not yet
    // coord.c's acknowledgment, which comes a moment later in the same second.
    let up_to = |e: &&LogEntry| parse_instant(&e.at).unwrap() <= opened && e.seq != c.seq;
    let before = in_order(r.log.iter().filter(up_to).cloned().collect());
    let mut after = before.clone();
    after.push(LogEntry {
        at: format_instant(opened),
        seq: before.len() as u64,
        ..c.clone()
    });
    let at_open = |log: &[LogEntry]| rounds(&evaluate(&p, log, opened).requests);
    let announced = at_open(&before);
    assert_eq!(announced.len(), 1, "{announced:?}");
    assert_eq!(at_open(&after), announced);
}

/// An entry refused as out of order has no known receive time, so it never counts in an evidence
/// position: one that comes after a round was announced, claiming a time before the round opened,
/// leaves the announcement as it was (I0494).
#[test]
fn an_entry_refused_out_of_order_never_changes_what_a_round_announced() {
    let (p, r) = ran("silent-release");
    let opened = r.trace.requests.iter().find_map(|q| match q {
        Request::Round {
            round: 0,
            opened_at,
            ..
        } => Some(parse_instant(opened_at).unwrap()),
        _ => None,
    });
    let opened = opened.expect("round 0 opens");
    // Every entry before the round opened, so nothing of the opening second stops the count.
    let before = in_order(
        r.log
            .iter()
            .filter(|e| parse_instant(&e.at).unwrap() < opened)
            .cloned()
            .collect(),
    );
    let first = parse_instant(&before[0].at).unwrap();
    let mut after = before.clone();
    after.push(LogEntry {
        at: format_instant(first - 1),
        seq: before.len() as u64,
        ..before[0].clone()
    });
    let announced = rounds(&evaluate(&p, &before, opened).requests);
    assert_eq!(announced.len(), 1, "{announced:?}");
    let late = evaluate(&p, &after, opened);
    let refused = late
        .events
        .iter()
        .filter(|e| e.rule == "evidence.rejected.non_monotonic")
        .count();
    assert_eq!(refused, 1, "the late entry is refused as out of order");
    assert_eq!(rounds(&late.requests), announced);
}

/// A coordinator with a divided view acknowledges another position than the one announced, also
/// when the round announces 0 and there is no smaller one: its acknowledgment is a disagreement,
/// never an agreement by accident (I0493).
#[test]
fn a_divided_view_disagrees_also_with_a_round_that_announces_position_0() {
    let read = |path: String| std::fs::read_to_string(format!("{FIXTURES}/{path}")).unwrap();
    let mut s =
        parse_scenario(&read("scenarios/evening-walk-missed.scenario.json".into())).unwrap();
    let b = s
        .coordinators
        .get_mut("coord.b")
        .expect("coord.b serves the plan");
    b.stale_rounds = vec![0];
    let p = parse_and_validate(&read(format!("plans/{}.plan.json", s.plan)))
        .0
        .unwrap();
    let r = run(&p, &s);
    let first = rounds(&r.trace.requests)
        .into_iter()
        .find(|((_, _, round), _)| *round == 0)
        .map(|(_, (position, _))| position);
    assert_eq!(first, Some(0), "round 0 announces position 0");
    let disagreements = r
        .trace
        .events
        .iter()
        .filter(|e| e.rule == "coordination.disagreement")
        .count();
    assert_eq!(disagreements, 1, "{:?}", r.trace.events);
}

#[test]
fn every_fixture_round_keeps_what_it_announced_as_entries_arrive() {
    let dir = format!("{FIXTURES}/scenarios");
    let mut ids: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|f| {
            let name = f.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".scenario.json").map(str::to_owned)
        })
        .collect();
    ids.sort();
    let mut checked = 0;
    for id in &ids {
        let (p, r) = ran(id);
        let log = in_order(r.log.clone());
        let end = parse_instant(&r.trace.now).unwrap();
        let whole = rounds(&evaluate(&p, &log, end).requests);
        // Read after each entry, a second cut where its entries were, every round announced so
        // far is announced so to the end.
        for i in 1..=log.len() {
            let now = parse_instant(&log[i - 1].at).unwrap();
            for (round, said) in rounds(&evaluate(&p, &log[..i], now).requests) {
                assert_eq!(
                    whole.get(&round),
                    Some(&said),
                    "{id}, after entry {i}: {round:?}"
                );
                checked += 1;
            }
        }
    }
    assert!(ids.len() >= 22, "{ids:?}");
    assert!(checked > 0, "no fixture announces a round");
}
