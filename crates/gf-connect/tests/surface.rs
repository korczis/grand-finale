//! What the CLI and the browser show of the contract (`surface`): the list with every
//! connector's state, one connector by id or alias, and a binding judged before any call.
mod support;

use gf_connect::surface::{check_binding, describe, list, LIST_SCHEMA};
use gf_connect::CONTRACT_VERSION;
use serde_json::json;
use support::*;

#[test]
fn the_list_holds_every_connector_with_its_state() {
    let l = list();
    assert_eq!(l["schema"], LIST_SCHEMA);
    assert_eq!(l["contract"], CONTRACT_VERSION);
    let all = l["connectors"].as_array().unwrap();
    assert_eq!(
        (l["built"].as_u64(), l["total"].as_u64(), all.len()),
        (Some(38), Some(60), 60)
    );
    // The code and secrets connectors of I0302 are built and say they are not operational.
    let waiting: Vec<&str> = all
        .iter()
        .filter(|c| c["operational"] == false)
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        waiting,
        [
            "repository-visibility",
            "repository-succession",
            "collaborator-access",
            "domain-dns-handover",
            "api-token-handover",
            "ssh-key-handover",
            "password-manager-emergency-access"
        ]
    );
    let d = describe("predani-api-tokenu").unwrap();
    assert_eq!(
        (&d["state"], &d["operational"], &d["awaits"], &d["runtimes"]),
        (
            &json!("built"),
            &json!(false),
            &json!(["signed-bindings"]),
            &json!(["simulator"])
        )
    );
    let built = all.iter().find(|c| c["id"] == "email-check-in").unwrap();
    assert_eq!(
        (built["state"].as_str(), built["verified"].as_str()),
        (Some("built"), Some("emulator"))
    );
    let pending = all.iter().find(|c| c["id"] == "passkey-webauthn").unwrap();
    assert_eq!(pending["issue"], "I0313");
    assert!(pending["blocker"].as_str().unwrap().contains("(I0301)"));
    // The owner declined two (ADR 0024): they are not work in progress.
    let declined: Vec<&str> = all
        .iter()
        .filter(|c| c["state"] == "declined")
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        declined,
        ["legal-document-verification", "death-record-evidence"]
    );
}

#[test]
fn a_connector_is_described_by_its_alias_too() {
    let d = describe("e-mailova-zprava").unwrap();
    assert_eq!(
        (d["id"].as_str(), d["state"].as_str()),
        (Some("email-message"), Some("built"))
    );
    assert_eq!(d["limits"]["attempts"], 3);
    assert_eq!(
        describe("nothing"),
        Err(gf_connect::ConnectorError::validation(
            "no connector nothing"
        ))
    );
}

#[test]
fn a_binding_is_judged_as_the_gateway_would() {
    let plan = journalist();
    assert_eq!(
        check_binding(&plan, &inbound(&plan, &["ch.git"])),
        json!({"ok": true, "connector": "signed-webhook"})
    );
    let mut other = inbound(&plan, &["ch.git"]);
    other.connector = "nothing".into();
    assert_eq!(
        check_binding(&plan, &other)["error"]["why"],
        "no connector nothing"
    );
    let mut broken = plan.clone();
    broken.nodes.clear();
    let v = check_binding(&broken, &inbound(&plan, &["ch.git"]));
    assert_eq!(
        (v["ok"].as_bool(), v["error"]["why"].as_str()),
        (Some(false), Some("the plan is not valid"))
    );
}

/// `operational` is derived from the descriptor, never typed per connector: a built connector
/// without a host runtime, or one whose safety still waits for signed bindings, never reads as
/// operational, on any surface.
#[test]
fn a_built_connector_without_a_host_runtime_never_reads_as_operational() {
    use gf_connect::descriptor::{Await, Descriptor, Runtime};
    use gf_connect::registry::{find, Connector, ALL};
    let Some(Connector::Built {
        descriptor: email,
        adapter,
    }) = find("email-message")
    else {
        panic!("email-message is built");
    };
    let probe = |runtimes: &'static [Runtime], awaits: &'static [Await]| Connector::Built {
        descriptor: Descriptor {
            runtimes,
            awaits,
            ..*email
        },
        adapter: *adapter,
    };
    // The same connector, moved to the simulator only or made to wait: no longer operational.
    let said = |c: &Connector| {
        (
            c.descriptor().operational(),
            c.status()["operational"].clone(),
        )
    };
    assert_eq!(
        said(&probe(&[Runtime::Host], &[])),
        (true, serde_json::Value::Null)
    );
    for (runtimes, awaits) in [
        (&[Runtime::Simulator][..], &[][..]),
        (&[][..], &[][..]),
        (&[Runtime::Host][..], &[Await::SignedBindings][..]),
        (
            &[Runtime::Simulator, Runtime::Host][..],
            &[Await::SignedBindings][..],
        ),
    ] {
        assert_eq!(
            said(&probe(runtimes, awaits)),
            (false, json!(false)),
            "{runtimes:?} {awaits:?}"
        );
    }
    // Every built connector of the registry: one that cannot run on a host says it is not
    // operational in the list, in its description and in its status.
    let l = list();
    for c in ALL {
        let Connector::Built { descriptor: d, .. } = c else {
            continue;
        };
        let listed = l["connectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == d.id)
            .unwrap();
        let claims = |v: &serde_json::Value| v.get("operational") != Some(&json!(false));
        let reads = (
            claims(listed),
            claims(&describe(d.id).unwrap()),
            claims(&c.status()),
        );
        let host = d.runtimes.contains(&Runtime::Host) && d.awaits.is_empty();
        assert_eq!(reads, (host, host, host), "{}", d.id);
    }
}
