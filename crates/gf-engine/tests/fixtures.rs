//! Existing plans evaluate byte-identically (I0113): every fixture plan keeps its digest, every
//! fixture scenario keeps its trace digest, and every existing effect stays class C. The values are
//! pinned here, frozen from the generated site data (`site/static/sim/*.json`) before effect
//! classes existed; `cargo xtask gen` cannot rewrite them, so a change that moves a trace fails
//! here even when the generated pages are regenerated with it.

use gf_engine::sim::{ending, parse_scenario, run, run_until};
use gf_model::time::parse_instant;
use gf_model::validate::{parse_and_validate, AuthState};
use gf_model::*;
use std::path::PathBuf;

/// (scenario, expected state, trace digest).
const TRACES: &[(&str, &str, &str)] = &[
    (
        "automated-activity",
        "paused",
        "sha256:f5eaa78c247dc1a77e5410bd5eb2537a11d600ed21267fb7770da19d31a8ae25",
    ),
    (
        "cancel-after-effect",
        "effected",
        "sha256:a03db5bd9335449a72ea816be2df58cd6d233f504a16d972052cccbfae283243",
    ),
    (
        "cancel-during-hold",
        "awaiting",
        "sha256:655c81e25e2c60bfe8d6b4399f9b7e1f7f3664c2053e7004fc3e5efde47e8c1a",
    ),
    (
        "cautious-policy",
        "paused",
        "sha256:fe5a4b3a9e78d5bfd631822b07c124b7fd721b922621bd8e64c054d6cf15adb5",
    ),
    (
        "channel-outage",
        "paused",
        "sha256:222e329e3eaf964b6de72fc96e6acfff98509632653e25c548658a8c6fc3d28f",
    ),
    (
        "conflicting-attestations",
        "paused",
        "sha256:ac49ba14fae9fd703cbbfccd6257b9ae273403bb762fa421fb15045998af46bf",
    ),
    (
        "early-stand-down",
        "awaiting",
        "sha256:8376250d3b8576273c605cf79e58bdf95894168c3ac06787540b6477520d25df",
    ),
    (
        "evening-walk-missed",
        "effected",
        "sha256:9ba1823ef14cd798c92ab2f4a3de0dc0c815d65b95bda7b3e28f0a77b299e18f",
    ),
    (
        "family-archive-handover",
        "effected",
        "sha256:56c39fb425e0cea1350740c20c1f6907cb2498180c0dc27f09cc2d16ce5f4dc9",
    ),
    (
        "forged-and-replayed",
        "paused",
        "sha256:9aad5c92b46fb46ce14e45b029120a9a634d1d5cd095e0a56e3755fc5ad756c7",
    ),
    (
        "forged-attestations",
        "paused",
        "sha256:4ba3349cddd9d11b7a10cc93e81ab704e06cfeea1480de1166169f70a48e4850",
    ),
    (
        "friend-confirms-contact",
        "awaiting",
        "sha256:cca47b75173a09e2d8c95f25ba796741040a3b9bf53fd900edfd8f4eac48d0e8",
    ),
    (
        "friends-disagree",
        "awaiting",
        "sha256:0fb24368dc89188082d2e1482988d8362a38e3181f64aaa4ee338fa915fcd50a",
    ),
    (
        "late-confirmation",
        "awaiting",
        "sha256:659da8acd88c743da46ee42c4c2ce66c7a708f12971991c895a759a2350fa3d2",
    ),
    (
        "maintainer-handover",
        "effected",
        "sha256:396c72eba151cbcbd0b704a49319c5d46324632ebcb0d7465e3efaf4849497bf",
    ),
    (
        "malformed-and-duplicates",
        "awaiting",
        "sha256:0683f98e0f35552348765de2b79a6b02cb67abb43f862cfd13b6e95e9b03300c",
    ),
    (
        "no-agreement",
        "paused",
        "sha256:759fdcb65e469b23386d57993c0441d769df209fdc165691c111389f682e4127",
    ),
    (
        "partition-recovery",
        "effected",
        "sha256:176b5333d330a8b4545fb7ba23878617e31e0d9d679924d333f012b0c049ccc7",
    ),
    (
        "ride-without-a-return",
        "effected",
        "sha256:f5342bf109565faeafcda8f38dd7b083f189d567741839f1cc5c16059b60f1e2",
    ),
    (
        "silent-release",
        "effected",
        "sha256:52b226d0b56466db1291bc2dff8389ae260972b54241f36114d8e463f650ffa8",
    ),
    (
        "timely-confirmation",
        "awaiting",
        "sha256:ea24defc3706d1e6f41dab5619b6f1d3a3c11ce859f3f7b74e91b4d71698591d",
    ),
    (
        "trusted-person-reaches",
        "awaiting",
        "sha256:f1d45f0ed9354d2d5dd03721f7beba2aa737a698b3ee9bf296046bea108ba22a",
    ),
];

