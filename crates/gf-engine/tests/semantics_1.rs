//! Semantics 1 stays byte for byte what it was before there was a second one (ADR 0019 decision 1):
//! many runs of every kind of evidence, told by one digest over all their traces. The pinned digest was
//! computed by this very file on the trunk before semantics 2 came (commit f0ca41ca).

use gf_engine::sim::{run, Act, Scenario, SimEvent, SCENARIO_SCHEMA};
use gf_model::canonical::sha256_tagged;
use gf_model::time::{format_span, HOUR, MINUTE};
use gf_model::validate::parse_and_validate;
use gf_model::{HealthStatus, Observation, Plan};
use std::path::PathBuf;

/// A small generator of numbers, the same on every machine.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len() as u64) as usize]
    }
}

fn act(dice: &mut Dice) -> Act {
    let channel = dice.of(&["ch.email", "ch.sms", "ch.git"]).to_string();
    let friend = dice.of(&["friend.ana", "friend.ben", "friend.cyril"]);
    let tamper = match dice.below(4) {
        0 => Some(
            dice.of(&["wrong_nonce", "wrong_cycle", "bad_proof"])
                .to_string(),
        ),
        _ => None,
    };
    match dice.below(8) {
        0 => Act::Confirm { channel, tamper },
        1 => Act::LinkFetch { channel },
        2 => Act::Cancel {
            of_cycle: None,
            tamper: tamper.map(|_| "wrong_key".into()),
        },
        3 => Act::Sos { tamper: None },
        4 => Act::Health {
            channel,
            span: format!("{}h", 1 + dice.below(60)),
            status: [HealthStatus::Down, HealthStatus::Healthy][dice.below(2) as usize],
            complete: true,
            received: None,
        },
        n => Act::Attest {
            friend: friend.into(),
            observation: [Observation::NoContact, Observation::Contact][usize::from(n == 7)],
            tamper: None,
        },
    }
}

/// A silent cycle whose friends attest, with up to five random entries beside them.
fn events(dice: &mut Dice) -> Vec<SimEvent> {
    let at = |after: String, act| SimEvent {
        cycle: 0,
        after,
        act,
        repeat: 1,
    };
    let mut all: Vec<SimEvent> = ["ch.email", "ch.sms", "ch.git"]
        .map(|c| {
            let report = Act::Health {
                channel: c.into(),
                span: "7d".into(),
                status: HealthStatus::Healthy,
                complete: true,
                received: None,
            };
            at("0h".into(), report)
        })
        .into();
    for (after, friend) in [("8d", "friend.ana"), ("8d6h", "friend.ben")] {
        let said = Act::Attest {
            friend: friend.into(),
            observation: Observation::NoContact,
            tamper: None,
        };
        all.push(at(after.into(), said));
    }
    for _ in 0..dice.below(6) {
        let after = format_span(dice.below(14 * 24 * 4) as i64 * 15 * MINUTE);
        all.push(at(after, act(dice)));
    }
    all
}

fn digest_of_runs(plan: &str, runs: u64) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join(format!("fixtures/plans/{plan}.plan.json")));
    let plan: Plan = parse_and_validate(&text.unwrap()).0.unwrap();
    let mut dice = Dice(2027);
    let mut all = String::new();
    let mut endings = std::collections::BTreeSet::new();
    for _ in 0..runs {
        let scenario = Scenario {
            schema: SCENARIO_SCHEMA.into(),
            id: "random".into(),
            title: String::new(),
            summary: String::new(),
            plan: plan.id.clone(),
            until: format_span((1 + dice.below(20 * 24)) as i64 * HOUR),
            events: events(&mut dice),
            coordinators: Default::default(),
            expect: None,
        };
        let t = run(&plan, &scenario).trace;
        endings.insert(t.status.state.clone());
        all.push_str(&t.trace_digest);
    }
    assert!(endings.len() > 2, "the runs end in every way: {endings:?}");
    sha256_tagged(all.as_bytes())
}

#[test]
fn random_runs_of_semantics_1_read_as_they_did_before_semantics_2() {
    assert_eq!(
        digest_of_runs("journalist", 200),
        "sha256:61d5fb27ff3e610d29837a613cbe0ee04db9757242a71d6c7dd5df038083bfa9"
    );
}
