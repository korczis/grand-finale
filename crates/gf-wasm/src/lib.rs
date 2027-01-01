//! The browser entry point: `gf_call(json) -> json` over a raw C ABI (the AlgoGlyph pattern: no
//! wasm-bindgen, no generated glue). The same [`call`] runs natively in tests, so the browser and
//! the CLI share one evaluator and one set of fixtures.
//!
//! ABI v1: `gf_alloc(len) -> ptr`, write UTF-8 JSON there, `gf_call(ptr, len) -> u64` returns
//! `(out_ptr << 32) | out_len`; read the response, then `gf_free(out_ptr, out_len)` and
//! `gf_free(ptr, len)`.
//!
//! Requests: `{"op": "version"}`, `{"op": "validate", "plan": {...}}`,
//! `{"op": "sign_test", "plan": {...}}`, `{"op": "simulate", "plan": {...}, "scenario": {...},
//! "until"?: "20d"}`, `{"op": "project", "plan": {...}, "words": {...}}` (the plan's graph,
//! worded with the site strings the caller hands over), `{"op": "describe", "plan": {...}, "words":
//! {...}}` (the plan in plain sentences, with the same strings), `{"op": "statement", "plan": {...},
//! "evidence"?: {...}}` (who signs that evidence, or the plan itself, and the exact text they
//! sign; the engine never sees their key), `{"op": "evaluate", "plan": {...}, "log": [...],
//! "now": "..."}` (the trace of a given log, as `grand-finale evaluate`), `{"op": "registry"}`, `{"op": "test_public_key", "verifier": "id"}`.
//!
//! A connector tried in the reader's browser (ADR 0027): `{"op": "trial_open", "id", "plan",
//! "channel", "random", "now"}` gives the trial's own plan, its challenge and the code an answer
//! carries (with a `"public_key"`, the plan that key's owner has to authorize and what their signed
//! answer travels in); `{"op": "notice_open", "id", "plan", "message", "random", "now"}` the message a
//! sending connector words, and `{"op": "notice_judge", "sent", "answer"}` whether it came back whole;
//! `{"op": "file_open", "id", "plan", "random", "now"}` the file a publishing connector makes; `{"op": "trial_judge", "id", "plan", "channel", "answer", "now"}` the verdict on it.
//!
//! Safety Sessions (ADR 0015), the same Rust semantics the CLI runs, never re-implemented in
//! JavaScript:
//!
//! - `{"op": "safety_validate", "session": {...}}`: `{"ok", "digest", "problems"}`;
//! - `{"op": "safety_sign_test", "session": {...}, "by": "id"}`: the session approved by `by`
//!   with its public test key, for the editor and the simulator only;
//! - `{"op": "safety_simulate", "session": {...}, "scenario": {...}}`: one case replayed, the same
//!   JSON as `grand-finale safety simulate --json`: `{"trace", "trace_digest", "moments", "failures"}`;
//! - `{"op": "geo_sign_test", "observation": {...}}`: an observation signed with its observer's
//!   test key, for synthetic tracks;
//! - `{"op": "geo_evaluate", "session": {...}, "entries": [...], "now": "..."}`: the geo trace;
//! - `{"op": "geo_to_geojson", "geofences": [...]}`: a GeoJSON FeatureCollection;
//! - `{"op": "geo_from_geojson", "geojson": {...}}`: `{"geofences", "problems"}`.
//!
//! The public tools (ADR 0025, ADR 0028; [`tool`]): `{"op": "tool_answer", "name": "...",
//! "lang": "en", "args": {...}, "files": {...}}` is one call of a tool: its `{"result"}`, the published
//! files it `{"need"}`s first, or its `{"error": {"code", "message"}}`; `{"op": "plan_report", "plan": {...}}` is the answer of the
//! tool `validate_plan`.
//!
//! Every response is `{"ok": true, "result": ...}` or `{"ok": false, "error": "..."}`.
//!
//! [`OPERATIONS`] lists every operation with its class ([`OpClass`]). The dispatcher runs that
//! table and the site's generator reads it, so a public tool can only bind an operation that
//! exists and that reads or simulates; one that signs with a test key never reaches a tool
//! (ADR 0025).

use gf_engine::adapters::REGISTRY;
use gf_engine::eval::evaluate;
use gf_engine::policy::LIMITS;
use gf_engine::sim::{first_of, parse_scenario, run, run_until};
use gf_model::canonical::to_canonical;
use gf_model::crypto::{test_public_key, test_signing_key};
use gf_model::describe::describe;
use gf_model::graph::project;
use gf_model::plan::ResponseProof;
use gf_model::safety::fence::{check_fences, Geofence};
use gf_model::safety::geojson::{fences_from_geojson, fences_to_geojson};
use gf_model::safety::observe::{GeoEntry, GeoObservation};
use gf_model::safety::scenario::{simulate, SafetyScenario};
use gf_model::safety::session::{approve, SafetySession};
use gf_model::safety::track::geo_evaluate;
use gf_model::safety::Problem;
use gf_model::time::{parse_instant, parse_span};
use gf_model::validate::{authorize, parse_and_validate, plan_digest, Report};
use gf_model::{plan_statement, Evidence, LogEntry, Plan, NODE_KINDS};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;

pub mod tool;

pub const ABI_VERSION: u32 = 1;

/// A request field as a contract type, given as JSON or as a JSON string. A macro rather than a
/// generic function, so the crate needs no direct serde dependency.
macro_rules! field {
    ($req:expr, $name:literal, $t:ty) => {{
        let v = $req
            .get($name)
            .ok_or_else(|| format!("missing {}", $name))?;
        let parsed: Result<$t, _> = match v {
            Value::String(s) => serde_json::from_str(s),
            v => serde_json::from_value(v.clone()),
        };
        parsed.map_err(|e| format!("{}: {}", $name, unfit(&e)))?
    }};
}

/// Why a document does not fit its contract, said the same whether it came as text or as an object:
/// only text has lines and columns. A text that is no JSON keeps the place where it breaks.
fn unfit(e: &serde_json::Error) -> String {
    let why = e.to_string();
    match why.rsplit_once(" at line ") {
        Some((said, _)) if e.is_data() => said.into(),
        _ => why,
    }
}

fn problem(p: Problem) -> String {
    format!("{}: {}", p.code, p.message)
}

fn safety_validate(req: &Value) -> Result<Value, String> {
    let s = field!(req, "session", SafetySession);
    let problems = s.validate();
    Ok(json!({"ok": problems.is_empty(), "digest": s.digest(), "problems": problems}))
}

fn safety_sign_test(req: &Value) -> Result<Value, String> {
    let s = field!(req, "session", SafetySession);
    let by = req.get("by").and_then(Value::as_str).ok_or("missing by")?;
    Ok(serde_json::to_value(approve(s, by, &test_signing_key(by))).unwrap())
}

fn safety_simulate(req: &Value) -> Result<Value, String> {
    let s = field!(req, "session", SafetySession);
    let sc = field!(req, "scenario", SafetyScenario);
    Ok(serde_json::to_value(simulate(&s, &sc).map_err(problem)?).unwrap())
}

