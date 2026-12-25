//! Every connector's folder (`modules/connectors/<id>/`): its rules run on each case its
//! `config.toml` states, a built connector has one, and no rule can allow what the contract refuses.
mod support;

use gf_connect::binding::{Binding, CODES, MAX_NAMED, MAX_VALUE};
use gf_connect::generated::MODULES;
use gf_connect::modules::find;
use gf_connect::registry::{self, Connector, ALL};
use std::collections::BTreeMap;
use std::path::PathBuf;
use support::*;

fn config(id: &str) -> toml::Table {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../modules/connectors");
    let text = std::fs::read_to_string(dir.join(id).join("config.toml")).unwrap();
    text.parse().unwrap()
}

fn strings(v: Option<&toml::Value>) -> Vec<String> {
    let list = v.and_then(|v| v.as_array()).cloned().unwrap_or_default();
    list.iter().map(|s| s.as_str().unwrap().into()).collect()
}

fn map(v: Option<&toml::Value>) -> BTreeMap<String, String> {
    let table = v.and_then(|v| v.as_table()).cloned().unwrap_or_default();
    let text = |(k, v): (String, toml::Value)| (k, v.as_str().unwrap().to_string());
    table.into_iter().map(text).collect()
}

#[test]
fn a_connector_has_rules_exactly_when_it_is_built() {
    for c in ALL {
        let id = c.descriptor().id;
        let built = matches!(c, Connector::Built { .. });
        assert_eq!(find(id).is_some(), built, "{id}");
        if built {
            let version = config(id)["version"].as_integer().unwrap();
            assert_eq!(version, i64::from(c.descriptor().config_version), "{id}");
        }
    }
}

#[test]
fn every_case_of_every_module_is_judged_as_it_says() {
    let mut n = 0;
    for m in MODULES {
        let d = registry::find(m.id).unwrap().descriptor();
        for case in config(m.id)["case"].as_array().unwrap() {
            let binding = Binding {
                schema: String::new(),
                connector: m.id.into(),
                config_version: d.config_version,
                plan_digest: String::new(),
                channels: strings(case.get("channels")),
                recipients: map(case.get("recipients")),
                settings: map(case.get("settings")),
            };
            let found: Vec<&str> = m.judge(d, &binding).iter().map(|p| p.code).collect();
            assert_eq!(
                found,
                strings(case.get("refused")),
                "{}: {}",
                m.id,
                case["name"].as_str().unwrap()
            );
            n += 1;
        }
    }
    assert!(n >= 2 * MODULES.len(), "{n} cases");
}

/// The rule about a resource's name and the plan's own check of an id are two texts of one thing: a
/// name the plan takes is never refused here, and one it cannot hold always is.
#[test]
fn the_rule_about_a_resource_refuses_exactly_what_no_plan_can_name() {
    let d = registry::find("collaborator-access").unwrap().descriptor();
    let long = "a".repeat(64);
    let longer = "a".repeat(65);
    let letters = "az09._-AZ /:@č";
    let mut names: Vec<String> = [&long, &longer, "repo.archive", "vault_1-b"]
        .map(String::from)
        .to_vec();
    names.extend(letters.chars().map(String::from));
    names.extend(letters.chars().map(|c| format!("a{c}")));
    let (mut taken, mut refused) = (0, 0);
    for name in names {
        let binding = Binding {
            schema: String::new(),
            connector: d.id.into(),
            config_version: d.config_version,
            plan_digest: String::new(),
            channels: vec![],
            recipients: BTreeMap::new(),
            settings: BTreeMap::from([("resource".into(), name.clone())]),
        };
        let found = find(d.id).unwrap().judge(d, &binding);
        let ok = gf_model::validate::valid_id(&name);
        let codes: Vec<&str> = found.iter().map(|p| p.code).collect();
        assert_eq!(
            codes,
            if ok { vec![] } else { vec!["resource_name"] },
            "{name:?}"
        );
        taken += usize::from(ok);
        refused += usize::from(!ok);
    }
    assert!(taken > 5 && refused > 5, "{taken} taken, {refused} refused");
}

