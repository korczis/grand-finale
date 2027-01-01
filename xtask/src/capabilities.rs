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
/// The types an argument may have; a plan and a connector's binding are given as an object or as
/// their JSON text.
const TYPES: [&str; 4] = ["string", "integer", "plan", "binding"];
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
    /// The engine operation whose answer is its answer (ADR 0028): it then has no handler, and only
    /// such a capability can be offered on the command line.
    pub answer: Option<String>,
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
    /// Its allowed values with their words, when the site has no list of them.
    #[serde(default)]
    pub options: Vec<Choice>,
    pub pattern: Option<String>,
    pub min_length: Option<u32>,
    pub max_length: Option<u32>,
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
/// | CAP023 | an `answer` that is not the one engine operation the capability binds |
/// | CAP024 | a capability offered on the command line without an `answer` |
/// | CAP025 | error codes that are not the engine's, or one that exits as a success |
/// | CAP026 | surfaces that are not the known ones, in their order, or one without its words |
/// | CAP027 | a debt to an issue that is closed or not in the plan, or for a surface nobody built |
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
    /// The modules with a handler file: those with a capability the engine does not answer.
    pub handled: Vec<String>,
    pub surfaces: Vec<Surface>,
    pub errors: Vec<CallError>,
    pub capabilities: Vec<Capability>,
    pub findings: Vec<Finding>,
}

/// One token of a handler file, as a lexer reads it: comments are skipped, and a string, a
/// template literal or a regular expression is one token, so nothing written inside one is read
/// as code.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    /// A name, a keyword or a number.
    Word(String),
    /// One punctuation character. A template literal's `${` is a `{` and the `}` that closes it a
    /// `}`, so the expression inside keeps the depth of what surrounds it.
    Punct(char),
    /// A string literal's text, without its quotes.
    Str(String),
    /// A template literal or a regular expression.
    Lit,
}

/// The keywords after which a `/` starts a regular expression, not a division.
const BEFORE_OPERAND: [&str; 14] = [
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
];

/// Whether the token before a `/` ends an operand, so that the `/` divides.
fn divides(before: Option<&(Tok, usize)>) -> bool {
    match before {
        None => false,
        Some((Tok::Word(w), _)) => !BEFORE_OPERAND.contains(&w.as_str()),
        Some((Tok::Punct(p), _)) => matches!(p, ')' | ']' | '}'),
        Some((Tok::Str(_) | Tok::Lit, _)) => true,
    }
}

/// Reads a template literal's text from `i` to its closing backtick (false) or to its next `${`
/// (true), and leaves `i` after it.
fn template_text(c: &[char], i: &mut usize, line: &mut usize) -> bool {
    while let Some(&ch) = c.get(*i) {
        *i += 1;
        match ch {
            '\\' => {
                if c.get(*i) == Some(&'\n') {
                    *line += 1;
                }
                *i += 1;
            }
            '`' => return false,
            '$' if c.get(*i) == Some(&'{') => {
                *i += 1;
                return true;
            }
            '\n' => *line += 1,
            _ => {}
        }
    }
    false
}