fn geo_sign_test(req: &Value) -> Result<Value, String> {
    let o = field!(req, "observation", GeoObservation);
    let key = test_signing_key(&o.observer);
    Ok(serde_json::to_value(o.signed(&key)).unwrap())
}

fn geo_evaluate_op(req: &Value) -> Result<Value, String> {
    let s = field!(req, "session", SafetySession);
    let entries = field!(req, "entries", Vec<GeoEntry>);
    let now = req
        .get("now")
        .and_then(Value::as_str)
        .ok_or("missing now")?;
    let trace = geo_evaluate(&s, &entries, now).map_err(problem)?;
    Ok(serde_json::to_value(trace).unwrap())
}

fn geo_to_geojson(req: &Value) -> Result<Value, String> {
    let fences = field!(req, "geofences", Vec<Geofence>);
    Ok(fences_to_geojson(&fences))
}

fn geo_from_geojson(req: &Value) -> Result<Value, String> {
    let geojson = field!(req, "geojson", Value);
    let fences = fences_from_geojson(&geojson).map_err(problem)?;
    let mut problems = Vec::new();
    check_fences(&fences, "geofences", &mut problems);
    Ok(json!({"geofences": fences, "problems": problems}))
}

/// The request's plan, when the engine can read it, with the validator's report either way.
fn report_of(req: &Value) -> Result<(Option<Plan>, Report), String> {
    let text = match req.get("plan") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => return Err("missing plan".into()),
    };
    Ok(parse_and_validate(&text))
}

fn plan_of(req: &Value) -> Result<(Plan, Report), String> {
    match report_of(req)? {
        (Some(p), r) => Ok((p, r)),
        (None, r) => Err(r
            .errors
            .iter()
            .map(|e| format!("{}: {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join("; ")),
    }
}

/// What `say` writes with the words the request carries; a word it lacks is an error, never a gap
/// in a sentence.
fn worded(
    req: &Value,
    say: impl FnOnce(&dyn Fn(&str) -> String) -> Value,
) -> Result<Value, String> {
    let words = req
        .get("words")
        .and_then(Value::as_object)
        .ok_or("missing words")?;
    let missing = RefCell::new(BTreeSet::new());
    let said = say(&|k| match words.get(k).and_then(Value::as_str) {
        Some(w) => w.to_string(),
        None => {
            missing.borrow_mut().insert(k.to_string());
            String::new()
        }
    });
    let missing = missing.into_inner();
    if missing.is_empty() {
        Ok(said)
    } else {
        let keys: Vec<String> = missing.into_iter().collect();
        Err(format!("missing words: {}", keys.join(", ")))
    }
}

fn version(_: &Value) -> Result<Value, String> {
    Ok(json!({"abi": ABI_VERSION, "engine": env!("CARGO_PKG_VERSION")}))
}

fn validate(req: &Value) -> Result<Value, String> {
    // A plan the engine cannot read is a finding too: the report names it.
    let (_, r) = report_of(req)?;
    Ok(serde_json::to_value(r).unwrap())
}

/// The answer of the tool `validate_plan`: the validator's report as the registry promises it.
fn plan_report(req: &Value) -> Result<Value, String> {
    let (_, r) = report_of(req)?;
    Ok(tool::plan_answer(&r))
}

/// One call of a public tool: every surface asks here and nowhere else. An error is a request that
/// cannot be read; how the call ended is in the answer.
fn tool_answer(req: &Value) -> Result<Value, String> {
    tool::answer(tool::registry(), req)
}

fn sign_test(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let key = test_signing_key(&p.principal.verifier);
    Ok(serde_json::to_value(authorize(p, &key)).unwrap())
}

fn simulate_op(req: &Value) -> Result<Value, String> {
    let (p, r) = plan_of(req)?;
    if !r.ok {
        return Err(format!(
            "invalid plan: {}",
            r.errors
                .iter()
                .map(|e| e.code.clone())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let s = match req.get("scenario") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => return Err("missing scenario".into()),
    };
    let s = parse_scenario(&s)?;
    let result = match req.get("until").and_then(Value::as_str) {
        Some(u) => {
            let first = first_of(&p).ok_or("no schedule")?;
            run_until(&p, &s, first + parse_span(u).map_err(|e| e.0)?)
        }
        None => run(&p, &s),
    };
    Ok(serde_json::to_value(result).unwrap())
}

/// Who signs this evidence and what, or why no signature over that text would count: the evaluator
/// takes a reply only from the key that answers on its channel, and a passkey or a commit signs
/// other bytes, which carry the digest of the text.
fn signed(p: &Plan, digest: &str, evidence: &Evidence) -> Result<(String, Value), String> {
    if let Evidence::Response {
        channel, verifier, ..
    } = evidence
    {
        let answers = p.answering(channel);
        if verifier != answers {
            return Err(format!(
                "'{verifier}' does not answer on '{channel}', '{answers}' does"
            ));
        }
        let other = match p.channel(channel).map(|c| c.proof) {
            Some(ResponseProof::Webauthn) => "a passkey",
            Some(ResponseProof::GitCommit) => "a signed commit",
            _ => "",
        };
        if !other.is_empty() {
            return Err(format!(
                "'{channel}' is answered with {other}, which does not sign this text itself"
            ));
        }
    }
    let (signer, st) = evidence
        .statement(p, digest)
        .ok_or("nobody signs this evidence")?;
    match p.verifier(&signer) {
        Some(_) => Ok((signer, st)),
        None => Err(format!("the plan has no verifier '{signer}'")),
    }
}

fn statement(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let digest = plan_digest(&p);
    let (signer, st) = match req.get("evidence") {
        None => (
            p.principal.verifier.clone(),
            plan_statement(&p.id, p.revision, &digest),
        ),
        Some(_) => signed(&p, &digest, &field!(req, "evidence", Evidence))?,
    };
    let text = to_canonical(&st).map_err(|e| format!("statement: {e:?}"))?;
    Ok(json!({"signer": signer, "digest": digest, "text": text}))
}

fn evaluate_op(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let log = field!(req, "log", Vec<LogEntry>);
    let now = req
        .get("now")
        .and_then(Value::as_str)
        .ok_or("missing now")?;
    let now = parse_instant(now).map_err(|e| e.0)?;
    Ok(serde_json::to_value(evaluate(&p, &log, now)).unwrap())
}

fn project_op(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let source = format!("{}.plan.json", p.id);
    worded(req, |ui| project(&p, &plan_digest(&p), &source, ui))
}

fn describe_op(req: &Value) -> Result<Value, String> {
    let (p, r) = plan_of(req)?;
    worded(req, |ui| describe(&p, &r, &ui))
}

fn registry(_: &Value) -> Result<Value, String> {
    Ok(json!({"node_kinds": NODE_KINDS, "adapters": REGISTRY, "limits": LIMITS}))
}

fn connectors(_: &Value) -> Result<Value, String> {
    Ok(gf_connect::surface::list())
}

fn connector(req: &Value) -> Result<Value, String> {
    let name = req.get("id").and_then(Value::as_str).ok_or("missing id")?;
    gf_connect::surface::describe(name).map_err(|e| e.to_string())
}

fn text<'a>(req: &'a Value, name: &str) -> Result<&'a str, String> {
    let given = req.get(name).and_then(Value::as_str);
    given.ok_or_else(|| format!("missing {name}"))
}

/// A trial of a connector in the reader's browser (ADR 0027): its plan, challenge and code.
fn trial_open(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let now = parse_instant(text(req, "now")?).map_err(|e| e.0)?;
    let (id, channel) = (text(req, "id")?, text(req, "channel")?);
    let random = text(req, "random")?;
    match req.get("public_key") {
        None => gf_connect::trial::open(id, p, channel, random, now),
        Some(_) => {
            let key = text(req, "public_key")?;
            gf_connect::trial::open_signed(id, p, channel, random, key, now)
        }
    }
    .map_err(|e| e.to_string())
}

/// The verdict on the answer the reader brought back.
fn trial_judge(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let now = parse_instant(text(req, "now")?).map_err(|e| e.0)?;
    let (id, channel) = (text(req, "id")?, text(req, "channel")?);
    gf_connect::trial::judge(id, &p, channel, text(req, "answer")?, now).map_err(|e| e.to_string())
}

/// The message a sending connector words for a trial in the reader's browser (ADR 0027).
fn notice_open(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let now = parse_instant(text(req, "now")?).map_err(|e| e.0)?;
    let (id, message) = (text(req, "id")?, text(req, "message")?);
    gf_connect::notice::open(id, p, message, text(req, "random")?, now).map_err(|e| e.to_string())
}

/// The file a publishing connector would hand over, for a trial in the reader's browser (ADR 0027).
fn file_open(req: &Value) -> Result<Value, String> {
    let (p, _) = plan_of(req)?;
    let now = parse_instant(text(req, "now")?).map_err(|e| e.0)?;
    let (id, random) = (text(req, "id")?, text(req, "random")?);
    gf_connect::notice::file(id, p, random, now).map_err(|e| e.to_string())
}

/// Whether the message the reader sent to themselves came back whole.
fn notice_judge(req: &Value) -> Result<Value, String> {
    gf_connect::notice::judge(text(req, "sent")?, text(req, "answer")?).map_err(|e| e.to_string())
}

fn binding_check(req: &Value) -> Result<Value, String> {
    use gf_connect::{binding::Binding, surface, ConnectorError};
    let text = match req.get("binding").ok_or("missing binding")? {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let (plan, report) = report_of(req)?;
    let Some(plan) = plan else {
        let why: Vec<&str> = report.errors.iter().map(|e| e.message.as_str()).collect();
        let e = ConnectorError::validation(why.join("; "));
        return Ok(surface::unreadable("plan_invalid", "plan", e));
    };
    Ok(match Binding::parse(&text) {
        Ok(b) => surface::check_binding(&plan, &b),
        Err(e) => surface::unreadable("schema", "binding", e),
    })
}

fn test_public_key_op(req: &Value) -> Result<Value, String> {
    let v = req
        .get("verifier")
        .and_then(Value::as_str)
        .ok_or("missing verifier")?;
    Ok(json!(test_public_key(v)))
}

/// What an operation may be used for, and so where it may be offered (ADR 0025).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpClass {
    /// Reads its request and answers; it holds and uses no key.
    Read,
    /// Runs the engine over a plan and a scenario, a log or a track at an explicit time.
    Simulate,
    /// Signs with a published test key or hands one out: for the editor and the simulator only,
    /// never for an assistant's tool. ADR 0025 also names a class `sign`, for a real key; this
    /// engine holds none, so no operation has it.
    TestSign,
}

impl OpClass {
    /// The class's name in the generated registry.
    pub fn name(self) -> &'static str {
        match self {
            OpClass::Read => "read",
            OpClass::Simulate => "simulate",
            OpClass::TestSign => "test_sign",
        }
    }
}

/// Whether a public tool may ask for an operation: a decision made once per operation in
/// [`OPERATIONS`], never inferred from its class or its name (ADR 0025). Offering another to a tool is
/// a change a reviewer sees here, in the API gate
/// (`scripts/api-gate.mjs`) and in the executor (`gf-tools.js`), each of which pins the same set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// A public tool's binding may name it.
    Tool,
    /// No tool may ask for it, and this is why.
    Kept(Why),
}

/// Why no tool may ask for an operation. The set is closed, and "not yet" is not in it: an operation
/// that answers a caller's question is a tool (I0538).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It signs with a test key or hands one out.
    Signs,
    /// The executors ask it about the engine or a call; it answers no question of a caller's.
    Serves,
    /// One step of a trial the reader runs on a page, between that page's own steps (ADR 0027).
    Trial,
    /// The named operation, which a tool may ask for, gives the same answer.
    Within(&'static str),
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Why::Signs => f.write_str("signs"),
            Why::Serves => f.write_str("serves"),
            Why::Trial => f.write_str("trial"),
            Why::Within(op) => write!(f, "within:{op}"),
        }
    }
}

