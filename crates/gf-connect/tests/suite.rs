//! The contract suite, derived from the registry: every built inbound connector, bound from its own
//! descriptor, refuses a body that is not JSON, an event its host cannot verify for lack of a
//! secret, and an unsigned one; none of them crashes on garbage.
mod support;

use gf_connect::descriptor::{Direction, Runtime};
use gf_connect::gateway::{Gateway, Received};
use gf_connect::journal::{Journal, Memory};
use gf_connect::registry::{Connector, ALL};
use gf_connect::{Binding, ConnectorError, Descriptor, RawEvent, Secrets};
use gf_model::plan::Plan;
use support::*;

/// A binding made from the descriptor alone: a channel whose proof it reads, every required
/// setting, a secret one as a reference.
fn binding(plan: &Plan, d: &Descriptor) -> Binding {
    let channel = plan
        .channels
        .iter()
        .find(|c| d.proof.is_none_or(|p| p == c.proof))
        .unwrap();
    let channels: Vec<&str> = if d.channels {
        vec![channel.id.as_str()]
    } else {
        vec![]
    };
    let settings: Vec<(String, String)> = d
        .settings
        .iter()
        .filter(|f| f.required)
        .map(|f| {
            (
                f.name.to_string(),
                if f.secret {
                    format!("secret:{}", f.name)
                } else {
                    "friend.ana".into()
                },
            )
        })
        .collect();
    let pairs: Vec<(&str, &str)> = settings
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    bind(plan, d.id, &channels, &pairs)
}

/// Every secret a binding can name resolves.
struct Everything;
impl Secrets for Everything {
    fn resolve(&self, reference: &str) -> Option<String> {
        Some(format!("value of {reference}"))
    }
}

fn inbound() -> impl Iterator<Item = &'static Descriptor> {
    ALL.iter().filter_map(|c| match c {
        Connector::Built { descriptor, .. } if descriptor.direction == Direction::Inbound => {
            Some(descriptor)
        }
        _ => None,
    })
}

fn try_receive(
    plan: &Plan,
    d: &Descriptor,
    secrets: Option<&dyn Secrets>,
    e: &RawEvent,
) -> Result<Received, ConnectorError> {
    let b = binding(plan, d);
    let channel = b.channels.first().cloned();
    let mut sink = Memory::default();
    let mut g = Gateway::new(plan, Runtime::Host, Journal::default(), &mut sink);
    if let Some(s) = secrets {
        g = g.with_secrets(s);
    }
    g.receive(&b, channel.as_deref(), e, &[])
}

fn fresh(body: &[u8], content_type: &str) -> RawEvent {
    let mut e = event("suite-1", 1_800_000_000, body.to_vec());
    e.headers.insert("content-type".into(), content_type.into());
    e.headers
        .insert("x-slack-request-timestamp".into(), "1800000000".into());
    e
}

#[test]
fn every_inbound_connector_refuses_a_body_that_is_not_json() {
    let plan = journalist();
    for d in inbound() {
        let e = try_receive(&plan, d, Some(&Everything), &fresh(b"{}", "text/plain")).unwrap_err();
        assert!(
            e.code() == "validation" && e.to_string().contains("application/json"),
            "{}: {e}",
            d.id
        );
    }
}

#[test]
fn every_connector_with_a_secret_refuses_what_its_host_cannot_verify() {
    let plan = journalist();
    let mut checked = 0;
    for d in inbound().filter(|d| d.settings.iter().any(|f| f.secret)) {
        let e = try_receive(&plan, d, None, &fresh(b"{}", "application/json")).unwrap_err();
        assert_eq!(e.code(), "unavailable", "{}: {e}", d.id);
        let e = try_receive(
            &plan,
            d,
            Some(&Everything),
            &fresh(b"{}", "application/json"),
        )
        .unwrap_err();
        assert_eq!(e.code(), "denied", "{}: an unsigned event: {e}", d.id);
        checked += 1;
    }
    assert_eq!(
        checked, 11,
        "every connector that verifies its provider or sender"
    );
}

#[test]
fn a_connector_without_a_provider_secret_turns_garbage_into_malformed() {
    let plan = journalist();
    let mut checked = 0;
    for d in inbound().filter(|d| !d.settings.iter().any(|f| f.secret)) {
        let got =
            try_receive(&plan, d, None, &fresh(b"[\"garbage\"]", "application/json")).unwrap();
        let Received::Entry(entry) = got else {
            panic!("{}: a new event", d.id)
        };
        assert_eq!(entry.evidence.kind(), "malformed", "{}", d.id);
        checked += 1;
    }
    assert_eq!(
        checked, 5,
        "signed-webhook, the coordinators' and the three attestation connectors"
    );
}
