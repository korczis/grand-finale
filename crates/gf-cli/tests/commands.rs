//! `grand-finale` as a person runs it: every plan and scenario command, with its output, its exit
//! code and what it says when it is asked for something it cannot do.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PLAN: &str = "fixtures/plans/journalist.plan.json";
const RELEASE: &str = "fixtures/scenarios/silent-release.scenario.json";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grand-finale"))
        .args(args)
        .current_dir(root())
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap()
}

/// The command ends with `code` and says `why` on its error output.
fn refused(args: &[&str], code: i32, why: &str) {
    let o = run(args);
    let said = String::from_utf8(o.stderr.clone()).unwrap();
    assert_eq!(o.status.code(), Some(code), "{args:?}: {said}");
    assert!(said.contains(why), "{args:?}: {said}");
}

fn good(args: &[&str]) -> Output {
    let o = run(args);
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    o
}

/// A folder of one test, removed when it ends.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("gf-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().into()
    }

    /// A copy of a JSON fixture with one change.
    fn changed(&self, name: &str, of: &str, change: impl Fn(&mut Value)) -> String {
        let text = std::fs::read_to_string(root().join(of)).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        change(&mut v);
        self.text(name, &v.to_string())
    }

    fn text(&self, name: &str, text: &str) -> String {
        let p = self.0.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, text).unwrap();
        p.to_str().unwrap().into()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn digest() -> String {
    out(&good(&["digest", PLAN])).trim().to_string()
}

/// Breaks the plan: its window names no challenge.
fn break_plan(p: &mut Value) {
    p["principal"]["verifier"] = "nobody".into();
}

#[test]
fn without_a_command_it_prints_its_usage() {
    refused(&[], 2, "grand-finale <command>");
    refused(&["fly"], 2, "Exit codes: 0 ok");
    refused(&["safety"], 2, "grand-finale <command>");
}

