//! The answers of the public tools that read the site's published files (ADR 0028): one
//! implementation, asked by the browser, the MCP server and the command line alike.
//!
//! A handler is a pure function of its arguments and of a [`Context`], its only door: it names the
//! published files it needs and the operations of the engine it asks for. This crate depends on no
//! other crate of the workspace, so a handler cannot reach a key, a signature or an operation the
//! door does not open. A file that is not at hand is named in [`End::Need`]; the surface reads it
//! and asks again.

use serde_json::{Map, Value};

mod catalog;
mod connectors;
mod simulation;

/// The paths a tool may ask a surface to read: the API and its description, the recorded runs,
/// their explanations, the example bindings and the site's words. Every surface holds to it before it reads.
pub const READABLE: &str = r"^(?:(?:api/v1/(?:cs|en)|sim|gen/cases|gen/bindings)/[a-z0-9/.-]+|api/v1/openapi|gen/words\.(?:cs|en))\.json$";

/// How many times a surface reads files for one call: an entry is read after its list says it is
/// there, and nothing needs more.
pub const ROUNDS: usize = 2;

/// Whether a tool may ask for this file.
pub fn readable(path: &str) -> bool {
    let allowed = regex_lite::Regex::new(READABLE).expect("a pattern of this file");
    allowed.is_match(path) && !path.contains("..")
}

/// Why a handler stopped without an answer.
#[derive(Debug, PartialEq)]
pub enum End {
    /// It needs these files first.
    Need(Vec<String>),
    /// The arguments are sound and what they ask for cannot be had.
    Refused(String),
    /// The tool, its data or the engine is at fault, never the caller.
    Defect(String),
}

/// What a handler answers, or why it does not.
pub type Answer = Result<Value, End>;

/// A question to the engine: an operation and its request.
pub type Ask<'a> = &'a dyn Fn(&str, Value) -> Answer;

/// Everything a handler reaches.
pub struct Context<'a> {
    /// The language of the caller's registry.
    pub lang: &'a str,
    /// The files read so far, by path.
    pub files: &'a Map<String, Value>,
    /// The engine, which refuses an operation the tool does not declare.
    pub ask: Ask<'a>,
}

impl Context<'_> {
    /// These files, or the whole list of those still to be read.
    fn read<const N: usize>(&self, paths: [String; N]) -> Result<[&Value; N], End> {
        let missing = paths.iter().filter(|p| !self.files.contains_key(*p));
        let missing: Vec<String> = missing.cloned().collect();
        if missing.is_empty() {
            Ok(paths.each_ref().map(|p| &self.files[p]))
        } else {
            Err(End::Need(missing))
        }
    }
}

/// One tool's answer: its arguments were checked against its schema and its defaults are in them.
pub type Handler = fn(&Map<String, Value>, &Context) -> Answer;

/// Every handler by its tool's name. The generator refuses a tool without its handler and a
/// handler without its tool (CAP019, CAP020).
pub const HANDLERS: &[(&str, Handler)] = &[
    ("list_entities", catalog::list_entities),
    ("get_entity", catalog::get_entity),
    ("search_site", catalog::search_site),
    ("describe_api", catalog::describe_api),
    ("list_connectors", connectors::list_connectors),
    ("describe_connector", connectors::describe_connector),
    ("simulate_scenario", simulation::simulate_scenario),
    ("explain_run", simulation::explain_run),
];

/// The handler of a tool.
pub fn handler(name: &str) -> Option<Handler> {
    HANDLERS.iter().find(|(n, _)| *n == name).map(|(_, h)| *h)
}

/// A text argument, or nothing when it was left out.
fn text<'a>(args: &'a Map<String, Value>, name: &str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// The language asked for, or the caller's own.
fn lang<'a>(args: &'a Map<String, Value>, ctx: &'a Context) -> &'a str {
    Some(text(args, "lang"))
        .filter(|l| !l.is_empty())
        .unwrap_or(ctx.lang)
}

/// The members of a list; one that is none is a fault of the published file.
fn list<'a>(doc: &'a Value, name: &str) -> Result<&'a Vec<Value>, End> {
    let why = || End::Defect(format!("a published file has no list '{name}'"));
    doc[name].as_array().ok_or_else(why)
}

