//! A binding: one connector, configured by its host for one plan revision. The plan says what may
//! happen; the binding says through which connector, for which channels or recipients, with which
//! settings. It is pinned to the plan's digest, so a changed plan needs a new approval of every
//! binding before anything is sent through it.

use crate::descriptor::{Descriptor, Direction};
use crate::error::ConnectorError;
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

    /// Check the binding against its connector and the plan revision it is for.
    pub fn check(
        &self,
        d: &Descriptor,
        plan: &Plan,
        plan_digest: &str,
    ) -> Result<(), ConnectorError> {
        if self.schema != BINDING_SCHEMA {
            return Err(ConnectorError::validation(format!(
                "schema is {}, not {BINDING_SCHEMA}",
                self.schema
            )));
        }
        if !d.answers_to(&self.connector) {
            return Err(ConnectorError::validation(format!(
                "binding names {}, not {}",
                self.connector, d.id
            )));
        }
        if self.config_version != d.config_version {
            return Err(ConnectorError::validation(format!(
                "configuration version {} is not {}: write it again for this version",
                self.config_version, d.config_version
            )));
        }
        if self.plan_digest != plan_digest {
            return Err(ConnectorError::denied(
                "the binding was approved for another revision of the plan",
            ));
        }
        match d.direction {
            Direction::Inbound => {
                if !self.recipients.is_empty() {
                    return Err(ConnectorError::validation(
                        "an inbound binding names no recipients",
                    ));
                }
                if d.channels == self.channels.is_empty() {
                    let names = if d.channels {
                        "names the plan channels it reads"
                    } else {
                        "names no channels"
                    };
                    return Err(ConnectorError::validation(format!(
                        "a binding of {} {names}",
                        d.id
                    )));
                }
                for id in &self.channels {
                    let c = plan.channel(id).ok_or_else(|| {
                        ConnectorError::validation(format!("channels: no channel {id} in the plan"))
                    })?;
                    if d.proof.is_some_and(|p| p != c.proof) {
                        return Err(ConnectorError::validation(format!(
                            "channels: {id} expects another proof than {} reads",
                            d.id
                        )));
                    }
                }
            }
            Direction::Outbound => {
                if !self.channels.is_empty() {
                    return Err(ConnectorError::validation(
                        "an outbound binding names no channels",
                    ));
                }
                if d.public && !self.recipients.is_empty() {
                    return Err(ConnectorError::validation(format!(
                        "{} publishes to everyone: its binding names no recipients",
                        d.id
                    )));
                }
                if !d.public && self.recipients.is_empty() {
                    return Err(ConnectorError::validation(
                        "an outbound binding names its recipients",
                    ));
                }
                for (id, target) in &self.recipients {
                    let friend = plan
                        .verifiers
                        .iter()
                        .any(|v| &v.id == id && v.role == Role::Friend);
                    if !friend && !plan.recipients.iter().any(|r| &r.id == id) {
                        return Err(ConnectorError::validation(format!(
                            "recipients: no recipient or friend {id} in the plan"
                        )));
                    }
                    if !is_secret_ref(target) {
                        return Err(ConnectorError::validation(format!(
                            "recipients.{id}: an address is given as a secret reference"
                        )));
                    }
                }
            }
        }
        for field in d.settings {
            match self.settings.get(field.name) {
                None if field.required => {
                    return Err(ConnectorError::validation(format!(
                        "settings.{} is required",
                        field.name
                    )))
                }
                Some(v) if field.secret && !is_secret_ref(v) => {
                    return Err(ConnectorError::validation(format!(
                        "settings.{} is a secret and is given as a secret reference",
                        field.name
                    )))
                }
                _ => {}
            }
        }
        if let Some(name) = self
            .settings
            .keys()
            .find(|k| !d.settings.iter().any(|f| f.name == k.as_str()))
        {
            return Err(ConnectorError::validation(format!(
                "settings.{name} is not a setting of {}",
                d.id
            )));
        }
        Ok(())
    }
}
