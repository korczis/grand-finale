//! The capability registry (ADR 0025).
//!
//! A capability is declared once, in its module's contract file
//! `registry/capabilities/<module>.toml`, and implemented once, by the export of the same name in
//! `site/static/js/capabilities/<module>.js`. `registry/capabilities.toml` composes the modules in
//! the order their capabilities are offered. A new capability is a record in its module's contract
//! file and a function in its handler file; a new module is those two files and one entry of the
//! composition. Nothing else names a capability: the generator, the executor and every transport
//! read what this file compiles.
//!
//! The compiler refuses every conflict it can see, each with a stable code ([`Finding`]), and
//! derives what is computable instead of asking for it: the id (`gf.<module>.<name>`), the class
//! (a capability that asks the engine to simulate is a simulation, any other a query), the module
//! that composes the handlers, and the registry's fingerprint (in `api.rs`, over the compiled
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
/// The folder of the modules' handler files.
pub const HANDLERS: &str = "site/static/js/capabilities";
/// The module that composes the handlers, written by `cargo xtask gen`.
pub const COMPOSED: &str = "site/static/js/gen/capabilities.js";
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
/// The types an argument may have; a plan is given as an object or as its JSON text.
const TYPES: [&str; 3] = ["string", "integer", "plan"];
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
    /// The surfaces that offer it. A surface it does not name never offers it; none means it is
    /// offered nowhere yet.
    #[serde(default)]
    pub exposure: Vec<String>,
    /// Its name on a surface where it is not its public name (`http`, `cli`).
    #[serde(default)]
    pub alias: BTreeMap<String, String>,
    /// The engine operations its handler may ask for.
    pub engine: Vec<String>,
    /// The result repeats text the caller gave.
    pub untrusted: bool,
    pub example: Map<String, Value>,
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
    pub pattern: Option<String>,
    pub min_length: Option<u32>,
    pub max_length: Option<u32>,
    pub minimum: Option<i64>,
    pub maximum: Option<i64>,
    pub cs: ParamText,
    pub en: ParamText,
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
/// | CAP007 | a capability offered on one surface twice |
/// | CAP008 | a contract version below 1 |
/// | CAP009 | an argument of an unknown type |
/// | CAP010 | an argument filled from a list the site does not have |
/// | CAP011 | an example without a required argument |
/// | CAP012 | a result schema that is no JSON Schema of an object |
/// | CAP013 | a module of the composition without its contract or handler file |
/// | CAP014 | a contract file the composition does not list |
/// | CAP015 | a module listed twice, or a name that is no module name |
/// | CAP016 | a text missing in a language |
/// | CAP017 | a name two capabilities share on one surface, through an alias |
/// | CAP018 | an alias on a surface that does not offer the capability, or where its tool name is its public name |
/// | CAP019 | a capability its module's handler file does not export |
/// | CAP020 | a handler file's export that no capability of its module declares |
/// | CAP021 | a tool record in `registry/tools.toml`, outside every module |
/// | CAP022 | a handler file that imports, re-exports from another file or requires |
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
    pub capabilities: Vec<Capability>,
    pub findings: Vec<Finding>,
}

/// The names a handler file exports: `export [async] function <name>`, `export const|let <name>`.
///
/// Every form of an export statement counts: a function (`async`, a generator), a `const`, `let`,
/// `var` or `class`, each name of an export list (`export { a, b as c }`, its exported name, also
/// over several lines), `default`, and `*` for a re-export of another file's names. A name nothing
/// declares is refused (CAP020), so no form hides a handler.
pub fn exports(js: &str) -> Vec<String> {
    let ident = |s: &str| -> String {
        s.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
            .collect()
    };
    let mut out = Vec::new();
    let mut lines = js.lines();
    while let Some(line) = lines.next() {
        let Some(l) = line.trim_start().strip_prefix("export") else {
            continue;
        };
        if !l.starts_with([' ', '{', '*']) {
            continue;
        }
        let l = l.trim_start();
        if l.starts_with("default") {
            out.push("default".into());
        } else if l.starts_with('*') {
            out.push("*".into());
        } else if let Some(mut list) = l.strip_prefix('{') {
            let mut names = String::new();
            loop {
                if let Some(end) = list.find('}') {
                    names.push_str(&list[..end]);
                    break;
                }
                names.push_str(list);
                names.push(',');
                match lines.next() {
                    Some(next) => list = next,
                    None => break,
                }
            }
            for item in names.split(',').map(str::trim).filter(|i| !i.is_empty()) {
                out.push(ident(item.rsplit(" as ").next().unwrap_or(item).trim()));
            }
        } else {
            let l = l.strip_prefix("async ").map_or(l, str::trim_start);
            let Some(rest) = ["function", "const ", "let ", "var ", "class "]
                .iter()
                .find_map(|k| l.strip_prefix(k))
            else {
                continue;
            };
            let name = ident(rest.trim_start().trim_start_matches('*').trim_start());
            if !name.is_empty() {
                out.push(name);
            }
        }
    }
    out
}