/// The tokens of a handler file, each with the line it starts on.
///
/// A `/` starts a regular expression where an operand is expected, as a lexer without a parser
/// tells: at the start, after punctuation other than `)`, `]` and `}`, or after a keyword such as
/// `return`. A regular expression right after `if (...)` or a block's `}` is therefore read as a
/// division. A string or a regular expression ends at the end of its line, as in the language, so
/// such a misreading hides at most the rest of that line; the module's real exports meet the
/// registry again at run time (gf-tools.js), where no way of writing a file escapes.
fn tokens(js: &str) -> Vec<(Tok, usize)> {
    let c: Vec<char> = js.chars().collect();
    let name = |ch: char| ch.is_alphanumeric() || ch == '_' || ch == '$';
    let mut out: Vec<(Tok, usize)> = Vec::new();
    let (mut i, mut line, mut braces) = (0, 1, 0usize);
    // The brace depth inside each `${` of a template literal that is still open.
    let mut holes: Vec<usize> = Vec::new();
    while let Some(&ch) = c.get(i) {
        let next = c.get(i + 1).copied();
        match ch {
            '\n' => {
                line += 1;
                i += 1;
            }
            _ if ch.is_whitespace() => i += 1,
            '/' if next == Some('/') => {
                while c.get(i).is_some_and(|&x| x != '\n') {
                    i += 1;
                }
            }
            '/' if next == Some('*') => {
                i += 2;
                while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i += 2;
            }
            '/' if !divides(out.last()) => {
                let (start, mut class) = (line, false);
                i += 1;
                while let Some(&x) = c.get(i) {
                    if x == '\n' {
                        break;
                    }
                    i += 1;
                    match x {
                        '\\' if c.get(i).is_some_and(|&y| y != '\n') => i += 1,
                        '[' => class = true,
                        ']' => class = false,
                        '/' if !class => break,
                        _ => {}
                    }
                }
                while c.get(i).is_some_and(|&x| name(x)) {
                    i += 1;
                }
                out.push((Tok::Lit, start));
            }
            '\'' | '"' => {
                let (start, mut text) = (line, String::new());
                i += 1;
                while let Some(&x) = c.get(i) {
                    if x == '\n' {
                        break;
                    }
                    i += 1;
                    if x == ch {
                        break;
                    }
                    text.push(x);
                    if let Some(&y) = c.get(i).filter(|_| x == '\\') {
                        line += usize::from(y == '\n');
                        text.push(y);
                        i += 1;
                    }
                }
                out.push((Tok::Str(text), start));
            }
            '`' | '}' if ch == '`' || holes.last() == Some(&braces) => {
                if ch == '`' {
                    out.push((Tok::Lit, line));
                } else {
                    holes.pop();
                    braces -= 1;
                    out.push((Tok::Punct('}'), line));
                }
                i += 1;
                if template_text(&c, &mut i, &mut line) {
                    braces += 1;
                    holes.push(braces);
                    out.push((Tok::Punct('{'), line));
                }
            }
            _ if name(ch) => {
                let start = i;
                while c.get(i).is_some_and(|&x| name(x)) {
                    i += 1;
                }
                out.push((Tok::Word(c[start..i].iter().collect()), line));
            }
            _ => {
                match ch {
                    '{' => braces += 1,
                    '}' => braces = braces.saturating_sub(1),
                    _ => {}
                }
                out.push((Tok::Punct(ch), line));
                i += 1;
            }
        }
    }
    out
}

/// The word at `k`, if the token there is one.
fn word_at(t: &[(Tok, usize)], k: usize) -> Option<&str> {
    match t.get(k) {
        Some((Tok::Word(w), _)) => Some(w),
        _ => None,
    }
}

/// Whether the token at `k` is the punctuation `p`.
fn punct_at(t: &[(Tok, usize)], k: usize, p: char) -> bool {
    matches!(t.get(k), Some((Tok::Punct(q), _)) if *q == p)
}

/// Whether the token at `k` names a property: it follows a `.`.
fn property(t: &[(Tok, usize)], k: usize) -> bool {
    k > 0 && punct_at(t, k - 1, '.')
}

/// Moves `j` over an expression: to the first of `stops` outside any bracket, to a bracket that
/// closes one opened before the expression, or to an `export` or `import` statement, which no
/// expression holds.
fn skip(t: &[(Tok, usize)], j: &mut usize, stops: &[char]) {
    let mut depth = 0usize;
    while let Some((tok, _)) = t.get(*j) {
        match tok {
            Tok::Punct(p) if depth == 0 && stops.contains(p) => return,
            Tok::Punct('{' | '(' | '[') => depth += 1,
            Tok::Punct('}' | ')' | ']') => {
                if depth == 0 {
                    return;
                }
                depth -= 1;
            }
            Tok::Word(w)
                if depth == 0
                    && (w == "export" || w == "import")
                    && !property(t, *j)
                    && !punct_at(t, *j + 1, '(')
                    && !punct_at(t, *j + 1, '.') =>
            {
                return;
            }
            _ => {}
        }
        *j += 1;
    }
}

