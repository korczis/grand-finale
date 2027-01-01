//! `grand-finale tool` as a program: what it prints, where, and with which exit code.

use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .arg("tool")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command that reads nothing may have ended before this is written.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn fixture(path: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    serde_json::from_str(&std::fs::read_to_string(root.join(path)).unwrap()).unwrap()
}

fn answer(o: &Output) -> Value {
    let said = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{said}");
    serde_json::from_slice(&o.stdout).unwrap()
}

/// The error's code and message, and the exit code; nothing is on standard output.
fn refusal(o: &Output) -> (String, String, i32) {
    assert!(o.stdout.is_empty());
    let v: Value = serde_json::from_slice(&o.stderr).unwrap();
    let text = |k: &str| v["error"][k].as_str().unwrap().to_string();
    (text("code"), text("message"), o.status.code().unwrap())
}

#[test]
fn the_tools_are_listed_with_what_can_be_called_here() {
    let all = answer(&run(&["list"], ""));
    let of = |name: &str| -> Value {
        let mut tools = all["tools"].as_array().unwrap().iter();
        tools.find(|t| t["name"] == name).unwrap().clone()
    };
    assert_eq!(of("validate_plan")["offered"], true);
    assert_eq!(of("check_connector_binding")["offered"], true);
    assert_eq!(of("search_site")["offered"], false);
    assert_eq!(
        of("search_site")["elsewhere"],
        json!(["console", "webmcp", "mcp"])
    );
    let told = answer(&run(&["describe", "validate_plan", "--lang", "cs"], ""));
    assert_eq!(told["title"], "Zkontrolovat plán");
    assert_eq!(told["inputSchema"]["required"], json!(["plan"]));
}

#[test]
fn a_tool_is_called_with_its_input_as_text_or_from_standard_input() {
    let plan = fixture("plans/journalist.plan.json");
    let binding = fixture("bindings/journalist.email-check-in.binding.json");
    let input = json!({"plan": plan, "binding": binding}).to_string();
    let good = json!({"ok": true, "connector": "email-check-in"});
    let tool = ["call", "check_connector_binding", "--input"];
    assert_eq!(answer(&run(&[&tool[..], &[&input]].concat(), "")), good);
    assert_eq!(answer(&run(&[&tool[..], &["-"]].concat(), &input)), good);
    // An answer that says no is an answer.
    let said = answer(&run(
        &[&tool[..], &[r#"{"plan": "{}", "binding": "{}"}"#]].concat(),
        "",
    ));
    assert_eq!(said["ok"], false);
}

#[test]
fn a_call_without_an_answer_says_its_code_and_exits_with_the_declared_one() {
    let call = |name: &str, input: &str| refusal(&run(&["call", name, "--input", input], ""));
    let (code, _, exit) = call("nothing", "{}");
    assert_eq!((code.as_str(), exit), ("unknown_tool", 2));
    let (code, why, exit) = call("search_site", r#"{"query": "plan"}"#);
    assert_eq!((code.as_str(), exit), ("not_offered", 3));
    assert!(why.contains("not offered on the command line yet"), "{why}");
    let (code, why, exit) = call("validate_plan", r#"{"plan": 1, "more": 2}"#);
    assert_eq!((code.as_str(), exit), ("input_invalid", 2));
    assert_eq!(
        why,
        "there is no parameter more; plan must be object or string"
    );
    assert_eq!(call("validate_plan", "{").0, "input_invalid");
    let missing = refusal(&run(&["describe", "nothing"], ""));
    assert_eq!((missing.0.as_str(), missing.2), ("unknown_tool", 2));
}

#[test]
fn a_command_that_is_not_one_shows_how_it_is_written() {
    for args in [&[][..], &["call", "validate_plan"], &["list", "more"]] {
        let o = run(args, "");
        assert_eq!(o.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&o.stderr).contains("tool list | describe <name>"));
    }
    for args in [
        &["list", "--lang"][..],
        &["list", "--lang", "de"],
        &["call", "x", "--input"],
    ] {
        assert_eq!(run(args, "").status.code(), Some(1), "{args:?}");
    }
    // Standard input that is no text.
    let mut child = Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .args(["tool", "call", "validate_plan", "--input", "-"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&[0xff, 0xfe])
        .unwrap();
    assert_eq!(
        refusal(&child.wait_with_output().unwrap()).0,
        "input_invalid"
    );
}