/// One operation [`call`] answers.
pub struct Operation {
    pub name: &'static str,
    pub class: OpClass,
    pub offer: Offer,
    /// Its request carries the site's words (`gen/words.<lang>.json`), which no caller gives: a
    /// tool's call reads them (`tool::answer`).
    pub words: bool,
    run: fn(&Value) -> Result<Value, String>,
}

impl Operation {
    /// Whether a public tool may ask for it.
    pub fn public(&self) -> bool {
        self.offer == Offer::Tool
    }

    /// Why no tool may ask for it, when none may.
    pub fn kept(&self) -> Option<Why> {
        match self.offer {
            Offer::Tool => None,
            Offer::Kept(why) => Some(why),
        }
    }
}

/// Every operation [`call`] answers, with its class and to whom it is offered: the one table the
/// dispatcher runs and the generator reads, so a public tool can only bind an operation that exists
/// and is offered to tools.
pub const OPERATIONS: &[Operation] = &[
    op("version", OpClass::Read, Offer::Kept(Why::Serves), version),
    op(
        "validate",
        OpClass::Read,
        Offer::Kept(Why::Within("plan_report")),
        validate,
    ),
    op("plan_report", OpClass::Read, Offer::Tool, plan_report),
    op(
        "tool_answer",
        OpClass::Read,
        Offer::Kept(Why::Serves),
        tool_answer,
    ),
    op(
        "sign_test",
        OpClass::TestSign,
        Offer::Kept(Why::Signs),
        sign_test,
    ),
    op("simulate", OpClass::Simulate, Offer::Tool, simulate_op),
    op("statement", OpClass::Read, Offer::Tool, statement),
    op("evaluate", OpClass::Simulate, Offer::Tool, evaluate_op),
    Operation {
        words: true,
        ..op("project", OpClass::Read, Offer::Tool, project_op)
    },
    Operation {
        words: true,
        ..op("describe", OpClass::Read, Offer::Tool, describe_op)
    },
    op("registry", OpClass::Read, Offer::Tool, registry),
    op("connectors", OpClass::Read, Offer::Tool, connectors),
    op("connector", OpClass::Read, Offer::Tool, connector),
    op("binding_check", OpClass::Read, Offer::Tool, binding_check),
    op(
        "trial_open",
        OpClass::TestSign,
        Offer::Kept(Why::Signs),
        trial_open,
    ),
    op(
        "trial_judge",
        OpClass::Read,
        Offer::Kept(Why::Trial),
        trial_judge,
    ),
    op(
        "notice_open",
        OpClass::Simulate,
        Offer::Kept(Why::Trial),
        notice_open,
    ),
    op(
        "file_open",
        OpClass::Simulate,
        Offer::Kept(Why::Trial),
        file_open,
    ),
    op(
        "notice_judge",
        OpClass::Read,
        Offer::Kept(Why::Trial),
        notice_judge,
    ),
    op(
        "test_public_key",
        OpClass::TestSign,
        Offer::Kept(Why::Signs),
        test_public_key_op,
    ),
    op(
        "safety_validate",
        OpClass::Read,
        Offer::Tool,
        safety_validate,
    ),
    op(
        "safety_sign_test",
        OpClass::TestSign,
        Offer::Kept(Why::Signs),
        safety_sign_test,
    ),
    op(
        "safety_simulate",
        OpClass::Simulate,
        Offer::Tool,
        safety_simulate,
    ),
    op(
        "geo_sign_test",
        OpClass::TestSign,
        Offer::Kept(Why::Signs),
        geo_sign_test,
    ),
    op(
        "geo_evaluate",
        OpClass::Simulate,
        Offer::Tool,
        geo_evaluate_op,
    ),
    op("geo_to_geojson", OpClass::Read, Offer::Tool, geo_to_geojson),
    op(
        "geo_from_geojson",
        OpClass::Read,
        Offer::Tool,
        geo_from_geojson,
    ),
];

