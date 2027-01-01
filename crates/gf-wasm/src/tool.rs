//! One call of a public tool, for every interface (ADR 0028): the browser, the MCP server and the
//! command line all ask [`answer`], through [`crate::call`]. It finds the tool in the registry this
//! crate carries (`tools.json`, written by `cargo xtask gen`), checks the arguments, and runs the
//! tool's handler ([`gf_tools`]) or the one operation that answers it. What a surface was served or
//! forgot to check changes none of it. The engine reads no file: it names those a tool needs.

use crate::operation;
use gf_model::validate::Report;
use gf_tools::{Context, End};
use regex_lite::Regex;
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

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
        "array" => v.is_array(),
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
        "title" | "description" | "default" => Ok(None),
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

/// The tools this engine was built with: what each takes, what it may ask and who answers it.
pub fn registry() -> &'static Value {
    static TOOLS: OnceLock<Value> = OnceLock::new();
    let read = || serde_json::from_str(include_str!("tools.json")).expect("generated JSON");
    TOOLS.get_or_init(read)
}

/// JSON has one kind of number: `2.0` is the whole number 2, as a browser reads it, and `1e16` is
/// 10000000000000000. A whole number no contract field can hold stays a float.
fn whole(value: &mut Value) {
    match value {
        Value::Number(n) => {
            let exact = n.as_f64().filter(|f| n.is_f64() && f.fract() == 0.0);
            // Every float below 2^63 in size is an i64, exactly.
            if let Some(f) = exact.filter(|f| f.abs() < 9_223_372_036_854_775_808.0) {
                *value = (f as i64).into();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(whole),
        Value::Object(fields) => fields.values_mut().for_each(whole),
        _ => {}
    }
}

/// An operation asked for on a tool's behalf, and what the engine said. Both must allow it: the
/// engine's table offers it to tools, and the tool declares it.
fn ask(tool: &Value, op: &str, mut request: Value) -> Result<Result<Value, String>, End> {
    let name = tool["name"].as_str().unwrap_or_default();
    let declared = tool["engine"]
        .as_array()
        .is_some_and(|all| all.iter().any(|o| o == op));
    let Some(operation) = operation(op).filter(|o| declared && o.public()) else {
        let why = format!("{name} may not ask the engine to '{op}'");
        return Err(End::Defect(why));
    };
    request["op"] = op.into();
    Ok((operation.run)(&request))
}

/// How a call ended, when not with a result.
fn ended(code: &str, message: String) -> Value {
    json!({"error": {"code": code, "message": message}})
}

/// One call of a tool of `registry`: `{"result"}`, `{"need": [paths]}` or `{"error"}` with a code of
/// [`ERRORS`]. An `Err` is a request that cannot be read.
pub fn answer(registry: &Value, req: &Value) -> Result<Value, String> {
    let name = req["name"].as_str().ok_or("missing name")?;
    let lang = req["lang"].as_str().ok_or("missing lang")?;
    let mut args = req.get("args").cloned().ok_or("missing args")?;
    let mut all = registry["tools"].as_array().into_iter().flatten();
    let Some(tool) = all.find(|t| t["name"] == name) else {
        return Ok(ended("unknown_tool", format!("there is no tool '{name}'")));
    };
    whole(&mut args);
    match problems(&tool["input"], &args) {
        Err(why) => return Ok(ended("defect", why)),
        Ok(all) if !all.is_empty() => return Ok(ended("input_invalid", all.join("; "))),
        Ok(_) => {}
    }
    // A handler writes its requests itself, so one the engine refuses is the handler's fault. Where
    // the operation is the answer, the request is the caller's own.
    let asked = |op: &str, request: Value| ask(tool, op, request)?.map_err(End::Defect);
    let said = if let Some(op) = tool["answer"].as_str() {
        if operation(op).is_some_and(|o| o.words) {
            let path = format!("gen/words.{lang}.json");
            let Some(words) = req["files"].get(&path) else {
                return Ok(json!({"need": [path]}));
            };
            args["words"] = words.clone();
        }
        ask(tool, op, args).and_then(|said| said.map_err(End::Refused))
    } else if let (Some(run), Value::Object(mut args)) = (gf_tools::handler(name), args) {
        // What the caller left out and the schema gives a value.
        for (k, s) in tool["input"]["properties"]
            .as_object()
            .into_iter()
            .flatten()
        {
            if let Some(v) = s.get("default") {
                args.entry(k).or_insert_with(|| v.clone());
            }
        }
        let mut files = req["files"].clone();
        whole(&mut files);
        let none = Map::new();
        let files = files.as_object().unwrap_or(&none);
        run(
            &args,
            &Context {
                lang,
                files,
                ask: &asked,
            },
        )
    } else {
        Err(End::Defect(format!("{name} has no handler")))
    };
    Ok(match said {
        Ok(result) => json!({"result": result}),
        Err(End::Need(paths)) => json!({"need": paths}),
        Err(End::Refused(why)) => ended("refused", why),
        Err(End::Defect(why)) => ended("defect", why),
    })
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

    /// What a call ended with: its code and its words.
    fn said(registry: &Value, name: &str, args: Value) -> (String, String) {
        let req = json!({"name": name, "lang": "en", "args": args, "files": {}});
        let e = answer(registry, &req).unwrap()["error"].take();
        let text = |k: &str| e[k].as_str().unwrap_or_default().to_string();
        (text("code"), text("message"))
    }

    /// The registry with one tool changed.
    fn forged(name: &str, field: &str, value: Value) -> Value {
        let mut all = registry().clone();
        let mut tools = all["tools"].as_array_mut().unwrap().iter_mut();
        tools.find(|t| t["name"] == name).unwrap()[field] = value;
        all
    }

    /// Every way a call ends without an answer, each with the code the registry declares.
    #[test]
    fn a_fault_of_the_call_is_told_apart_from_a_fault_of_the_tool() {
        let all = registry();
        let (code, why) = said(all, "nothing", json!({}));
        assert_eq!(
            (code.as_str(), why.as_str()),
            ("unknown_tool", "there is no tool 'nothing'")
        );
        let (code, why) = said(all, "validate_plan", json!({"plan": 1, "more": 2}));
        assert_eq!(code, "input_invalid");
        assert_eq!(
            why,
            "there is no parameter more; plan must be object or string"
        );
        let refused = said(all, "describe_connector", json!({"connector": "nothing"}));
        assert_eq!(refused.0, "refused");
        // A document the engine cannot read is the caller's, not a fault of the tool.
        let (code, why) = said(all, "check_session", json!({"session": {"id": 1}}));
        assert_eq!(code, "refused");
        assert!(why.starts_with("session: "), "{why}");
        let odd = forged(
            "describe_api",
            "input",
            json!({"properties": {"a": {"format": "uri"}}}),
        );
        let (code, why) = said(&odd, "describe_api", json!({"a": 1}));
        assert_eq!(
            (code.as_str(), why.as_str()),
            ("defect", "unknown schema keyword 'format'")
        );
        let odd = forged("describe_api", "name", "describe_nothing".into());
        let (code, why) = said(&odd, "describe_nothing", json!({}));
        assert_eq!(
            (code.as_str(), why.as_str()),
            ("defect", "describe_nothing has no handler")
        );
        for missing in ["name", "lang", "args"] {
            let mut req = json!({"name": "describe_api", "lang": "en", "args": {}});
            req.as_object_mut().unwrap().remove(missing);
            let why = answer(all, &req).unwrap_err();
            assert_eq!(why, format!("missing {missing}"));
        }
    }

    /// Whatever a registry declares, a tool reaches no operation the engine keeps from tools, as
    /// its answer or from its handler, and none it does not declare itself.
    #[test]
    fn a_tool_reaches_only_what_it_declares_and_the_engine_offers() {
        let plan = json!({"plan": "{}"});
        for o in crate::OPERATIONS.iter().filter(|o| !o.public()) {
            assert_eq!(said(registry(), o.name, json!({})).0, "unknown_tool");
            let mut odd = forged("validate_plan", "answer", o.name.into());
            let mut tools = odd["tools"].as_array_mut().unwrap().iter_mut();
            tools.find(|t| t["name"] == "validate_plan").unwrap()["engine"] = json!([o.name]);
            let (code, why) = said(&odd, "validate_plan", plan.clone());
            assert_eq!(code, "defect");
            assert_eq!(
                why,
                format!("validate_plan may not ask the engine to '{}'", o.name)
            );
            let mut smuggled = plan.clone();
            smuggled["op"] = o.name.into();
            let (code, why) = said(registry(), "validate_plan", smuggled);
            assert_eq!(
                (code.as_str(), why.as_str()),
                ("input_invalid", "there is no parameter op")
            );
        }
        let mute = forged("describe_connector", "engine", json!([]));
        let (code, why) = said(&mute, "describe_connector", json!({"connector": "a"}));
        assert_eq!(code, "defect");
        assert!(
            why.contains("may not ask the engine to 'connectors'"),
            "{why}"
        );
    }

    /// Every tool of this engine is answered by its handler or by an operation, its schema can be
    /// judged, and what its first call needs is a file a surface may read.
    #[test]
    fn every_tool_of_the_registry_can_be_called() {
        let tools = registry()["tools"].as_array().unwrap();
        for t in tools {
            let name = t["name"].as_str().unwrap();
            assert!(
                t["answer"].is_string() != gf_tools::handler(name).is_some(),
                "{name}"
            );
            assert_ne!(
                said(registry(), name, json!({"zz": 0})).0,
                "defect",
                "{name}"
            );
        }
        let needs = |req: Value| answer(registry(), &req).unwrap();
        let req = json!({"name": "search_site", "lang": "cs", "args": {"query": "plan"}});
        assert_eq!(needs(req)["need"], json!(["api/v1/cs/index.json"]));
        // The default of the schema is the limit, and a file's 2.0 is 2.
        let many: Vec<Value> = (0..60)
            .map(|i| json!({"title": "plan", "id": i, "n": 2.0}))
            .collect();
        let files = json!({"api/v1/cs/index.json": {"items": many}});
        let req =
            json!({"name": "search_site", "lang": "cs", "args": {"query": "plan"}, "files": files});
        let found = needs(req)["result"].take();
        assert_eq!(
            (&found["count"], found["items"].as_array().unwrap().len()),
            (&json!(60), 20)
        );
        assert_eq!(
            found["items"][0].to_string(),
            r#"{"id":0,"n":2,"title":"plan"}"#
        );
    }

    /// The plan in words and as a graph take the site's words, in the caller's language, from the
    /// published file: the caller cannot give their own.
    #[test]
    fn a_plan_is_told_in_the_words_of_the_site() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let plan = read("fixtures/plans/journalist.plan.json");
        let ask = |name: &str, lang: &str, plan: &str, files: Value| {
            let req = json!({"name": name, "lang": lang, "args": {"plan": plan}, "files": files});
            answer(registry(), &req).unwrap()
        };
        for (lang, title) in [
            ("cs", "Co tvůj plán udělá"),
            ("en", "What your plan will do"),
        ] {
            let path = format!("gen/words.{lang}.json");
            let words: Value = serde_json::from_str(&read(&format!("site/static/{path}"))).unwrap();
            assert_eq!(words["say_h"], title);
            let files = json!({path.clone(): words});
            for name in ["describe_plan", "draw_plan"] {
                assert_eq!(
                    ask(name, lang, &plan, json!({})),
                    json!({"need": [path]}),
                    "{name}"
                );
                let said = ask(name, lang, &plan, files.clone());
                assert!(said["result"]["schema"].is_string(), "{name}: {said}");
                let bad = ask(name, lang, "nonsense", files.clone());
                assert_eq!(bad["error"]["code"], "refused", "{name}: {bad}");
            }
            let graph = ask("draw_plan", lang, &plan, files);
            let first = &graph["result"]["nodes"][0]["kind_name"];
            assert_eq!(*first, words["nodename_schedule"]);
        }
        let own = json!({"plan": "{}", "words": {}});
        let (code, why) = said(registry(), "describe_plan", own);
        assert_eq!(code, "input_invalid", "{why}");
    }

    #[test]
    fn a_whole_number_written_with_a_point_is_that_number() {
        let mut v: Value = serde_json::from_str(
            r#"{"a": [2.0, -3.0, 1.5, 1e16, 1e19, 7], "b": {"c": 1e2, "d": "2.0"}}"#,
        )
        .unwrap();
        whole(&mut v);
        let said = r#"{"a":[2,-3,1.5,10000000000000000,1e+19,7],"b":{"c":100,"d":"2.0"}}"#;
        assert_eq!(v.to_string(), said);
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
