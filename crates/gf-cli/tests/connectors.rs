//! `grand-finale connectors`: the connector contract on the command line, the same JSON the
//! browser's operations give (`gf_connect::surface`), and a binding judged before any call.

use gf_connect::binding::{Binding, BINDING_SCHEMA};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .arg("connectors")
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

const PLAN: &str = "fixtures/plans/journalist.plan.json";

/// A binding of `signed-webhook` for the reference plan, written where the test can name it.
fn binding(name: &str, change: impl Fn(&mut Binding)) -> PathBuf {
    let text = std::fs::read_to_string(root().join(PLAN)).unwrap();
    let (_, report) = gf_model::validate::parse_and_validate(&text);
    let mut b = Binding {
        schema: BINDING_SCHEMA.into(),
        connector: "signed-webhook".into(),
        config_version: 1,
        plan_digest: report.digest.unwrap(),
        channels: vec!["ch.git".into()],
        recipients: Default::default(),
        settings: Default::default(),
    };
    change(&mut b);
    let dir = std::env::temp_dir().join(format!("gf-cli-connectors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, serde_json::to_vec(&b).unwrap()).unwrap();
    path
}

#[test]
fn the_list_is_the_contracts_own() {
    let o = run(&["list"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(json(&o), gf_connect::surface::list());
    assert_eq!(json(&o)["total"], 60);
}

#[test]
fn a_connector_is_described_by_id_or_alias_and_an_unknown_one_is_named() {
    let by_alias = json(&run(&["describe", "potvrzeni-e-mailem"]));
    assert_eq!(
        by_alias,
        gf_connect::surface::describe("email-check-in").unwrap()
    );
    assert_eq!(by_alias["state"], "built");
    let pending = json(&run(&["describe", "passkey-webauthn"]));
    assert_eq!(
        (pending["state"].as_str(), pending["issue"].as_str()),
        (Some("pending"), Some("I0313"))
    );
    let o = run(&["describe", "nothing"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("no connector nothing"), "{}", err(&o));
    let o = run(&["describe"]);
    assert!(err(&o).contains("describe needs a connector"));
}

#[test]
fn a_binding_is_judged_against_its_connector_and_the_plan_revision() {
    let ok = binding("ok.json", |_| {});
    let o = run(&["check", PLAN, ok.to_str().unwrap()]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(
        json(&o),
        serde_json::json!({"ok": true, "connector": "signed-webhook"})
    );
    let stale = binding("stale.json", |b| b.plan_digest = "sha256:0".into());
    let o = run(&["check", PLAN, stale.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(json(&o)["ok"], false);
    assert_eq!(json(&o)["error"]["kind"], "denied");
    let unknown = binding("unknown.json", |b| b.connector = "nothing".into());
    let o = run(&["check", PLAN, unknown.to_str().unwrap()]);
    assert_eq!(json(&o)["error"]["why"], "no connector nothing");
    let garbage = ok.with_file_name("garbage.json");
    std::fs::write(&garbage, b"{}").unwrap();
    let o = run(&["check", PLAN, garbage.to_str().unwrap()]);
    assert!(err(&o).contains("binding: missing field"), "{}", err(&o));
    assert!(err(&run(&["check"])).contains("check needs a plan"));
    assert!(err(&run(&["check", PLAN])).contains("check needs a binding"));
}

/// Every fixture binding fits its plan: the example the documentation runs.
#[test]
fn every_fixture_binding_fits_its_plan() {
    let dir = root().join("fixtures/bindings");
    let mut n = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let path = e.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let Some(stem) = name.strip_suffix(".binding.json") else {
            continue;
        };
        let plan = format!(
            "fixtures/plans/{}.plan.json",
            stem.split('.').next().unwrap()
        );
        let o = run(&["check", &plan, path.to_str().unwrap()]);
        assert!(
            o.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&o.stdout)
        );
        n += 1;
    }
    assert!(n > 0, "no fixture binding");
}

#[test]
fn anything_else_says_what_the_command_takes() {
    for args in [&[][..], &["send"][..]] {
        let o = run(args);
        assert_eq!(o.status.code(), Some(1));
        assert!(err(&o).contains("connectors list | describe <id> | check <plan> <binding>"));
    }
}