/// Reads one binding from `j` into `out`: a name, an object pattern (`{ a, b: c, d = 1, ...e }`)
/// or an array pattern (`[f, , g = 2, ...h]`), nested as deep as it is written; `j` ends after
/// it. False when it is none of these.
fn bindings(t: &[(Tok, usize)], j: &mut usize, out: &mut Vec<String>) -> bool {
    let close = match t.get(*j) {
        Some((Tok::Word(w), _)) => {
            out.push(w.clone());
            *j += 1;
            return true;
        }
        Some((Tok::Punct('{'), _)) => '}',
        Some((Tok::Punct('['), _)) => ']',
        _ => return false,
    };
    *j += 1;
    loop {
        if punct_at(t, *j, close) {
            *j += 1;
            return true;
        }
        if punct_at(t, *j, ',') {
            *j += 1;
            continue;
        }
        // A property's key, unless it is a shorthand (`a`, `a = 1`): `key:`, `"key":`, `[key]:`.
        let keyed = if close != '}' {
            false
        } else if punct_at(t, *j, '[') {
            *j += 1;
            skip(t, j, &[']']);
            *j += 1;
            true
        } else if matches!(t.get(*j), Some((Tok::Word(_) | Tok::Str(_), _)))
            && punct_at(t, *j + 1, ':')
        {
            *j += 1;
            true
        } else {
            false
        };
        if keyed {
            if !punct_at(t, *j, ':') {
                return false;
            }
            *j += 1;
        }
        while punct_at(t, *j, '.') {
            *j += 1;
        }
        if !bindings(t, j, out) {
            return false;
        }
        if punct_at(t, *j, '=') {
            *j += 1;
            skip(t, j, &[',', close]);
        }
    }
}

/// Reads the declarations of a `const`, `let` or `var` from `j`: each binding's names, over every
/// declaration of its list.
fn declarators(t: &[(Tok, usize)], mut j: usize, out: &mut Vec<String>) -> bool {
    loop {
        if !bindings(t, &mut j, out) {
            return false;
        }
        if punct_at(t, j, '=') {
            j += 1;
            skip(t, &mut j, &[',', ';']);
        }
        if !punct_at(t, j, ',') {
            return true;
        }
        j += 1;
    }
}

/// Reads an export list from `j`, right after its `{`: each item's exported name, the one after
/// `as` where there is one.
fn names(t: &[(Tok, usize)], mut j: usize, out: &mut Vec<String>) -> bool {
    let text = |j: usize| match t.get(j) {
        Some((Tok::Word(w) | Tok::Str(w), _)) => Some(w.clone()),
        _ => None,
    };
    loop {
        if punct_at(t, j, '}') {
            return true;
        }
        if punct_at(t, j, ',') {
            j += 1;
            continue;
        }
        let Some(mut name) = text(j) else {
            return false;
        };
        j += 1;
        if word_at(t, j) == Some("as") {
            let Some(alias) = text(j + 1) else {
                return false;
            };
            name = alias;
            j += 2;
        }
        out.push(name);
    }
}