const fn op(
    name: &'static str,
    class: OpClass,
    offer: Offer,
    run: fn(&Value) -> Result<Value, String>,
) -> Operation {
    Operation {
        name,
        class,
        offer,
        words: false,
        run,
    }
}

/// The operation a name stands for.
pub fn operation(name: &str) -> Option<&'static Operation> {
    OPERATIONS.iter().find(|o| o.name == name)
}

fn dispatch(req: &Value) -> Result<Value, String> {
    let name = req.get("op").and_then(Value::as_str).ok_or("missing op")?;
    let op = operation(name).ok_or_else(|| format!("unknown op '{name}'"))?;
    (op.run)(req)
}

/// The one entry point, native or wasm.
pub fn call(request: &str) -> String {
    let out = match serde_json::from_str::<Value>(request) {
        Ok(req) => match dispatch(&req) {
            Ok(v) => json!({"ok": true, "result": v}),
            Err(e) => json!({"ok": false, "error": e}),
        },
        Err(e) => json!({"ok": false, "error": format!("request is not JSON: {e}")}),
    };
    out.to_string()
}

#[no_mangle]
pub extern "C" fn gf_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `len` must come from `gf_alloc` or `gf_call` and be freed once.
#[no_mangle]
pub unsafe extern "C" fn gf_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

