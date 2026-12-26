//! The program itself, started as CI starts it: its exit code and where it says what is wrong.

use std::process::{Command, Output};

fn xtask(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn a_gate_that_holds_exits_0_and_a_refusal_exits_1_with_its_reason() {
    let held = xtask(&["languages"]);
    assert!(held.status.success());
    assert!(String::from_utf8_lossy(&held.stdout).contains("no Python"));
    let refused = xtask(&["covered", "no-such.lcov", "HEAD"]);
    assert_eq!(refused.status.code(), Some(1));
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(said.starts_with("xtask: no-such.lcov"), "{said}");
}
