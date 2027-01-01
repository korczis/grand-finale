//! The simulation module's answers: the published scenarios, replayed by the engine from the
//! published plan and evidence, so every effect in an answer is simulated.

use crate::{lang, list, picked, text, Answer, Context, End};
use serde_json::{json, Map, Value};

/// A published run replayed by the engine, up to `until` when it is given, and whether the replay
/// is the run that was published.
fn play(run: &Value, until: &str, ctx: &Context) -> Result<(Value, bool), End> {
    let mut request = json!({"plan": run["plan"], "scenario": run["scenario"]});
    if !until.is_empty() {
        request["until"] = until.into();
    }
    let trace = (ctx.ask)("simulate", request)?["trace"].take();
    let same = trace["trace_digest"] == run["expect"]["trace_digest"];
    Ok((trace, same))
}

/// The address of the scenario's page.
fn page(index: &Value, id: &str) -> Result<Value, End> {
    let shown = list(index, "items")?.iter().find(|i| i["id"] == id);
    Ok(shown.map_or(Value::Null, |i| i["url"].clone()))
}

fn scenarios(lang: &str) -> String {
    format!("api/v1/{lang}/scenarios/index.json")
}

pub fn simulate_scenario(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let (id, until) = (text(args, "scenario"), text(args, "until"));
    let [run, index] = ctx.read([format!("sim/{id}.json"), scenarios(lang(args, ctx))])?;
    let (trace, same) = play(run, until, ctx)?;
    let of = |name: &str, fields: &[&str]| -> Result<Vec<Value>, End> {
        let names: Vec<(&str, &str)> = fields.iter().map(|f| (*f, *f)).collect();
        let all = list(&trace, name)?.iter();
        Ok(all.map(|v| Value::Object(picked(v, &names))).collect())
    };
    Ok(json!({
        "scenario": id,
        "plan": trace["plan"],
        "plan_digest": trace["plan_digest"],
        "trace_digest": trace["trace_digest"],
        "as_published": if until.is_empty() { json!(same) } else { Value::Null },
        "now": trace["now"],
        "state": trace["status"]["state"],
        "reason": trace["status"]["reason"],
        "cycles": of("cycles", &["cycle", "result"])?,
        "simulated_effects": of("intents", &["at", "cycle", "kind", "reason"])?,
        "url": page(index, id)?,
    }))
}

/// One step of a run in words, with the rule it applies and that rule's page.
fn step(s: &Value, rules: &[Value]) -> Value {
    let mut out = picked(
        s,
        &[
            ("n", "n"),
            ("at", "at"),
            ("offset", "offset"),
            ("what", "label"),
            ("where", "node_name"),
            ("then", "then"),
            ("who_can_step_in", "intervene"),
            ("engine_rule", "engine_rule"),
        ],
    );
    let of_rule = |path: &str| {
        let end = format!("/{path}");
        let mut all = rules.iter();
        all.find(|r| r["url"].as_str().is_some_and(|u| u.ends_with(&end)))
    };
    if let Some(rule) = s["rule"]["path"].as_str().and_then(of_rule) {
        let about = picked(rule, &[("title", "title"), ("url", "url")]);
        out.insert("rule".into(), about.into());
    }
    out.into()
}

pub fn explain_run(args: &Map<String, Value>, ctx: &Context) -> Answer {
    let (id, lang) = (text(args, "scenario"), lang(args, ctx));
    let [run, told, index, rules] = ctx.read([
        format!("sim/{id}.json"),
        format!("gen/cases/{id}.{lang}.json"),
        scenarios(lang),
        format!("api/v1/{lang}/rules/index.json"),
    ])?;
    let (trace, same) = play(run, "", ctx)?;
    if !same {
        let digest = trace["trace_digest"].as_str().unwrap_or_default();
        return Err(End::Refused(format!(
            "the run of {id} differs from the explained one ({digest}), so its explanation does not apply"
        )));
    }
    let rules = list(rules, "items")?;
    let steps = list(told, "steps")?.iter().map(|s| step(s, rules));
    Ok(json!({
        "scenario": id,
        "title": told["title"],
        "end": told["end_label"],
        "trace_digest": trace["trace_digest"],
        "decided": step(&told["decided"], rules),
        "steps": steps.collect::<Vec<_>>(),
        "url": page(index, id)?,
    }))
}