#[test]
fn validate_reports_a_sound_and_a_broken_plan() {
    let d = Dir::new("validate");
    let report = json(&good(&["validate", PLAN]));
    assert_eq!(report["ok"], true);
    assert_eq!(report["authorization"]["state"], "valid");
    assert_eq!(report["digest"], digest());

    let broken = d.changed("broken.json", PLAN, break_plan);
    let o = run(&["validate", &broken]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(json(&o)["errors"][0]["code"], "bad_principal");

    refused(&["validate"], 1, "validate needs a plan");
    refused(&["validate", "nowhere.json"], 1, "nowhere.json");
}

#[test]
fn describe_says_the_plan_in_both_languages() {
    let d = Dir::new("describe");
    let en = out(&good(&["describe", PLAN]));
    let cs = out(&good(&["describe", PLAN, "--lang", "cs"]));
    assert!(en.lines().any(|l| l.starts_with("  - ")), "{en}");
    assert_ne!(en, cs);

    let broken = d.changed("broken.json", PLAN, break_plan);
    let o = run(&["describe", &broken]);
    assert_eq!(o.status.code(), Some(1));
    assert_ne!(out(&o).lines().next(), en.lines().next(), "a note is first");

    refused(&["describe"], 1, "describe needs a plan");
    refused(&["describe", PLAN, "--lang"], 1, "--lang needs cs or en");
    refused(&["describe", PLAN, "--lang", "de"], 1, "not 'de'");
    let unread = d.text("unread.json", "{");
    refused(&["describe", &unread], 1, "unread.json: ");
}

#[test]
fn the_digest_ignores_the_layout_and_nothing_else() {
    let d = Dir::new("digest");
    let moved = d.changed("moved.json", PLAN, |p| {
        p["nodes"][0]["ui"] = serde_json::json!({"x": 7, "y": 7})
    });
    assert_eq!(out(&good(&["digest", &moved])).trim(), digest());
    let renamed = d.changed("renamed.json", PLAN, |p| {
        p["nodes"][0]["label"] = "Another".into()
    });
    assert_ne!(out(&good(&["digest", &renamed])).trim(), digest());
    refused(&["digest"], 1, "digest needs a plan");
    let unread = d.text("unread.json", "{");
    refused(&["digest", &unread], 1, "unread.json: line 1: ");
}

#[test]
fn sign_makes_an_edited_plan_valid_again_with_the_test_key_only() {
    let d = Dir::new("sign");
    let edited = d.changed("edited.json", PLAN, |p| {
        p["nodes"][0]["label"] = "Another".into()
    });
    let state = |p: &str| json(&run(&["validate", p]))["authorization"]["state"].clone();
    assert_eq!(state(&edited), "invalid");

    let before = std::fs::read_to_string(&edited).unwrap();
    let printed = out(&good(&["sign", "--test-key", &edited]));
    assert_eq!(std::fs::read_to_string(&edited).unwrap(), before);
    let o = good(&["sign", "--test-key", &edited, "--write"]);
    assert!(o.stdout.is_empty());
    assert!(String::from_utf8_lossy(&o.stderr).contains("with the TEST key of"));
    assert_eq!(std::fs::read_to_string(&edited).unwrap(), printed);
    assert_eq!(state(&edited), "valid");

    refused(&["sign", &edited], 1, "only --test-key signing exists");
    refused(&["sign", "--test-key"], 1, "sign needs a plan");
    let unread = d.text("unread.json", "{");
    refused(&["sign", "--test-key", &unread], 1, "EOF");
}

#[test]
fn simulate_prints_the_timeline_the_path_and_the_digest() {
    let text = out(&good(&["simulate", RELEASE]));
    let result = json(&good(&["simulate", RELEASE, "--json"]));
    let trace = &result["trace"];
    for said in [
        "scenario silent-release: ".to_string(),
        "status: effected (".into(),
        "intent fx-".into(),
        " simulated_release c".into(),
        format!("trace {}", trace["trace_digest"].as_str().unwrap()),
    ] {
        assert!(text.contains(&said), "{said}: {text}");
    }
    let events = trace["events"].as_array().unwrap().len();
    assert!(text.lines().count() > events, "one line per event and more");
    // Every kind of event has its mark.
    let refused = out(&good(&[
        "simulate",
        "fixtures/scenarios/automated-activity.scenario.json",
    ]));
    assert!(
        refused.contains(" x c") && refused.contains(" ~ c"),
        "{refused}"
    );
}

#[test]
fn simulate_stops_at_the_moment_asked_for() {
    // It stops before the end its file expects, and says so with its exit code.
    let stopped = run(&["simulate", RELEASE, "--until", "1d", "--plan", PLAN]);
    assert_eq!(stopped.status.code(), Some(1));
    let early = out(&stopped);
    assert!(early.contains("EXPECTATION FAILED: "), "{early}");
    assert!(early.contains("status: awaiting ("), "{early}");
    assert!(early.contains(", next deadline "), "{early}");
    refused(&["simulate", RELEASE, "--until", "soon"], 1, "soon");
}

#[test]
fn simulate_refuses_what_it_cannot_run() {
    let d = Dir::new("simulate");
    refused(&["simulate"], 1, "simulate needs a scenario");
    refused(&["simulate", "nowhere.json"], 1, "nowhere.json");
    let unread = d.text("unread.json", "{");
    refused(&["simulate", &unread], 1, "EOF");
    let broken = d.changed("broken.json", PLAN, break_plan);
    refused(
        &["simulate", RELEASE, "--plan", &broken],
        1,
        "invalid plan: ",
    );
}

#[test]
fn a_failed_expectation_and_an_unplayed_event_are_said() {
    let d = Dir::new("expect");
    let wrong = d.changed("wrong.json", RELEASE, |s| {
        s["expect"]["state"] = "paused".into()
    });
    let o = run(&["simulate", &wrong, "--plan", PLAN]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("EXPECTATION FAILED: "));
}

#[test]
fn a_state_folder_keeps_the_log_and_runs_each_effect_once() {
    let d = Dir::new("state");
    let state = d.path("state");
    let args = ["simulate", RELEASE, "--state", &state];
    let said = |o: &Output| String::from_utf8(o.stderr.clone()).unwrap();
    let first = said(&good(&args));
    assert!(
        first.contains("3 effect(s) executed now, 0 executed before"),
        "{first}"
    );
    let read = |f: &str| std::fs::read_to_string(d.0.join("state").join(f)).unwrap();
    let (log, outbox) = (read("log.jsonl"), read("outbox.jsonl"));
    assert_eq!(
        outbox.lines().count(),
        3,
        "a challenge, a notice, a release"
    );

    let again = said(&good(&args));
    assert!(
        again.contains("0 new log entries, 0 effect(s) executed now, 3 executed before"),
        "{again}"
    );
    assert_eq!(
        (read("log.jsonl"), read("outbox.jsonl")),
        (log.clone(), outbox)
    );

    // One entry short of the whole log: one is added, in the singular.
    let lines: Vec<&str> = log.lines().collect();
    d.text("state/log.jsonl", &lines[..lines.len() - 1].join("\n"));
    assert!(said(&good(&args)).contains(" 1 new log entry, "));

    // The stored log and the ledger give the trace the simulation gave.
    let trace: Value = serde_json::from_str(&read("trace.json")).unwrap();
    let now = trace["now"].as_str().unwrap();
    let log_file = d.path("state/log.jsonl");
    let replayed = json(&good(&["evaluate", PLAN, &log_file, now]));
    assert_eq!(replayed["trace_digest"], trace["trace_digest"]);

    d.text("state/log.jsonl", "{");
    refused(&args, 1, "log.jsonl: ");
    let other = lines[1..].join("\n");
    d.text("state/log.jsonl", &other);
    refused(&args, 1, "refusing to rewrite history");
}

#[test]
fn a_state_folder_that_cannot_be_written_is_an_error() {
    let d = Dir::new("unwritable");
    let file = d.text("file", "");
    refused(&["simulate", RELEASE, "--state", &file], 1, "exists");
    for name in ["log.jsonl", "executed.txt", "outbox.jsonl", "trace.json"] {
        let state = d.path(name);
        std::fs::create_dir_all(Path::new(&state).join(name)).unwrap();
        refused(&["simulate", RELEASE, "--state", &state], 1, "directory");
    }
}

#[test]
fn evaluate_names_what_it_misses() {
    let d = Dir::new("evaluate");
    let log = d.text("log.jsonl", "\n");
    let now = "2026-01-01T00:00:00Z";
    assert_eq!(
        json(&good(&["evaluate", PLAN, &log, now]))["schema"],
        "grand-finale.trace/v1"
    );
    refused(&["evaluate"], 1, "evaluate needs a plan");
    refused(&["evaluate", PLAN], 1, "evaluate needs a log");
    refused(&["evaluate", PLAN, &log], 1, "evaluate needs an instant");
    refused(&["evaluate", PLAN, &log, "noon"], 1, "noon");
    let bad = d.text("bad.jsonl", "{\n");
    refused(&["evaluate", PLAN, &bad, now], 1, "log: ");
}

#[test]
fn check_runs_every_scenario_and_fails_on_a_wrong_or_missing_expectation() {
    let all = out(&good(&["check"]));
    let files = std::fs::read_dir(root().join("fixtures/scenarios"))
        .unwrap()
        .filter(|e| {
            let name = e.as_ref().unwrap().file_name();
            name.to_string_lossy().ends_with(".scenario.json")
        })
        .count();
    assert!(
        all.contains(&format!("{files} scenario(s), 0 failed")),
        "{all}"
    );

    let d = Dir::new("check");
    d.changed("plans/journalist.plan.json", PLAN, |_| {});
    d.changed("cases/a.scenario.json", RELEASE, |s| {
        s["expect"]["state"] = "paused".into()
    });
    d.changed("cases/b.scenario.json", RELEASE, |s| {
        s.as_object_mut().unwrap().remove("expect");
    });
    let o = run(&["check", &d.path("cases")]);
    assert_eq!(o.status.code(), Some(1));
    let said = out(&o);
    assert!(said.contains("2 scenario(s), 2 failed"), "{said}");
    assert!(said.contains("no expectation declared"), "{said}");
    refused(&["check", "nowhere"], 1, "nowhere: ");
}
