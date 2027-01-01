//! What a rule accepts and what it refuses, each an engine run, and the function and the test that
//! enforce it (`registry/rules.toml`: `function`, `test`, `accepts`, `refuses`; I0173).
//!
//! An example is a fixture scenario, with at most a small change, run by the engine the way
//! `exceptions.rs` runs an exception ([`super::exceptions::run_changed`]). The page shows the trace
//! event the engine wrote for it, never a typed sentence. The generator refuses:
//!
//! - an implemented or verified rule without `function` and `test` (named at any status, both are
//!   checked and linked);
//! - a `function` that is not a `fn` of the rule's source;
//! - a `test` that is not a `#[test]` of one of the rule's tests;
//! - a rule that is not proposed but lacks an accepted or a refused example;
//! - a proposed rule with an example, since its page offers no run;
//! - an example whose run never reaches the engine rule it names, or whose scenario no use case
//!   plays;
//! - a pair of examples neither of which reaches one of the rule's own engine rules.

use super::exceptions::{run_changed, Change, Policy};
use super::{steps, Ctx, Event, Lang, Plan, Rule, Trace};
use gf_model::plan::{EffectClass, NodeSpec};
use gf_model::time::{format_span, parse_instant};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The status of a rule the engine does not run yet: its page says so and shows no run.
pub const PROPOSED: &str = "proposed";

/// Whether a rule's status claims the engine enforces it, so its function and test must be named.
fn enforced(status: &str) -> bool {
    matches!(status, "implemented" | "verified")
}

/// One example: a fixture scenario, the change made to it and the engine rule its run must reach.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub scenario: String,
    /// The engine rule id whose trace event the page shows.
    pub rule: String,
    /// The trace event's kind, where one rule id is both accepted and refused (a policy's answer).
    pub kind: Option<String>,
    #[serde(default)]
    without: Vec<Map<String, Value>>,
    #[serde(default)]
    with: Vec<Value>,
    until: Option<String>,
    policy: Option<Policy>,
    /// The plan without the principal's signature.
    #[serde(default)]
    unsigned: bool,
}

impl Example {
    fn changed(&self) -> bool {
        !self.without.is_empty()
            || !self.with.is_empty()
            || self.until.is_some()
            || self.policy.is_some()
            || self.unsigned
    }
}

/// The page's words, from `registry/rules.toml` (`[words.cs]`, `[words.en]`).
pub type Words = Lang<BTreeMap<String, String>>;

/// An example after its run: what the page and the browser need.
pub struct Ran {
    verdict: &'static str,
    example: Example,
    /// Index of the trace event the example names.
    event: usize,
    /// How the run ended, in the words a case's end is told in (`case_end_*`).
    end: String,
    out: gf_engine::sim::SimResult,
    plan: Value,
    scenario: Value,
}

/// A function or a test found in its file: the path and the 1-based line of its `fn`.
#[derive(Clone)]
pub struct Found {
    path: String,
    name: String,
    line: usize,
}

/// Everything this module derives for one rule. It is derived again where it is used (a page in
/// each language, the data file) rather than kept on the context: a run takes milliseconds, and
/// the context stays the one every module builds.
#[derive(Default)]
pub struct Derived {
    function: Option<Found>,
    test: Option<Found>,
    ran: Vec<Ran>,
}

/// Whether a line of Rust source declares a function, the way [`locate`] reads one.
pub fn is_fn(line: &str) -> bool {
    let rest = line.trim_start();
    let rest = rest.strip_prefix("pub ").unwrap_or(rest);
    let rest = rest.strip_prefix("pub(crate) ").unwrap_or(rest);
    rest.starts_with("fn ")
}

