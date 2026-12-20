//! A file that is not a plan, on the command line (I0229): `validate` prints the finding the editor
//! reads, and `describe` and `digest` name the same place, or none when the reason lies in no part.

use gf_model::validate::parse_and_validate;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn first_plan() -> String {
    std::fs::read_to_string(root().join("fixtures/plans/away-for-a-while.plan.json")).unwrap()
}

/// The first plan without `field` of the object at `at`, written as `name` where the test can name
/// it, with its text.
fn without(name: &str, at: &str, field: &str) -> (PathBuf, String) {
    let mut plan: Value = serde_json::from_str(&first_plan()).unwrap();
    plan.pointer_mut(at)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove(field);
    let text = plan.to_string();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, &text).unwrap();
    (path, text)
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
}

#[test]
fn validate_prints_the_finding_the_editor_reads() {
    let (path, text) = without("validate-no-id.plan.json", "/nodes/2", "id");
    let o = run(&["validate", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    let printed: Value = serde_json::from_slice(&o.stdout).unwrap();
    let (_, report) = parse_and_validate(&text);
    assert_eq!(
        printed["errors"],
        serde_json::to_value(&report.errors).unwrap()
    );
    assert_eq!(printed["errors"][0]["path"], "nodes[2]");
}

#[test]
fn describe_and_digest_name_the_place_or_none() {
    for (name, at, field, said) in [
        (
            "no-id.plan.json",
            "/nodes/2",
            "id",
            "nodes[2]: missing field `id`",
        ),
        ("no-title.plan.json", "", "title", "missing field `title`"),
    ] {
        let (path, _) = without(name, at, field);
        for command in ["describe", "digest"] {
            let o = run(&[command, path.to_str().unwrap()]);
            assert_eq!(o.status.code(), Some(1), "{command}");
            assert!(o.stdout.is_empty(), "{command}");
            let err = String::from_utf8(o.stderr).unwrap();
            let expected = format!("grand-finale: {}: {said}\n", path.display());
            assert_eq!(err, expected, "{command}");
        }
    }
}

#[test]
fn digest_still_prints_the_digest_of_a_plan() {
    let o = run(&["digest", "fixtures/plans/away-for-a-while.plan.json"]);
    assert_eq!(o.status.code(), Some(0));
    let digest = parse_and_validate(&first_plan()).1.digest.unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{digest}\n"));
}
