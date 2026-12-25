//! What a connector's own folder (`modules/connectors/<id>/`) adds to its adapter: rules in Rhai
//! that judge its configuration, and the words of what they refuse.
//!
//! A rule may only refuse. It runs after every check of [`Binding::problems`] on the same binding,
//! its list is added to theirs, and nothing it answers can remove one. It sees names and secret
//! references, never a secret: the host has not resolved any. A rule that fails (an error, a limit,
//! an answer of another shape, a refusal its folder does not declare) refuses the binding.
//!
//! [`Binding::problems`]: crate::binding::Binding::problems

use crate::binding::{Binding, Problem};
use crate::descriptor::Descriptor;
use crate::generated;
use gf_engine::policy::{Ctx, CtxValue, Policy};

/// One reason a rule may give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub about: &'static str,
}

/// A connector's folder, as `cargo xtask gen` compiled it into the crate.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    pub id: &'static str,
    /// Its `rules.rhai`, without the shared part.
    pub rules: &'static str,
    /// What its rules may refuse beyond [`generated::REFUSALS`].
    pub refusals: &'static [Refusal],
}

pub fn find(id: &str) -> Option<&'static Module> {
    generated::MODULES.iter().find(|m| m.id == id)
}

impl Module {
    /// What its rules refuse in this binding.
    pub fn judge(&self, d: &Descriptor, binding: &Binding) -> Vec<Problem> {
        self.run(d, binding).unwrap_or_else(|why| {
            vec![Problem::new(
                "rules_failed",
                "",
                format!("the rules of {} could not judge it: {why}", self.id),
            )]
        })
    }

    fn run(&self, d: &Descriptor, binding: &Binding) -> Result<Vec<Problem>, String> {
        let source = format!("{}\n{}", generated::SHARED_RULES, self.rules);
        let policy = Policy::load(self.id, &source).map_err(|e| e.message)?;
        let found = policy
            .call_maps("check", &context(d, binding))
            .map_err(|e| e.message)?;
        found
            .iter()
            .map(|m| {
                let (code, field) = match (m.get("code"), m.get("field")) {
                    (Some(c), Some(f)) if m.len() == 2 => (c, f),
                    _ => return Err("a refusal is a code and a field".to_string()),
                };
                let refusal = self
                    .refusals
                    .iter()
                    .chain(generated::REFUSALS)
                    .find(|r| r.code == code)
                    .ok_or_else(|| format!("{code} is not a refusal it declares"))?;
                Ok(Problem::new(refusal.code, field, refusal.about))
            })
            .collect()
    }
}

/// What a rule sees: every setting by its name, empty when not given, and the binding's lists.
fn context(d: &Descriptor, b: &Binding) -> Ctx {
    let mut c: Ctx = d
        .settings
        .iter()
        .map(|f| {
            let given = b.settings.get(f.name).cloned().unwrap_or_default();
            (f.name.to_string(), CtxValue::Str(given))
        })
        .collect();
    let mut list = |name: &str, values: Vec<String>| {
        c.insert(name.into(), CtxValue::List(values));
    };
    list("channels", b.channels.clone());
    list("recipients", b.recipients.keys().cloned().collect());
    list("addresses", b.recipients.values().cloned().collect());
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use std::collections::BTreeMap;

    fn bound(rules: &'static str) -> Vec<Problem> {
        let d = registry::find("scheduled-heartbeat").unwrap().descriptor();
        let b = Binding {
            schema: String::new(),
            connector: d.id.into(),
            config_version: 1,
            plan_digest: String::new(),
            channels: vec![],
            recipients: BTreeMap::new(),
            settings: BTreeMap::from([("source".into(), "home".into())]),
        };
        let refusals = &[Refusal {
            code: "own",
            about: "its own reason",
        }];
        Module {
            id: "test",
            rules,
            refusals,
        }
        .judge(d, &b)
    }

    #[test]
    fn a_rule_sees_every_setting_and_refuses_with_its_own_words_or_the_shared_ones() {
        assert_eq!(bound("fn check(c) { common(c) }"), []);
        let own = bound("fn check(c) { [refuse(\"own\", c.source + c.signing_secret)] }");
        assert_eq!(own, [Problem::new("own", "home", "its own reason")]);
        let shared = bound("fn check(c) { [refuse(\"channel_twice\", \"channels\")] }");
        assert_eq!(shared[0].why, "The same channel is named twice.");
    }

    #[test]
    fn a_rule_that_fails_refuses() {
        for (rules, says) in [
            ("fn check(c) { loop {} }", "operations"),
            ("fn check(c) { true }", "expected a list"),
            ("fn check(c) { c.nothing.x }", "test"),
            ("fn check(c) {", "test"),
            ("", "is not defined"),
            ("fn check(c) { [#{ code: \"own\" }] }", "a code and a field"),
            (
                "fn check(c) { [refuse(\"new\", \"x\")] }",
                "new is not a refusal",
            ),
        ] {
            let p = bound(rules);
            assert_eq!((p.len(), p[0].code), (1, "rules_failed"), "{rules}");
            assert!(p[0].why.contains(says), "{rules}: {}", p[0].why);
        }
    }
}
