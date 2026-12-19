//! The xtask binary as CI calls it: `gen --check`, `verification attach`, and its usage line.

use std::process::Command;

fn xtask(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .output()
        .expect("xtask runs")
}

#[test]
fn every_generated_file_is_current() {
    let out = xtask(&["gen", "--check"]);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("every generated file is current"));
}

#[test]
fn a_report_of_another_revision_is_refused_and_its_own_is_attached() {
    let dir = std::env::temp_dir().join(format!("gf-xtask-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let report = dir.join("report.json");
    let sha = "1cf574d5cd021935b8f967a43e032f89dad4b962";
    let built = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["verification", "build", "--sha", sha, "--out"])
        .arg(&report)
        .env_remove("GITHUB_EVENT_PATH")
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(String::from_utf8_lossy(&built.stdout).starts_with("verification: missing (0 tests)"));
    let path = report.to_string_lossy();
    let own = xtask(&["verification", "attach", "--report", &path, "--commit", sha]);
    assert!(own.status.success());
    let other = xtask(&[
        "verification",
        "attach",
        "--report",
        &path,
        "--commit",
        &"0".repeat(40),
    ]);
    assert_eq!(other.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&other.stderr).contains("revision mismatch"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_unknown_command_prints_the_usage() {
    let out = xtask(&["nothing"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cargo xtask verification"));
}