/// The lines of a handler file that reach outside it: an `import`, a re-export `from` another
/// file, a dynamic `import(` or a `require(`. Comment lines are not read. A handler gets the site's
/// data and the engine through its ctx and nothing else, so each such line is refused (CAP022).
pub fn reaches(js: &str) -> Vec<String> {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    // A word at a place where the language reads it as the keyword: what may stand before it, and
    // what must follow it after any spaces.
    let uses = |l: &str, word: &str, before: &dyn Fn(char) -> bool, then: &[char]| {
        l.match_indices(word).any(|(i, _)| {
            let prior = l[..i].chars().next_back();
            let next = l[i + word.len()..].trim_start().chars().next();
            prior.is_none_or(before) && next.is_some_and(|c| then.contains(&c))
        })
    };
    let word = |c: char| !ident(c);
    // `from` follows a name list's `}`, a `*` or a space, never a quote: `'from'` is a string.
    let clause = |c: char| c.is_whitespace() || c == '}' || c == '*';
    js.lines()
        .map(str::trim)
        .filter(|l| !(l.starts_with("//") || l.starts_with('*') || l.starts_with("/*")))
        .filter(|l| {
            let import =
                l.starts_with("import") && uses(l, "import", &word, &['{', '*', '\'', '"', '(']);
            import
                || uses(l, "from", &clause, &['\'', '"'])
                || uses(l, "import", &word, &['('])
                || uses(l, "require", &word, &['('])
        })
        .map(String::from)
        .collect()
}

