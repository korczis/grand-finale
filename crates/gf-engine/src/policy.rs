//! The Rhai policy host. A policy proposes; the host validates the proposal and enforces.
//!
//! What a policy gets:
//! - one argument, `ctx`, a map of integers, strings and booleans the host built from validated
//!   state (no evidence payloads, no keys, no addresses);
//! - the Rhai core and standard packages, minus `eval`, printing, imports and time
//!   (`no_time`), with no host function registered: no filesystem, network, shell, credentials,
//!   clock or randomness exist in the engine at all;
//! - limits: [`LIMITS`] operations, call depth, expression depth, string, array and map sizes,
//!   zero modules.
//!
//! The host calls functions with `eval_ast(false)`: a module's top-level statements are never
//! evaluated and functions cannot see a global scope, so a module has no ambient state and every
//! call is a pure function of `ctx`. Every failure (compile error,
//! missing function, wrong return type, a limit hit) is normalized to [`PolicyError`], which the
//! evaluator turns into the explicit outcome `unknown`.

use rhai::{CallFnOptions, Dynamic, Engine, EvalAltResult, Map, Scope, AST};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Limits {
    pub max_operations: u64,
    pub max_call_levels: usize,
    pub max_expr_depth: usize,
    pub max_fn_expr_depth: usize,
    pub max_string_size: usize,
    pub max_array_size: usize,
    pub max_map_size: usize,
    pub max_modules: usize,
}

pub const LIMITS: Limits = Limits {
    max_operations: 20_000,
    max_call_levels: 16,
    max_expr_depth: 32,
    max_fn_expr_depth: 16,
    max_string_size: 256,
    max_array_size: 64,
    max_map_size: 64,
    max_modules: 0,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicyError {
    /// `compile`, `missing_function`, `operation_limit`, `size_limit`,
    /// `depth_limit`, `module_refused`, `wrong_type`, `runtime`.
    pub code: String,
    pub message: String,
}

impl PolicyError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        PolicyError {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// A context value passed to a policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum CtxValue {
    Int(i64),
    Str(String),
    Bool(bool),
    List(Vec<String>),
}

pub type Ctx = BTreeMap<String, CtxValue>;

/// The sandboxed engine every policy runs in.
pub fn sandboxed_engine() -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(LIMITS.max_operations);
    e.set_max_call_levels(LIMITS.max_call_levels);
    e.set_max_expr_depths(LIMITS.max_expr_depth, LIMITS.max_fn_expr_depth);
    e.set_max_string_size(LIMITS.max_string_size);
    e.set_max_array_size(LIMITS.max_array_size);
    e.set_max_map_size(LIMITS.max_map_size);
    e.set_max_modules(LIMITS.max_modules);
    e.set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new());
    e.set_strict_variables(true);
    e.disable_symbol("eval");
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
    e
}

/// A loaded policy module.
pub struct Policy {
    pub id: String,
    engine: Engine,
    ast: AST,
}

fn classify(err: &EvalAltResult) -> PolicyError {
    let code = match err {
        EvalAltResult::ErrorTooManyOperations(_) => "operation_limit",
        EvalAltResult::ErrorDataTooLarge(..) => "size_limit",
        EvalAltResult::ErrorStackOverflow(_) => "depth_limit",
        EvalAltResult::ErrorTooManyModules(_) | EvalAltResult::ErrorModuleNotFound(..) => {
            "module_refused"
        }
        EvalAltResult::ErrorFunctionNotFound(..) => "missing_function",
        EvalAltResult::ErrorMismatchOutputType(..) => "wrong_type",
        EvalAltResult::ErrorParsing(..) => "compile",
        _ => "runtime",
    };
    PolicyError::new(code, err.to_string())
}