/// Reads one export statement, from `j` right after its `export`, into `out`; false when its
/// form is not one this check knows.
fn exported(t: &[(Tok, usize)], mut j: usize, out: &mut Vec<String>) -> bool {
    if word_at(t, j) == Some("async") {
        j += 1;
        if word_at(t, j) != Some("function") {
            return false;
        }
    }
    match word_at(t, j) {
        Some("default") => {
            out.push("default".into());
            true
        }
        Some("function" | "class") => {
            j += 1;
            if punct_at(t, j, '*') {
                j += 1;
            }
            match word_at(t, j) {
                Some(name) => {
                    out.push(name.to_string());
                    true
                }
                None => false,
            }
        }
        Some("const" | "let" | "var") => declarators(t, j + 1, out),
        Some(_) => false,
        None if punct_at(t, j, '*') => {
            out.push("*".into());
            true
        }
        None => punct_at(t, j, '{') && names(t, j + 1, out),
    }
}

/// The names a handler file exports.
///
/// Every `export` at the top of the file is read as the language reads it, whatever comments or
/// line breaks stand between its words: a function (`async`, a generator), a `class`, every name
/// a `const`, `let` or `var` declares (each of a list, and each of a destructuring pattern), each
/// name of an export list (`export { a, b as c }`, its exported name), `default`, and `*` for a
/// re-export of another file's names. An `export` in a form this check does not know gives a
/// name that says so, which no capability declares (CAP020), so no form hides a handler.
pub fn exports(js: &str) -> Vec<String> {
    let t = tokens(js);
    let mut out = Vec::new();
    let mut depth = 0usize;
    for (k, (tok, line)) in t.iter().enumerate() {
        match tok {
            Tok::Punct('{' | '(' | '[') => depth += 1,
            Tok::Punct('}' | ')' | ']') => depth = depth.saturating_sub(1),
            Tok::Word(w) if w == "export" && depth == 0 && !property(&t, k) => {
                let read = exported(&t, k + 1, &mut out);
                if !read {
                    out.push(format!(
                        "(the export on line {line}, in a form this check cannot read)"
                    ));
                }
            }
            _ => {}
        }
    }
    out
}

/// What in a handler file reaches outside it: an `import` in any form (`import x from`,
/// `import { .. }`, `import * as`, `import '..'`, `import(`), a re-export `from` another file, or
/// a `require(`, each once, with the lines its statement spans. The file is read as a lexer reads
/// the language: a comment is not read, a string or a regular expression is not code, and a
/// statement counts whatever comments or line breaks stand between its words. A handler gets the
/// site's data and the engine through its ctx and nothing else, so each is refused (CAP022).
pub fn reaches(js: &str) -> Vec<String> {
    let t = tokens(js);
    let lines: Vec<&str> = js.lines().collect();
    let string = |k: usize| matches!(t.get(k), Some((Tok::Str(_), _)));
    let mut starts = Vec::new();
    let mut out = Vec::new();
    for k in 0..t.len() {
        if property(&t, k) {
            continue;
        }
        let (start, end) = match word_at(&t, k) {
            // `import.meta` names this file, and `import:` is a property's key.
            Some("import") if !punct_at(&t, k + 1, '.') && !punct_at(&t, k + 1, ':') => {
                let end = if punct_at(&t, k + 1, '(') {
                    k + 1
                } else {
                    (k + 1..t.len())
                        .find(|&e| string(e) || punct_at(&t, e, ';'))
                        .unwrap_or(t.len() - 1)
                };
                (k, end)
            }
            Some("require") if punct_at(&t, k + 1, '(') => (k, k + 1),
            // A `from` belongs to the import or export statement it ends.
            Some("from") if string(k + 1) => {
                let start = (0..k)
                    .rev()
                    .take_while(|&s| !punct_at(&t, s, ';'))
                    .find(|&s| {
                        matches!(word_at(&t, s), Some("import" | "export")) && !property(&t, s)
                    })
                    .unwrap_or(k);
                (start, k + 1)
            }
            _ => continue,
        };
        if starts.contains(&start) {
            continue;
        }
        starts.push(start);
        let (first, last) = (t[start].1, t[end].1.min(lines.len()));
        let text: Vec<&str> = lines[first - 1..last]
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        out.push(text.join(" "));
    }
    out
}

