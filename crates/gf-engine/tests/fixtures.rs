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
        "defense-account-takeover",
        "awaiting",
        "sha256:3b3b392a385114a28e1fc1057cb31120f19262cca03021205d23edb3133d79ab",
    ),
    (
        "defense-account-takeover-refused",
        "paused",
        "sha256:bf38c40a3b23e345618a9d552b2892a3371b8ba460012c38493aae24b4c84801",
    ),
    (
        "defense-blackmail",
        "awaiting",
        "sha256:4b60b88c12eae0fe42a959b2bfc3daca1d45d94b05c0e4b5efd73451a674387b",
    ),
    (
        "defense-blackmail-refused",
        "paused",
        "sha256:7050141ac36e1b1d005fa31f2c4f6522210fd9e094f00dc77855afebbb16337b",
    ),
    (
        "defense-compromised-contact",
        "effected",
        "sha256:94491aec7c84ea3dcadf416f1cbb11da646c34513f30de9046f4a98a94530e22",
    ),
    (
        "defense-compromised-contact-refused",
        "paused",
        "sha256:f1fa8822c2695191e5e0810605ddcfbf722cc534ea433be61378fce68b85a745",
    ),
    (
        "defense-custodian-pressure",
        "effected",
        "sha256:1ff3ddbbc1cdf16ff8b34e60b0389322a870ceb865c00aeeb6536b9e63205606",
    ),
    (
        "defense-custodian-pressure-refused",
        "paused",
        "sha256:9633161b5073fed76f204c98f850394adfb1044d7c2045159a29a374e8ad470f",
    ),
    (
        "defense-cut-off",
        "effected",
        "sha256:2de62ab8e676f1983655e779508c8df12e88456861b557efbc4ed645e91bc7ef",
    ),
    (
        "defense-cut-off-refused",
        "awaiting",
        "sha256:3f8e8781a8571c96565a6776cbc872b2b131246674499284b8564c6b112ba123",
    ),
    (
        "defense-detention",
        "effected",
        "sha256:8ed01a3c5f6dacbbfd4864f59e83b4eadda6ae21501ec34f3e41ae76b3ea182d",
    ),
    (
        "defense-detention-refused",
        "paused",
        "sha256:ead3abc4b25777537c7774bc3f62d1f126bca585a5585f25dc50ff43fc5c2987",
    ),
    (
        "defense-duress-reply",
        "awaiting",
        "sha256:18998085c73aa99456058e8f6ae39fd8e93c73076a32cecec9827a4014a6a360",
    ),
    (
        "defense-duress-reply-refused",
        "awaiting",
        "sha256:0386aee369fd9df1d425374cb5816de4922cbd2d3b82c67a08c0d0168bd3652e",
    ),
    (
        "defense-evidence-destruction",
        "effected",
        "sha256:48a537372b532714790179f27cfa9a0a9d0933fd17e44a268ba67b53a0784404",
    ),
    (
        "defense-evidence-destruction-refused",
        "paused",
        "sha256:b89c034854857635f6a59c9cb7fb1e69d31d44a61cde470c25e5ed8aeb1deb5c",
    ),
    (
        "defense-forced-disable",
        "awaiting",
        "sha256:c3830a290b7a0e469ee632a1584ef6eb7a31a45a49edac37c63f915e81f23b8c",
    ),
    (
        "defense-forced-disable-refused",
        "paused",
        "sha256:eeb770501f1201d201bef3eb78b44240e995a9186d9e9976569ab5d1f29ce3c1",
    ),
    (
        "defense-forged-reassurance",
        "effected",
        "sha256:d685e3cebdd50025dfd51c5cf35a20ce0f23e9d26eeae4c73bf6371fd4922056",
    ),
    (
        "defense-forged-reassurance-refused",
        "paused",
        "sha256:ce289204799f8698761c2267a75eb747280bdc7c9422023d4adaaa9eda3dede7",
    ),
    (
        "defense-intimate-image-blackmail",
        "effected",
        "sha256:6835e53400068b2834c0fb22954c5fc8afa06c0ab18b307da41fbb0e2b170767",
    ),
    (
        "defense-intimate-image-blackmail-refused",
        "paused",
        "sha256:49ffb4b0165e152c358584ba6678388fa2c9a7c82b7f097a5672b8658b23b54b",
    ),
    (
        "defense-journalist-under-pressure",
        "effected",
        "sha256:f857e217272d979619f2e9be92620c1e573994216f4bb36b749b3f5b22ad0246",
    ),
    (
        "defense-journalist-under-pressure-refused",
        "paused",
        "sha256:ee73f7a28faa8f62ece3a9ac41dbda44ca608e14efa3e8f0be13167f709b6bba",
    ),
    (
        "defense-provider-blocked",
        "effected",
        "sha256:cd35407c36f485ac00d43acad28261f5de5da3c475ecb9e7b7cb5f3327c08ce1",
    ),
    (
        "defense-provider-blocked-refused",
        "paused",
        "sha256:3bedc9a182fbf36195507cbf04d204b4412f3126b4c65860916421d7825dabae",
    ),
    (
        "defense-provider-blocked-unclear",
        "effected",
        "sha256:c59b7831739cd308ac8097452c57ac50569d277e298895b673cd7da83f59a45e",
    ),
    (
        "defense-risky-meeting",
        "effected",
        "sha256:cc4a56f00730153ad1ed499e77b15be4d8679dfa88e8467e9b00dfcc0599ada7",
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
        "sha256:7c0d0bc748485613db560024f7689d1baacda9f1a12ad90c101a9402e9b4dcec",
    ),
    (
        "defense-safe-departure-refused",
        "paused",
        "sha256:8e706e82126e91e0993e850b76eb48666a6fcb19fed592dde373ca7a4828b130",
    ),
    (
        "defense-seized-phone",
        "effected",
        "sha256:ae63e8f755f9eb229b98ba5a6166403cf838d4a33e7c40c14f3fa3ec4b914684",
    ),
    (
        "defense-seized-phone-refused",
        "awaiting",
        "sha256:35a9d637bafe8f7bab69a1d0c2eaf15777a61e4e604cddb51cc65029dca9b12a",
    ),
    (
        "defense-stalking",
        "effected",
        "sha256:a010ed2beab2bab1e07ada0739d153b39161019e77801313d21582d160171bc3",
    ),
    (
        "defense-stalking-refused",
        "paused",
        "sha256:6bf1f92fc32778f78cb5f98913a27f9502c938dae2eb588be9726b916c6d8772",
    ),
    (
        "defense-temporary-delegation",
        "effected",
        "sha256:8af8f24b0e3c2eab73f4486e602800f0ae06797a4aff36ed3f4b21b6b662e5dd",
    ),
    (
        "defense-temporary-delegation-refused",
        "paused",
        "sha256:fe3907fa9f32e71f2042845643ab814bf77559b9a5d9ae8eb21f5d6aa9c102a6",
    ),
    (
        "defense-threatened-witness",
        "awaiting",
        "sha256:bcf1133792031358f119d6df2eda207c0069c9b8b57ffc6b9b6f6a0ef9af53ad",
    ),
    (
        "defense-threatened-witness-refused",
        "paused",
        "sha256:eabcbf6aa33616c7538addcb9c3f8290a08406e7f692b551021e50cf0605a3cb",
    ),
    (
        "defense-whistleblower",
        "effected",
        "sha256:922d87b2a41728968a5907976c72230ad4ae276b96f3b20910815fed5334814d",
    ),
    (
        "defense-whistleblower-refused",
        "paused",
        "sha256:a58b8b46ab38edafa404044d040ca199dcef1844f5f55da33eac289d0f864c29",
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
        "sha256:f0a01fc17f615e2ec7e0f327b9d538718fb771ae5d1814be0f03754bec006ec6",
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
        "sha256:0d6ccbe538752e33f08ad46602933ea311bc9e94fb35c60bbe6491878fb162a7",
    ),
    (
        "defense-detention",
        "sha256:8a76d659062bfe187b7befc15903ea1c81584e82bde57163f3d3e0dccb645e97",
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
        "sha256:c920f48b9ea894c4a9d92be0ddb186ffbaa842553bb64c0642e18493cc6e4178",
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
        "sha256:c68c2aaaf7643e9a2254275bc343c0d5b3232a24bf3c968e61c9be6256956908",
    ),
    (
        "defense-provider-blocked",
        "sha256:5292e7e64f38b6eb9a8b8f758a94bc53a12dde78e188d1e5a7d3faace0785d05",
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
    // so did the defensive plans (semantics 2); defense.rs holds every fixture plan to no class D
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