/// The 1-based line of `fn <name>` in `text`, and for a test, only one that `#[test]` marks and
/// no `#[ignore]` keeps from running: CI never runs an ignored test, so it proves nothing.
pub fn locate(text: &str, name: &str, test: bool) -> Option<usize> {
    let lines: Vec<&str> = text.lines().collect();
    lines.iter().enumerate().find_map(|(i, l)| {
        let rest = l.trim_start();
        let rest = rest.strip_prefix("pub ").unwrap_or(rest);
        let rest = rest.strip_prefix("pub(crate) ").unwrap_or(rest);
        let after = rest.strip_prefix("fn ")?.strip_prefix(name)?;
        if !after.starts_with('(') && !after.starts_with('<') {
            return None;
        }
        // A test's attributes and doc comments stand right above its `fn`.
        let above: Vec<&str> = lines[..i]
            .iter()
            .rev()
            .map(|l| l.trim())
            .take_while(|l| l.starts_with("#[") || l.starts_with("///"))
            .collect();
        let runs = above.contains(&"#[test]") && !above.iter().any(|l| l.starts_with("#[ignore"));
        (!test || runs).then_some(i + 1)
    })
}

/// Run every rule's examples and find its function and test before any page shows them, and
/// report what the generator refuses.
pub fn check(ctx: &mut Ctx) {
    let reg = ctx.reg;
    for r in &reg.rules {
        let (_, problems) = derive(ctx, r);
        for p in problems {
            ctx.problem(format!("registry/rules.toml: rule '{}': {p}", r.id));
        }
    }
}

fn derive(ctx: &Ctx, r: &Rule) -> (Derived, Vec<String>) {
    let mut d = Derived::default();
    let mut problems = Vec::new();
    let read = |p: &str| std::fs::read_to_string(ctx.root.join(p)).unwrap_or_default();
    // Named at any status, a function and a test are found and linked; from `implemented` on they
    // must be named.
    match &r.function {
        None if enforced(&r.status) => problems.push(format!(
            "status '{}' needs `function`, the fn of {} that enforces it",
            r.status, r.source
        )),
        None => {}
        Some(f) => match locate(&read(&r.source), f, false) {
            Some(line) => {
                d.function = Some(Found {
                    path: r.source.clone(),
                    name: f.clone(),
                    line,
                })
            }
            None => problems.push(format!("function '{f}' is not a fn of {}", r.source)),
        },
    }
    match r.test.as_deref().map(|t| t.split_once("::")) {
        None if enforced(&r.status) => problems.push(format!(
            "status '{}' needs `test`, a #[test] that exercises it, as <file>::<fn>",
            r.status
        )),
        None => {}
        Some(None) => problems.push("`test` is not <file>::<fn>".into()),
        Some(Some((path, name))) if !r.tests.iter().any(|t| t == path) => problems.push(format!(
            "test {path}::{name}: {path} is not one of its `tests`"
        )),
        Some(Some((path, name))) => match locate(&read(path), name, true) {
            Some(line) => {
                d.test = Some(Found {
                    path: path.into(),
                    name: name.into(),
                    line,
                })
            }
            None => problems.push(format!(
                "test '{name}' is not a #[test] fn of {path} that CI runs"
            )),
        },
    }
    let pair = [("accepts", &r.accepts), ("refuses", &r.refuses)];
    if r.status == PROPOSED {
        for (verdict, e) in pair {
            if e.is_some() {
                problems.push(format!(
                    "a proposed rule offers no example run, and `{verdict}` names one"
                ));
            }
        }
        return (d, problems);
    }
    for (verdict, e) in pair {
        let Some(e) = e else {
            problems.push(format!(
                "`{verdict}` is missing: a rule the engine runs shows both"
            ));
            continue;
        };
        if !ctx.reg.use_cases.iter().any(|u| u.scenario == e.scenario) {
            problems.push(format!(
                "`{verdict}`: no use case plays scenario '{}', so no simulation shows it",
                e.scenario
            ));
            continue;
        }
        match ran(ctx, verdict, e) {
            Ok(x) => d.ran.push(x),
            Err(p) => problems.push(format!("`{verdict}` on {}: {p}", e.scenario)),
        }
    }
    let own = |x: &Ran| super::topics::covers(&r.engine_rules, &x.out.trace.events[x.event].rule);
    if d.ran.len() == 2 && !d.ran.iter().any(own) {
        problems.push(format!(
            "neither example reaches one of its own engine rules {:?}",
            r.engine_rules
        ));
    }
    (d, problems)
}