/// The members `from` has, under the names `to`; one it lacks is left out.
fn picked(from: &Value, names: &[(&str, &str)]) -> Map<String, Value> {
    let has = names.iter().filter_map(|(to, name)| {
        let v = from.get(*name)?;
        Some((to.to_string(), v.clone()))
    });
    has.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An engine that knows two connectors and plays one run.
    fn engine(op: &str, request: Value) -> Answer {
        match op {
            "connectors" => Ok(json!({"schema": "s", "total": 2, "connectors": [
                {"id": "mail", "aliases": ["posta"], "direction": "inbound", "state": "built"},
                {"id": "post", "aliases": [], "direction": "outbound", "state": "pending"}]})),
            "connector" => Ok(json!({"id": request["id"], "limits": {}})),
            _ if request["until"] == "9d" => Err(End::Defect("too far".into())),
            _ => Ok(
                json!({"trace": {"plan": "p", "plan_digest": "d", "trace_digest": "t",
                "now": "n", "status": {"state": "idle", "reason": "r"},
                "cycles": [{"cycle": 0, "result": "confirmed", "more": 1}],
                "intents": [{"at": "a", "cycle": 0, "kind": "k", "reason": "r", "more": 1}]}}),
            ),
        }
    }

    fn files() -> Map<String, Value> {
        let entry = |id: &str, title: &str| {
            json!({"kind": "rules", "id": id, "title": title, "description": "Popis",
                   "url": format!("https://x/{id}/")})
        };
        let index = json!({"count": 2, "items": [entry("cas", "Čas"), entry("klid", "Klid času")]});
        let connectors = json!({"items": [
            {"id": "mail", "title": "Mail", "url": "https://x/mail/"},
            {"id": "post", "title": "Post", "url": "https://x/post/"}]});
        let step = json!({"n": 1, "at": "a", "label": "l", "rule": {"path": "cas/"}});
        let docs = json!({
            "api/v1/cs/rules/index.json": index, "api/v1/cs/index.json": index,
            "api/v1/cs/rules/cas.json": {"id": "cas"}, "api/v1/openapi.json": {"openapi": "3.1.0"},
            "api/v1/cs/connectors/index.json": connectors,
            "gen/bindings/mail.json": {"plan": "p"},
            "api/v1/cs/scenarios/index.json": {"items": [{"id": "run", "url": "https://x/run/"}]},
            "sim/run.json": {"plan": {}, "scenario": {}, "expect": {"trace_digest": "t"}},
            "sim/other.json": {"plan": {}, "scenario": {}, "expect": {"trace_digest": "u"}},
            "gen/cases/run.cs.json": {"title": "T", "end_label": "E", "decided": step,
                "steps": [step, {"n": 2, "at": "b", "label": "m", "then": "x"}]},
            "gen/cases/other.cs.json": {},
        });
        docs.as_object().unwrap().clone()
    }

    /// The answer as a surface gets it: it reads what is asked for, at most [`ROUNDS`] times.
    fn told(name: &str, args: Value) -> Answer {
        let (all, mut read) = (files(), Map::new());
        for round in 0.. {
            let ctx = Context {
                lang: "cs",
                files: &read,
                ask: &engine,
            };
            let said = handler(name).unwrap()(args.as_object().unwrap(), &ctx);
            let Err(End::Need(paths)) = said else {
                return said;
            };
            assert!(round < ROUNDS, "{name} reads too often");
            for p in paths {
                assert!(readable(&p), "{p}");
                let doc = all.get(&p).cloned().unwrap_or(Value::Null);
                assert!(read.insert(p.clone(), doc).is_none(), "{p} twice");
            }
        }
        unreachable!()
    }

    fn refused(name: &str, args: Value, why: &str) {
        let said = told(name, args).unwrap_err();
        assert!(
            matches!(&said, End::Refused(m) if m.contains(why)),
            "{said:?}"
        );
    }

    #[test]
    fn the_catalogue_is_listed_read_and_searched() {
        let all = told("list_entities", json!({"kind": "rules"})).unwrap();
        assert_eq!((&all["count"], &all["lang"]), (&json!(2), &json!("cs")));
        let one = told(
            "get_entity",
            json!({"kind": "rules", "id": "cas", "lang": "cs"}),
        );
        assert_eq!(one.unwrap(), json!({"id": "cas"}));
        refused(
            "get_entity",
            json!({"kind": "rules", "id": "nic"}),
            "no 'nic' among rules",
        );
        assert_eq!(told("describe_api", json!({})).unwrap()["openapi"], "3.1.0");
        // Neither case nor accents matter, however the accent is written, and a title comes first.
        for query in ["cas", "ČAS", "C\u{30c}as", "\u{feff}čas"] {
            let found = told("search_site", json!({"query": query, "limit": 20})).unwrap();
            assert_eq!(found["count"], 2, "{query}");
            assert_eq!(found["query"], query);
        }
        let found = told("search_site", json!({"query": "popis klid", "limit": 1})).unwrap();
        assert_eq!(
            (&found["count"], &found["items"][0]["id"]),
            (&json!(1), &json!("klid"))
        );
        let found = told("search_site", json!({"query": "popis", "limit": 1})).unwrap();
        assert_eq!(
            (&found["count"], found["items"].as_array().unwrap().len()),
            (&json!(2), 1)
        );
        let none = told(
            "search_site",
            json!({"query": "popis", "kind": "terms", "limit": 5}),
        );
        assert_eq!(none.unwrap()["count"], 0);
    }

    #[test]
    fn a_connector_is_found_by_its_page_and_a_built_one_has_an_example() {
        let all = told("list_connectors", json!({})).unwrap();
        assert_eq!((&all["count"], &all["total"]), (&json!(2), &json!(2)));
        let some = told(
            "list_connectors",
            json!({"direction": "inbound", "state": "built"}),
        );
        let some = some.unwrap();
        assert_eq!(some["connectors"][0]["title"], "Mail");
        assert_eq!(some["count"], 1);
        let mail = told("describe_connector", json!({"connector": "posta"})).unwrap();
        assert_eq!(
            (&mail["id"], &mail["example"]["plan"]),
            (&json!("mail"), &json!("p"))
        );
        let post = told("describe_connector", json!({"connector": "post"})).unwrap();
        assert_eq!(
            (&post["url"], &post["example"]),
            (&json!("https://x/post/"), &Value::Null)
        );
        refused(
            "describe_connector",
            json!({"connector": "nic"}),
            "no connector 'nic'",
        );
    }

    #[test]
    fn a_run_is_played_and_explained_only_as_it_was_published() {
        let run = told("simulate_scenario", json!({"scenario": "run"})).unwrap();
        assert_eq!(
            (&run["as_published"], &run["url"]),
            (&json!(true), &json!("https://x/run/"))
        );
        assert_eq!(run["cycles"], json!([{"cycle": 0, "result": "confirmed"}]));
        assert_eq!(run["simulated_effects"][0].as_object().unwrap().len(), 4);
        let cut = told(
            "simulate_scenario",
            json!({"scenario": "run", "until": "1d"}),
        )
        .unwrap();
        assert_eq!(cut["as_published"], Value::Null);
        let far = told(
            "simulate_scenario",
            json!({"scenario": "run", "until": "9d"}),
        );
        assert_eq!(far.unwrap_err(), End::Defect("too far".into()));
        let said = told("explain_run", json!({"scenario": "run"})).unwrap();
        assert_eq!(
            said["decided"]["rule"],
            json!({"title": "Čas", "url": "https://x/cas/"})
        );
        let second = json!({"n": 2, "at": "b", "what": "m", "then": "x"});
        assert_eq!(said["steps"][1], second);
        refused(
            "explain_run",
            json!({"scenario": "other"}),
            "differs from the explained one (t)",
        );
    }

    /// A published file of another shape is a defect, never a panic or an empty answer.
    #[test]
    fn a_file_of_another_shape_is_a_defect() {
        let said = told("list_entities", json!({"kind": "terms"}));
        assert!(matches!(said, Err(End::Defect(_))), "{said:?}");
    }

    #[test]
    fn a_path_outside_the_published_data_is_not_readable() {
        for good in [
            "api/v1/openapi.json",
            "sim/a.json",
            "api/v1/cs/rules/index.json",
            "gen/words.en.json",
        ] {
            assert!(readable(good), "{good}");
        }
        for bad in [
            "api/v1/cs/../../x.json",
            "wasm/x.json",
            "sim/Key.json",
            "gen/words.de.json",
            "gen/nav/search.en.json",
            "/sim/a.json",
        ] {
            assert!(!readable(bad), "{bad}");
        }
        assert!(handler("nothing").is_none());
    }
}
