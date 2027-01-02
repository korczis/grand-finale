//! The capability registry (ADR 0025).
//!
//! A capability is declared once, in its module's contract file
//! `registry/capabilities/<module>.toml`, and answered once, in Rust (ADR 0028): by the engine
//! operation it names in `answer`, or by the handler of its name in [`gf_tools::HANDLERS`].
//! `registry/capabilities.toml` composes the modules in the order their capabilities are offered.
//! Every built surface offers it; one that does not is a debt to an open issue. Nothing else names a
//! capability: the generator, the engine and every transport read what this file compiles.
//!
//! The compiler refuses every conflict it can see, each with a stable code ([`Finding`]), and
//! derives what is computable instead of asking for it: the id (`gf.<module>.<name>`), the class
//! (a capability that asks the engine to simulate is a simulation, any other a query), the surfaces
//! that offer it, and the registry's fingerprint (in `api.rs`, over the compiled
//! registry). The operations a capability may ask the engine for are the engine's own table
//! ([`gf_wasm::OPERATIONS`]), never a list typed here.

use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

/// The composition: the modules, in the order their capabilities are offered.
pub const COMPOSITION: &str = "registry/capabilities.toml";
/// The folder of the modules' contract files.
pub const CONTRACTS: &str = "registry/capabilities";
/// The plan's issues, which every debt of the registry names.
const ISSUES: &str = ".ai/repo/project/issues";
/// Where a capability may be offered: the API page's console, a browser's WebMCP, the MCP server,
/// the HTTP host and the command line (ADR 0025 decision 5). Each transport offers exactly what
/// names it.
pub const SURFACES: [&str; 5] = ["console", "webmcp", "mcp", "http", "cli"];
/// The surfaces whose tool name is the capability's public name: no alias there.
const NAMED: [&str; 3] = ["console", "webmcp", "mcp"];
/// How every capability behaves, by the executor's construction: it has no effect, it is
/// deterministic (its handler gets only the site's published JSON and the engine, no clock and no
/// network), and a cancellation is honoured before the handler starts and after it returns.
const EFFECTS: &str = "none";
const CANCELLATION: &str = "before_and_after";
/// The types an argument may have: a text, a whole number, or JSON. A plan, a connector's binding
/// and any other document are given as an object or as their JSON text, a list as an array or as
/// its text.
const TYPES: [&str; 6] = ["string", "integer", "plan", "binding", "document", "list"];
/// The site's lists an argument may take its allowed values from.
const FILLS: [&str; 3] = ["kinds", "langs", "scenarios"];
/// A word of a name that starts with one of these names an effect or a secret, which no
/// capability here may have.
const REFUSED: [&str; 18] = [
    "release", "execut", "sign", "send", "deliver", "notify", "publish", "export", "upload",
    "download", "fetch", "write", "delete", "key", "secret", "token", "password", "authoriz",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Composition {
    modules: Vec<String>,
    surface: Vec<Surface>,
    error: Vec<CallError>,
}

/// A surface in words: what it is called, what a call needs there, and why a capability is not
/// offered on it.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub id: String,
    /// The open issue that builds it; until then nothing is offered there.
    pub planned: Option<String>,
    pub cs: SurfaceText,
    pub en: SurfaceText,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceText {
    pub name: String,
    pub needs: String,
    pub absent: String,
}

/// How a call can end without an answer: a code of [`gf_wasm::tool::ERRORS`], the exit code of the
/// command line and what it means.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallError {
    pub id: String,
    pub exit: u8,
    pub cs: String,
    pub en: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contracts {
    capability: Vec<Capability>,
}

/// One capability as its module declares it.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    /// The public name: the tool's name in MCP, WebMCP and the console, and its handler's export.
    pub name: String,
    /// The contract's version. It rises with every change a caller can notice.
    pub version: u32,
    /// The surfaces that do not offer it yet, each with the open issue that will (I0538).
    #[serde(default)]
    pub owed: BTreeMap<String, String>,
    /// The surfaces that offer it: every built one it does not owe. Derived, never declared.
    #[serde(skip)]
    pub exposure: Vec<String>,
    /// Its name on a surface where it is not its public name (`http`, `cli`).
    #[serde(default)]
    pub alias: BTreeMap<String, String>,
    /// The engine operations it may ask for.
    pub engine: Vec<String>,
    /// The engine operation whose answer is its answer (ADR 0028). Without one, the handler of its
    /// name answers it.
    pub answer: Option<String>,
    /// The result repeats text the caller gave.
    pub untrusted: bool,
    #[serde(default)]
    pub example: Map<String, Value>,
    /// The arguments of the example that are files of this repository, by their paths.
    #[serde(default)]
    pub example_files: BTreeMap<String, String>,
    /// The Czech example, where the words differ.
    pub example_cs: Option<Map<String, Value>>,
    pub cs: Text,
    pub en: Text,
    /// The JSON Schema of the result: the normative contract, never read from a sample.
    pub output: String,
    pub param: Vec<Param>,
    /// The module that declares it, from the name of its file.
    #[serde(skip)]
    pub module: String,
}