fn ran(ctx: &Ctx, verdict: &'static str, e: &Example) -> Result<Ran, String> {
    let change = Change {
        without: &e.without,
        with: &e.with,
        until: e.until.as_deref(),
        coordinators: None,
        policy: e.policy.as_ref(),
        unsigned: e.unsigned,
        expect: None,
    };
    let c = run_changed(ctx.root, &e.scenario, &change)?;
    let event = c
        .out
        .trace
        .events
        .iter()
        .position(|x| x.rule == e.rule && e.kind.as_ref().is_none_or(|k| &x.kind == k))
        .ok_or_else(|| {
            let mut seen: Vec<String> = c.out.trace.events.iter().map(|x| x.rule.clone()).collect();
            seen.dedup();
            format!(
                "the engine never writes '{}'{}; it wrote {}",
                e.rule,
                e.kind
                    .as_ref()
                    .map(|k| format!(" as {k}"))
                    .unwrap_or_default(),
                seen.join(", ")
            )
        })?;
    // How the run ended, told as a case's end is: a plan that only notifies people is notified,
    // not effected (`super::worded`).
    let plan: Plan = serde_json::from_value(c.plan.clone()).map_err(|e| e.to_string())?;
    let mut end = super::cases::ending(&c.out.trace);
    if end.is_empty() {
        end = c.out.trace.status.state.clone();
    }
    let told = plan.nodes.iter().all(|n| match &n.spec {
        NodeSpec::Action { effect, .. } => effect.class() == EffectClass::SafetyNotice,
        _ => true,
    });
    if end == "effected" && told {
        end = "notified".into();
    }
    Ok(Ran {
        verdict,
        example: e.clone(),
        event,
        end,
        out: c.out,
        plan: c.plan,
        scenario: c.scenario,
    })
}

/// Words of one language, each refused when missing so no page shows a key.
fn word<'a>(words: &'a Words, lang: &str, key: &str) -> &'a str {
    words.get(lang).get(key).map(String::as_str).unwrap_or("")
}

/// The keys every language must define (rule project.bilingual-parity).
pub fn word_problems(words: &Words) -> Vec<String> {
    let mut out = Vec::new();
    for (a, b) in [("cs", "en"), ("en", "cs")] {
        for k in words.get(a).keys() {
            if !words.get(b).contains_key(k) {
                out.push(format!(
                    "registry/rules.toml: words.{a}.{k} has no words.{b}.{k}"
                ));
            }
        }
    }
    out
}

/// One scenario event in the reader's words: its cycle and time where it has them (a `without`
/// filter may name neither), what happens, and the fields that make it what it is.
fn said(words: &Words, lang: &str, ev: &Value) -> String {
    let act = ev["do"].as_str().unwrap_or_default();
    let what = match word(words, lang, &format!("act_{act}")) {
        "" => act.to_string(),
        w => w.to_string(),
    };
    let mut head = Vec::new();
    if let Some(c) = ev.get("cycle") {
        head.push(format!("{} {c}", word(words, lang, "cycle")));
    }
    if let Some(a) = ev["after"].as_str() {
        head.push(format!("+{a}"));
    }
    head.push(what);
    let fields: Vec<String> = ev
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| !matches!(k.as_str(), "cycle" | "after" | "do"))
        .map(|(k, v)| match v {
            Value::String(s) => format!("{k}: {s}"),
            v => format!("{k}: {v}"),
        })
        .collect();
    let head = head.join(" · ");
    if fields.is_empty() {
        head
    } else {
        format!("{head} ({})", fields.join(", "))
    }
}

/// When an event happened: its own cycle and how far into that cycle. An event outside a cycle (a
/// plan nobody signed never opens one) has no such time, and the page shows none.
fn when(t: &Trace, ev: &Event) -> Option<(u32, String)> {
    let c = t.cycles.iter().find(|c| Some(c.cycle) == ev.cycle)?;
    let at = parse_instant(&ev.at).ok()? - parse_instant(&c.opened_at).ok()?;
    Some((c.cycle, format!("+{}", format_span(at))))
}

fn link(ctx: &Ctx, f: &Found) -> Value {
    json!({"path": f.path, "name": f.name, "line": f.line,
           "url": format!("{}#L{}", ctx.gh(&f.path), f.line)})
}

