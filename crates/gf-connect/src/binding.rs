//! A binding: one connector, configured by its host for one plan revision. The plan says what may
//! happen; the binding says through which connector, for which channels or recipients, with which
//! settings. It is pinned to the plan's digest, so a changed plan needs a new approval of every
//! binding before anything is sent through it.

use crate::descriptor::{Descriptor, Direction};
use crate::error::ConnectorError;
use crate::modules;
use gf_model::plan::{Plan, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const BINDING_SCHEMA: &str = "grand-finale.binding/v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub schema: String,
    /// The connector's id or one of its aliases.
    pub connector: String,
    pub config_version: u32,
    /// The digest of the plan revision this binding was approved for.
    pub plan_digest: String,
    /// Inbound: the plan channels this connector carries.
    #[serde(default)]
    pub channels: Vec<String>,
    /// Outbound: plan recipient id to the secret reference of that recipient's address.
    #[serde(default)]
    pub recipients: BTreeMap<String, String>,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
}

/// The longest value a setting or a reference may have, in characters.
pub const MAX_VALUE: usize = 200;
/// The most channels or recipients one binding may name.
pub const MAX_NAMED: usize = 64;

/// Every code the contract's own checks give, so that a page can word each one; the connectors'
/// rules add theirs ([`crate::modules`]).
pub const CODES: &[&str] = &[
    "schema",
    "other_connector",
    "config_version",
    "other_revision",
    "recipients_inbound",
    "channels_missing",
    "channels_none",
    "channel_unknown",
    "channel_proof",
    "channels_outbound",
    "recipients_public",
    "recipients_missing",
    "recipient_unknown",
    "secret_ref",
    "required",
    "setting_long",
    "too_many",
    "setting_unknown",
    "rules_failed",
    "plan_invalid",
    "no_connector",
];

