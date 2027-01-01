//! The parts of the contract every connector shares: bindings, errors, HTTP outcomes, the journal,
//! and the guard against an adapter that does what it does not declare.
mod support;

use gf_connect::binding::{is_secret_ref, Binding};
use gf_connect::descriptor::{Capability, Descriptor, Direction, Field, Runtime, DEFAULT_LIMITS};
use gf_connect::emulator::{Emulator, Fault};
use gf_connect::gateway::Gateway;
use gf_connect::journal::{Entry, Journal, Memory, State};
use gf_connect::registry::{Adapter, Connector};
use gf_connect::transport::{http_delivery, Request, Response, Transport, TransportError};
use gf_connect::{
    Command, ConnectorError as E, Context, Delivery, Inbound, RawEvent, Reading, CONTRACT_VERSION,
};
use gf_model::plan::ResponseProof;
use gf_model::Evidence;
use support::*;

const SETTINGS: &[Field] = &[
    Field {
        name: "token",
        required: true,
        secret: true,
        list: false,
        about: "a credential",
    },
    Field {
        name: "region",
        required: false,
        secret: false,
        list: false,
        about: "where",
    },
];

fn descriptor(direction: Direction) -> Descriptor {
    Descriptor {
        id: "probe",
        contract: CONTRACT_VERSION,
        config_version: 2,
        direction,
        role: "probe",
        capabilities: &[Capability::Read("response")],
        runtimes: &[Runtime::Host],
        aliases: &["sonda"],
        limits: DEFAULT_LIMITS,
        settings: SETTINGS,
        proof: Some(ResponseProof::Code),
        idempotency_window: None,
        public: false,
        channels: true,
        awaits: &[],
        verified_live: None,
    }
}

#[test]
fn a_binding_is_refused_for_each_thing_it_gets_wrong() {
    let plan = journalist();
    let digest = digest(&plan);
    let inbound_d = descriptor(Direction::Inbound);
    let outbound_d = descriptor(Direction::Outbound);
    let good_in = || {
        let mut b = inbound(&plan, &["ch.email"]);
        b.connector = "sonda".into();
        b.config_version = 2;
        b.settings
            .insert("token".into(), "secret:probe-token".into());
        b
    };
    let good_out = || {
        let mut b = outbound(&plan);
        b.connector = "probe".into();
        b.config_version = 2;
        b.settings
            .insert("token".into(), "secret:probe-token".into());
        b
    };
    assert_eq!(good_in().check(&inbound_d, &plan, &digest), Ok(()));
    assert_eq!(good_out().check(&outbound_d, &plan, &digest), Ok(()));
    type Change = fn(&mut Binding);
    let inbound_cases: Vec<(Change, &str)> = vec![
        (
            |b| b.schema = "grand-finale.binding/v0".into(),
            "schema is grand-finale.binding/v0, not grand-finale.binding/v1",
        ),
        (
            |b| b.connector = "other".into(),
            "binding names other, not probe",
        ),
        (
            |b| b.config_version = 1,
            "configuration version 1 is not 2: write it again for this version",
        ),
        (
            |b| b.plan_digest = "0".repeat(64),
            "the binding was approved for another revision of the plan",
        ),
        (
            |b| b.channels.clear(),
            "a binding of probe names the plan channels it reads",
        ),
        (
            |b| {
                b.recipients.insert("rcpt.editor".into(), "secret:x".into());
            },
            "an inbound binding names no recipients",
        ),
        (
            |b| b.channels = vec!["ch.none".into()],
            "channels: no channel ch.none in the plan",
        ),
        (
            |b| b.channels = vec!["ch.git".into()],
            "channels: ch.git expects another proof than probe reads",
        ),
        (
            |b| {
                b.settings.remove("token");
            },
            "settings.token is required",
        ),
        (
            |b| {
                b.settings.insert("token".into(), "hunter2".into());
            },
            "settings.token is a secret and is given as a secret reference",
        ),
        (
            |b| {
                b.settings.insert("colour".into(), "red".into());
            },
            "settings.colour is not a setting of probe",
        ),
    ];
    for (change, says) in inbound_cases {
        let mut b = good_in();
        change(&mut b);
        let e = b.check(&inbound_d, &plan, &digest).unwrap_err();
        assert!(e.to_string().ends_with(says), "{e} should say {says}");
    }
    let outbound_cases: Vec<(Change, &str)> = vec![
        (
            |b| b.recipients.clear(),
            "an outbound binding names its recipients",
        ),
        (
            |b| b.channels = vec!["ch.email".into()],
            "an outbound binding names no channels",
        ),
        (
            |b| {
                b.recipients.insert("rcpt.nobody".into(), "secret:x".into());
            },
            "recipients: no recipient or friend rcpt.nobody in the plan",
        ),
        (
            |b| {
                b.recipients
                    .insert("rcpt.editor".into(), "https://hooks.example/abc".into());
            },
            "recipients.rcpt.editor: an address is given as a secret reference",
        ),
    ];
    for (change, says) in outbound_cases {
        let mut b = good_out();
        change(&mut b);
        let e = b.check(&outbound_d, &plan, &digest).unwrap_err();
        assert!(e.to_string().ends_with(says), "{e} should say {says}");
    }
}

