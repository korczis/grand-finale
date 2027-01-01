//! What a public tool does before and instead of a handler of its own: the check of its arguments
//! and the answers the engine shapes. One implementation for every interface (ADR 0028): the
//! browser, the MCP server and the command line all ask here, through [`crate::call`].

use gf_model::validate::Report;
use regex_lite::Regex;
use serde_json::{json, Map, Value};

/// How a call can end without an answer, the same words on every interface. The registry declares
/// each with its text and its exit code (`registry/capabilities.toml`), and the generator refuses
/// a registry that names others.
pub const ERRORS: [&str; 6] = [
    "unknown_tool",
    "not_offered",
    "input_invalid",
    "refused",
    "data_unavailable",
    "defect",
];

/// Whether `v` is of the JSON Schema type `ty`. A whole number written with a point is an integer,
/// as JSON Schema says and as a browser reads it.
fn is(ty: &str, v: &Value) -> Result<bool, String> {
    Ok(match ty {
        "object" => v.is_object(),
        "string" => v.is_string(),
        "integer" => {
            v.is_i64()
                || v.is_u64()
                || v.as_f64()
                    .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
        }
        _ => return Err(format!("unknown schema type '{ty}'")),
    })
}

/// A schema value as the reader sees it: a string without its quotes.
fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

/// What one keyword says against a value, or nothing.
fn verdict(rule: &str, wanted: &Value, v: &Value) -> Result<Option<String>, String> {
    let length = v.as_str().map(|s| s.chars().count() as f64);
    let limit = wanted.as_f64().unwrap_or_default();
    let unless = |holds: bool, why: String| Ok((!holds).then_some(why));
    match rule {
        "type" => {
            let types: Vec<&str> = match wanted {
                Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
                one => one.as_str().into_iter().collect(),
            };
            let mut fits = false;
            for ty in &types {
                fits |= is(ty, v)?;
            }
            unless(fits, format!("must be {}", types.join(" or ")))
        }
        "enum" => {
            let all = wanted.as_array().map(Vec::as_slice).unwrap_or_default();
            let names: Vec<String> = all.iter().map(plain).collect();
            unless(
                all.contains(v),
                format!("must be one of: {}", names.join(", ")),
            )
        }
        "pattern" => {
            let pattern = plain(wanted);
            let re = Regex::new(&pattern).map_err(|e| format!("pattern {pattern}: {e}"))?;
            let fits = v.as_str().is_none_or(|s| re.is_match(s));
            unless(fits, format!("must match {pattern}"))
        }
        "minLength" => unless(
            length.is_none_or(|n| n >= limit),
            format!("must have at least {wanted} characters"),
        ),
        "maxLength" => unless(
            length.is_none_or(|n| n <= limit),
            format!("must have at most {wanted} characters"),
        ),
        "minimum" => unless(
            v.as_f64().is_none_or(|n| n >= limit),
            format!("must be at least {wanted}"),
        ),
        "maximum" => unless(
            v.as_f64().is_none_or(|n| n <= limit),
            format!("must be at most {wanted}"),
        ),
        "title" | "description" => Ok(None),
        _ => Err(format!("unknown schema keyword '{rule}'")),
    }
}

/// What is wrong with a tool's arguments: the part of JSON Schema the registry can write. The
/// type is judged first, and each argument is told its first fault only. A keyword it does not know
/// is an error, never a check left out.
pub fn problems(schema: &Value, args: &Value) -> Result<Vec<String>, String> {
    let Some(args) = args.as_object() else {
        return Ok(vec!["the arguments must be an object".into()]);
    };
    let properties = schema["properties"].as_object();
    let required = schema["required"].as_array().into_iter().flatten();
    let mut out: Vec<String> = required
        .filter_map(Value::as_str)
        .filter(|name| !args.contains_key(*name))
        .map(|name| format!("{name} is required"))
        .collect();
    for (name, value) in args {
        let Some(rules) = properties
            .and_then(|p| p.get(name))
            .and_then(Value::as_object)
        else {
            out.push(format!("there is no parameter {name}"));
            continue;
        };
        let ordered = rules.get_key_value("type").into_iter();
        for (rule, wanted) in ordered.chain(rules.iter().filter(|(k, _)| *k != "type")) {
            if let Some(why) = verdict(rule, wanted, value)? {
                out.push(format!("{name} {why}"));
                break;
            }
        }
    }
    Ok(out)
}

/// A question for AlgoGlyph's own server, which a client that has it connected can ask and compare.
/// Nothing is called from here.
fn question(tool: &str, arguments: Value) -> Value {
    json!({"tool": tool, "arguments": arguments})
}