/// A module's name, which is also a JavaScript identifier in the composed module.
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
    for o in gf_wasm::OPERATIONS {
        if let Some(gf_wasm::Why::Owed(issue)) = o.kept() {
            owed.push(("crates/gf-wasm/src/lib.rs".into(), o.name.into(), issue));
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
    let mut handled = Vec::new();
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
        let contracts = format!("{CONTRACTS}/{m}.toml");
        let file: Option<Contracts> = match read(&contracts) {
            Ok(text) => Some(toml::from_str(&text).map_err(|e| format!("{contracts}: {e}"))?),
            Err(_) => None,
        };
        // A module the engine answers for has no handler file; a file it still has is read below,
        // and each of its exports is refused.
        let needs = |f: &Contracts| f.capability.iter().any(|c| c.answer.is_none());
        let written = root.join(&handlers).is_file();
        if !written && file.as_ref().is_none_or(needs) {
            let repair = "write its handlers, or take the module out of the composition";
            let why = format!("{handlers} is missing");
            findings.push(Finding::new("CAP013", COMPOSITION, &m, why, repair));
        }
        if written {
            handled.push(m.clone());
        }
        match file {
            Some(file) => {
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
                    let own = file.capability.iter().filter(|c| c.answer.is_none());
                    let declared: Vec<&str> = own.map(|c| c.name.as_str()).collect();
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
                    c.exposure = offered_on(&composition.surface, &c.owed);
                    c
                }));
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
    findings.extend(debts(root, &composition.surface, &capabilities));
    findings.sort();
    Ok(Loaded {
        modules,
        handled,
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
        if c.answer.is_none() && c.exposure.iter().any(|s| s == "cli") {
            let what = "the command line cannot run a handler written in JavaScript".into();
            let repair = "move its answer into the engine and name it in answer, or owe it: \
                          owed.cli = \"<open issue>\""
                .into();
            say("CAP024", what, repair);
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
        for issue in ["I0482", "I0521", "I0538"] {
            copy(&format!("{ISSUES}/{issue}.yaml"));
        }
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
        assert_eq!(of("search_site").exposure, ["console", "webmcp", "mcp"]);
        let said = |tag: &str, file: &'static str, from: &'static str, to: &'static str| {
            let loaded = planted(tag, |root: &Path| edit(root, file, from, to));
            let all = check(&loaded.capabilities).into_iter();
            let all = all.chain(loaded.findings).map(|f| f.to_string());
            all.collect::<Vec<_>>().join("\n")
        };
        let debt = "owed.cli = \"I0521\"\n";
        // Without its debt the tool is offered where it cannot run.
        let one = said("undeclared", SIMULATION, debt, "");
        assert!(one.contains("CAP024") && one.contains("owed.cli"), "{one}");
        let one = said("nobody", SIMULATION, debt, "owed.cli = \"I9999\"\n");
        assert!(one.contains("I9999, which is not in the plan"), "{one}");
        let one = said(
            "unbuilt",
            SIMULATION,
            debt,
            "owed = { cli = \"I0521\", http = \"I0482\" }\n",
        );
        assert!(one.contains("it owes http, which is not built"), "{one}");
        let closed = planted("closed", |root: &Path| {
            let file = root.join(ISSUES).join("I0538.yaml");
            let text = std::fs::read_to_string(&file).unwrap();
            std::fs::write(file, format!("{text}completed_at: 2027-01-01\n")).unwrap();
        });
        assert!(closed.findings.iter().all(|f| f.code == "CAP027"));
        let said = closed.findings.iter().map(ToString::to_string);
        let said: Vec<String> = said.collect();
        assert!(
            said.iter()
                .any(|s| s.contains("describe") && s.contains("is closed")),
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

    /// Changes one word of a file of the planted registry.
    fn edit(root: &Path, file: &str, from: &str, to: &str) {
        let path = root.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file}: {from}");
        std::fs::write(path, text.replacen(from, to, 1)).unwrap();
    }

    const PLAN: &str = "registry/capabilities/plan.toml";
    const SIMULATION: &str = "registry/capabilities/simulation.toml";
    const ANSWER: &str = "answer = \"plan_report\"\n";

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

    /// What the engine answers has no handler: a file is not asked for, and one that is there may
    /// not stand in for the engine.
    #[test]
    fn a_capability_the_engine_answers_has_no_handler() {
        let loaded = load(Path::new(REPO)).unwrap();
        assert!(loaded.modules.contains(&"plan".to_string()));
        assert!(!loaded.handled.contains(&"plan".to_string()));
        let loaded = planted("shadow", |root| {
            let js = "export async function validate_plan() {}\n";
            std::fs::write(root.join(HANDLERS).join("plan.js"), js).unwrap();
        });
        assert_eq!(codes(&loaded.findings), ["CAP020"]);
        let loaded = planted("bare", |root| edit(root, PLAN, ANSWER, ""));
        assert_eq!(codes(&loaded.findings), ["CAP013"]);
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
            (
                Box::new(|c: &mut Capability| c.exposure.push("cli".into())),
                "CAP024",
                "cannot run a handler",
            ),
            // An operation that only reads or simulates is still not a tool's unless the engine's
            // table offers it to tools.
            (
                Box::new(|c: &mut Capability| c.engine = vec!["evaluate".into()]),
                "CAP005",
                "'evaluate' (class simulate) is not offered to tools",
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
        let inside =
            "// it imports nothing from 'anywhere'\n/*\n * from 'a comment'\n */\n/* import x */\n\
                      const important = 1;\nconst s = 'went from here';\nconst t = imported('x');\n\
                      const fromage = 'from';\n";
        assert_eq!(reaches(inside), Vec::<String>::new());
        let handlers = |text: &'static str| {
            move |root: &Path| {
                edit(root, PLAN, ANSWER, "");
                std::fs::write(root.join(HANDLERS).join("plan.js"), text).unwrap()
            }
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
    fn a_statement_counts_whatever_comments_or_line_breaks_stand_in_it() {
        // The review of #167 (N1): each of these escaped the reading line by line.
        for (js, said) in [
            (
                "/* c */ import { x } from './x.js';\n",
                "/* c */ import { x } from './x.js';",
            ),
            (
                "import\n* as h from './h.js';\n",
                "import * as h from './h.js';",
            ),
            (
                "export\n* from './plan.js';\n",
                "export * from './plan.js';",
            ),
            ("import\n'./x.js';\n", "import './x.js';"),
            (
                "const v = 'http://x'; import('./y.js');\n",
                "const v = 'http://x'; import('./y.js');",
            ),
            (
                "const w = a / b; require('z');\n",
                "const w = a / b; require('z');",
            ),
            (
                "/*\n */ export { a } from './a.js';\n",
                "*/ export { a } from './a.js';",
            ),
            // A regular expression or a string ends at its line's end, and so does what it hid.
            ("const q = /abc\nimport('./y.js');\n", "import('./y.js');"),
            ("const r = /a\\\nimport('./x.js');\n", "import('./x.js');"),
            ("const s = 'abc\nimport('./z.js');\n", "import('./z.js');"),
            // An import the file ends in is refused too.
            ("const t = 1;\nimport x\n", "import x"),
        ] {
            assert_eq!(reaches(js), [said], "{js:?}");
        }
        // A comment, a string, a template literal, a regular expression or a property is no reach.
        let inside = "/*\n import { x } from './x.js';\n */\nconst re = /import('x')|from 'y'/;\n\
                      const u = `from '${a}' import('b')`;\nconst o = { import: 1 }.import;\n\
                      const m = import.meta.url;\nconst d = n / 2 / k; // import('c')\n";
        assert_eq!(reaches(inside), Vec::<String>::new());
        // A `/` opens a regular expression where an operand is expected, and divides after one.
        let more = "/import('a')/.test(s);\nfunction f() { return /import('b')/; }\n\
                    const r = /a\\/b[/]import('c')/gi;\nconst q = 'a' / 2 + `b` / 3 + (c) / 4;\n\
                    const e = 'it\\'s import(\"d\")';\nconst w = `${ {a: 1}.a } import('e')`;\n\
                    const x = `\\` import('f')`;\nconst require = from; y.from('g');\n\
                    /* import('h')";
        assert_eq!(reaches(more), Vec::<String>::new());
        assert_eq!(reaches("const s = `import('i')"), Vec::<String>::new());
        for (js, names) in [
            ("export /* c */ async function evil() {}\n", vec!["evil"]),
            ("export\nasync function evil2() {}\n", vec!["evil2"]),
            ("export const a = 1, b = 2;\n", vec!["a", "b"]),
            (
                "export const { c, d: e, ...f } = g, [h, , i = 1, ...[j]] = k;\n",
                vec!["c", "e", "f", "h", "i", "j"],
            ),
            (
                "export const l = (m, n) => m + n, o = { p: [1, 2], q: f(3, 4) };\n",
                vec!["l", "o"],
            ),
            (
                "export let r = `${s, t}`, u = /,/g, v = 'w, x';\n",
                vec!["r", "u", "v"],
            ),
            (
                "export const { 'y z': y, [key]: z = 1 } = obj;\n",
                vec!["y", "z"],
            ),
            ("export { a1 as \"b c\" };\n", vec!["b c"]),
            (
                "export const d1 = 1\nexport const e1 = 2\n",
                vec!["d1", "e1"],
            ),
            (
                "const f1 = { export: 1 }.export;\n// export function g1() {}\n",
                vec![],
            ),
            (
                "const h1 = 'export function i1() {}';\n/* export const j1 = 1; */\n",
                vec![],
            ),
            // What ends a declaration: its own `,` or `;`, a bracket it did not open, a statement.
            ("export const p1 = 1 )\n", vec!["p1"]),
            (
                "export const q1 = import('x'), q2 = import.meta, q3 = o.export, q4 = 1;\n",
                vec!["q1", "q2", "q3", "q4"],
            ),
        ] {
            assert_eq!(exports(js), names, "{js:?}");
        }
        // An export in a form this check cannot read is a name nothing declares, so it is refused.
        let unread = "(the export on line 1, in a form this check cannot read)";
        for js in [
            "export foo;\n",
            "export const = 1;\n",
            "export async () => 1;\n",
            "export { a as };\n",
            "export { * };\n",
            "export function () {}\n",
            "export const { [k] } = o;\n",
            "export const { a: } = o;\n",
            "export const { 'a' } = o;\n",
        ] {
            assert_eq!(exports(js), [unread], "{js:?}");
        }
        // Lines are counted through every template literal, string and comment.
        let at = |n: &str| unread.replace("line 1", &format!("line {n}"));
        assert_eq!(exports("\n\nexport =\n"), [at("3")]);
        assert_eq!(exports("const s = `x\n\\\ny`;\nexport foo;\n"), [at("4")]);
        assert_eq!(exports("const s = 'a\\\nb';\nexport foo;\n"), [at("3")]);
        assert_eq!(exports("/*\n\n*/ export foo;\n"), [at("3")]);
        let loaded = planted("declarators", |root: &Path| {
            let js = "export async function validate_plan() {}\nexport const a = 1, b = 2;\n";
            edit(root, PLAN, ANSWER, "");
            std::fs::write(root.join(HANDLERS).join("plan.js"), js).unwrap();
        });
        let said: Vec<String> = loaded.findings.iter().map(ToString::to_string).collect();
        assert_eq!(codes(&loaded.findings), ["CAP020", "CAP020"], "{said:?}");
        assert!(
            said[0].contains("declares no a") && said[1].contains("declares no b"),
            "{said:?}"
        );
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