/// A secret reference: `secret:` and a name of letters, digits, `.`, `-` and `_`.
pub fn is_secret_ref(value: &str) -> bool {
    value.strip_prefix("secret:").is_some_and(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

impl Binding {
    pub fn parse(text: &str) -> Result<Binding, ConnectorError> {
        serde_json::from_str(text).map_err(|e| ConnectorError::validation(format!("binding: {e}")))
    }

    /// Check the binding against its connector and the plan revision it is for: the first of its
    /// [`problems`](Binding::problems).
    pub fn check(
        &self,
        d: &Descriptor,
        plan: &Plan,
        plan_digest: &str,
    ) -> Result<(), ConnectorError> {
        match self.problems(d, plan, plan_digest).into_iter().next() {
            None => Ok(()),
            Some(p) if p.code == "other_revision" => Err(ConnectorError::denied(p.why)),
            Some(p) => Err(ConnectorError::validation(p.why)),
        }
    }

    /// Everything wrong with the binding, in the order a person would mend it. The contract's own
    /// checks come first and the connector's rules (`modules/connectors/<id>/rules.rhai`) add to
    /// them; a rule never takes one away.
    pub fn problems(&self, d: &Descriptor, plan: &Plan, plan_digest: &str) -> Vec<Problem> {
        let mut found = Vec::new();
        let mut add = |code, field: &str, why: String| found.push(Problem::new(code, field, why));
        if self.schema != BINDING_SCHEMA {
            add(
                "schema",
                "schema",
                format!("schema is {}, not {BINDING_SCHEMA}", self.schema),
            );
        }
        if !d.answers_to(&self.connector) {
            add(
                "other_connector",
                "connector",
                format!("binding names {}, not {}", self.connector, d.id),
            );
        }
        if self.config_version != d.config_version {
            add(
                "config_version",
                "config_version",
                format!(
                    "configuration version {} is not {}: write it again for this version",
                    self.config_version, d.config_version
                ),
            );
        }
        if self.plan_digest != plan_digest {
            add(
                "other_revision",
                "plan_digest",
                "the binding was approved for another revision of the plan".into(),
            );
        }
        match d.direction {
            Direction::Inbound => {
                if !self.recipients.is_empty() {
                    add(
                        "recipients_inbound",
                        "recipients",
                        "an inbound binding names no recipients".into(),
                    );
                }
                if d.channels == self.channels.is_empty() {
                    let (code, names) = if d.channels {
                        ("channels_missing", "names the plan channels it reads")
                    } else {
                        ("channels_none", "names no channels")
                    };
                    add(code, "channels", format!("a binding of {} {names}", d.id));
                }
                for id in &self.channels {
                    match plan.channel(id) {
                        None => add(
                            "channel_unknown",
                            "channels",
                            format!("channels: no channel {id} in the plan"),
                        ),
                        Some(c) if d.proof.is_some_and(|p| p != c.proof) => add(
                            "channel_proof",
                            "channels",
                            format!("channels: {id} expects another proof than {} reads", d.id),
                        ),
                        Some(_) => {}
                    }
                }
            }
            Direction::Outbound => {
                if !self.channels.is_empty() {
                    add(
                        "channels_outbound",
                        "channels",
                        "an outbound binding names no channels".into(),
                    );
                }
                if d.public && !self.recipients.is_empty() {
                    add(
                        "recipients_public",
                        "recipients",
                        format!(
                            "{} publishes to everyone: its binding names no recipients",
                            d.id
                        ),
                    );
                }
                if !d.public && self.recipients.is_empty() {
                    add(
                        "recipients_missing",
                        "recipients",
                        "an outbound binding names its recipients".into(),
                    );
                }
                for (id, target) in &self.recipients {
                    let friend = plan
                        .verifiers
                        .iter()
                        .any(|v| &v.id == id && v.role == Role::Friend);
                    if !friend && !plan.recipients.iter().any(|r| &r.id == id) {
                        add(
                            "recipient_unknown",
                            &format!("recipients.{id}"),
                            format!("recipients: no recipient or friend {id} in the plan"),
                        );
                    }
                    if !is_secret_ref(target) {
                        add(
                            "secret_ref",
                            &format!("recipients.{id}"),
                            format!("recipients.{id}: an address is given as a secret reference"),
                        );
                    }
                }
            }
        }
        for field in d.settings {
            match self.settings.get(field.name) {
                None if field.required => add(
                    "required",
                    field.name,
                    format!("settings.{} is required", field.name),
                ),
                Some(v) if field.secret && !is_secret_ref(v) => add(
                    "secret_ref",
                    field.name,
                    format!(
                        "settings.{} is a secret and is given as a secret reference",
                        field.name
                    ),
                ),
                _ => {}
            }
        }
        for name in self.settings.keys() {
            if !d.settings.iter().any(|f| f.name == name.as_str()) {
                add(
                    "setting_unknown",
                    name,
                    format!("settings.{name} is not a setting of {}", d.id),
                );
            }
        }
        for (name, value) in self.settings.iter().chain(&self.recipients) {
            if value.chars().count() > MAX_VALUE {
                add(
                    "setting_long",
                    name,
                    format!("{name} is longer than {MAX_VALUE} characters"),
                );
            }
        }
        if self.channels.len().max(self.recipients.len()) > MAX_NAMED {
            add(
                "too_many",
                "",
                format!("a binding names at most {MAX_NAMED} channels or recipients"),
            );
        }
        // What does not fit the contract's bounds would not fit the sandbox's either.
        let bounded = !found
            .iter()
            .any(|p| ["setting_long", "too_many"].contains(&p.code));
        if let Some(m) = modules::find(d.id).filter(|_| bounded) {
            // A rule reads a setting that is not given as empty; that it is required is already said.
            let missing: Vec<String> = found
                .iter()
                .filter(|p| p.code == "required")
                .map(|p| p.field.clone())
                .collect();
            let judged = m.judge(d, self);
            found.extend(judged.into_iter().filter(|p| !missing.contains(&p.field)));
        }
        found
    }
}

/// One thing wrong with a binding: a code a page can word in any language, the field it is about
/// (empty when it is about the whole) and the reason in English.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: &'static str,
    pub field: String,
    pub why: String,
}

impl Problem {
    pub fn new(code: &'static str, field: &str, why: impl Into<String>) -> Self {
        Problem {
            code,
            field: field.into(),
            why: why.into(),
        }
    }
}
