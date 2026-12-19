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
        "effected",
        "sha256:79f789f0ce03798c2707a7e8e96ebc7d14b97fe65eb956e7a1ecf77c2b8ff625",
    ),
    (
        "defense-blackmail-refused",
        "paused",
        "sha256:97d3884b885b88282e901a96b06d90d9ffad0edc4ab26ae1aec102bc1c17e37e",
    ),
    (
        "defense-compromised-contact",
        "effected",
        "sha256:38333f7aadf6ab6c0edf789173267f9edf9dea2b3884724f72c6571c5c606681",
    ),
    (
        "defense-compromised-contact-refused",
        "paused",
        "sha256:739ffddca3196f034ae951c5473cc56dccb39f9017e6b6c9e30a5ee10e72de48",
    ),
    (
        "defense-custodian-pressure",
        "effected",
        "sha256:5a9fefc5f834e1f6d70587b2cdad0222885d3525bb62326df14ba632544221fa",
    ),
    (
        "defense-custodian-pressure-refused",
        "paused",
        "sha256:8471174b89c71a248637921a1f3a3c55555fdd29967686dc1e761cd666c9033a",
    ),
    (
        "defense-cut-off",
        "awaiting",
        "sha256:2194c44aea54f791c680e504957e93176ac88cb2150c19152520510ed15ac7a6",
    ),
    (
        "defense-cut-off-refused",
        "paused",
        "sha256:3b1ef7452dea9a341fde3c7b84bcea2a1a55dd4e5a34e58d31fc69b321d451c8",
    ),
    (
        "defense-detention",
        "effected",
        "sha256:42c5452aaa8d74e5c20691b79a836c6fc8f389bba95e02fca65a0d5b292c85e3",
    ),
    (
        "defense-detention-refused",
        "paused",
        "sha256:ff8285b6b1a5a57719388b1b585cda8b1e9d7d08d298ff7987fed7ba6bb71301",
    ),
    (
        "defense-duress-reply",
        "effected",
        "sha256:a59d6a850df91f617e95fcb7057346002339f55a71b3beee229929f03409b0f5",
    ),
    (
        "defense-duress-reply-refused",
        "awaiting",
        "sha256:cc9082e007725f33b1017670b31df38553e8b24e8523a530a9cd0d0d6fb3d24d",
    ),
    (
        "defense-evidence-destruction",
        "effected",
        "sha256:c9b3693803a197db3a673c9d5785bc2d420b6d15cf107c0d8fb2bc9153bffcdb",
    ),
    (
        "defense-evidence-destruction-refused",
        "paused",
        "sha256:b89c034854857635f6a59c9cb7fb1e69d31d44a61cde470c25e5ed8aeb1deb5c",
    ),
    (
        "defense-forced-disable",
        "effected",
        "sha256:22669f69692622456da96d61c28a9eac8c4a2974e3b3700797ddc1c41469f74b",
    ),
    (
        "defense-forced-disable-refused",
        "paused",
        "sha256:c66e7e473f599cf28fab79c8cacd3f620fe470079e63b7c6b6208f7b6b590930",
    ),
    (
        "defense-forged-reassurance",
        "effected",
        "sha256:f08714439b56fc20110d3273d85cf97c51e824fc41e7b1a4f973e96e2b3775f3",
    ),
    (
        "defense-forged-reassurance-refused",
        "paused",
        "sha256:ce289204799f8698761c2267a75eb747280bdc7c9422023d4adaaa9eda3dede7",
    ),
    (
        "defense-intimate-image-blackmail",
        "effected",
        "sha256:3ccf75a1b76824eecf18eaa183906980e3077b57938c974ae8a401f4b4f7b83a",
    ),
    (
        "defense-intimate-image-blackmail-refused",
        "paused",
        "sha256:49ffb4b0165e152c358584ba6678388fa2c9a7c82b7f097a5672b8658b23b54b",
    ),
    (
        "defense-journalist-under-pressure",
        "effected",
        "sha256:b1df4a93f8b440652a89ef5da603dcf90b8cc4ca7300ff681efc735cb04f5cf9",
    ),
    (
        "defense-journalist-under-pressure-refused",
        "paused",
        "sha256:d75355ae5687f068fdaf8b00956377a669ac5f25c04f0740ba46db3163a62628",
    ),
    (
        "defense-provider-blocked",
        "effected",
        "sha256:622561812826c1be1d67efcc452cae65a957856f1cc1cbed0f112bc6d01f1b77",
    ),
    (
        "defense-provider-blocked-refused",
        "effected",
        "sha256:a8c7b3272c81c080059bb8be42e3d3daf762f7b73ec13933de3c81f88dd0aca3",
    ),
    (
        "defense-risky-meeting",
        "effected",
        "sha256:68c8ee498332d4f750a10c24702c05ec1f58100cf7f39b2542a77d71a9dcf5f4",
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
        "defense-safe-departure-refused",
        "paused",
        "sha256:8e706e82126e91e0993e850b76eb48666a6fcb19fed592dde373ca7a4828b130",
    ),
    (
        "defense-seized-phone",
        "effected",
        "sha256:dd0432c636acbd94d0b597bba8ba724e97317e9e922853756fbf1e81c7a1cbe4",
    ),
    (
        "defense-seized-phone-refused",
        "awaiting",
        "sha256:35a9d637bafe8f7bab69a1d0c2eaf15777a61e4e604cddb51cc65029dca9b12a",
    ),
    (
        "defense-stalking",
        "effected",
        "sha256:edc73e047cf5d636c33e0b392b6b365ec101fa72b142ef91429386eaf76e3236",
    ),
    (
        "defense-stalking-refused",
        "paused",
        "sha256:ca60a9e512e2f6a1e56dbbbb70f4442fc6f6adb4e3272d1b2bc611a8444d8932",
    ),
    (
        "defense-temporary-delegation",
        "effected",
        "sha256:873ea680a3b4120efd8aa5c9c388fe310b2c6a4a316eb7676634f1ae3d9bd94a",
    ),
    (
        "defense-temporary-delegation-refused",
        "paused",
        "sha256:fe3907fa9f32e71f2042845643ab814bf77559b9a5d9ae8eb21f5d6aa9c102a6",
    ),
    (
        "defense-threatened-witness",
        "effected",
        "sha256:8d2d5902b003d2721b32046d7ce87cd82123365feca9342c59c4af770ca8cdcf",
    ),
    (
        "defense-threatened-witness-refused",
        "paused",
        "sha256:2adcd924e39a8e219773e5a8552de82d79972d36d29e2466eda632fe3d8cc8a5",
    ),
    (
        "defense-whistleblower",
        "effected",
        "sha256:25f45074577e74beff80d5e64af749d440cedbc11a1628a6b851482559543cbf",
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
        "defense-account-takeover",
        "sha256:8f51f57715f03354c4d15b1b7f9e333aee938c14f09a20501975cf3935e71965",
    ),
    (
        "defense-blackmail",
        "sha256:32062a24f435d6c687ab0690b549993866dae7d6b370133a6e56f8a022c73d7e",
    ),
    (
        "defense-compromised-contact",
        "sha256:ef5f449217ccf9ccaf62b2b4aaa380d9fd3c59ad9723d0ff5e101bc2a6942aa3",
    ),
    (
        "defense-custodian-pressure",
        "sha256:5e392c53123d10fc84c91811084bef96bed9e7f1ab6c9b4c27f59110dae45172",
    ),
    (
        "defense-cut-off",
        "sha256:ecb9de32713f1a64031b4dfe4021d3b0b4fb8dc10c6124459808ffd76e03c9a7",
    ),
    (
        "defense-detention",
        "sha256:e18bbe777f7763c3c1ea34f9c6327955522966b1debccabe3279c3813ba2a08b",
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
        "sha256:740180820769607a8d31a93c58dae557f604407ae538942bb3d30bdb87691986",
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
        "sha256:c875c8ac200545cec31f50b1a61d73fb37701c080babd1a340a4dbf89643d365",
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
        "sha256:5219d16e9fbef3723392671036f4c4ed9a53251ac0ca0c25e2967399035c6299",
    ),
    (
        "defense-temporary-delegation",
        "sha256:b47c4c4b19d03e2e10831d6dd1e84b8e5cd3be0b2068ee37aa115e0200ad58c4",
    ),
    (
        "defense-threatened-witness",
        "sha256:7a7f93c5a9f28738500674d04c760f236f29ed115284834794a12b7ab74a6952",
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
