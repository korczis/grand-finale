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
    for name in ["validate_plan", "check_connector_binding", "search_site"] {
        assert_eq!(of(name)["offered"], true);
        assert_eq!(of(name)["elsewhere"], json!(["console", "webmcp", "mcp"]));
    }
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

/// A folder with the published files one search reads, built with `fingerprint`.
fn site(tag: &str, fingerprint: &str) -> std::path::PathBuf {
    let site = std::env::temp_dir().join(format!("gf-site-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&site);
    let dir = site.join("api/v1/en");
    std::fs::create_dir_all(&dir).unwrap();
    let registry = json!({"fingerprint": fingerprint}).to_string();
    std::fs::write(dir.join("tools.json"), registry).unwrap();
    let index = json!({"items": [{"kind": "rules", "id": "a", "title": "A plan"}]});
    std::fs::write(dir.join("index.json"), index.to_string()).unwrap();
    site
}

/// A tool that needs the site's files gets them from a built site of the same tools, named or
/// found, and from nowhere else.
#[test]
fn a_tool_reads_the_site_it_is_given_and_no_other() {
    let ours = answer(&run(&["list"], ""))["fingerprint"].clone();
    let good = site("good", ours.as_str().unwrap());
    let other = site("other", "sha256:other");
    let search = ["call", "search_site", "--input", r#"{"query": "plan"}"#];
    let over = |site: &Path| {
        run(
            &[&search[..], &["--site", site.to_str().unwrap()]].concat(),
            "",
        )
    };
    assert_eq!(answer(&over(&good))["count"], 1);
    let unavailable = |o: &Output, words: &str| {
        let (code, why, exit) = refusal(o);
        assert_eq!((code.as_str(), exit), ("data_unavailable", 4));
        assert!(why.contains(words), "{why}");
    };
    unavailable(&over(&other), "it was built with other tools");
    unavailable(&over(&good.join("nowhere")), "api/v1/en/tools.json");
    // By the environment, and by the checkout the command runs in.
    let asked = |site: Option<&Path>, dir: &Path| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_grand-finale"));
        c.arg("tool")
            .args(search)
            .current_dir(dir)
            .env_remove("GF_SITE");
        if let Some(site) = site {
            c.env("GF_SITE", site);
        }
        c.output().unwrap()
    };
    assert_eq!(answer(&asked(Some(&good), &other))["count"], 1);
    unavailable(&asked(None, &good), "--site or GF_SITE");
    std::fs::create_dir_all(other.join("site/public")).unwrap();
    std::fs::rename(good.join("api"), other.join("site/public/api")).unwrap();
    assert_eq!(answer(&asked(None, &other.join("api")))["count"], 1);
    // A file that is no JSON, one that leads out of the folder, and one that is not there.
    let moved = other.join("site/public");
    let index = moved.join("api/v1/en/index.json");
    std::fs::write(&index, "{").unwrap();
    unavailable(&over(&moved), "api/v1/en/index.json: ");
    std::fs::remove_file(&index).unwrap();
    std::fs::write(good.join("index.json"), r#"{"items": []}"#).unwrap();
    std::os::unix::fs::symlink(good.join("index.json"), &index).unwrap();
    unavailable(&over(&moved), "it leads out of the site's folder");
    for dir in [good, other] {
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_call_without_an_answer_says_its_code_and_exits_with_the_declared_one() {
    let call = |name: &str, input: &str| refusal(&run(&["call", name, "--input", input], ""));
    let (code, _, exit) = call("nothing", "{}");
    assert_eq!((code.as_str(), exit), ("unknown_tool", 2));
    let (code, _, exit) = call("describe_connector", r#"{"connector": "nothing"}"#);
    assert_eq!((code.as_str(), exit), ("refused", 1));
    let deep = format!(r#"{{"plan": {}1{}}}"#, "[".repeat(126), "]".repeat(126));
    assert_eq!(call("validate_plan", &deep).0, "input_invalid");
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

/// The words of a plan's sentences are in the program: no site is needed.
#[test]
fn a_plan_is_told_without_a_site() {
    let args = json!({"plan": fixture("plans/journalist.plan.json")}).to_string();
    for (lang, word) in [("cs", "plán"), ("en", "plan")] {
        let call = [
            "call",
            "describe_plan",
            "--input",
            "-",
            "--lang",
            lang,
            "--site",
            "/nowhere",
        ];
        let told = answer(&run(&call, &args));
        assert_eq!(told["valid"], true);
        assert!(told["sections"].to_string().contains(word), "{told}");
    }
}

/// Arguments this program can read and the request around them cannot carry.
#[test]
fn arguments_nested_too_deep_are_the_callers_fault() {
    let deep = format!("{{\"plan\":{}{}}}", "[".repeat(126), "]".repeat(126));
    let (code, _, exit) = refusal(&run(&["call", "validate_plan", "--input", "-"], &deep));
    assert_eq!((code.as_str(), exit), ("input_invalid", 2));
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
        &["call", "x", "--site"],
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

/// Every command of the program that answers a question has a tool that answers it too, or says why
/// not (I0538). The commands are read from the program's own help, so a new one fails here until it
/// is decided.
#[test]
fn every_command_has_its_tool_or_a_reason() {
    let decided = [
        ("validate", Ok("validate_plan")),
        ("describe", Ok("describe_plan")),
        ("digest", Ok("validate_plan")),
        ("sign", Err("it signs")),
        ("simulate", Ok("simulate_scenario")),
        ("evaluate", Ok("evaluate_plan")),
        ("check", Err("it runs simulate over a folder of files")),
        ("safety simulate", Ok("simulate_session")),
        ("safety check", Err("it runs safety simulate over a folder")),
        ("connectors list", Ok("list_connectors")),
        ("connectors describe", Ok("describe_connector")),
        ("connectors check", Ok("check_connector_binding")),
        ("tool list", Err("it is the tools")),
        ("tool describe", Err("it is the tools")),
        ("tool call", Err("it is the tools")),
    ];
    let mut bare = Command::new(env!("CARGO_BIN_EXE_grand-finale"));
    let said = bare.output().unwrap();
    let help = String::from_utf8_lossy(&said.stderr).into_owned();
    // A command stands two spaces in; what explains it stands further.
    let lines = help.lines().filter_map(|l| l.strip_prefix("  "));
    let commands: Vec<String> = lines
        .filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
        .map(|l| {
            let word = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase());
            let end = l.find("  ").unwrap_or(l.len());
            let words: Vec<&str> = l[..end].split(' ').take_while(word).collect();
            words.join(" ")
        })
        .collect();
    assert_eq!(commands, decided.map(|(command, _)| command));
    let all = answer(&run(&["list"], ""));
    let tools = all["tools"].as_array().unwrap();
    for (command, tool) in decided {
        if let Ok(tool) = tool {
            let known = tools
                .iter()
                .any(|t| t["name"] == tool && t["offered"] == true);
            assert!(known, "{command}: {tool}");
        }
    }
}
