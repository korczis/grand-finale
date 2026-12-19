//! The `cargo xtask` binary itself: a failing command exits 1 and says why on stderr.

use std::process::Command;

#[test]
fn a_failing_command_exits_one_and_says_why() {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["bench", "--fast"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        "xtask: bench: unknown argument --fast"
    );
}