impl Param {
    /// The JSON types of a value that is JSON itself and may come as its text too. Such a value is
    /// pasted into a form and never put into an address.
    pub fn json(&self) -> Option<&'static str> {
        match self.ty.as_str() {
            "plan" | "binding" | "document" => Some("object"),
            "list" => Some("array"),
            _ => None,
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub title: String,
    pub description: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Param {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub required: bool,
    pub fill: Option<String>,
    /// Its allowed values with their words, when the site has no list of them.
    #[serde(default)]
    pub options: Vec<Choice>,
    pub pattern: Option<String>,
    pub min_length: Option<u32>,
    pub max_length: Option<u32>,
    /// The whole number that stands for it when it is left out.
    pub default: Option<i64>,
    pub minimum: Option<i64>,
    pub maximum: Option<i64>,
    pub cs: ParamText,
    pub en: ParamText,
}

/// One allowed value of an argument and what a form calls it.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub cs: String,
    pub en: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamText {
    pub label: String,
    pub help: String,
}

impl Capability {
    /// The stable identity: its module and its name.
    pub fn id(&self) -> String {
        format!("gf.{}.{}", self.module, self.name)
    }

    /// `simulation` when it asks the engine to simulate, otherwise `query`.
    pub fn class(&self) -> &'static str {
        let simulates = self.engine.iter().any(|op| {
            gf_wasm::operation(op).is_some_and(|o| o.class == gf_wasm::OpClass::Simulate)
        });
        if simulates {
            "simulation"
        } else {
            "query"
        }
    }

    /// Its behaviour: its class, and what every capability shares by the executor's construction.
    pub fn behavior(&self) -> serde_json::Value {
        serde_json::json!({
            "class": self.class(), "effects": EFFECTS, "deterministic": true,
            "cancellation": CANCELLATION,
        })
    }

    /// Its name on a surface.
    pub fn name_on(&self, surface: &str) -> &str {
        self.alias.get(surface).unwrap_or(&self.name)
    }

    /// The file that declares it.
    pub fn file(&self) -> String {
        format!("{CONTRACTS}/{}.toml", self.module)
    }
}

/// One refusal of the registry: a stable code, the file, the capability, what is wrong and how
/// to repair it.
///
/// | Code | Refused |
/// |---|---|
/// | CAP001 | a name two capabilities share |
/// | CAP002 | a name that is no lower-case identifier of at most 64 characters |
/// | CAP003 | a name of a capability or argument that names an effect or a secret |
/// | CAP004 | an engine operation the engine does not have |
/// | CAP005 | an engine operation no public capability may ask for |
/// | CAP006 | a surface that does not exist |
/// | CAP008 | a contract version below 1 |
/// | CAP009 | an argument of an unknown type |
/// | CAP010 | an argument filled from a list the site does not have |
/// | CAP011 | an example without a required argument, or whose file is no JSON |
/// | CAP012 | a result schema that is no JSON Schema of an object |
/// | CAP013 | a module of the composition without its contract file |
/// | CAP014 | a contract file the composition does not list |
/// | CAP015 | a module listed twice, or a name that is no module name |
/// | CAP016 | a text missing in a language |
/// | CAP017 | a name two capabilities share on one surface, through an alias |
/// | CAP018 | an alias on a surface that does not offer the capability, or where its tool name is its public name |
/// | CAP019 | a capability nothing answers: no `answer` and no handler in `gf-tools` |
/// | CAP020 | a handler in `gf-tools` that no capability declares |
/// | CAP021 | a tool record in `registry/tools.toml`, outside every module |
/// | CAP023 | an `answer` that is not the one engine operation the capability binds |
/// | CAP025 | error codes that are not the engine's, or one that exits as a success |
/// | CAP026 | surfaces that are not the known ones, in their order, or one without its words |
/// | CAP027 | a debt to an issue that is closed or not in the plan, or for a surface nobody built |
/// | CAP028 | an engine operation offered to tools that no capability binds |
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub code: &'static str,
    pub file: String,
    pub capability: String,
    pub what: String,
    pub repair: String,
}

impl Finding {
    pub(super) fn new(
        code: &'static str,
        file: impl Into<String>,
        capability: impl Into<String>,
        what: impl Into<String>,
        repair: impl Into<String>,
    ) -> Self {
        Finding {
            code,
            file: file.into(),
            capability: capability.into(),
            what: what.into(),
            repair: repair.into(),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}: {}: {}; {}",
            self.code, self.file, self.capability, self.what, self.repair
        )
    }
}

/// The composed modules, their capabilities in the composition's order, and what is wrong with
/// the composition.
pub struct Loaded {
    pub modules: Vec<String>,
    pub surfaces: Vec<Surface>,
    pub errors: Vec<CallError>,
    pub capabilities: Vec<Capability>,
    pub findings: Vec<Finding>,
}