/// The data file the rule page's engine control fetches when the reader first runs it.
pub fn data_path(rule: &str) -> String {
    format!("sim/rule/{rule}.json")
}

/// The page's part: the enforcing function and test, and each example with its run.
pub fn extend(ctx: &mut Ctx, r: &Rule, lang: &str, extra: &mut Map<String, Value>) {
    let reg = ctx.reg;
    let words = &reg.rule_words;
    let w: BTreeMap<&String, &String> = words.get(lang).iter().collect();
    extra.insert("words".into(), json!(w));
    extra.insert("proposed".into(), json!(r.status == PROPOSED));
    let (d, _) = derive(ctx, r);
    // Whichever is named is shown: a rule below `implemented` may name only its function.
    let enforced: Map<String, Value> = [("function", &d.function), ("test", &d.test)]
        .into_iter()
        .filter_map(|(k, f)| Some((k.to_string(), link(ctx, f.as_ref()?))))
        .collect();
    if !enforced.is_empty() {
        extra.insert("enforced".into(), Value::Object(enforced));
    }
    let mut examples = Vec::new();
    for (n, x) in d.ran.into_iter().enumerate() {
        let (verdict, e, end) = (x.verdict, x.example, x.end);
        let t = &x.out.trace;
        let ev = &t.events[x.event];
        // A cycle still open when the run stops is waiting; every other result keeps its name.
        let cycles: Vec<String> = t
            .cycles
            .iter()
            .map(|c| match c.result.as_str() {
                "pending" => "awaiting",
                result => result,
            })
            .map(|result| reg.ui(lang, &format!("state_short_{result}")))
            .collect();
        let (cycle, offset) = when(t, ev).unzip();
        let events: Vec<Value> = x.scenario["events"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, v)| json!({"n": i, "text": said(words, lang, v)}))
            .collect();
        let u = reg
            .use_cases
            .iter()
            .find(|u| u.scenario == e.scenario)
            .expect("checked");
        let case = ctx.link_use_case(&u.id, lang);
        // The step of the use case's own simulation where the engine wrote this event: only an
        // unchanged run is that simulation.
        let step = (!e.changed())
            .then(|| {
                steps(ctx, &e.scenario, lang)
                    .into_iter()
                    .find(|s| s["engine_rule"] == json!(ev.rule) && s["kind"] == json!(ev.kind))
                    .map(|s| s["n"].clone())
            })
            .flatten();
        let mut changes: Vec<String> = Vec::new();
        for g in &e.without {
            changes.push(format!(
                "{}: {}",
                word(words, lang, "left_out"),
                said(words, lang, &Value::Object(g.clone()))
            ));
        }
        for g in &e.with {
            changes.push(format!(
                "{}: {}",
                word(words, lang, "added"),
                said(words, lang, g)
            ));
        }
        if let Some(p) = &e.policy {
            changes.push(format!(
                "{}: {}",
                word(words, lang, "policy_replaced"),
                p.id
            ));
        }
        if e.unsigned {
            changes.push(word(words, lang, "unsigned").into());
        }
        // One rule id that both accepts and refuses has one label, and it tells the acceptance.
        // The words name the other kind (`kind_violation`).
        let label = match word(words, lang, &format!("kind_{}", ev.kind)) {
            "" => reg.label(&ev.rule, lang).unwrap_or_else(|| ev.rule.clone()),
            w => w.to_string(),
        };
        examples.push(json!({
            "n": n,
            "verdict": verdict,
            "verdict_label": word(words, lang, verdict),
            "label": label,
            "scenario": e.scenario,
            "use_case": case,
            "step": step,
            "changes": changes,
            "event": {"kind": ev.kind, "rule": ev.rule, "detail": ev.detail,
                      "cycle": cycle, "offset": offset},
            "end": end,
            "end_label": reg.ui(lang, &format!("case_end_{end}")),
            "cycles": cycles,
            "events": events,
        }));
    }
    if !examples.is_empty() {
        extra.insert("examples".into(), json!(examples));
        // The reader's own run can end in any way, so the page carries the words for all of them.
        let ends: BTreeMap<&str, String> = super::ENDINGS
            .iter()
            .map(|end| (*end, reg.ui(lang, &format!("case_end_{end}"))))
            .collect();
        extra.insert("ends".into(), json!(ends));
        extra.insert("examples_data".into(), json!(data_path(&r.id)));
    }
}