/// A module's name, which is also a JavaScript identifier in the composed module.
fn module_name(m: &str) -> bool {
    let mut chars = m.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Reads the composition and every module it lists.
pub fn load(root: &Path) -> Result<Loaded, String> {
    let read = |file: &str| std::fs::read_to_string(root.join(file));
    let text = read(COMPOSITION).map_err(|e| format!("{COMPOSITION}: {e}"))?;
    let composition: Composition =
        toml::from_str(&text).map_err(|e| format!("{COMPOSITION}: {e}"))?;
    let mut findings = Vec::new();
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
        let handlers = format!("{HANDLERS}/{m}.js");
        if !root.join(&handlers).is_file() {
            let repair = "write its handlers, or take the module out of the composition";
            let why = format!("{handlers} is missing");
            findings.push(Finding::new("CAP013", COMPOSITION, &m, why, repair));
        }
        let contracts = format!("{CONTRACTS}/{m}.toml");
        match read(&contracts) {
            Ok(text) => {
                let file: Contracts =
                    toml::from_str(&text).map_err(|e| format!("{contracts}: {e}"))?;
                // Each capability is one export of its module's handler file, and each export one
                // capability: a handler nothing declares would be code no surface can reach.
                if let Ok(js) = read(&handlers) {
                    for line in reaches(&js) {
                        let what = format!("it reaches outside its file: `{line}`");
                        let repair =
                            "take what it needs from its ctx { read, ask, refuse }; import nothing";
                        findings.push(Finding::new("CAP022", &handlers, &m, what, repair));
                    }
                    let written = exports(&js);
                    let declared: Vec<&str> =
                        file.capability.iter().map(|c| c.name.as_str()).collect();
                    for name in declared.iter().filter(|n| !written.iter().any(|w| w == *n)) {
                        let what = format!("{handlers} exports no {name}");
                        let repair = format!("export async function {name}(args, ctx) from it");
                        findings.push(Finding::new(
                            "CAP019",
                            &handlers,
                            format!("gf.{m}.{name}"),
                            what,
                            repair,
                        ));
                    }
                    for name in written.iter().filter(|w| !declared.contains(&w.as_str())) {
                        let what = format!("{contracts} declares no {name}");
                        let repair = "declare it, or stop exporting it: a helper stays in its file";
                        findings.push(Finding::new(
                            "CAP020",
                            &handlers,
                            format!("gf.{m}.{name}"),
                            what,
                            repair,
                        ));
                    }
                }
                capabilities.extend(file.capability.into_iter().map(|mut c| {
                    c.module = m.clone();
                    c
                }));
            }
            Err(_) => {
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
    findings.sort();
    Ok(Loaded {
        modules,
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
/// name on every surface and an export of its handler file.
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
        for s in c
            .exposure
            .iter()
            .filter(|s| !SURFACES.contains(&s.as_str()))
        {
            let what = format!("there is no surface '{s}'");
            say(
                "CAP006",
                what,
                format!("name one of: {}", SURFACES.join(", ")),
            );
        }
        let surfaces: BTreeSet<&String> = c.exposure.iter().collect();
        if surfaces.len() != c.exposure.len() {
            let what = "it is offered on one surface twice".into();
            say(
                "CAP007",
                what,
                "name each surface that offers it once".into(),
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

/// The module that composes the handlers: one import per module, in the composition's order.
pub fn composed(modules: &[String]) -> String {
    let mut s = String::from(
        "// Generated by `cargo xtask gen` from registry/capabilities.toml (ADR 0025); do not edit.\n\
         // A module's handlers are the exports of site/static/js/capabilities/<module>.js.\n",
    );
    for m in modules {
        s.push_str(&format!("import * as {m} from '../capabilities/{m}.js';\n"));
    }
    s.push_str(&format!(
        "\nexport const MODULES = Object.freeze({{{}}});\n",
        if modules.is_empty() {
            String::new()
        } else {
            format!(" {} ", modules.join(", "))
        }
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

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
        for dir in [CONTRACTS, HANDLERS] {
            for e in std::fs::read_dir(Path::new(REPO).join(dir))
                .unwrap()
                .flatten()
            {
                copy(&format!("{dir}/{}", e.file_name().to_string_lossy()));
            }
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
            assert!(
                c.id().starts_with(&format!("gf.{}.", c.module)),
                "{}",
                c.id()
            );
            assert_eq!(c.file(), format!("{CONTRACTS}/{}.toml", c.module));
        }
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
        assert_eq!(codes(&loaded.findings), ["CAP013", "CAP013"]);
        let said: Vec<&str> = loaded.findings.iter().map(|f| f.what.as_str()).collect();
        assert_eq!(
            said,
            [
                format!("{CONTRACTS}/moon.toml is missing"),
                format!("{HANDLERS}/moon.js is missing")
            ]
        );
        let loaded = planted("orphan", |root| {
            let file = root.join(CONTRACTS).join("moon.toml");
            std::fs::write(file, "capability = []\n").unwrap();
        });
        assert_eq!(codes(&loaded.findings), ["CAP014"]);
        assert!(loaded.findings[0].repair.contains("\"moon\""));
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
            // An operation that only reads or simulates is still not a tool's unless the engine's
            // table offers it to tools.
            (
                Box::new(|c: &mut Capability| c.engine = vec!["evaluate".into()]),
                "CAP005",
                "'evaluate' (class simulate) is not offered to tools",
            ),
            (
                Box::new(|c: &mut Capability| c.exposure.push("radio".into())),
                "CAP006",
                "no surface 'radio'",
            ),
            (
                Box::new(|c: &mut Capability| _ = c.alias.insert("mcp".into(), "other".into())),
                "CAP018",
                "where its tool name is its name",
            ),
            (
                Box::new(|c: &mut Capability| _ = c.alias.insert("cli".into(), "check".into())),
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
                    c.exposure.push("cli".into());
                    c.alias.insert("cli".into(), "Check".into());
                }),
                "CAP002",
                "alias 'Check'",
            ),
            (
                Box::new(|c: &mut Capability| c.exposure.push(c.exposure[0].clone())),
                "CAP007",
                "on one surface twice",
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
        // On the command line both are offered; one's alias is the other's name there.
        for t in &mut two {
            t.exposure.push("cli".into());
        }
        let mut clash = two.clone();
        clash[1].alias.insert("cli".into(), one.name.clone());
        let found = check(&clash);
        assert_eq!(codes(&found), ["CAP017"]);
        assert!(found[0]
            .to_string()
            .contains(&format!("'{}' names two capabilities on cli", one.name)));
        // The clash is the same when the earlier one takes the later one's name as its alias.
        let mut clash = two.clone();
        clash[0]
            .alias
            .insert("cli".into(), "check_plan_again".into());
        assert_eq!(codes(&check(&clash)), ["CAP017"]);
        // Distinct aliases, and an alias equal to a name on a surface the other is not on, pass.
        let mut fine = two.clone();
        fine[0].alias.insert("cli".into(), "check".into());
        fine[1].alias.insert("cli".into(), "recheck".into());
        assert_eq!(check(&fine), vec![]);
        assert_eq!(fine[0].name_on("cli"), "check");
        assert_eq!(fine[0].name_on("mcp"), one.name);
    }

    #[test]
    fn every_capability_has_its_handler_and_every_handler_its_capability() {
        let js = "export async function a(x) {}\nexport function b() {}\nexport const c = 1;\n\
                  export let d;\nconst e = 2;\n  export function f() {}\nexport default g;\n\
                  export function* h() {}\nexport async function *i() {}\nexport var j;\n\
                  export class K {}\nexport { l, m as n };\nexport {\n  o,\n  p as q,\n};\n\
                  export * from './x.js';\nexported();\nexport{r}\n";
        assert_eq!(
            exports(js),
            [
                "a", "b", "c", "d", "f", "default", "h", "i", "j", "K", "l", "n", "o", "q", "*",
                "r"
            ]
        );
        // What reaches outside the file, whatever its form; comments and look-alikes do not.
        let out = "import x from './a.js';\nimport './b.js';\nimport{c}from\"./c.js\";\n\
                   export * from './d.js';\n} from \"./e.js\";\nconst f = await import('./f.js');\n\
                   const g = require('g');\nimport * as h from './h.js';\n";
        assert_eq!(reaches(out).len(), 8, "{:?}", reaches(out));
        let inside = "// it imports nothing from 'anywhere'\n * from 'a comment'\n/* import x */\n\
                      const important = 1;\nconst s = 'went from here';\nconst t = imported('x');\n\
                      const fromage = 'from';\n";
        assert_eq!(reaches(inside), Vec::<String>::new());
        let handlers = |text: &'static str| {
            move |root: &Path| std::fs::write(root.join(HANDLERS).join("plan.js"), text).unwrap()
        };
        let loaded = planted("nohandler", handlers("export async function other() {}\n"));
        let said: Vec<String> = loaded.findings.iter().map(ToString::to_string).collect();
        assert_eq!(codes(&loaded.findings), ["CAP019", "CAP020"], "{said:?}");
        assert!(said[0].contains("exports no validate_plan"), "{said:?}");
        assert!(said[1].contains("declares no other"), "{said:?}");
        // A handler that brings code from elsewhere is refused, even when its exports fit.
        let loaded = planted(
            "importer",
            handlers("import { x } from './x.js';\nexport async function validate_plan() {}\n"),
        );
        let said: Vec<String> = loaded.findings.iter().map(ToString::to_string).collect();
        assert_eq!(codes(&loaded.findings), ["CAP022"], "{said:?}");
        assert!(said[0].contains("reaches outside its file: `import { x } from './x.js';`"));
    }

    #[test]
    fn the_class_follows_the_engine_operations() {
        let mut c = load(Path::new(REPO)).unwrap().capabilities.remove(0);
        c.engine = vec![];
        assert_eq!(c.class(), "query");
        c.engine = vec!["validate".into()];
        assert_eq!(c.class(), "query");
        c.engine = vec!["validate".into(), "simulate".into()];
        assert_eq!(c.class(), "simulation");
        assert_eq!(
            c.behavior(),
            serde_json::json!({"class": "simulation", "effects": "none", "deterministic": true,
                               "cancellation": "before_and_after"})
        );
    }

    #[test]
    fn the_composed_module_imports_each_module_once_in_order() {
        let text = composed(&["plan".into(), "catalog".into()]);
        let imports: Vec<&str> = text.lines().filter(|l| l.starts_with("import")).collect();
        assert_eq!(
            imports,
            [
                "import * as plan from '../capabilities/plan.js';",
                "import * as catalog from '../capabilities/catalog.js';"
            ]
        );
        assert!(text.ends_with("export const MODULES = Object.freeze({ plan, catalog });\n"));
        assert!(composed(&[]).ends_with("export const MODULES = Object.freeze({});\n"));
    }
}