/// A module's name, which is part of its capabilities' ids.
fn module_name(m: &str) -> bool {
    let mut chars = m.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// What is wrong with the words of the surfaces and the codes of the errors.
fn words(surfaces: &[Surface], errors: &[CallError]) -> Vec<Finding> {
    let mut out = Vec::new();
    let ids: Vec<&str> = surfaces.iter().map(|s| s.id.as_str()).collect();
    if ids != SURFACES {
        let what = format!("it describes the surfaces {}", ids.join(", "));
        let repair = format!("describe {}, in this order", SURFACES.join(", "));
        out.push(Finding::new("CAP026", COMPOSITION, "surface", what, repair));
    }
    let blank = |t: &SurfaceText| {
        [&t.name, &t.needs, &t.absent]
            .iter()
            .any(|w| w.trim().is_empty())
    };
    for s in surfaces.iter().filter(|s| blank(&s.cs) || blank(&s.en)) {
        let repair = "write its name, needs and absent in both languages";
        out.push(Finding::new(
            "CAP026",
            COMPOSITION,
            &s.id,
            "a text is missing",
            repair,
        ));
    }
    let ids: Vec<&str> = errors.iter().map(|e| e.id.as_str()).collect();
    if ids != gf_wasm::tool::ERRORS {
        let what = format!("it declares the errors {}", ids.join(", "));
        let repair = format!(
            "declare {}, in this order",
            gf_wasm::tool::ERRORS.join(", ")
        );
        out.push(Finding::new("CAP025", COMPOSITION, "error", what, repair));
    }
    for e in errors {
        if e.exit == 0 || e.cs.trim().is_empty() || e.en.trim().is_empty() {
            let what = "it exits as a success or a text is missing";
            let repair = "give it an exit code above 0 and both texts";
            out.push(Finding::new("CAP025", COMPOSITION, &e.id, what, repair));
        }
    }
    out
}

/// The surfaces that offer a capability: every built one it does not owe.
fn offered_on(surfaces: &[Surface], owed: &BTreeMap<String, String>) -> Vec<String> {
    let built = surfaces.iter().filter(|s| s.planned.is_none());
    let ids = built.map(|s| s.id.clone());
    ids.filter(|id| !owed.contains_key(id)).collect()
}

/// Each capability is answered by an operation or by the handler of its name, and each handler is
/// the answer of one capability: one nothing declares would be code no surface can reach.
fn unanswered(caps: &[Capability]) -> Vec<Finding> {
    let handlers = || gf_tools::HANDLERS.iter().map(|(name, _)| *name);
    let own = |c: &&Capability| c.answer.is_none();
    let mut out = Vec::new();
    for c in caps.iter().filter(own) {
        if !handlers().any(|h| h == c.name) {
            let what = format!("nothing answers {}", c.name);
            let repair = "write its handler in crates/gf-tools, or name the operation in answer";
            out.push(Finding::new("CAP019", c.file(), c.id(), what, repair));
        }
    }
    for name in handlers().filter(|h| !caps.iter().filter(own).any(|c| c.name == *h)) {
        let what = format!("no capability without an answer is named {name}");
        let repair = "declare it, or delete its handler";
        out.push(Finding::new(
            "CAP020",
            "crates/gf-tools/src/lib.rs",
            name,
            what,
            repair,
        ));
    }
    out
}

/// Each operation the engine offers to tools is bound by a capability; one that none binds is
/// offered by name and reached by nobody.
fn unbound(caps: &[Capability]) -> Vec<Finding> {
    let bound = |name: &str| caps.iter().any(|c| c.engine.iter().any(|op| op == name));
    gf_wasm::OPERATIONS
        .iter()
        .filter(|o| o.public() && !bound(o.name))
        .map(|o| {
            let what = format!("no capability binds the engine operation {}", o.name);
            let repair = "declare its tool, or keep it with its reason in gf-wasm OPERATIONS";
            Finding::new("CAP028", CONTRACTS, o.name, what, repair)
        })
        .collect()
}

/// Every gap is a debt to an open issue: a surface nobody built, a capability a surface lacks and
/// an engine operation no tool offers. A debt to an issue that is not there, or is closed, is
/// refused, and so is one written twice.
fn debts(root: &Path, surfaces: &[Surface], caps: &[Capability]) -> Vec<Finding> {
    let mut owed: Vec<(String, String, &str)> = Vec::new();
    let mut out = Vec::new();
    for s in surfaces {
        if let Some(issue) = &s.planned {
            owed.push((COMPOSITION.into(), s.id.clone(), issue));
        }
    }
    for c in caps {
        for (surface, issue) in &c.owed {
            owed.push((c.file(), c.id(), issue));
            if surfaces
                .iter()
                .any(|s| s.id == *surface && s.planned.is_some())
            {
                let what = format!("it owes {surface}, which is not built");
                let repair = "drop it: nothing is offered there before the surface is built";
                out.push(Finding::new("CAP027", c.file(), c.id(), what, repair));
            }
        }
    }
    for (file, who, issue) in owed {
        let record = std::fs::read_to_string(root.join(format!("{ISSUES}/{issue}.yaml")));
        let why = match record {
            Err(_) => "is not in the plan",
            Ok(text)
                if text
                    .lines()
                    .any(|l| l.trim_start().starts_with("completed_at:")) =>
            {
                "is closed"
            }
            Ok(_) => continue,
        };
        let what = format!("it is owed to {issue}, which {why}");
        let repair = "offer it, or name the open issue that will";
        out.push(Finding::new("CAP027", file, who, what, repair));
    }
    out
}

/// Reads the composition and every module it lists.
pub fn load(root: &Path) -> Result<Loaded, String> {
    let read = |file: &str| std::fs::read_to_string(root.join(file));
    let text = read(COMPOSITION).map_err(|e| format!("{COMPOSITION}: {e}"))?;
    let composition: Composition =
        toml::from_str(&text).map_err(|e| format!("{COMPOSITION}: {e}"))?;
    let mut findings = words(&composition.surface, &composition.error);
    let mut modules = Vec::new();
    let mut capabilities = Vec::new();
    for m in composition.modules {
        if modules.contains(&m) {
            let why = "the module is listed twice";
            findings.push(Finding::new("CAP015", COMPOSITION, &m, why, "list it once"));
            continue;
        }
        if !module_name(&m) {
            let repair = "name it with lower-case letters, digits and _";
            let why = "not a module name";
            findings.push(Finding::new("CAP015", COMPOSITION, &m, why, repair));
            continue;
        }
        let contracts = format!("{CONTRACTS}/{m}.toml");
        let file: Option<Contracts> = match read(&contracts) {
            Ok(text) => Some(toml::from_str(&text).map_err(|e| format!("{contracts}: {e}"))?),
            Err(_) => None,
        };
        match file {
            Some(file) => {
                for mut c in file.capability {
                    c.module = m.clone();
                    c.exposure = offered_on(&composition.surface, &c.owed);
                    for (argument, path) in &c.example_files {
                        let said = read(path).map_err(|e| e.to_string());
                        match said.and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
                        {
                            Ok(value) => _ = c.example.insert(argument.clone(), value),
                            Err(e) => {
                                let why = format!("the example's {argument}, {path}: {e}");
                                let repair = "name a JSON file of this repository";
                                findings
                                    .push(Finding::new("CAP011", &contracts, &c.name, why, repair));
                            }
                        }
                    }
                    capabilities.push(c);
                }
            }
            None => {
                let repair = "write its contracts, or take the module out of the composition";
                let why = format!("{contracts} is missing");
                findings.push(Finding::new("CAP013", COMPOSITION, &m, why, repair));
            }
        }
        modules.push(m);
    }
    // A contract file the composition does not list would never be offered: refuse it rather
    // than keep a capability nobody can reach.
    let listed: BTreeSet<&str> = modules.iter().map(String::as_str).collect();
    let dir = std::fs::read_dir(root.join(CONTRACTS)).map_err(|e| format!("{CONTRACTS}: {e}"))?;
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(m) = name.strip_suffix(".toml") {
            if !listed.contains(m) {
                let file = format!("{CONTRACTS}/{name}");
                let repair = format!("add \"{m}\" to the modules of {COMPOSITION}, or delete it");
                let why = "the composition does not list this module";
                findings.push(Finding::new("CAP014", file, m, why, repair));
            }
        }
    }
    findings.extend(unanswered(&capabilities));
    findings.extend(unbound(&capabilities));
    findings.extend(debts(root, &composition.surface, &capabilities));
    findings.sort();
    Ok(Loaded {
        modules,
        surfaces: composition.surface,
        errors: composition.error,
        capabilities,
        findings,
    })
}

