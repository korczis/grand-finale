//! Existing plans evaluate byte-identically (I0113): every fixture plan keeps its digest, every
//! fixture scenario keeps its trace digest, and every existing effect stays class C. The values are
//! pinned here, frozen from the generated site data (`site/static/sim/*.json`) before effect
//! classes existed; `cargo xtask gen` cannot rewrite them, so a change that moves a trace fails
//! here even when the generated pages are regenerated with it. The defensive plans and scenarios
//! (semantics 2, I0402) are pinned from the day they came.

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
        "defense-account-takeover",
        "awaiting",
        "sha256:3b3b392a385114a28e1fc1057cb31120f19262cca03021205d23edb3133d79ab",
    ),
    (
        "defense-account-takeover-refused",
        "paused",
        "sha256:3083bd96fc67b11bd70314007b3d8908af749b06f8d4ede74ca8252ccf7d7081",
    ),
    (
        "defense-blackmail",
        "awaiting",
        "sha256:07aa16c546d9fce39e27c17a863222f5bcd820323049b6fa57fbe25918838a5b",
    ),
    (
        "defense-blackmail-refused",
        "paused",
        "sha256:25745635ab83c1b59990e941f1eb9292a62b67a75d82e626c5303f895a5267bb",
    ),
    (
        "defense-compromised-contact",
        "effected",
        "sha256:5c9f60c47336a3a427750b139796828eead9bc5491e4ffaba2bd09c27641b1c0",
    ),
    (
        "defense-compromised-contact-refused",
        "paused",
        "sha256:f1fa8822c2695191e5e0810605ddcfbf722cc534ea433be61378fce68b85a745",
    ),
    (
        "defense-custodian-pressure",
        "effected",
        "sha256:c296471e2a348113c490e48230a07bdefad8fcdffdf99a37ff9f53e16148b0c1",
    ),
    (
        "defense-custodian-pressure-refused",
        "paused",
        "sha256:b013588082bcd6eb2714972d8946c58d3ac2250290358e3187a4a5615cc91b22",
    ),
    (
        "defense-cut-off",
        "paused",
        "sha256:3b1ef7452dea9a341fde3c7b84bcea2a1a55dd4e5a34e58d31fc69b321d451c8",
    ),
    (
        "defense-cut-off-refused",
        "awaiting",
        "sha256:8264c8c5f29f7e8b5401b7ea046619cf733b5a59912e8895cc5264738e94ace2",
    ),
    (
        "defense-detention",
        "effected",
        "sha256:4114f365916e3e764b71f957c8df7d00dc7ff9c9452864b4673c4702f5a99129",
    ),
    (
        "defense-detention-refused",
        "paused",
        "sha256:6f85d2451c95b29e019997b006d52aaf6f62a7034b856fbacb480948f1b7186b",
    ),
    (
        "defense-duress-reply",
        "awaiting",
        "sha256:3d2bc284d9a87e676fd82ef5c245f173cd7ccdd36fdbf239c1442b2d43f9d40a",
    ),
    (
        "defense-duress-reply-refused",
        "awaiting",
        "sha256:0386aee369fd9df1d425374cb5816de4922cbd2d3b82c67a08c0d0168bd3652e",
    ),
    (
        "defense-evidence-destruction",
        "effected",
        "sha256:abe37facc9bd003863ae8edd7590c98d8ef7dd48dbc7ca910e5cad0848d75493",
    ),
    (
        "defense-evidence-destruction-refused",
        "paused",
        "sha256:b89c034854857635f6a59c9cb7fb1e69d31d44a61cde470c25e5ed8aeb1deb5c",
    ),
    (
        "defense-forced-disable",
        "awaiting",
        "sha256:ceec08e37fc00cb06ad9410953f2961794b18f274cf5f71abf7bdbb9e82ef22d",
    ),
    (
        "defense-forced-disable-refused",
        "paused",
        "sha256:fe2c4e847c1b39467702c61b6228b11d8adf95f7e0e2776fbbbf906cdfabadaf",
    ),
    (
        "defense-forged-reassurance",
        "effected",
        "sha256:3dd6562972c0d461285a99e87e7afb29843ede21bafe084d5c4d82d774898b2d",
    ),
    (
        "defense-forged-reassurance-refused",
        "paused",
        "sha256:ce289204799f8698761c2267a75eb747280bdc7c9422023d4adaaa9eda3dede7",
    ),
    (
        "defense-intimate-image-blackmail",
        "effected",
        "sha256:d200eddc31c8f4f8a6e055de083ba30c9629b49022ce1c967c55a2abe7863572",
    ),
    (
        "defense-intimate-image-blackmail-refused",
        "paused",
        "sha256:49ffb4b0165e152c358584ba6678388fa2c9a7c82b7f097a5672b8658b23b54b",
    ),
    (
        "defense-journalist-under-pressure",
        "effected",
        "sha256:0e054918d63b89aff425c76073190b799604b7630be2ae7df031464a2b92ed9b",
    ),
    (
        "defense-journalist-under-pressure-refused",
        "paused",
        "sha256:29d13455541885c3f805f7c81a8dc1a6b20683cbd29838742c00672a4aaf4d6c",
    ),
    (
        "defense-risky-meeting",
        "effected",
        "sha256:b594cd6771462bcf400b14d34b0ec80cf9ec909fafc288733998da95eecd9c7b",
    ),
    (
        "defense-risky-meeting-refused",
        "paused",
        "sha256:90e91a2cf52c1de857f5432dfecf6104b0a5d127c0d10f2675ed924566a5d977",
    ),
    (
        "defense-safe-departure",
        "awaiting",
        "sha256:92d264903180d78fbff889f912a540dbc170e28824288246d998cc88991118e8",
    ),
    (
        "defense-safe-departure-missed",
        "effected",
        "sha256:d583e193f6842fc1dcc834559ba126986ed55da61d75fee90d5160361b9c75b8",
    ),
    (
        "defense-safe-departure-refused",
        "paused",
        "sha256:8e706e82126e91e0993e850b76eb48666a6fcb19fed592dde373ca7a4828b130",
    ),
    (
        "defense-seized-phone",
        "effected",
        "sha256:04b1037223c0c73bbb35f07d1122439469ecf0dbc1c02313f22512392a479547",
    ),
    (
        "defense-seized-phone-refused",
        "awaiting",
        "sha256:267c73c63b7c672b53dbb112357b63df7886582b3723f143f344ed32ed86188a",
    ),
    (
        "defense-stalking",
        "effected",
        "sha256:9481bfc8196a4bd892aa920d2749543720a7283b151ec6174f3c581162dfc0bf",
    ),
    (
        "defense-stalking-refused",
        "paused",
        "sha256:6bf1f92fc32778f78cb5f98913a27f9502c938dae2eb588be9726b916c6d8772",
    ),
    (
        "defense-temporary-delegation",
        "effected",
        "sha256:25966fb01cfb0ee2916973d1064352daaf44a3d222586cc2e38885724ae23535",
    ),
    (
        "defense-temporary-delegation-refused",
        "paused",
        "sha256:fe3907fa9f32e71f2042845643ab814bf77559b9a5d9ae8eb21f5d6aa9c102a6",
    ),
    (
        "defense-threatened-witness",
        "awaiting",
        "sha256:2191772bb55e86dd37e38e57bd98727765edbb58504db3bb26c47b3af169e4bc",
    ),
    (
        "defense-threatened-witness-refused",
        "paused",
        "sha256:eabcbf6aa33616c7538addcb9c3f8290a08406e7f692b551021e50cf0605a3cb",
    ),
    (
        "defense-whistleblower",
        "effected",
        "sha256:1e612c350d2c06b8f4a5651a192ef19c0e262c9fbc2f3a0cd62c42a3c39edced",
    ),
    (
        "defense-whistleblower-refused",
        "paused",
        "sha256:feed204a6f239eed7afe0a845a11e501c870cc9e2051fbb53125ecc78b3380c9",
    ),
    (
        "early-stand-down",
        "awaiting",
        "sha256:8376250d3b8576273c605cf79e58bdf95894168c3ac06787540b6477520d25df",
    ),
    (
        "evening-walk-missed",
        "effected",
        "sha256:80f84e28fbea7e30dd822b220e2f861e87070323fab2d968104b5b40e40b2c01",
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
        "sha256:8c5d8ba9c20a86e4f197ed7bfd1f69de1ea8a7e3a2f402bdea4404ef715f45c7",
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
        "defense-account-takeover",
        "sha256:8f51f57715f03354c4d15b1b7f9e333aee938c14f09a20501975cf3935e71965",
    ),
    (
        "defense-blackmail",
        "sha256:a830656d024dcfc8d4be2c494d55f9495e0671594f607d08f021203c352dcf17",
    ),
    (
        "defense-compromised-contact",
        "sha256:ef5f449217ccf9ccaf62b2b4aaa380d9fd3c59ad9723d0ff5e101bc2a6942aa3",
    ),
    (
        "defense-custodian-pressure",
        "sha256:7a90a9e7546efaea9545ed2a3e9a273519350d9b4e6634b7a3b102b6a4770552",
    ),
    (
        "defense-cut-off",
        "sha256:ecb9de32713f1a64031b4dfe4021d3b0b4fb8dc10c6124459808ffd76e03c9a7",
    ),
    (
        "defense-detention",
        "sha256:46a5a7401a9a765807d1f815f17233529f177d656c7ed304e4ee7e4ae22c5a2f",
    ),
    (
        "defense-duress-reply",
        "sha256:1c1b2ed9f737cd7169ab1bf97cfe519ccc9e3755b0a6d65da15813200c02f7d5",
    ),
    (
        "defense-evidence-destruction",
        "sha256:623747266a691a5950dc4ad68e9ac3dcc34e8ef97deedfbb600e745f8b88c69e",
    ),
    (
        "defense-forced-disable",
        "sha256:6ef0ca8903b864067301595b2128e5507f28b84207160d2ba804fd052245c6d2",
    ),
    (
        "defense-forged-reassurance",
        "sha256:b82d80711dacc24d8b4e60a041e5d5be2eef018753124371ad226c48b909cd18",
    ),
    (
        "defense-intimate-image-blackmail",
        "sha256:5a5befbe321764dcb068dd0d778548a13943b153288bcbf20c260910f605040c",
    ),
    (
        "defense-journalist-under-pressure",
        "sha256:0dcc3b08419450cbab16d4d0608411ccf4f9524eff0e5648d4fa0b3ba690b567",
    ),
    (
        "defense-risky-meeting",
        "sha256:58061e685427d0a58df14190994b23b6b82bf15f584f580c5a98522cb466470d",
    ),
    (
        "defense-safe-departure",
        "sha256:faf13342ceb03a55fc80730d7c4fde00de2fd6b11ac72ff36bc3f8f21845a15a",
    ),
    (
        "defense-seized-phone",
        "sha256:26697526fde9c20844746b90fcd1bb3408092d9057184c65ac46d4be396bdb57",
    ),
    (
        "defense-stalking",
        "sha256:8055fc2e988fe81f2065b9704b3311dee3602f014d2e0e1318ebb49f02713791",
    ),
    (
        "defense-temporary-delegation",
        "sha256:b47c4c4b19d03e2e10831d6dd1e84b8e5cd3be0b2068ee37aa115e0200ad58c4",
    ),
    (
        "defense-threatened-witness",
        "sha256:73ba3f9eee824049d722b422ea62d261c579892daf70e7f0fc099b675ec5f584",
    ),
    (
        "defense-whistleblower",
        "sha256:0a3e528cb412b552db947b9a6105849b6039d1facfdb5e72baa99cfa782adb99",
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
    // so did the defensive plans (semantics 2), whose classes xtask/src/defense.rs judges
    let later = |id: &str| safety.contains(&id) || id.starts_with("defense-");
    for (id, _) in PLANS.iter().filter(|(id, _)| !later(id)) {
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