impl Policy {
    /// Compile a policy module; refuse top-level statements.
    pub fn load(id: &str, source: &str) -> Result<Policy, PolicyError> {
        let engine = sandboxed_engine();
        let ast = engine.compile(source).map_err(|e| {
            let msg = e.to_string();
            if msg.contains("too deeply nested")
                || msg.contains("Expression exceeds maximum complexity")
            {
                PolicyError::new("depth_limit", msg)
            } else {
                PolicyError::new("compile", msg)
            }
        })?;
        Ok(Policy {
            id: id.into(),
            engine,
            ast,
        })
    }

    pub fn has_function(&self, name: &str) -> bool {
        self.ast
            .iter_functions()
            .any(|f| f.name == name && f.params.len() == 1)
    }

    pub fn functions(&self) -> Vec<String> {
        self.ast
            .iter_functions()
            .map(|f| f.name.to_string())
            .collect()
    }

    fn call(&self, function: &str, ctx: &Ctx) -> Result<Dynamic, PolicyError> {
        if !self.has_function(function) {
            return Err(PolicyError::new(
                "missing_function",
                format!("{}::{function}(ctx) is not defined", self.id),
            ));
        }
        let mut map = Map::new();
        for (k, v) in ctx {
            let d = match v {
                CtxValue::Int(i) => Dynamic::from(*i),
                CtxValue::Str(s) => Dynamic::from(s.clone()),
                CtxValue::Bool(b) => Dynamic::from(*b),
                CtxValue::List(l) => {
                    Dynamic::from_array(l.iter().map(|s| Dynamic::from(s.clone())).collect())
                }
            };
            map.insert(k.as_str().into(), d);
        }
        let mut scope = Scope::new();
        let opts = CallFnOptions::new().eval_ast(false).rewind_scope(true);
        self.engine
            .call_fn_with_options::<Dynamic>(opts, &mut scope, &self.ast, function, (map,))
            .map_err(|e| classify(&e))
    }

    /// Call a function that must return a string.
    pub fn call_str(&self, function: &str, ctx: &Ctx) -> Result<String, PolicyError> {
        let d = self.call(function, ctx)?;
        let t = d.type_name().to_string();
        d.into_immutable_string()
            .map(|s| s.to_string())
            .map_err(|_| {
                PolicyError::new(
                    "wrong_type",
                    format!("{}::{function} returned {t}, expected a string", self.id),
                )
            })
    }

    /// Call a function that must return a list of maps whose values are strings, such as the
    /// refusals of a connector's rules.
    pub fn call_maps(
        &self,
        function: &str,
        ctx: &Ctx,
    ) -> Result<Vec<BTreeMap<String, String>>, PolicyError> {
        let d = self.call(function, ctx)?;
        let t = d.type_name().to_string();
        d.into_array()
            .ok()
            .and_then(|list| {
                list.into_iter()
                    .map(|m| {
                        m.try_cast::<Map>()?
                            .into_iter()
                            .map(|(k, v)| {
                                Some((k.to_string(), v.into_immutable_string().ok()?.to_string()))
                            })
                            .collect()
                    })
                    .collect()
            })
            .ok_or_else(|| {
                PolicyError::new(
                    "wrong_type",
                    format!(
                        "{}::{function} returned {t}, expected a list of maps of strings",
                        self.id
                    ),
                )
            })
    }