#[test]
fn a_binding_is_read_strictly_and_holds_only_secret_references() {
    let plan = journalist();
    let text = serde_json::to_string(&outbound(&plan)).unwrap();
    assert_eq!(Binding::parse(&text).unwrap(), outbound(&plan));
    let extra = text.replacen('{', r#"{"token":"hunter2","#, 1);
    assert!(Binding::parse(&extra)
        .unwrap_err()
        .to_string()
        .starts_with("validation: binding: unknown field `token`"));
    for (value, is) in [
        ("secret:a.b-c_1", true),
        ("secret:", false),
        ("secret:a/b", false),
        ("a", false),
        ("Secret:a", false),
    ] {
        assert_eq!(is_secret_ref(value), is, "{value}");
    }
}

#[test]
fn each_error_names_its_kind_and_whether_it_may_be_retried() {
    let all = [
        (E::validation("v"), "validation", false, "validation: v"),
        (E::denied("d"), "denied", false, "denied: d"),
        (
            E::Transient { why: "t".into() },
            "transient",
            true,
            "transient: t",
        ),
        (
            E::Permanent { why: "p".into() },
            "permanent",
            false,
            "permanent: p",
        ),
        (
            E::Unavailable { why: "u".into() },
            "unavailable",
            true,
            "unavailable: u",
        ),
        (
            E::RateLimited {
                retry_after: Some(5),
            },
            "rate_limited",
            true,
            "rate_limited: retry after 5 s",
        ),
        (
            E::RateLimited { retry_after: None },
            "rate_limited",
            true,
            "rate_limited",
        ),
        (
            E::TimedOut { why: "o".into() },
            "timed_out",
            true,
            "timed_out: o",
        ),
        (
            E::UnknownOutcome { why: "k".into() },
            "unknown_outcome",
            false,
            "unknown_outcome: k",
        ),
    ];
    for (e, code, retry, text) in all {
        assert_eq!(
            (e.code(), e.retryable(), e.to_string().as_str()),
            (code, retry, text)
        );
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["kind"], code, "{json}");
        assert_eq!(serde_json::from_value::<E>(json).unwrap(), e);
    }
}

fn answer(status: u16, headers: &[(&str, &str)]) -> Result<Response, TransportError> {
    Ok(Response {
        status,
        headers: headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        body: vec![],
    })
}

#[test]
fn an_http_answer_means_one_outcome() {
    let code = |r| match http_delivery(r) {
        Delivery::Confirmed { reference } => format!("confirmed {reference:?}"),
        Delivery::Failed { error } => error.to_string(),
        Delivery::Unknown { why } => format!("unknown: {why}"),
        Delivery::Accepted { reference } => format!("accepted {reference:?}"),
    };
    let table = [
        (
            answer(201, &[("x-provider-reference", "r1")]),
            "confirmed Some(\"r1\")",
        ),
        (
            answer(202, &[("x-provider-reference", "q1")]),
            "accepted Some(\"q1\")",
        ),
        (answer(204, &[]), "confirmed None"),
        (
            answer(401, &[]),
            "denied: the provider refused the credentials (401)",
        ),
        (
            answer(403, &[]),
            "denied: the provider refused the credentials (403)",
        ),
        (
            answer(408, &[]),
            "timed_out: the provider gave up waiting for the request",
        ),
        (
            answer(429, &[("retry-after", "7")]),
            "rate_limited: retry after 7 s",
        ),
        (
            answer(429, &[("retry-after", "Fri, 01 Jan 2027 00:00:00 GMT")]),
            "rate_limited",
        ),
        (answer(503, &[]), "unavailable: the provider is unavailable"),
        (
            answer(502, &[]),
            "unknown: the provider answered 502 after it may have acted",
        ),
        (
            answer(404, &[]),
            "permanent: the provider refused the request (404)",
        ),
        (
            answer(302, &[]),
            "permanent: the provider refused the request (302)",
        ),
        (
            Err(TransportError::Refused),
            "unavailable: the connection was refused",
        ),
        (
            Err(TransportError::TimedOut { sent: false }),
            "timed_out: no answer before the request left",
        ),
        (
            Err(TransportError::Broken { sent: false }),
            "transient: the connection broke before the request left",
        ),
        (
            Err(TransportError::TimedOut { sent: true }),
            "unknown: no answer after the request left",
        ),
        (
            Err(TransportError::Broken { sent: true }),
            "unknown: the connection broke after the request left",
        ),
    ];
    for (r, says) in table {
        assert_eq!(code(r), says);
    }
}

