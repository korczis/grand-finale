//! What every surface shows of the contract, from one function each: the CLI
//! (`grand-finale connectors ...`) and the browser's WASM operations (`connectors`, `connector`,
//! `binding_check`) print the same JSON, so they cannot disagree. Everything here reads: nothing
//! sends, resolves a secret or writes a journal.

use crate::binding::{Binding, Problem};
use crate::registry::{self, Connector};
use crate::{ConnectorError, CONTRACT_VERSION};
use gf_model::plan::Plan;
use gf_model::validate::validate;
use serde_json::{json, Value};

/// The schema of [`list`]'s answer.
pub const LIST_SCHEMA: &str = "grand-finale.connector-contract/v1";

/// Where one connector stands: built, or pending with its issue and what that issue waits for. A
/// built one always says whether it is [operational](crate::descriptor::Descriptor::operational)
/// and what its safety waits for, so no reader infers either from a missing key.
fn state(c: &Connector) -> Value {
    match c {
        Connector::Built { descriptor, .. } => json!({
            "state": "built",
            "verified": "emulator",
            "host_accepts": descriptor.host_accepts(),
            "operational": descriptor.operational(),
            "awaits": descriptor.awaits,
        }),
        Connector::Pending { issue, blocker, .. } => {
            let state = if c.declined() { "declined" } else { "pending" };
            json!({"state": state, "issue": issue, "blocker": blocker})
        }
    }
}

/// Every connector of the catalog, in catalog order, with its state.
pub fn list() -> Value {
    let connectors: Vec<Value> = registry::ALL
        .iter()
        .map(|c| {
            let d = c.descriptor();
            let mut v = json!({
                "id": d.id,
                "aliases": d.aliases,
                "direction": d.direction,
                "role": d.role,
                "capabilities": d.capabilities,
            });
            v.as_object_mut()
                .expect("an object")
                .extend(state(c).as_object().expect("an object").clone());
            v
        })
        .collect();
    let built = connectors.iter().filter(|c| c["state"] == "built").count();
    json!({
        "schema": LIST_SCHEMA,
        "contract": CONTRACT_VERSION,
        "built": built,
        "total": connectors.len(),
        "connectors": connectors,
    })
}

/// One connector, by id or alias: its whole descriptor and its state.
pub fn describe(name: &str) -> Result<Value, ConnectorError> {
    let c = registry::find(name)
        .ok_or_else(|| ConnectorError::validation(format!("no connector {name}")))?;
    let mut v = serde_json::to_value(c.descriptor()).expect("a descriptor serializes");
    v.as_object_mut()
        .expect("an object")
        .extend(state(c).as_object().expect("an object").clone());
    Ok(v)
}

/// The verdict on a request whose plan or binding cannot be read: a refusal like any other, so a
/// caller that hands over something else learns where it is wrong, in the same shape.
pub fn unreadable(code: &'static str, field: &str, error: ConnectorError) -> Value {
    let p = Problem::new(code, field, error.to_string());
    json!({"ok": false, "connector": null, "error": error, "problems": [p]})
}

/// Whether a binding fits its connector and this plan revision, as the gateway would judge it
/// before any call: `error` is the first reason, `problems` every one, each with the field it is
/// about. A pending connector's binding is judged against its descriptor too, so a host can prepare
/// one before the connector is built.
pub fn check_binding(plan: &Plan, binding: &Binding) -> Value {
    let refused = |error: ConnectorError, problems: Vec<Problem>| json!({"ok": false, "connector": binding.connector, "error": error, "problems": problems});
    let report = validate(plan);
    if !report.ok {
        let why = "the plan is not valid";
        let p = Problem::new("plan_invalid", "plan", why);
        return refused(ConnectorError::validation(why), vec![p]);
    }
    let Some(c) = registry::find(&binding.connector) else {
        let why = format!("no connector {}", binding.connector);
        let p = Problem::new("no_connector", "connector", &why);
        return refused(ConnectorError::validation(why), vec![p]);
    };
    let digest = report.digest.as_deref().unwrap_or("");
    match binding.check(c.descriptor(), plan, digest) {
        Ok(()) => json!({"ok": true, "connector": binding.connector}),
        Err(e) => refused(e, binding.problems(c.descriptor(), plan, digest)),
    }
}