/// The first word of a name that names an effect or a secret.
fn refused(name: &str) -> Option<&str> {
    name.split(['_', '-', '.'])
        .find(|w| REFUSED.iter().any(|r| w.to_lowercase().starts_with(r)))
}

/// A capability's name: a lower-case identifier of at most 64 characters, so that it is a tool
/// name on every surface and the name of its handler.
fn capability_name(n: &str) -> bool {
    n.len() <= 64 && module_name(n)
}

/// Everything wrong with the capabilities, each with its code.
pub fn check(caps: &[Capability]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut names = BTreeSet::new();
    for c in caps {
        let file = c.file();
        let who = c.id();
        let mut say = |code, what: String, repair: String| {
            out.push(Finding::new(
                code,
                file.as_str(),
                who.as_str(),
                what,
                repair,
            ));
        };
        let name = &c.name;
        if !names.insert(name) {
            let repair = "give one of them another name".into();
            say("CAP001", format!("tool {name} is declared twice"), repair);
        }
        if !capability_name(name) {
            let repair = "use lower-case letters, digits and _, at most 64".into();
            say("CAP002", format!("tool '{name}': not a tool name"), repair);
        }
        let of_params = c.param.iter().map(|p| p.name.as_str());
        for n in std::iter::once(name.as_str()).chain(of_params) {
            if let Some(word) = refused(n) {
                let what = format!("'{n}' names an effect or a secret ('{word}')");
                say("CAP003", what, "tools only read and simulate".into());
            }
        }
        let public: Vec<&str> = gf_wasm::OPERATIONS
            .iter()
            .filter(|o| o.public())
            .map(|o| o.name)
            .collect();
        for op in &c.engine {
            match gf_wasm::operation(op) {
                None => {
                    let what = format!("engine operation '{op}' does not exist");
                    say(
                        "CAP004",
                        what,
                        format!("name one of: {}", public.join(", ")),
                    );
                }
                Some(o) if !o.public() => {
                    let what = format!(
                        "engine operation '{op}' (class {}) is not offered to tools",
                        o.class.name()
                    );
                    say(
                        "CAP005",
                        what,
                        format!("name one of: {}", public.join(", ")),
                    );
                }
                Some(_) => {}
            }
        }
        // Its answer is the one operation it binds, so what the gate and the executor allow it is
        // what it does.
        if c.answer.is_some() && c.answer.as_slice() != c.engine {
            let what = format!("its answer is not engine = [{}]", c.engine.join(", "));
            say(
                "CAP023",
                what,
                "bind that one operation and no other".into(),
            );
        }
        for s in c.owed.keys().filter(|s| !SURFACES.contains(&s.as_str())) {
            let what = format!("there is no surface '{s}'");
            say(
                "CAP006",
                what,
                format!("name one of: {}", SURFACES.join(", ")),
            );
        }
        for (surface, alias) in &c.alias {
            if !SURFACES.contains(&surface.as_str()) {
                let what = format!("there is no surface '{surface}'");
                say(
                    "CAP006",
                    what,
                    format!("name one of: {}", SURFACES.join(", ")),
                );
            } else if NAMED.contains(&surface.as_str()) {
                let what = format!("an alias on {surface}, where its tool name is its name");
                say(
                    "CAP018",
                    what,
                    format!("drop the alias {surface} = \"{alias}\""),
                );
            } else if !c.exposure.contains(surface) {
                let what = format!("an alias on {surface}, which does not offer it");
                say(
                    "CAP018",
                    what,
                    format!("offer it on {surface}, or drop the alias"),
                );
            }
            if !capability_name(alias) {
                let repair = "use lower-case letters, digits and _, at most 64".into();
                say(
                    "CAP002",
                    format!("alias '{alias}': not a tool name"),
                    repair,
                );
            }
        }
        if c.version < 1 {
            let what = "its contract version is below 1".into();
            say("CAP008", what, "start at version = 1".into());
        }
        for p in &c.param {
            if !TYPES.contains(&p.ty.as_str()) {
                let what = format!("{} has no type '{}'", p.name, p.ty);
                say("CAP009", what, format!("use one of: {}", TYPES.join(", ")));
            }
            if let Some(f) = p.fill.as_deref() {
                if !FILLS.contains(&f) {
                    let what = format!("{} is filled from '{f}'", p.name);
                    say(
                        "CAP010",
                        what,
                        format!("fill from one of: {}", FILLS.join(", ")),
                    );
                }
            }
            if p.fill.is_some() && !p.options.is_empty() {
                let what = format!("{} has both a fill and its own options", p.name);
                say("CAP010", what, "keep one of them".into());
            }
            let wordless = |o: &&Choice| o.cs.trim().is_empty() || o.en.trim().is_empty();
            if let Some(o) = p.options.iter().find(wordless) {
                let what = format!("{}: the option '{}' has no words", p.name, o.value);
                say("CAP016", what, "name it in both languages".into());
            }
            if p.required && !c.example.contains_key(&p.name) {
                let what = format!("the example has no {}", p.name);
                say(
                    "CAP011",
                    what,
                    "give the example every required argument".into(),
                );
            }
            for (lang, t) in [("cs", &p.cs), ("en", &p.en)] {
                if t.label.trim().is_empty() || t.help.trim().is_empty() {
                    let what = format!("{} has no label or help in {lang}", p.name);
                    say("CAP016", what, "write both texts in both languages".into());
                }
            }
        }
        for (lang, t) in [("cs", &c.cs), ("en", &c.en)] {
            if t.title.trim().is_empty() || t.description.trim().is_empty() {
                let what = format!("it has no title or description in {lang}");
                say("CAP016", what, "write both texts in both languages".into());
            }
        }
        for surface in &c.exposure {
            let on = c.name_on(surface);
            let clash = caps
                .iter()
                .take_while(|o| !std::ptr::eq(*o, c))
                .find(|o| o.exposure.contains(surface) && o.name_on(surface) == on);
            // Two equal public names are CAP001's; a clash through an alias is this one.
            if clash.is_some_and(|o| c.alias.contains_key(surface) || o.alias.contains_key(surface))
            {
                let what = format!("'{on}' names two capabilities on {surface}");
                say("CAP017", what, "give one of them another alias".into());
            }
        }
        match serde_json::from_str::<Value>(&c.output) {
            Ok(Value::Object(o)) if o.get("type") == Some(&Value::from("object")) => {}
            Ok(_) => {
                let what = "output is no schema of an object".into();
                say(
                    "CAP012",
                    what,
                    "describe the result as {\"type\": \"object\", ...}".into(),
                );
            }
            Err(e) => {
                let what = format!("output is not JSON: {e}");
                say(
                    "CAP012",
                    what,
                    "write the result's JSON Schema as JSON".into(),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    fn choice(value: &str, words: &str) -> Choice {
        Choice {
            value: value.into(),
            cs: words.into(),
            en: words.into(),
        }
    }

    /// A copy of the repository's registry in a folder of its own, changed by `change`.
    fn planted(tag: &str, change: impl FnOnce(&Path)) -> Loaded {
        let root = std::env::temp_dir().join(format!("gf-caps-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let copy = |rel: &str| {
            let from = Path::new(REPO).join(rel);
            let to = root.join(rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(from, to).unwrap();
        };
        copy(COMPOSITION);
        // Issues of its own, all open: the plan closes the real ones, and no test may hang on that.
        std::fs::create_dir_all(root.join(ISSUES)).unwrap();
        for issue in ["I0482", "I0521", "I0538"] {
            let file = root.join(ISSUES).join(format!("{issue}.yaml"));
            std::fs::write(file, format!("id: {issue}\n")).unwrap();
        }
        for c in &load(Path::new(REPO)).unwrap().capabilities {
            c.example_files.values().for_each(|file| copy(file));
        }
        let contracts = std::fs::read_dir(Path::new(REPO).join(CONTRACTS)).unwrap();
        for e in contracts.flatten() {
            copy(&format!("{CONTRACTS}/{}", e.file_name().to_string_lossy()));
        }
        change(&root);
        let loaded = load(&root).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        loaded
    }

    fn codes(findings: &[Finding]) -> Vec<&'static str> {
        findings.iter().map(|f| f.code).collect()
    }

    #[test]
    fn the_repository_composes_cleanly() {
        let loaded = load(Path::new(REPO)).unwrap();
        assert_eq!(loaded.findings, vec![]);
        assert!(!loaded.capabilities.is_empty());
        assert_eq!(check(&loaded.capabilities), vec![]);
        for c in &loaded.capabilities {
            let id = c.id();
            assert!(id.starts_with(&format!("gf.{}.", c.module)), "{id}");
            assert_eq!(c.file(), format!("{CONTRACTS}/{}.toml", c.module));
        }
    }

    #[test]
    fn a_gap_is_a_debt_to_an_open_issue_or_it_is_refused() {
        // A tool that says nothing about surfaces is on every built one.
        let loaded = load(Path::new(REPO)).unwrap();
        let of = |name: &str| loaded.capabilities.iter().find(|c| c.name == name).unwrap();
        assert_eq!(
            of("validate_plan").exposure,
            ["console", "webmcp", "mcp", "cli"]
        );
        assert_eq!(of("search_site").exposure, of("validate_plan").exposure);
        let with = |tag: &str, debt: &'static str| {
            let name = "name = \"explain_run\"\n";
            planted(tag, |root: &Path| {
                edit(root, SIMULATION, name, &format!("{name}{debt}"))
            })
        };
        let owing = with("owing", "owed.cli = \"I0538\"\n");
        assert_eq!(owing.findings, vec![]);
        let run = owing.capabilities.iter().find(|c| c.name == "explain_run");
        assert_eq!(run.unwrap().exposure, ["console", "webmcp", "mcp"]);
        let one = with("nobody", "owed.cli = \"I9999\"\n").findings[0].to_string();
        assert!(one.contains("I9999, which is not in the plan"), "{one}");
        let one = with("unbuilt", "owed.http = \"I0482\"\n").findings[0].to_string();
        assert!(one.contains("it owes http, which is not built"), "{one}");
        let closed = planted("closed", |root: &Path| {
            let name = "name = \"explain_run\"\n";
            edit(
                root,
                SIMULATION,
                name,
                &format!("{name}owed.cli = \"I0538\"\n"),
            );
            let file = root.join(ISSUES).join("I0538.yaml");
            let text = std::fs::read_to_string(&file).unwrap();
            std::fs::write(file, format!("{text}completed_at: 2027-01-01\n")).unwrap();
        });
        assert!(closed.findings.iter().all(|f| f.code == "CAP027"));
        let said = closed.findings.iter().map(ToString::to_string);
        let said: Vec<String> = said.collect();
        assert!(
            said.iter()
                .any(|s| s.contains("explain_run") && s.contains("is closed")),
            "{said:?}"
        );
    }

    #[test]
    fn a_composition_that_does_not_fit_is_refused() {
        let add = |m: &'static str| {
            move |root: &Path| {
                let file = root.join(COMPOSITION);
                let text = std::fs::read_to_string(&file).unwrap();
                let text = text.replacen("modules = [", &format!("modules = [\"{m}\", "), 1);
                std::fs::write(file, text).unwrap();
            }
        };
        let loaded = planted("twice", add("plan"));
        assert_eq!(codes(&loaded.findings), ["CAP015"]);
        assert!(loaded.findings[0].to_string().contains("listed twice"));
        let loaded = planted("name", add("Plan"));
        assert_eq!(codes(&loaded.findings), ["CAP015"]);
        let loaded = planted("missing", add("moon"));
        assert_eq!(codes(&loaded.findings), ["CAP013"]);
        let said = &loaded.findings[0].what;
        assert_eq!(*said, format!("{CONTRACTS}/moon.toml is missing"));
        let loaded = planted("orphan", |root| {
            let file = root.join(CONTRACTS).join("moon.toml");
            std::fs::write(file, "capability = []\n").unwrap();
        });
        assert_eq!(codes(&loaded.findings), ["CAP014"]);
        assert!(loaded.findings[0].repair.contains("\"moon\""));
        // An example that names a file carries what the file holds, or is refused.
        const WALK: &str = "fixtures/safety/walk-home.session.json";
        let whole = load(Path::new(REPO)).unwrap();
        let check = |l: &Loaded| {
            let found = l.capabilities.iter().find(|c| c.name == "check_session");
            found.unwrap().example.get("session").cloned()
        };
        assert_eq!(check(&whole).unwrap()["id"], "walk-home-2027-03-01");
        let loaded = planted("unread", |root| {
            std::fs::write(root.join(WALK), "no JSON").unwrap();
        });
        assert!(codes(&loaded.findings).iter().all(|c| *c == "CAP011"));
        assert!(loaded.findings[0].what.contains(WALK));
        assert_eq!(check(&loaded), None);
    }

    /// Changes one word of a file of the planted registry.
    fn edit(root: &Path, file: &str, from: &str, to: &str) {
        let path = root.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file}: {from}");
        std::fs::write(path, text.replacen(from, to, 1)).unwrap();
    }

    const SIMULATION: &str = "registry/capabilities/simulation.toml";
    /// The surfaces' words and the errors' codes are whole, and the codes are the engine's.
    #[test]
    fn a_surface_without_words_or_an_error_the_engine_does_not_have_is_refused() {
        for (tag, from, to, code, words) in [
            (
                "surface",
                "id = \"http\"",
                "id = \"radio\"",
                "CAP026",
                "mcp, radio, cli",
            ),
            (
                "needs",
                "en.name = \"WebMCP\"",
                "en.name = \" \"",
                "CAP026",
                "webmcp: a text is missing",
            ),
            (
                "error",
                "id = \"refused\"",
                "id = \"rejected\"",
                "CAP025",
                "input_invalid, rejected",
            ),
            (
                "exit",
                "exit = 5",
                "exit = 0",
                "CAP025",
                "defect: it exits as a success",
            ),
        ] {
            let loaded = planted(tag, |root| edit(root, COMPOSITION, from, to));
            assert_eq!(codes(&loaded.findings), [code], "{tag}");
            let said = loaded.findings[0].to_string();
            assert!(said.contains(words), "{said}");
        }
    }

    #[test]
    fn every_kind_of_capability_defect_has_its_code() {
        let caps = load(Path::new(REPO)).unwrap().capabilities;
        let refusal = |change: &dyn Fn(&mut Capability)| {
            let mut c = caps.clone();
            change(&mut c[0]);
            let found = check(&c);
            (
                codes(&found),
                found
                    .iter()
                    .map(|f| f.to_string())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        };
        type Change = Box<dyn Fn(&mut Capability)>;
        let cases: Vec<(Change, &str, &str)> = vec![
            (
                Box::new(|c: &mut Capability| c.name = "Two words".into()),
                "CAP002",
                "not a tool name",
            ),
            (
                Box::new(|c: &mut Capability| c.name = "release_now".into()),
                "CAP003",
                "('release')",
            ),
            (
                Box::new(|c: &mut Capability| c.param[0].name = "private_key".into()),
                "CAP003",
                "'private_key' names an effect or a secret",
            ),
            (
                Box::new(|c: &mut Capability| c.engine = vec!["validat".into()]),
                "CAP004",
                "'validat' does not exist",
            ),
            (
                Box::new(|c: &mut Capability| c.engine = vec!["sign_test".into()]),
                "CAP005",
                "class test_sign",
            ),
            (
                Box::new(|c: &mut Capability| c.answer = Some("simulate".into())),
                "CAP023",
                "its answer is not engine = []",
            ),
            // An operation that only reads or simulates is still not a tool's unless the engine's
            // table offers it to tools.
            (
                Box::new(|c: &mut Capability| c.engine = vec!["validate".into()]),
                "CAP005",
                "'validate' (class read) is not offered to tools",
            ),
            (
                Box::new(|c: &mut Capability| _ = c.owed.insert("radio".into(), "I0521".into())),
                "CAP006",
                "no surface 'radio'",
            ),
            (
                Box::new(|c: &mut Capability| _ = c.alias.insert("mcp".into(), "other".into())),
                "CAP018",
                "where its tool name is its name",
            ),
            (
                Box::new(|c: &mut Capability| _ = c.alias.insert("http".into(), "check".into())),
                "CAP018",
                "which does not offer it",
            ),
            (
                Box::new(|c: &mut Capability| _ = c.alias.insert("radio".into(), "x".into())),
                "CAP006",
                "no surface 'radio'",
            ),
            (
                Box::new(|c: &mut Capability| {
                    c.exposure.push("http".into());
                    c.alias.insert("http".into(), "Check".into());
                }),
                "CAP002",
                "alias 'Check'",
            ),
            (
                Box::new(|c: &mut Capability| c.version = 0),
                "CAP008",
                "below 1",
            ),
            (
                Box::new(|c: &mut Capability| c.param[0].ty = "date".into()),
                "CAP009",
                "no type 'date'",
            ),
            (
                Box::new(|c: &mut Capability| c.param[0].fill = Some("people".into())),
                "CAP010",
                "filled from 'people'",
            ),
            (
                Box::new(|c: &mut Capability| {
                    c.param[0].fill = Some("kinds".into());
                    c.param[0].options = vec![choice("a", "a")];
                }),
                "CAP010",
                "both a fill and its own options",
            ),
            (
                Box::new(|c: &mut Capability| {
                    c.param[0].fill = None;
                    c.param[0].options = vec![choice("a", " ")];
                }),
                "CAP016",
                "the option 'a' has no words",
            ),
            (
                Box::new(|c: &mut Capability| c.example.clear()),
                "CAP011",
                "the example has no",
            ),
            (
                Box::new(|c: &mut Capability| c.output = "{".into()),
                "CAP012",
                "output is not JSON",
            ),
            (
                Box::new(|c: &mut Capability| c.output = "[]".into()),
                "CAP012",
                "no schema of an object",
            ),
            (
                Box::new(|c: &mut Capability| c.cs.title = " ".into()),
                "CAP016",
                "in cs",
            ),
            (
                Box::new(|c: &mut Capability| c.param[0].en.help = String::new()),
                "CAP016",
                "in en",
            ),
        ];
        for (change, code, words) in cases {
            let (found, said) = refusal(&*change);
            // A renamed argument also leaves the example without it; every other change is refused
            // by its own code alone.
            assert!(found.contains(&code), "{code}: {said}");
            assert!(
                found.iter().all(|f| *f == code || *f == "CAP011"),
                "{code}: {said}"
            );
            assert!(said.contains(words), "{code}: {said}");
            assert!(said.contains(&format!("{CONTRACTS}/")), "{said}");
        }
    }

    #[test]
    fn two_capabilities_share_no_name_on_any_surface() {
        let one = load(Path::new(REPO)).unwrap().capabilities.remove(0);
        let mut two = vec![one.clone(), one.clone()];
        two[1].name = "check_plan_again".into();
        assert_eq!(check(&two), vec![]);
        let mut same = two.clone();
        same[1].name = one.name.clone();
        assert_eq!(codes(&check(&same)), ["CAP001"]);
        // On the HTTP host both are offered; one's alias is the other's name there.
        for t in &mut two {
            t.exposure.push("http".into());
        }
        let mut clash = two.clone();
        clash[1].alias.insert("http".into(), one.name.clone());
        let found = check(&clash);
        assert_eq!(codes(&found), ["CAP017"]);
        assert!(found[0]
            .to_string()
            .contains(&format!("'{}' names two capabilities on http", one.name)));
        // The clash is the same when the earlier one takes the later one's name as its alias.
        let mut clash = two.clone();
        clash[0]
            .alias
            .insert("http".into(), "check_plan_again".into());
        assert_eq!(codes(&check(&clash)), ["CAP017"]);
        // Distinct aliases, and an alias equal to a name on a surface the other is not on, pass.
        let mut fine = two.clone();
        fine[0].alias.insert("http".into(), "check".into());
        fine[1].alias.insert("http".into(), "recheck".into());
        assert_eq!(check(&fine), vec![]);
        assert_eq!(fine[0].name_on("http"), "check");
        assert_eq!(fine[0].name_on("mcp"), one.name);
    }

    #[test]
    fn every_capability_has_its_answer_and_every_handler_its_capability() {
        let of = |tag: &str, from: &'static str, to: &'static str| {
            let loaded = planted(tag, |root: &Path| edit(root, SIMULATION, from, to));
            let said: Vec<String> = loaded.findings.iter().map(ToString::to_string).collect();
            (codes(&loaded.findings), said.join("\n"))
        };
        let (found, said) = of("unwritten", "\"explain_run\"", "\"explain_walk\"");
        assert_eq!(found, ["CAP019", "CAP020"]);
        assert!(said.contains("nothing answers explain_walk"), "{said}");
        assert!(said.contains("is named explain_run"), "{said}");
        // An operation that answers a tool leaves its handler without one.
        let loaded = planted("twofold", |root: &Path| {
            edit(
                root,
                SIMULATION,
                "name = \"explain_run\"\n",
                "name = \"explain_run\"\nanswer = \"simulate\"\n",
            )
        });
        assert_eq!(codes(&loaded.findings), ["CAP020"]);
    }

    #[test]
    fn an_operation_offered_to_tools_has_its_tool() {
        let mut caps = load(Path::new(REPO)).unwrap().capabilities;
        assert_eq!(unbound(&caps), vec![]);
        caps.retain(|c| c.name != "draw_plan");
        let found = unbound(&caps);
        assert_eq!(codes(&found), ["CAP028"]);
        assert!(found[0].what.contains("project"), "{}", found[0]);
    }

    #[test]
    fn the_class_follows_the_engine_operations() {
        let mut c = load(Path::new(REPO)).unwrap().capabilities.remove(0);
        c.engine = vec![];
        assert_eq!(c.class(), "query");
        c.engine = vec!["plan_report".into()];
        assert_eq!(c.class(), "query");
        c.engine = vec!["plan_report".into(), "simulate".into()];
        assert_eq!(c.class(), "simulation");
        assert_eq!(
            c.behavior(),
            serde_json::json!({"class": "simulation", "effects": "none", "deterministic": true,
                               "cancellation": "before_and_after"})
        );
    }
}