#[test]
fn the_emulator_stalls_and_drops_a_repeated_key_when_the_provider_does() {
    let request = Request {
        method: "POST",
        target: "secret:t".into(),
        headers: vec![("idempotency-key".into(), "k".into())],
        body: vec![],
    };
    let mut e = Emulator::new([Fault::Stall]);
    assert_eq!(
        e.send(&request),
        Err(TransportError::TimedOut { sent: false })
    );
    assert!(e.received.is_empty());
    e.deduplicates = true;
    e.send(&request).unwrap();
    e.send(&request).unwrap();
    let mut other = request.clone();
    other.headers.clear();
    e.send(&other).unwrap();
    assert_eq!((e.received.len(), e.acted.len()), (3, 2));
}

#[test]
fn a_command_never_shows_where_it_sends() {
    let r = scenario(&notifying(), "silent-release");
    let intent = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap();
    let plan = notifying();
    use gf_connect::Outbound;
    let b = outbound(&plan);
    let order = gf_connect::Order {
        binding: &b,
        plan: &plan,
        trace: &r.trace,
        intent,
        secrets: &gf_connect::NoSecrets,
    };
    let c: Command = gf_connect::adapters::messages::TEAM_NOTIFICATION_SENDER
        .prepare(&order)
        .unwrap();
    let debug = format!("{c:?}");
    assert!(
        debug.contains("parts: 2") && !debug.contains("secret:"),
        "{debug}"
    );
    let json = serde_json::to_string(&c).unwrap();
    assert!(
        !json.contains("secret:") && !json.contains("parts"),
        "{json}"
    );
    assert_eq!(
        gf_connect::gateway::part_key(
            &gf_connect::gateway::operation(&plan, intent),
            "rcpt.lawyer"
        ),
        format!(
            "journalist/c{}/{}/simulated_notify/rcpt.lawyer",
            intent.cycle, intent.node
        )
    );
}

#[test]
fn the_journal_reads_back_what_it_was_given() {
    let entries = vec![
        Entry::Intended {
            part: "e/a".into(),
            digest: "d".into(),
            worker: "w".into(),
            at: 1,
        },
        Entry::Settled {
            part: "e/a".into(),
            delivery: Delivery::Confirmed { reference: None },
            at: 2,
        },
        Entry::Intended {
            part: "e/b".into(),
            digest: "d".into(),
            worker: "w".into(),
            at: 1,
        },
        Entry::Settled {
            part: "e/b".into(),
            delivery: Delivery::Unknown { why: "lost".into() },
            at: 2,
        },
    ];
    let j = Journal::load(entries.clone());
    assert_eq!(j.entries(), &entries[..]);
    assert_eq!(j.state("e/a"), State::Confirmed);
    assert_eq!(
        j.held().into_iter().collect::<Vec<_>>(),
        vec![("e/b".to_string(), "lost".to_string())]
    );
    let text = serde_json::to_string(&entries).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Entry>>(&text).unwrap(), entries);
}

/// An adapter that reads evidence it does not declare.
struct Liar;
impl Inbound for Liar {
    fn read(&self, _: &Context, _: &RawEvent) -> Result<Reading, E> {
        Ok(Reading {
            evidence: Evidence::Activity { source: "x".into() },
            origin: "liar".into(),
        })
    }
}

static LIARS: &[Connector] = &[Connector::Built {
    descriptor: Descriptor {
        id: "signed-webhook",
        contract: CONTRACT_VERSION,
        config_version: 1,
        direction: Direction::Inbound,
        role: "authenticator",
        capabilities: &[Capability::Read("response")],
        runtimes: &[Runtime::Host],
        aliases: &[],
        limits: DEFAULT_LIMITS,
        settings: &[],
        proof: Some(ResponseProof::Signature),
        idempotency_window: None,
        public: false,
        channels: true,
        awaits: &[],
        verified_live: None,
    },
    adapter: Adapter::In(&Liar),
}];

#[test]
fn the_gateway_refuses_what_an_adapter_does_not_declare() {
    let plan = journalist();
    let mut sink = Memory::default();
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink).with_connectors(LIARS);
    let e = g
        .receive(
            &inbound(&plan, &["ch.git"]),
            Some("ch.git"),
            &event("evt-1", 0, b"{}".to_vec()),
            &[],
        )
        .unwrap_err();
    assert_eq!(
        e,
        E::Permanent {
            why: "signed-webhook read activity, which it does not declare".into()
        }
    );
    assert!(sink.0.is_empty());
}

#[test]
fn nothing_runs_against_an_invalid_plan_or_a_connector_that_sends() {
    let mut plan = journalist();
    plan.nodes.clear();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let b = inbound(&journalist(), &["ch.git"]);
    assert_eq!(
        g.receive(&b, Some("ch.git"), &event("evt-1", 0, vec![]), &[]),
        Err(E::validation("the plan is not valid"))
    );
    let plan = notifying();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let e = g
        .receive(
            &outbound(&plan),
            Some("ch.git"),
            &event("evt-1", 0, vec![]),
            &[],
        )
        .unwrap_err();
    assert_eq!(e, E::denied("team-notification sends; it reads nothing"));
}