#[test]
fn a_rule_adds_to_what_the_contract_refuses_and_every_reason_is_told() {
    let plan = journalist();
    let mut b = inbound(&plan, &["ch.git", "ch.git"]);
    b.settings.insert("extra".into(), "x".into());
    b.plan_digest = "sha256:0".into();
    let d = registry::find("signed-webhook").unwrap().descriptor();
    let digest = inbound(&plan, &["ch.git"]).plan_digest;
    let codes: Vec<&str> = b
        .problems(d, &plan, &digest)
        .iter()
        .map(|p| p.code)
        .collect();
    assert_eq!(
        codes,
        ["other_revision", "setting_unknown", "channel_twice"]
    );
}

/// Every binding a person can get wrong, each with the code it is told; together with the shapes no
/// form can produce they are every code of the contract, so a page can word each one.
#[test]
fn every_code_of_the_contract_is_given_by_some_binding() {
    let plan = journalist();
    let digest = inbound(&plan, &["ch.git"]).plan_digest;
    let good = || inbound(&plan, &["ch.git"]);
    let mut told: Vec<String> = vec![
        "rules_failed".into(),
        "plan_invalid".into(),
        "no_connector".into(),
    ];
    let mut ask = |id: &str, b: Binding, code: &str| {
        let d = registry::find(id).unwrap().descriptor();
        let codes: Vec<&str> = b
            .problems(d, &plan, &digest)
            .iter()
            .map(|p| p.code)
            .collect();
        assert!(codes.contains(&code), "{id}: {codes:?} without {code}");
        told.push(code.into());
    };
    let with = |f: &dyn Fn(&mut Binding)| {
        let mut b = good();
        f(&mut b);
        b
    };
    let to = |who: &str, at: &str| BTreeMap::from([(who.to_string(), at.to_string())]);
    ask("signed-webhook", with(&|b| b.schema.clear()), "schema");
    ask("email-check-in", good(), "other_connector");
    ask(
        "signed-webhook",
        with(&|b| b.config_version = 9),
        "config_version",
    );
    ask(
        "signed-webhook",
        with(&|b| b.plan_digest.clear()),
        "other_revision",
    );
    ask(
        "signed-webhook",
        with(&|b| b.recipients = to("rcpt.editor", "secret:x")),
        "recipients_inbound",
    );
    ask(
        "signed-webhook",
        with(&|b| b.channels.clear()),
        "channels_missing",
    );
    ask("event-webhook", good(), "channels_none");
    ask(
        "signed-webhook",
        with(&|b| b.channels = vec!["ch.fax".into()]),
        "channel_unknown",
    );
    ask(
        "signed-webhook",
        with(&|b| b.channels = vec!["ch.sms".into()]),
        "channel_proof",
    );
    ask("email-message", good(), "channels_outbound");
    ask("email-message", good(), "recipients_missing");
    ask(
        "blog-post",
        with(&|b| b.recipients = to("rcpt.editor", "secret:x")),
        "recipients_public",
    );
    ask(
        "email-message",
        with(&|b| b.recipients = to("nobody", "secret:x")),
        "recipient_unknown",
    );
    ask(
        "email-message",
        with(&|b| b.recipients = to("rcpt.editor", "a@b.example")),
        "secret_ref",
    );
    ask("email-check-in", good(), "required");
    ask(
        "signed-webhook",
        with(&|b| b.settings = to("x", "y")),
        "setting_unknown",
    );
    ask(
        "signed-webhook",
        with(&|b| b.settings = to("x", &"y".repeat(MAX_VALUE + 1))),
        "setting_long",
    );
    ask(
        "signed-webhook",
        with(&|b| b.channels = vec!["ch.git".into(); MAX_NAMED + 1]),
        "too_many",
    );
    told.sort();
    let mut all: Vec<&str> = CODES.to_vec();
    all.sort();
    assert_eq!(told, all);
}