/// Each example's run as its box's detail reads it (I0451, `rule_detail.rs`): the trace the engine
/// wrote for it, in the order of the page's examples.
pub fn traces(ctx: &Ctx, r: &Rule) -> Vec<Trace> {
    derive(ctx, r)
        .0
        .ran
        .into_iter()
        .map(|x| x.out.trace)
        .collect()
}

/// The data each rule page's engine control runs: per example the plan and the scenario the
/// engine was given, and what it reached at build time.
pub fn data(ctx: &Ctx, r: &Rule) -> Option<Value> {
    let (d, _) = derive(ctx, r);
    if d.ran.is_empty() {
        return None;
    }
    let examples: Vec<Value> = d
        .ran
        .iter()
        .map(|x| {
            let ev = &x.out.trace.events[x.event];
            json!({
                "verdict": x.verdict,
                "plan": x.plan,
                "scenario": x.scenario,
                "expect": {"trace_digest": x.out.trace.trace_digest, "state": x.out.trace.status.state,
                           "rule": ev.rule, "kind": ev.kind},
            })
        })
        .collect();
    Some(json!({
        "schema": "grand-finale.rule-examples/v1",
        "rule": r.id,
        "engine_rules": r.engine_rules,
        "examples": examples,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// A rule of the test's own, with `extra` in its table.
    fn rule(extra: &str) -> Rule {
        let text = |l: &str| {
            format!("{l} = {{ title = \"t\", description = \"d\", trigger = \"t\", conditions = \"c\", authority = \"a\", deadline = \"d\", result = \"r\", exceptions = \"e\" }}\n")
        };
        let base = format!(
            "id = \"x\"\nslug_cs = \"x\"\nslug_en = \"x\"\nengine_rules = [\"evidence.accepted.deliberate_confirmation\"]\nsource = \"crates/gf-engine/src/eval.rs\"\ntests = [\"crates/gf-engine/tests/semantics.rs\"]\nadr = \"0007\"\n{}{}",
            text("cs"),
            text("en")
        );
        toml::from_str(&format!("{base}{extra}")).unwrap()
    }

    /// The problems `derive` finds in one rule, against the real registry and engine.
    fn problems_of(extra: &str) -> (usize, Vec<String>) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let reg = super::super::Registry::load(root).unwrap();
        let ctx = Ctx {
            reg: &reg,
            root,
            sims: BTreeMap::new(),
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let r = rule(extra);
        let (d, p) = derive(&ctx, &r);
        (d.ran.len(), p)
    }

    const ACCEPTS: &str = "accepts = { scenario = \"timely-confirmation\", rule = \"evidence.accepted.deliberate_confirmation\" }\n";
    const REFUSES: &str =
        "refuses = { scenario = \"forged-and-replayed\", rule = \"evidence.rejected.bad_code\" }\n";
    const ENFORCED: &str = "function = \"check_response\"\ntest = \"crates/gf-engine/tests/semantics.rs::no_release_without_the_full_path\"\n";

    #[test]
    fn an_implemented_rule_with_its_function_test_and_both_runs_passes() {
        let (ran, p) = problems_of(&format!(
            "status = \"implemented\"\n{ENFORCED}{ACCEPTS}{REFUSES}"
        ));
        assert_eq!((ran, p), (2, Vec::<String>::new()));
    }

    #[test]
    fn a_proposed_rule_offers_no_run() {
        assert_eq!(problems_of("status = \"proposed\"\n"), (0, Vec::new()));
        let (ran, p) = problems_of(&format!("status = \"proposed\"\n{ACCEPTS}"));
        assert_eq!(ran, 0);
        assert!(
            p[0].contains("a proposed rule offers no example run"),
            "{p:?}"
        );
    }

    /// What the page of a proposed rule is built from; `tests/e2e/rule-examples.spec.mjs` renders
    /// a page with exactly these parts missing.
    #[test]
    fn a_proposed_rule_writes_its_notice_and_nothing_to_run() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let reg = super::super::Registry::load(root).unwrap();
        let mut ctx = Ctx {
            reg: &reg,
            root,
            sims: BTreeMap::new(),
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let r = rule("status = \"proposed\"\n");
        for lang in ["cs", "en"] {
            let mut extra = Map::new();
            extend(&mut ctx, &r, lang, &mut extra);
            assert_eq!(extra["proposed"], json!(true));
            assert_ne!(extra["words"]["proposed"], json!(""));
            assert_eq!(extra.len(), 2, "{:?}", extra.keys());
        }
        assert!(data(&ctx, &r).is_none());
    }

    #[test]
    fn an_implemented_rule_without_or_with_a_wrong_function_or_test_is_refused() {
        let (_, p) = problems_of(&format!("status = \"implemented\"\n{ACCEPTS}{REFUSES}"));
        assert!(
            p[0].contains("needs `function`") && p[1].contains("needs `test`"),
            "{p:?}"
        );
        let (_, p) = problems_of(&format!(
            "status = \"verified\"\nfunction = \"no_such_fn\"\ntest = \"crates/gf-engine/tests/semantics.rs::scenario\"\n{ACCEPTS}{REFUSES}"
        ));
        assert!(p[0].contains("'no_such_fn' is not a fn of"), "{p:?}");
        assert!(p[1].contains("'scenario' is not a #[test] fn"), "{p:?}");
        let (_, p) = problems_of(&format!(
            "status = \"implemented\"\nfunction = \"check_response\"\ntest = \"crates/gf-engine/tests/class_a.rs::x\"\n{ACCEPTS}{REFUSES}"
        ));
        assert!(p[0].contains("is not one of its `tests`"), "{p:?}");
        let (_, p) = problems_of(&format!(
            "status = \"implemented\"\nfunction = \"check_response\"\ntest = \"no_separator\"\n{ACCEPTS}{REFUSES}"
        ));
        assert!(p[0].contains("is not <file>::<fn>"), "{p:?}");
    }

    #[test]
    fn a_missing_unplayed_or_unreached_example_is_refused() {
        let (ran, p) = problems_of(&format!("status = \"simulated\"\n{ACCEPTS}"));
        assert_eq!(ran, 1);
        assert!(p[0].contains("`refuses` is missing"), "{p:?}");
        let (_, p) = problems_of(&format!(
            "status = \"simulated\"\n{ACCEPTS}refuses = {{ scenario = \"silent-release\", rule = \"quorum.met\" }}\n"
        ));
        assert!(
            p[0].contains("no use case plays scenario 'silent-release'"),
            "{p:?}"
        );
        let (_, p) = problems_of(&format!(
            "status = \"simulated\"\n{ACCEPTS}refuses = {{ scenario = \"timely-confirmation\", rule = \"quorum.met\" }}\n"
        ));
        assert!(
            p[0].contains("the engine never writes 'quorum.met'"),
            "{p:?}"
        );
        // A change that never happens proves nothing (exceptions::run_changed).
        let (_, p) = problems_of(&format!(
            "status = \"simulated\"\n{ACCEPTS}refuses = {{ scenario = \"timely-confirmation\", rule = \"window.confirmed\", without = [{{ do = \"sos\" }}] }}\n"
        ));
        assert!(p[0].contains("matches no event"), "{p:?}");
    }

    #[test]
    fn a_pair_that_never_reaches_the_rules_own_engine_rules_is_refused() {
        let (ran, p) = problems_of(&format!(
            "status = \"simulated\"\naccepts = {{ scenario = \"timely-confirmation\", rule = \"window.confirmed\" }}\n{REFUSES}"
        ));
        assert_eq!(ran, 2);
        assert!(
            p[0].contains("neither example reaches one of its own engine rules"),
            "{p:?}"
        );
    }

    /// Each example of a rule with the time its page shows.
    fn times(rule: &str) -> Vec<(String, Option<(u32, String)>)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let reg = super::super::Registry::load(root).unwrap();
        let r = reg.rules.iter().find(|r| r.id == rule).unwrap();
        let ctx = Ctx {
            reg: &reg,
            root,
            sims: BTreeMap::new(),
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let (d, p) = derive(&ctx, r);
        assert_eq!(p, Vec::<String>::new());
        let time = |x: &Ran| when(&x.out.trace, &x.out.trace.events[x.event]);
        d.ran
            .iter()
            .map(|x| (x.example.rule.clone(), time(x)))
            .collect()
    }

    #[test]
    fn an_event_is_timed_in_its_own_cycle_and_one_outside_a_cycle_is_not_timed() {
        // The forged reply comes two days into the second cycle, not sixteen days into the first.
        let t = times("deliberate-confirmation");
        assert_eq!(t[1].0, "evidence.rejected.bad_code");
        assert_eq!(t[1].1, Some((1, "+2d".to_string())));
        // A plan without its signature never opens a cycle.
        let t = times("authorized-revision");
        assert_eq!(t[1], ("plan.unauthorized".to_string(), None));
    }

    const SRC: &str = "/// Doc.\npub fn enforce(x: u8) {}\nfn other() {}\n\n#[test]\nfn proves_it() {}\n\nfn helper() {}\n#[test]\n#[ignore]\nfn later<T>() {}\n";

    #[test]
    fn a_function_and_a_test_are_found_on_their_line() {
        assert_eq!(locate(SRC, "enforce", false), Some(2));
        assert_eq!(locate(SRC, "proves_it", true), Some(6));
    }

    #[test]
    fn a_missing_function_a_prefix_and_an_unmarked_test_are_not_found() {
        assert_eq!(locate(SRC, "absent", false), None);
        assert_eq!(locate(SRC, "enf", false), None);
        // `helper` is a fn, but no #[test] marks it.
        assert_eq!(locate(SRC, "helper", false), Some(8));
        assert_eq!(locate(SRC, "helper", true), None);
        // `later` is a #[test] that #[ignore] keeps from running: a fn, but no proof, with a
        // reason or without one.
        assert_eq!(locate(SRC, "later", false), Some(11));
        assert_eq!(locate(SRC, "later", true), None);
        let why = SRC.replace("#[ignore]", "#[ignore = \"slow\"]");
        assert_eq!(locate(&why, "later", true), None);
    }

    fn words() -> Words {
        Words {
            cs: BTreeMap::from([
                ("cycle".into(), "cyklus".into()),
                ("act_attest".into(), "svědectví přítele".into()),
            ]),
            en: BTreeMap::from([
                ("cycle".into(), "cycle".into()),
                ("act_attest".into(), "a friend's attestation".into()),
            ]),
        }
    }

    #[test]
    fn an_event_is_said_with_what_it_has() {
        let full = json!({"cycle": 0, "after": "8d", "do": "attest", "friend": "friend.ana", "observation": "contact"});
        assert_eq!(
            said(&words(), "cs", &full),
            "cyklus 0 · +8d · svědectví přítele (friend: friend.ana, observation: contact)"
        );
        // A `without` filter names only what it matches; an act with no words keeps its own name.
        assert_eq!(
            said(&words(), "en", &json!({"do": "attest"})),
            "a friend's attestation"
        );
        assert_eq!(
            said(&words(), "en", &json!({"do": "sos", "after": "1d"})),
            "+1d · sos"
        );
    }

    #[test]
    fn words_missing_in_one_language_are_refused() {
        let words = Words {
            cs: BTreeMap::from([("a".to_string(), "A".to_string()), ("b".into(), "B".into())]),
            en: BTreeMap::from([("a".to_string(), "A".to_string())]),
        };
        assert_eq!(
            word_problems(&words),
            ["registry/rules.toml: words.cs.b has no words.en.b"]
        );
    }

    #[test]
    fn a_plan_that_only_tells_people_ends_notified() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let reg = super::super::Registry::load(root).unwrap();
        let ctx = Ctx {
            reg: &reg,
            root,
            sims: BTreeMap::new(),
            problems: Vec::new(),
            paths: BTreeMap::new(),
        };
        let told =
            toml::from_str("scenario = \"evening-walk-missed\"\nrule = \"schedule.due\"").unwrap();
        assert_eq!(ran(&ctx, "accepts", &told).unwrap().end, "notified");
    }
}
