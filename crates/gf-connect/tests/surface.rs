//! What the CLI and the browser show of the contract (`surface`): the list with every
//! connector's state, one connector by id or alias, and a binding judged before any call.
mod support;

use gf_connect::surface::{check_binding, describe, list, unreadable, LIST_SCHEMA};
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
    // Only emulators have answered, so nothing built says it is operational.
    let built = || all.iter().filter(|c| c["state"] == "built");
    assert!(built().all(|c| c["operational"] == false), "{l}");
    // The code and secrets connectors of I0302 are the ones a host refuses.
    let waiting: Vec<&str> = built()
        .filter(|c| c["host_accepts"] == false)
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
fn what_cannot_be_read_is_refused_in_the_same_shape() {
    let e = gf_connect::binding::Binding::parse("{}").unwrap_err();
    let v = unreadable("schema", "binding", e);
    assert_eq!((&v["ok"], &v["connector"]), (&json!(false), &json!(null)));
    assert_eq!(v["error"]["kind"], "validation");
    assert_eq!(v["problems"][0]["code"], "schema");
    assert_eq!(v["problems"][0]["field"], "binding");
    let why = v["problems"][0]["why"].as_str().unwrap();
    assert!(why.contains("missing field"), "{why}");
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
    // A binding that does not fit is refused with every reason, each at its field.
    let mut stale = inbound(&plan, &[]);
    stale.plan_digest = "sha256:other".into();
    let v = check_binding(&plan, &stale);
    let at: Vec<_> = v["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["code"].as_str().unwrap(), p["field"].as_str().unwrap()))
        .collect();
    assert_eq!(v["ok"], false);
    assert_eq!(
        at,
        [
            ("other_revision", "plan_digest"),
            ("channels_missing", "channels")
        ]
    );
    let mut broken = plan.clone();
    broken.nodes.clear();
    let v = check_binding(&broken, &inbound(&plan, &["ch.git"]));
    assert_eq!(
        (v["ok"].as_bool(), v["error"]["why"].as_str()),
        (Some(false), Some("the plan is not valid"))
    );
}

/// `operational` is derived from the descriptor, never typed per connector: it takes a host that
/// accepts the connector and a recorded run against the real provider. A connector only an emulator
/// has answered never reads as operational, on any surface; what a host does is said apart.
#[test]
fn a_connector_only_an_emulator_answered_never_reads_as_operational() {
    use gf_connect::descriptor::{Await, Descriptor, Runtime};
    use gf_connect::registry::{find, Connector, ALL};
    let Some(Connector::Built {
        descriptor: email,
        adapter,
    }) = find("email-message")
    else {
        panic!("email-message is built");
    };
    let probe = |runtimes: &'static [Runtime], awaits: &'static [Await], live| Connector::Built {
        descriptor: Descriptor {
            runtimes,
            awaits,
            verified_live: live,
            ..*email
        },
        adapter: *adapter,
    };
    // What a host does with it, and whether it is operational.
    let said = |c: &Connector| {
        let (d, s) = (c.descriptor(), c.status());
        assert_eq!(s["host_accepts"], json!(d.host_accepts()));
        assert_eq!(s["operational"], json!(d.operational()));
        (d.host_accepts(), d.operational())
    };
    let run = Some("docs/runs/email-message.md");
    assert_eq!(said(&probe(&[Runtime::Host], &[], run)), (true, true));
    assert_eq!(said(&probe(&[Runtime::Host], &[], None)), (true, false));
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
            said(&probe(runtimes, awaits, run)),
            (false, false),
            "{runtimes:?} {awaits:?}"
        );
    }
    // Every built connector of the registry says both, as booleans, in the list, in its description
    // and in its status, and none has a run against its provider on record.
    let l = list();
    let entry = |id: &str| {
        l["connectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == id)
            .unwrap()
            .clone()
    };
    let email = entry("email-message");
    assert_eq!(
        (
            &email["host_accepts"],
            &email["operational"],
            &email["awaits"]
        ),
        (&json!(true), &json!(false), &json!([]))
    );
    for c in ALL {
        let Connector::Built { descriptor: d, .. } = c else {
            continue;
        };
        let claims = |v: &serde_json::Value| {
            let says = |key: &str| {
                v[key]
                    .as_bool()
                    .unwrap_or_else(|| panic!("{}: {key} is not a boolean in {v}", d.id))
            };
            (says("host_accepts"), says("operational"))
        };
        let reads = (
            claims(&entry(d.id)),
            claims(&describe(d.id).unwrap()),
            claims(&c.status()),
        );
        let host = d.runtimes.contains(&Runtime::Host) && d.awaits.is_empty();
        let said = (host, false);
        assert_eq!(reads, (said, said, said), "{}", d.id);
    }
}