/// # Safety
/// `ptr..ptr+len` must be a live allocation from `gf_alloc` holding UTF-8.
#[no_mangle]
pub unsafe extern "C" fn gf_call(ptr: *const u8, len: usize) -> u64 {
    let input = std::slice::from_raw_parts(ptr, len);
    let text = String::from_utf8_lossy(input);
    let mut out = call(&text).into_bytes();
    out.shrink_to_fit();
    let (p, l) = (out.as_mut_ptr(), out.len());
    std::mem::forget(out);
    ((p as u64) << 32) | (l as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is the dispatcher: every operation it lists answers (with its own refusal of an
    /// empty request, never "unknown op"), each name is listed once, and an operation whose name
    /// names a key or a signature signs with a test key and is offered to no tool. The operations a
    /// tool may ask for are pinned: a change to them fails here, and in the gate and the executor.
    /// The table is built by the compiler, so the entry that builds it is run once here.
    #[test]
    fn an_operation_is_the_one_it_was_declared_as() {
        let v = operation("version").unwrap();
        let again = op(v.name, v.class, v.offer, v.run);
        assert_eq!((again.run)(&json!({})), (v.run)(&json!({})));
    }

    #[test]
    fn every_operation_is_listed_once_with_its_class() {
        let mut names = BTreeSet::new();
        for o in OPERATIONS {
            assert!(names.insert(o.name), "{} is listed twice", o.name);
            let v: Value = serde_json::from_str(&call(&json!({"op": o.name}).to_string())).unwrap();
            let said = v["error"].as_str().unwrap_or("");
            assert!(!said.contains("unknown op"), "{}: {said}", o.name);
            let keyed = o.name.contains("sign") || o.name.contains("key");
            if keyed {
                assert_eq!(o.class, OpClass::TestSign, "{}", o.name);
            }
            // What signs is kept for that reason and no other; what does not, never for it.
            let signs = o.kept() == Some(Why::Signs);
            assert_eq!(o.class == OpClass::TestSign, signs, "{}", o.name);
            if let Some(Why::Within(by)) = o.kept() {
                assert!(operation(by).unwrap().public(), "{} within {by}", o.name);
            }
            assert_eq!(operation(o.name).map(|x| x.class), Some(o.class));
        }
        let public: Vec<&str> = OPERATIONS
            .iter()
            .filter(|o| o.public())
            .map(|o| o.name)
            .collect();
        assert_eq!(
            public,
            [
                "plan_report",
                "simulate",
                "statement",
                "evaluate",
                "project",
                "describe",
                "registry",
                "connectors",
                "connector",
                "binding_check",
                "safety_validate",
                "safety_simulate",
                "geo_evaluate",
                "geo_to_geojson",
                "geo_from_geojson"
            ]
        );
        let said: BTreeSet<String> = OPERATIONS
            .iter()
            .filter_map(|o| o.kept().map(|w| w.to_string()))
            .collect();
        let all = ["serves", "signs", "trial", "within:plan_report"];
        assert_eq!(said, all.map(String::from).into());
        let classes: BTreeSet<&str> = OPERATIONS.iter().map(|o| o.class.name()).collect();
        assert_eq!(
            classes,
            ["read", "simulate", "test_sign"].into_iter().collect()
        );
        assert!(operation("nope").is_none());
        let v: Value = serde_json::from_str(&call(r#"{"op": 7}"#)).unwrap();
        assert_eq!(v["error"], "missing op");
    }

    #[test]
    fn ops() {
        let v: Value = serde_json::from_str(&call(r#"{"op":"version"}"#)).unwrap();
        assert_eq!(v["result"]["abi"], 1);
        let v: Value = serde_json::from_str(&call("nope")).unwrap();
        assert_eq!(v["ok"], false);
        let v: Value = serde_json::from_str(&call(r#"{"op":"what"}"#)).unwrap();
        assert!(v["error"].as_str().unwrap().contains("unknown op"));
        let v: Value = serde_json::from_str(&call(r#"{"op":"registry"}"#)).unwrap();
        assert!(v["result"]["node_kinds"].as_array().unwrap().len() >= 9);
    }

    /// A call of a tool through the one entry point, and the report as `validate_plan` gives it.
    #[test]
    fn a_tool_is_called_and_its_report_is_shaped() {
        let ask = |v: Value| -> Value { serde_json::from_str(&call(&v.to_string())).unwrap() };
        let all =
            ask(json!({"op": "tool_answer", "name": "describe_api", "lang": "en", "args": {}}));
        assert_eq!(all["result"]["need"], json!(["api/v1/openapi.json"]));
        let nameless = ask(json!({"op": "tool_answer"}));
        assert_eq!(nameless["error"], "missing name");

        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        let mut plan: Value = serde_json::from_str(&text).unwrap();
        let report = ask(json!({"op": "validate", "plan": plan}))["result"].take();
        let told = ask(json!({"op": "plan_report", "plan": plan}))["result"].take();
        assert_eq!(
            [&told["ok"], &told["digest"]],
            [&json!(true), &report["digest"]]
        );
        assert_eq!(told["authorization"], "valid");
        // The two questions are the ones AlgoGlyph's own server answered and we kept.
        let kept = |f: &str| -> Value {
            let f = root.join("fixtures/algoglyph").join(f);
            serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
        };
        assert_eq!(
            told["soonest"][0]["second_opinion"],
            kept("journalist.dijkstra.json")["asked"]
        );
        let routes = kept("journalist.dag-path-labels.json");
        assert_eq!(told["routes"]["second_opinion"], routes["safe"]["asked"]);
        let effect = &told["routes"]["effects"][0];
        let step =
            &report["inferred"]["routes"]["steps"][effect["vertex"].as_u64().unwrap() as usize];
        assert_eq!(step, &effect["action"]);
        // Without its edges the plan is refused, with the findings' three fields and no promise.
        plan["edges"] = json!([]);
        let told = ask(json!({"op": "plan_report", "plan": plan}))["result"].take();
        assert_eq!(told["soonest"], json!([]));
        let first = told["errors"][0].as_object().unwrap();
        assert_eq!(
            first.keys().collect::<Vec<_>>(),
            ["code", "message", "path"]
        );
        assert_eq!(
            ask(json!({"op": "plan_report", "plan": "nonsense"}))["result"]["routes"],
            Value::Null
        );
        assert_eq!(ask(json!({"op": "plan_report"}))["error"], "missing plan");
    }

    /// A trial in the reader's browser: what it opens is what it judges, and a refusal is an error
    /// with its reason (ADR 0027).
    #[test]
    fn trials() {
        let ask = |v: Value| -> Value { serde_json::from_str(&call(&v.to_string())).unwrap() };
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plan =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        let mut req = json!({"op": "trial_open", "id": "email-check-in", "channel": "ch.email",
            "plan": plan, "random": "0".repeat(32), "now": "2026-12-26T18:30:00Z"});
        let t = ask(req.clone())["result"].take();
        let v = ask(
            json!({"op": "trial_judge", "id": "email-check-in", "channel": "ch.email",
            "plan": t["plan"], "answer": t["code"], "now": "2026-12-26T18:31:00Z"}),
        );
        assert_eq!(v["result"]["outcome"], "confirmed", "{v}");
        let mut by_key = req.clone();
        by_key["public_key"] = test_public_key("anyone").into();
        assert_eq!(ask(by_key.clone())["ok"], false, "a message has no key");
        by_key["id"] = "signed-webhook".into();
        by_key["channel"] = "ch.git".into();
        let t = ask(by_key.clone())["result"].take();
        assert_eq!(t["means"], "signature", "{t}");
        by_key["public_key"] = 1.into();
        assert_eq!(ask(by_key)["error"], "missing public_key");
        req["id"] = "event-webhook".into();
        assert!(ask(req.clone())["error"]
            .as_str()
            .unwrap()
            .contains("no trial"));
        req["op"] = "trial_judge".into();
        assert_eq!(ask(req.clone())["error"], "missing answer");
        req["answer"] = "".into();
        assert!(ask(req.clone())["error"]
            .as_str()
            .unwrap()
            .contains("no trial"));
        req["now"] = "today".into();
        assert_eq!(ask(req.clone())["ok"], false);
        req["op"] = "trial_open".into();
        assert_eq!(ask(req)["ok"], false);
    }

    /// A message a connector sends, tried in the browser: worded by the connector, judged as it came.
    #[test]
    fn notices() {
        let ask = |v: Value| -> Value { serde_json::from_str(&call(&v.to_string())).unwrap() };
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plan =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        let mut req = json!({"op": "notice_open", "id": "email-message", "plan": plan,
            "message": "A trial.", "random": "0".repeat(32), "now": "2026-12-26T18:30:00Z"});
        let sent = ask(req.clone())["result"]["text"].take();
        let v = ask(json!({"op": "notice_judge", "sent": sent, "answer": sent}));
        assert_eq!(v["result"]["outcome"], "confirmed", "{v}");
        let v = ask(json!({"op": "notice_judge", "sent": "", "answer": ""}));
        assert_eq!(v["ok"], false, "{v}");
        req["id"] = "email-check-in".into();
        assert_eq!(ask(req.clone())["ok"], false, "it sends nothing");
        req["op"] = "file_open".into();
        assert_eq!(ask(req.clone())["ok"], false, "nor does it publish");
        req["id"] = "blog-post".into();
        assert_eq!(ask(req)["result"]["name"], "blog-post.json");
    }

    /// The connector contract in the browser: the same JSON the CLI prints, read only.
    #[test]
    fn the_connector_contract_is_the_same_as_on_the_command_line() {
        let ask = |req: Value| -> Value { serde_json::from_str(&call(&req.to_string())).unwrap() };
        let v = ask(json!({"op": "connectors"}));
        assert_eq!(v["result"], gf_connect::surface::list());
        let v = ask(json!({"op": "connector", "id": "nouzova-eskalace"}));
        assert_eq!(
            v["result"],
            gf_connect::surface::describe("emergency-escalation").unwrap()
        );
        let v = ask(json!({"op": "connector", "id": "nothing"}));
        assert_eq!(v["error"], "validation: no connector nothing");
        assert_eq!(ask(json!({"op": "connector"}))["error"], "missing id");
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plan: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap(),
        )
        .unwrap();
        let digest = gf_model::validate::validate(&serde_json::from_value(plan.clone()).unwrap())
            .digest
            .unwrap();
        let binding = json!({"schema": gf_connect::binding::BINDING_SCHEMA, "connector": "signed-webhook",
            "config_version": 1, "plan_digest": digest, "channels": ["ch.git"], "recipients": {}, "settings": {}});
        let v = ask(json!({"op": "binding_check", "plan": plan, "binding": binding}));
        assert_eq!(
            v["result"],
            json!({"ok": true, "connector": "signed-webhook"})
        );
        let v = ask(json!({"op": "binding_check", "plan": plan}));
        assert_eq!(v["error"], "missing binding");
        // Both may be given as text, as a form hands them over.
        let v = ask(
            json!({"op": "binding_check", "plan": plan.to_string(), "binding": binding.to_string()}),
        );
        assert_eq!(v["result"]["ok"], true);
        // What cannot be read is a refusal at its field, never a failed call.
        for (p, b, field) in [
            (plan.clone(), json!({}), "binding"),
            (plan.clone(), json!("nonsense"), "binding"),
            (json!("nonsense"), binding.clone(), "plan"),
        ] {
            let v = ask(json!({"op": "binding_check", "plan": p, "binding": b}));
            assert_eq!(v["result"]["ok"], false, "{v}");
            assert_eq!(v["result"]["problems"][0]["field"], field, "{v}");
        }
    }

    /// The preview the editor shows: worded from the request's own strings, and an edit changes the
    /// sentence it is about and no other. Without the words the call names what is missing.
    #[test]
    fn describe_says_the_plan_in_the_request() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |p: &str| -> Value {
            serde_json::from_str(&std::fs::read_to_string(root.join(p)).unwrap()).unwrap()
        };
        let words = read("site/static/gen/words.en.json");
        let mut plan = read("fixtures/plans/journalist.plan.json");
        let ask = |plan: &Value, words: &Value| -> Value {
            let req = json!({"op": "describe", "plan": plan, "words": words});
            serde_json::from_str(&call(&req.to_string())).unwrap()
        };
        let lines = |v: &Value| -> Vec<String> {
            v["result"]["sections"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["lines"].as_array().unwrap())
                .map(|l| l["text"].as_str().unwrap().to_string())
                .collect()
        };
        let before = ask(&plan, &words);
        assert_eq!(before["result"]["schema"], "grand-finale.plan-in-words/v1");
        assert_eq!(before["result"]["valid"], true);
        for n in plan["nodes"].as_array_mut().unwrap() {
            if n["id"] == "window" {
                n["spec"]["duration"] = json!("8d");
            }
        }
        let (before, after) = (lines(&before), lines(&ask(&plan, &words)));
        let changed: Vec<&String> = after.iter().filter(|l| !before.contains(l)).collect();
        // The sentence about the answer, and the least time to the effect that it is a part of.
        assert_eq!(changed.len(), 2, "{changed:?}");
        assert!(changed[0].contains("8 days to answer"), "{changed:?}");
        assert!(changed[1].contains("sooner than 10 days"), "{changed:?}");
        let missing = ask(&plan, &json!({}));
        assert!(missing["error"].as_str().unwrap().contains("say_"));
    }

    /// A key the engine never holds signs the text `statement` gives, and `evaluate` takes the
    /// signature; one made with another key, or over another text, is refused.
    #[test]
    fn a_key_the_engine_never_holds_signs_what_it_verifies() {
        use ed25519_dalek::{Signer, SigningKey};
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let ask = |req: Value| -> Value { serde_json::from_str(&call(&req.to_string())).unwrap() };
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("fixtures/plans/maintainer-founder.plan.json");
        let mut plan: Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let seed = |id: &str| {
            id.bytes()
                .fold(0u8, |a, b| a.wrapping_mul(31).wrapping_add(b))
        };
        let key = |id: &str| SigningKey::from_bytes(&[seed(id); 32]);
        for v in plan["verifiers"].as_array_mut().unwrap() {
            let id = v["id"].as_str().unwrap().to_string();
            v["public_key"] = json!(hex(key(&id).verifying_key().as_bytes()));
        }
        let state = |plan: &Value| {
            ask(json!({"op": "validate", "plan": plan}))["result"]["authorization"]["state"].clone()
        };
        assert_eq!(
            state(&plan),
            "invalid",
            "the test key's signature is not ours"
        );
        plan["authorization"] = Value::Null;
        let st = ask(json!({"op": "statement", "plan": plan}))["result"].clone();
        assert_eq!(st["signer"], "key.principal");
        let sign = |id: &str, text: &Value| {
            hex(&key(id).sign(text.as_str().unwrap().as_bytes()).to_bytes())
        };
        plan["authorization"] = json!({"verifier": st["signer"], "digest": st["digest"],
            "signature": sign("key.principal", &st["text"])});
        assert_eq!(state(&plan), "valid");

        let at = "2027-01-04T10:00:00Z";
        let trace = |log: Value| {
            ask(json!({"op": "evaluate", "plan": plan, "log": log, "now": at}))["result"].clone()
        };
        let opened = trace(json!([]));
        assert_eq!(opened["status"]["state"], "awaiting");
        let asked = opened["requests"][0].clone();
        let mut reply = json!({"type": "response", "channel": "ch.git", "cycle": 0,
            "nonce": asked["nonce"], "purpose": asked["purpose"], "verifier": "key.principal",
            "expires_at": asked["expires_at"], "proof": ""});
        let st = ask(json!({"op": "statement", "plan": plan, "evidence": reply}))["result"].clone();
        let result = |reply: &Value| {
            let log = json!([{"seq": 0, "at": "2027-01-04T09:30:00Z", "source": "browser", "evidence": reply}]);
            trace(log)["cycles"][0]["result"].clone()
        };
        reply["proof"] = json!(sign("friend.eva", &st["text"]));
        assert_eq!(
            result(&reply),
            "pending",
            "another key's signature is no confirmation"
        );
        reply["proof"] = json!(sign("key.principal", &json!("another text")));
        assert_eq!(result(&reply), "pending");
        reply["proof"] = json!(sign("key.principal", &st["text"]));
        assert_eq!(result(&reply), "confirmed");

        // A reply with a code has no statement to sign, and a missing field is named.
        reply["channel"] = json!("ch.sms");
        for (req, why) in [
            (
                json!({"op": "statement", "plan": plan, "evidence": reply}),
                "nobody signs",
            ),
            (
                json!({"op": "evaluate", "plan": plan, "log": []}),
                "missing now",
            ),
            (
                json!({"op": "evaluate", "plan": plan, "now": at}),
                "missing log",
            ),
        ] {
            assert!(ask(req)["error"].as_str().unwrap().contains(why), "{why}");
        }
    }

    /// The text of a statement is given only where a signature over it would count.
    #[test]
    fn a_statement_names_only_who_can_sign_it() {
        let ask = |req: Value| -> Value { serde_json::from_str(&call(&req.to_string())).unwrap() };
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("fixtures/plans/maintainer-founder.plan.json");
        let plan: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let reply = |who: &str| {
            json!({"type": "response", "channel": "ch.git", "cycle": 0, "nonce": "n",
                "purpose": "liveness", "verifier": who, "expires_at": "2027-01-04T10:00:00Z",
                "proof": ""})
        };
        let vouch = |who: &str| {
            json!({"type": "attestation", "friend": who, "cycle": 0, "nonce": "n",
                "observation": "no_contact", "basis_digest": "d",
                "expires_at": "2027-01-04T10:00:00Z", "signature": ""})
        };
        let with = |proof: &str| {
            let mut plan = plan.clone();
            for c in plan["channels"].as_array_mut().unwrap() {
                if c["id"] == "ch.git" {
                    c["proof"] = proof.into();
                }
            }
            plan
        };
        let of = |plan: &Value, evidence: Value| {
            ask(json!({"op": "statement", "plan": plan, "evidence": evidence}))
        };
        assert_eq!(
            of(&plan, reply("key.principal"))["result"]["signer"],
            "key.principal"
        );
        assert_eq!(
            of(&plan, vouch("friend.eva"))["result"]["signer"],
            "friend.eva"
        );
        for (answer, why) in [
            (
                of(&plan, reply("friend.eva")),
                "does not answer on 'ch.git'",
            ),
            (
                of(&with("webauthn"), reply("key.principal")),
                "answered with a passkey",
            ),
            (
                of(&with("git_commit"), reply("key.principal")),
                "answered with a signed commit",
            ),
            (of(&plan, vouch("nobody")), "no verifier 'nobody'"),
        ] {
            let said = answer["error"].as_str().unwrap_or_default();
            assert!(said.contains(why), "{why}: {answer}");
        }
    }

    /// The drawing the editor shows is the one the site build writes: same plan, same words, same
    /// projection; an edit changes the node it touched and nothing else that is drawn.
    #[test]
    fn project_draws_the_plan_in_the_request() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let mut plan: Value =
            serde_json::from_str(&read("fixtures/plans/journalist.plan.json")).unwrap();
        for lang in ["cs", "en"] {
            let words: Value =
                serde_json::from_str(&read(&format!("site/static/gen/words.{lang}.json"))).unwrap();
            let ask = |plan: &Value| -> Value {
                let req = json!({"op": "project", "plan": plan, "words": words});
                serde_json::from_str(&call(&req.to_string())).unwrap()
            };
            let live = ask(&plan);
            let built: Value = serde_json::from_str(&read(&format!(
                "site/static/gen/graph/journalist.{lang}.json"
            )))
            .unwrap();
            for key in ["schema", "plan", "plan_digest", "edges", "kinds"] {
                assert_eq!(live["result"][key], built[key], "{lang} {key}");
            }
            // Everything a node is drawn from; only the file it was read from may differ.
            let drawn = |g: &Value| -> Vec<Value> {
                let mut nodes = g["nodes"].as_array().unwrap().clone();
                for n in &mut nodes {
                    n.as_object_mut().unwrap().remove("source").unwrap();
                }
                nodes
            };
            let before = drawn(&live["result"]);
            assert_eq!(before, drawn(&built), "{lang}");
            let original = plan.clone();
            for n in plan["nodes"].as_array_mut().unwrap() {
                if n["id"] == "window" {
                    n["spec"]["duration"] = json!("8d");
                }
            }
            let after = drawn(&ask(&plan)["result"]);
            let changed: Vec<&Value> = before
                .iter()
                .zip(&after)
                .filter(|(a, b)| a != b)
                .map(|(a, _)| &a["id"])
                .collect();
            assert_eq!(changed, [&json!("window")], "{lang}");
            plan = original;
        }
        let v: Value = serde_json::from_str(&call(
            &json!({"op": "project", "plan": plan, "words": {}}).to_string(),
        ))
        .unwrap();
        assert!(v["error"].as_str().unwrap().contains("nodename_schedule"));
        let v: Value =
            serde_json::from_str(&call(&json!({"op": "project", "plan": plan}).to_string()))
                .unwrap();
        assert_eq!(v["error"], "missing words");
    }

    #[test]
    fn validate_reports_a_plan_it_cannot_read() {
        for (plan, code) in [
            (json!({"nodes": 1}), "schema"),
            (json!("{"), "malformed_json"),
        ] {
            let v: Value =
                serde_json::from_str(&call(&json!({"op": "validate", "plan": plan}).to_string()))
                    .unwrap();
            assert_eq!(v["result"]["ok"], false, "{v}");
            assert_eq!(v["result"]["digest"], Value::Null);
            assert_eq!(v["result"]["errors"][0]["code"], code);
        }
        let v: Value = serde_json::from_str(&call(r#"{"op":"validate"}"#)).unwrap();
        assert_eq!(v["error"], "missing plan");
    }

    #[test]
    fn simulate_matches_the_native_engine() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let plan =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        let scen = std::fs::read_to_string(
            root.join("fixtures/scenarios/partition-recovery.scenario.json"),
        )
        .unwrap();
        let req = json!({"op": "simulate", "plan": plan, "scenario": scen});
        let v: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        let p: Plan = serde_json::from_str(&plan).unwrap();
        let native = run(&p, &parse_scenario(&scen).unwrap());
        assert_eq!(
            v["result"]["trace"]["trace_digest"],
            json!(native.trace.trace_digest)
        );
        // Editing the plan in the "editor" changes the result: threshold 3 of 3 friends.
        let mut edited: Value = serde_json::from_str(&plan).unwrap();
        for n in edited["nodes"].as_array_mut().unwrap() {
            if n["id"] == "quorum" {
                n["spec"]["threshold"] = json!(3);
            }
        }
        let signed: Value = serde_json::from_str(&call(
            &json!({"op": "sign_test", "plan": edited}).to_string(),
        ))
        .unwrap();
        let req = json!({"op": "simulate", "plan": signed["result"], "scenario": scen});
        let v: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        assert_eq!(v["result"]["trace"]["status"]["state"], "paused");
    }

    fn ok(req: Value) -> Value {
        let v: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        v["result"].clone()
    }

    fn err(req: Value) -> String {
        let v: Value = serde_json::from_str(&call(&req.to_string())).unwrap();
        assert_eq!(v["ok"], false, "{v}");
        v["error"].as_str().unwrap().to_string()
    }

    /// A fictional walk home (synthetic coordinates in the open sea near 0.1° N 0.1° E).
    fn session() -> Value {
        let party = |id: &str| json!({"id": id, "label": id, "public_key": test_public_key(id)});
        json!({
            "schema": "grand-finale.safety-session/v1",
            "id": "walk-home-2027-03-01",
            "plan": {"id": "walk-home", "revision": 1, "digest": format!("sha256:{}", "0".repeat(64))},
            "parties": [party("child"), party("parent"), party("phone")],
            "subject": "child",
            "organizer": "parent",
            "authorizing": ["parent"],
            "observers": ["phone"],
            "start": "2027-03-01T15:00:00Z",
            "expected_at": "2027-03-01T15:40:00Z",
            "expiry": "2027-03-01T16:30:00Z",
            "max_duration_s": 7200,
            "geofences": [{
                "id": "home", "kind": "circle", "role": "destination", "label": "Home",
                "hysteresis_m": 15, "min_dwell_s": 0,
                "center": {"lat_e7": 1_000_000, "lon_e7": 1_000_000}, "radius_m": 60
            }],
            "checkin": {"cadence_s": 2400, "accepted": ["safe_completion"]},
            "deadlines": {"reminder_after_s": 300, "escalate_after_s": 600},
            "recipients": [{"party": "parent", "precision": "exact"}],
            "location": {"max_fix_age_s": 180, "max_speed_mps": 15},
            "retention_s": 604800,
            "stop": {"cancel_by": ["child", "parent"], "cancel_grace_s": 60,
                     "emergency_stop_by": ["child", "parent"]}
        })
    }

    fn fix(seq: u64, at: &str, lat_e7: i64) -> Value {
        let observation = ok(json!({"op": "geo_sign_test", "observation": {
            "schema": "grand-finale.geo-evidence/v1",
            "session": "walk-home-2027-03-01",
            "plan_digest": format!("sha256:{}", "0".repeat(64)),
            "observer": "phone", "nonce": format!("n{seq}"), "seq": seq, "kind": "fix",
            "position": {"lat_e7": lat_e7, "lon_e7": 1_000_000}, "accuracy_m": 5,
            "provenance": "synthetic", "sensor_time": at, "signature": ""
        }}));
        json!({"seq": seq, "at": at, "observation": observation})
    }

    /// Every recorded case of every fixture session gives its recorded trace through the op the
    /// browser calls; a session changed after it was signed is never replayed.
    #[test]
    fn safety_simulate_gives_the_recorded_traces() {
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/safety");
        let read = |p: std::path::PathBuf| -> Value {
            serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
        };
        let mut seen = 0;
        for name in ["motorcycle-ride", "walk-home"] {
            let session = read(dir.join(format!("{name}.session.json")));
            for e in std::fs::read_dir(dir.join(name)).unwrap() {
                let file = e.unwrap().file_name().into_string().unwrap();
                let Some(case) = file.strip_suffix(".scenario.json") else {
                    continue;
                };
                let scenario = read(dir.join(name).join(&file));
                let run =
                    ok(json!({"op": "safety_simulate", "session": session, "scenario": scenario}));
                let recorded = read(dir.join(name).join(format!("{case}.trace.json")));
                assert_eq!(run["trace"], recorded, "{name}/{case}");
                assert_eq!(run["failures"], json!([]), "{name}/{case}");
                seen += 1;
            }
        }
        assert!(seen > 1);

        let mut session = read(dir.join("motorcycle-ride.session.json"));
        let scenario = read(dir.join("motorcycle-ride/route-deviation.scenario.json"));
        session["geofences"][0]["half_width_m"] = json!(100_000);
        let run = ok(json!({"op": "safety_simulate", "session": session, "scenario": scenario}));
        assert_eq!(run["trace"]["phase"], "draft");
        assert_eq!(run["trace"]["alerts"], json!([]));
        assert!(!run["failures"].as_array().unwrap().is_empty());
        session["id"] = json!("another-ride");
        let e = err(json!({"op": "safety_simulate", "session": session, "scenario": scenario}));
        assert!(e.starts_with("scenario_session"), "{e}");
    }

    #[test]
    fn safety_ops_answer_as_the_native_calls_do() {
        // validate: unsigned, then signed in the browser, equal to the native approval
        let draft = session();
        let report = ok(json!({"op": "safety_validate", "session": draft}));
        assert_eq!(report["ok"], false);
        assert!(report["problems"]
            .to_string()
            .contains("session_unauthorized"));
        let signed = ok(json!({"op": "safety_sign_test", "session": draft, "by": "parent"}));
        let native: SafetySession = serde_json::from_value(draft.clone()).unwrap();
        let native = approve(native, "parent", &test_signing_key("parent"));
        assert_eq!(signed, serde_json::to_value(&native).unwrap());
        let report = ok(json!({"op": "safety_validate", "session": signed.to_string()}));
        assert_eq!(
            report,
            json!({"ok": true, "digest": native.digest(), "problems": []})
        );

        // evaluate: walking home, as the native evaluator sees it
        // 300 m north, 30 m closer every 15 s, then 10 fixes at home
        let entries: Vec<Value> = (0..20)
            .map(|k| {
                let at = format!(
                    "2027-03-01T15:{:02}:{:02}Z",
                    (k + 1) * 15 / 60,
                    (k + 1) * 15 % 60
                );
                fix(k + 1, &at, 1_027_000 - (k as i64 * 2_700).min(27_000))
            })
            .collect();
        let now = "2027-03-01T15:05:00Z";
        let trace =
            ok(json!({"op": "geo_evaluate", "session": signed, "entries": entries, "now": now}));
        let native_entries: Vec<GeoEntry> = serde_json::from_value(json!(entries)).unwrap();
        let expected = geo_evaluate(&native, &native_entries, now).unwrap();
        assert_eq!(trace, serde_json::to_value(&expected).unwrap());
        assert!(trace["events"].to_string().contains("arrival"), "{trace}");
        let e = err(json!({"op": "geo_evaluate", "session": draft, "entries": [], "now": now}));
        assert!(e.starts_with("session_unauthorized"), "{e}");
        let e = err(json!({"op": "geo_evaluate", "session": signed, "entries": [], "now": "x"}));
        assert!(e.starts_with("geo_now"), "{e}");
        assert_eq!(
            err(json!({"op": "geo_evaluate", "session": signed, "entries": []})),
            "missing now"
        );

        // GeoJSON: out and back through the browser, equal to the native projection
        let fences = signed["geofences"].clone();
        let gj = ok(json!({"op": "geo_to_geojson", "geofences": fences}));
        assert_eq!(gj, fences_to_geojson(&native.geofences));
        let back = ok(json!({"op": "geo_from_geojson", "geojson": gj.to_string()}));
        assert_eq!(back, json!({"geofences": fences, "problems": []}));
        let mut wide = gj.clone();
        wide["features"][0]["geometry"]["coordinates"] = json!([179.99999, 0.1]);
        wide["features"][0]["properties"]["radius_m"] = json!(5000);
        let back = ok(json!({"op": "geo_from_geojson", "geojson": wide}));
        assert_eq!(back["problems"][0]["code"], "fence_antimeridian");
        let e = err(json!({"op": "geo_from_geojson", "geojson": {"type": "Feature"}}));
        assert!(e.starts_with("geojson_not_feature"), "{e}");

        // malformed requests
        assert_eq!(err(json!({"op": "safety_validate"})), "missing session");
        assert!(
            err(json!({"op": "safety_validate", "session": {"id": 1}})).starts_with("session: ")
        );
        // As text or as an object, a document that does not fit is told the same way.
        let told = err(json!({"op": "safety_validate", "session": {}}));
        assert_eq!(told, "session: missing field `schema`");
        assert_eq!(err(json!({"op": "safety_validate", "session": "{}"})), told);
        let broken = err(json!({"op": "safety_validate", "session": "{"}));
        assert!(broken.contains("line 1 column 1"), "{broken}");
        assert_eq!(
            err(json!({"op": "safety_sign_test", "session": draft})),
            "missing by"
        );
        assert!(err(json!({"op": "geo_nope"})).contains("unknown op"));
    }
}