/// The answer of `validate_plan` from the validator's report: its findings, how soon each effect can
/// come, and invariant S1 as a count of routes by the flags they pass.
pub fn plan_answer(report: &Report) -> Value {
    let r = serde_json::to_value(report).expect("a report is JSON");
    let issues = |list: &Value| -> Vec<Value> {
        let all = list.as_array().into_iter().flatten();
        all.map(|i| json!({"code": i["code"], "path": i["path"], "message": i["message"]}))
            .collect()
    };
    let inferred = &r["inferred"];
    let soonest = inferred["soonest"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let mut s: Map<String, Value> = s.as_object().cloned().unwrap_or_default();
            let ask = json!({
                "input": {"kind": "graph", "graph": {"edges": inferred["waits"]}},
                "params": {"start": s["route"][0]["node"], "target": s["action"]},
            });
            s.insert(
                "second_opinion".into(),
                question("algoglyph_graph_dijkstra", ask),
            );
            Value::Object(s)
        });
    let routes = &inferred["routes"];
    let steps = routes["steps"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let effects = routes["effects"].as_array().into_iter().flatten().map(|e| {
        let vertex = steps.iter().position(|s| *s == e["action"]);
        json!({"action": e["action"], "vertex": vertex, "may_pass": e["may_pass"]})
    });
    let ask =
        json!({"edges": routes["edges"], "source": routes["source"], "vertices": steps.len()});
    let safety = json!({
        "effects": effects.collect::<Vec<_>>(),
        "second_opinion": question("algoglyph_dag-path-labels", ask),
    });
    json!({
        "ok": r["ok"],
        "digest": r["digest"],
        "authorization": r["authorization"]["state"],
        "errors": issues(&r["errors"]),
        "warnings": issues(&r["warnings"]),
        "soonest": soonest.collect::<Vec<_>>(),
        "routes": if routes.is_null() { Value::Null } else { safety },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each fault is told in one sentence, every keyword the registry can write is judged at its
    /// limit and past it, and a character is a character, not a byte.
    #[test]
    fn an_argument_is_judged_at_its_limit_and_past_it() {
        let schema = json!({"required": ["a"], "properties": {
            "a": {"type": ["object", "string"], "title": "A", "maxLength": 3},
            "n": {"type": "integer", "description": "N", "minimum": 1, "maximum": 5},
            "k": {"type": "string", "enum": ["x", "y"]},
            "p": {"type": "string", "pattern": "^([0-9]{1,2}[dh]){1,2}$", "minLength": 3},
        }});
        let said = |args: Value| problems(&schema, &args).unwrap().join("; ");
        for good in [
            json!({"a": {}}),
            json!({"a": "ěšč"}),
            json!({"a": "", "n": 1}),
            json!({"a": "", "n": 5.0}),
            json!({"a": "", "k": "y"}),
            json!({"a": "", "p": "1d2h"}),
        ] {
            assert_eq!(said(good.clone()), "", "{good}");
        }
        for (bad, why) in [
            (json!([]), "the arguments must be an object"),
            (json!({}), "a is required"),
            (json!({"a": 1}), "a must be object or string"),
            (json!({"a": "abcd"}), "a must have at most 3 characters"),
            (json!({"a": "", "n": 0}), "n must be at least 1"),
            (json!({"a": "", "n": 6}), "n must be at most 5"),
            (json!({"a": "", "n": 1.5}), "n must be integer"),
            (json!({"a": "", "n": "1"}), "n must be integer"),
            (json!({"a": "", "k": "z"}), "k must be one of: x, y"),
            (
                json!({"a": "", "p": "1d"}),
                "p must have at least 3 characters",
            ),
            (
                json!({"a": "", "p": "1 d"}),
                "p must match ^([0-9]{1,2}[dh]){1,2}$",
            ),
            (json!({"a": "", "z": 1}), "there is no parameter z"),
            (json!({"n": 0}), "a is required; n must be at least 1"),
        ] {
            assert_eq!(said(bad.clone()), why, "{bad}");
        }
    }

    /// A schema this check cannot judge is an error, never a check left out.
    #[test]
    fn a_schema_it_cannot_judge_is_an_error() {
        for (rule, why) in [
            (json!({"format": "uri"}), "unknown schema keyword 'format'"),
            (json!({"type": "date"}), "unknown schema type 'date'"),
            (json!({"pattern": "("}), "pattern (: "),
        ] {
            let schema = json!({"required": [], "properties": {"a": rule}});
            let said = problems(&schema, &json!({"a": "x"})).unwrap_err();
            assert!(said.starts_with(why), "{said}");
        }
    }
}