    /// Call a function that must return an integer.
    pub fn call_int(&self, function: &str, ctx: &Ctx) -> Result<i64, PolicyError> {
        let d = self.call(function, ctx)?;
        let t = d.type_name().to_string();
        d.as_int().map_err(|_| {
            PolicyError::new(
                "wrong_type",
                format!("{}::{function} returned {t}, expected an integer", self.id),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        let mut c = Ctx::new();
        c.insert("missed_cycles".into(), CtxValue::Int(1));
        c.insert("mode".into(), CtxValue::Str("x".into()));
        c
    }

    #[test]
    fn routes_from_ctx() {
        let p = Policy::load(
            "p",
            r#"fn route(ctx) { if ctx.missed_cycles >= 1 { "escalate" } else { "recheck" } }"#,
        )
        .unwrap();
        assert_eq!(p.call_str("route", &ctx()).unwrap(), "escalate");
    }

    #[test]
    fn top_level_statements_never_run() {
        let p = Policy::load("p", "while true {} fn route(ctx) { \"a\" }").unwrap();
        assert_eq!(p.call_str("route", &ctx()).unwrap(), "a");
    }

    #[test]
    fn operation_limit_is_an_error_not_a_hang() {
        let p = Policy::load("p", "fn route(ctx) { let i = 0; loop { i += 1; } }").unwrap();
        assert_eq!(
            p.call_str("route", &ctx()).unwrap_err().code,
            "operation_limit"
        );
    }

    #[test]
    fn recursion_is_bounded() {
        let p = Policy::load("p", "fn f(ctx) { f(ctx) } fn route(ctx) { f(ctx) }").unwrap();
        assert_eq!(p.call_str("route", &ctx()).unwrap_err().code, "depth_limit");
    }

    #[test]
    fn string_size_is_bounded() {
        let p = Policy::load(
            "p",
            r#"fn route(ctx) { let s = "x"; for i in 0..20 { s += s; } s }"#,
        )
        .unwrap();
        assert_eq!(p.call_str("route", &ctx()).unwrap_err().code, "size_limit");
    }

    #[test]
    fn imports_and_eval_are_unavailable() {
        let p = Policy::load("p", r#"fn route(ctx) { import "fs" as fs; "a" }"#).unwrap();
        assert_eq!(
            p.call_str("route", &ctx()).unwrap_err().code,
            "module_refused"
        );
        assert!(Policy::load("p", r#"fn route(ctx) { eval("1") }"#).is_err());
    }

    #[test]
    fn no_ambient_capabilities_exist() {
        for f in [
            "timestamp()",
            "rand()",
            "open_file(\"/etc/passwd\")",
            "system(\"ls\")",
            "http_get(\"x\")",
        ] {
            let p = Policy::load("p", &format!("fn route(ctx) {{ {f}; \"a\" }}")).unwrap();
            let e = p.call_str("route", &ctx()).unwrap_err();
            assert_eq!(e.code, "missing_function", "{f}: {}", e.message);
        }
    }

    #[test]
    fn strict_variables_and_types() {
        assert!(Policy::load("p", "fn route(ctx) { undefined_var }").is_err());
        let p = Policy::load("p", "fn route(ctx) { 42 }").unwrap();
        assert_eq!(p.call_str("route", &ctx()).unwrap_err().code, "wrong_type");
        assert_eq!(p.call_int("route", &ctx()).unwrap(), 42);
        assert_eq!(
            p.call_int("nope", &ctx()).unwrap_err().code,
            "missing_function"
        );
    }

    #[test]
    fn a_list_goes_in_and_a_list_of_maps_comes_out() {
        let mut c = ctx();
        c.insert("names".into(), CtxValue::List(vec!["a".into(), "b".into()]));
        let p = Policy::load("p", "fn f(ctx) { [#{ code: ctx.names[1], field: \"x\" }] }").unwrap();
        let out = p.call_maps("f", &c).unwrap();
        assert_eq!((out.len(), out[0]["code"].as_str()), (1, "b"));
        for wrong in ["42", "[1]", "[#{ code: 1 }]", "#{ code: \"a\" }"] {
            let p = Policy::load("p", &format!("fn f(ctx) {{ {wrong} }}")).unwrap();
            assert_eq!(
                p.call_maps("f", &c).unwrap_err().code,
                "wrong_type",
                "{wrong}"
            );
        }
    }

    #[test]
    fn runtime_errors_are_normalized() {
        let p = Policy::load("p", "fn route(ctx) { ctx.missing.field }").unwrap();
        assert_eq!(p.call_str("route", &ctx()).unwrap_err().code, "runtime");
    }
}