/// (plan, digest the principal signed).
const PLANS: &[(&str, &str)] = &[
    (
        "away-for-a-while",
        "sha256:f61f909210808287c4fb3513e226aee338eeba285900e84c2ad1684fd258c7d1",
    ),
    (
        "evening-walk",
        "sha256:3423968e46b14080133e676435ef28ab895a86e1b7c72e081e549193cd6077f0",
    ),
    (
        "family-legacy",
        "sha256:a12deee37eef8298f40a3967cca3acfd8fcb57818a867464da2fb227b401df3c",
    ),
    (
        "journalist",
        "sha256:45e13ab1a86efd2184562ba2beb0539b793ad545a22e829073d262404d30e5e2",
    ),
    (
        "journalist-cautious",
        "sha256:3fcea63e09e5b71271bc9fe4bf8ca0ec42413d5c3796d8751f911c6670f94a73",
    ),
    (
        "maintainer-founder",
        "sha256:0312184e415cb3733066e68af0ba9f9319ee3b82ec87a577cc4175af381147fb",
    ),
    (
        "motorcycle-ride",
        "sha256:bc6f25f8a578f7303eb27a746607954792fa2c787bd1b2ac4868b4a827277c41",
    ),
    (
        "walk-home",
        "sha256:f98c4272c0eeb72868d3f5e4788ca1a7cf3cb0964280f63bb58e820a755f4d50",
    ),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn plan(id: &str) -> Plan {
    let (p, r) = parse_and_validate(&read(&format!("fixtures/plans/{id}.plan.json")));
    assert!(r.ok, "{id}: {:?}", r.errors);
    assert_eq!(r.authorization, AuthState::Valid, "{id}");
    p.unwrap()
}

fn listed(dir: &str, suffix: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root().join(dir))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(suffix).map(str::to_string)
        })
        .collect();
    v.sort();
    v
}

#[test]
fn every_fixture_plan_keeps_its_digest() {
    let pinned: Vec<&str> = PLANS.iter().map(|p| p.0).collect();
    assert_eq!(
        listed("fixtures/plans", ".plan.json"),
        pinned,
        "pin every fixture plan"
    );
    for (id, digest) in PLANS {
        let (_, r) = parse_and_validate(&read(&format!("fixtures/plans/{id}.plan.json")));
        assert_eq!(r.digest.as_deref(), Some(*digest), "{id}");
    }
}

#[test]
fn every_fixture_scenario_keeps_its_trace() {
    let pinned: Vec<&str> = TRACES.iter().map(|t| t.0).collect();
    assert_eq!(
        listed("fixtures/scenarios", ".scenario.json"),
        pinned,
        "pin every scenario"
    );
    for (id, state, digest) in TRACES {
        let s = parse_scenario(&read(&format!("fixtures/scenarios/{id}.scenario.json"))).unwrap();
        let r = run(&plan(&s.plan), &s);
        assert_eq!(r.trace.trace_digest, *digest, "{id}");
        assert_eq!(r.trace.status.state, *state, "{id}");
    }
}

#[test]
fn every_existing_effect_stays_class_c() {
    let release = Effect::SimulatedRelease {
        document: "d".into(),
        recipients: vec![],
    };
    let notify = Effect::SimulatedNotify {
        recipients: vec![],
        message: "m".into(),
    };
    for e in [&release, &notify] {
        assert_eq!(e.class(), EffectClass::SensitiveRelease, "{e:?}");
        assert!(e.class().guarded());
    }
    // the Safety Session plans came after effect classes; safety_plans.rs holds them to class A
    let safety = ["evening-walk", "motorcycle-ride", "walk-home"];
    for (id, _) in PLANS.iter().filter(|(id, _)| !safety.contains(id)) {
        for n in &plan(id).nodes {
            if let NodeSpec::Action { effect, .. } = &n.spec {
                assert_eq!(
                    effect.class(),
                    EffectClass::SensitiveRelease,
                    "{id}.{}",
                    n.id
                );
            }
        }
    }
    let letters: String = EffectClass::ALL.iter().map(|c| c.letter()).collect();
    assert_eq!(letters, "abcd");
    let guarded: Vec<bool> = EffectClass::ALL.iter().map(|c| c.guarded()).collect();
    assert_eq!(guarded, [false, false, true, true]);
    assert_eq!(
        serde_json::to_string(&EffectClass::ALL).unwrap(),
        r#"["safety_notice","location_disclosure","sensitive_release","public_disclosure"]"#
    );
}

/// A reader is told how a run ended, and a plan that waits for its next cycle has closed one.
#[test]
fn a_closed_cycle_names_the_ending_and_an_open_one_is_still_waiting() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let read = |rel: String| std::fs::read_to_string(root.join(rel)).unwrap();
    let play = |scenario: &str| {
        let s = parse_scenario(&read(format!("scenarios/{scenario}.scenario.json"))).unwrap();
        let p: Plan = serde_json::from_str(&read(format!("plans/{}.plan.json", s.plan))).unwrap();
        let r = run(&p, &s);
        (p, r)
    };
    for (scenario, state, ended) in [
        ("trusted-person-reaches", "awaiting", "confirmed"),
        ("timely-confirmation", "awaiting", "confirmed"),
        ("late-confirmation", "awaiting", "cancelled"),
        ("cancel-during-hold", "awaiting", "cancelled"),
        ("channel-outage", "paused", "paused"),
        ("silent-release", "effected", "effected"),
        ("evening-walk-missed", "effected", "notified"),
    ] {
        let (_, r) = play(scenario);
        assert_eq!(r.trace.status.state, state, "{scenario}");
        assert_eq!(r.ending, ended, "{scenario}");
    }
    let (plan, r) = play("trusted-person-reaches");
    let first = parse_instant(&r.trace.cycles[0].opened_at).unwrap();
    let early = parse_scenario(&read(
        "scenarios/trusted-person-reaches.scenario.json".into(),
    ))
    .unwrap();
    let before = run_until(&plan, &early, first - 3600);
    assert_eq!(before.trace.status.state, "awaiting");
    assert_eq!(before.ending, "scheduled", "no challenge has come yet");
    assert_eq!(run_until(&plan, &early, first + 3600).ending, "awaiting");
    let mut trace = r.trace;
    trace.cycles.last_mut().unwrap().result = "missed".into();
    assert_eq!(ending(&plan, &trace), "missed");
    trace.cycles.last_mut().unwrap().closed_at = None;
    assert_eq!(ending(&plan, &trace), "awaiting");
}
