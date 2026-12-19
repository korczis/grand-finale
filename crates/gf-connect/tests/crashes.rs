//! The host stops, or its journal cannot be written, at each point of a send: before the intent,
//! after the request left and before the answer was stored, and while it holds a lost part.
mod support;

use gf_connect::adapters::messages::{TEAM_NOTIFICATION as DESCRIPTOR, TEAM_NOTIFICATION_SENDER};
use gf_connect::descriptor::{Descriptor, Limits, Runtime};
use gf_connect::emulator::Emulator;
use gf_connect::gateway::Gateway;
use gf_connect::journal::{Entry, Journal, Memory, Sink, SinkError, State};
use gf_connect::registry::{Adapter, Connector};
use gf_connect::ConnectorError;
use support::*;

/// A journal that takes `room` entries and then refuses every write, as a full disk does.
struct Fills {
    room: usize,
    kept: Vec<Entry>,
}

impl Sink for Fills {
    fn append(&mut self, _: usize, entry: &Entry) -> Result<(), SinkError> {
        if self.kept.len() == self.room {
            return Err(SinkError::Failed("disk full".into()));
        }
        self.kept.push(entry.clone());
        Ok(())
    }
}

fn intent(plan: &gf_model::plan::Plan) -> (gf_engine::sim::SimResult, String) {
    let run = scenario(plan, "silent-release");
    let id = run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap()
        .effect_id
        .clone();
    (run, id)
}

#[test]
fn a_stop_after_the_request_left_and_before_the_answer_was_stored_holds_the_part() {
    let plan = notifying();
    let (run, id) = intent(&plan);
    let mut e = Emulator::default();
    // The intent is stored, the request leaves and the provider acts, and the answer is not stored.
    let mut sink = Fills {
        room: 1,
        kept: vec![],
    };
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let out = g
        .execute(&outbound(&plan), &run.log, now(&run), &id, "w1", 60, &mut e)
        .unwrap();
    let refused = out.parts[0].refused.clone().unwrap();
    assert_eq!(
        refused,
        ConnectorError::Unavailable {
            why: "the journal cannot be written: disk full".into()
        }
    );
    assert_eq!(e.acted.len(), 1);
    // The host starts again from what it stored: the part was intended and never settled.
    let stored = sink.kept.clone();
    let mut sink = Memory(stored.clone());
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::load(stored), &mut sink);
    let out = g
        .execute(
            &outbound(&plan),
            &run.log,
            now(&run) + 120,
            &id,
            "w1",
            60,
            &mut e,
        )
        .unwrap();
    assert_eq!(
        out.parts[0].refused.as_ref().map(|e| e.code()),
        Some("unknown_outcome")
    );
    assert!(
        out.parts[1].sent.is_some(),
        "the other recipient is still told"
    );
    assert_eq!(
        e.acted
            .iter()
            .filter(|q| q.target == "secret:editor-webhook")
            .count(),
        1,
        "never twice"
    );
    assert!(matches!(
        g.journal
            .state(&part(&plan, &run, "simulated_notify", "rcpt.editor")),
        State::Unknown { .. }
    ));
}

#[test]
fn a_part_that_cannot_be_marked_unknown_is_not_sent() {
    let plan = notifying();
    let (run, id) = intent(&plan);
    let stale = vec![Entry::Intended {
        part: part(&plan, &run, "simulated_notify", "rcpt.editor"),
        digest: String::new(),
        worker: "w1".into(),
        at: now(&run),
    }];
    let mut sink = Fills {
        room: 0,
        kept: vec![],
    };
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::load(stale), &mut sink);
    let mut e = Emulator::default();
    let out = g.execute(
        &outbound(&plan),
        &run.log,
        now(&run) + 120,
        &id,
        "w1",
        60,
        &mut e,
    );
    // The stored intent has another digest than this effect: it is refused before anything else.
    assert_eq!(out.unwrap_err().code(), "denied");
    let mut first = Memory::default();
    Gateway::new(&plan, Runtime::Host, Journal::default(), &mut first)
        .execute(
            &outbound(&plan),
            &run.log,
            now(&run),
            &id,
            "w1",
            60,
            &mut Emulator::new([gf_connect::emulator::Fault::Stall]),
        )
        .unwrap();
    let digest = match &first.0[0] {
        Entry::Intended { digest, .. } => digest.clone(),
        _ => unreachable!(),
    };
    let stale = vec![Entry::Intended {
        part: part(&plan, &run, "simulated_notify", "rcpt.editor"),
        digest,
        worker: "w1".into(),
        at: now(&run),
    }];
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::load(stale), &mut sink);
    let out = g
        .execute(
            &outbound(&plan),
            &run.log,
            now(&run) + 120,
            &id,
            "w1",
            60,
            &mut e,
        )
        .unwrap();
    assert_eq!(
        out.parts[0].refused.as_ref().map(|e| e.code()),
        Some("unavailable")
    );
    assert!(e.received.is_empty());
}

#[test]
fn an_event_that_cannot_be_journaled_is_not_read() {
    let plan = journalist();
    let mut sink = Fills {
        room: 0,
        kept: vec![],
    };
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let e = g
        .receive(
            &inbound(&plan, &["ch.git"]),
            Some("ch.git"),
            &event("evt-1", 0, b"{}".to_vec()),
            &[],
        )
        .unwrap_err();
    assert_eq!(e.code(), "unavailable");
    assert!(g.journal.received("signed-webhook", "evt-1").is_none());
}

static SLOW: &[Connector] = &[Connector::Built {
    descriptor: Descriptor {
        limits: Limits {
            per_minute: 1,
            ..DESCRIPTOR.limits
        },
        ..DESCRIPTOR
    },
    adapter: Adapter::Out(&TEAM_NOTIFICATION_SENDER),
}];

#[test]
fn a_send_over_the_connector_limit_waits() {
    let plan = notifying();
    let (run, id) = intent(&plan);
    let mut sink = Memory::default();
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink).with_connectors(SLOW);
    let mut e = Emulator::default();
    let out = g
        .execute(&outbound(&plan), &run.log, now(&run), &id, "w1", 60, &mut e)
        .unwrap();
    assert!(out.parts[0].sent.is_some());
    assert_eq!(
        out.parts[1].refused,
        Some(ConnectorError::RateLimited {
            retry_after: Some(60)
        })
    );
    // A refused part was not intended, so it goes out once the window has room.
    let out = g
        .execute(
            &outbound(&plan),
            &run.log,
            now(&run) + 60,
            &id,
            "w1",
            60,
            &mut e,
        )
        .unwrap();
    assert!(out.parts[1].sent.is_some());
    assert_eq!(e.acted.len(), 2);
}

#[test]
fn a_connector_that_is_not_built_does_nothing() {
    let plan = journalist();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let mut b = inbound(&plan, &["ch.git"]);
    b.connector = "passkey".into();
    let e = g
        .receive(&b, Some("ch.git"), &event("evt-1", 0, vec![]), &[])
        .unwrap_err();
    assert_eq!(e, ConnectorError::validation("no connector passkey"));
    b.connector = "passkey-webauthn".into();
    let e = g
        .receive(&b, Some("ch.git"), &event("evt-1", 0, vec![]), &[])
        .unwrap_err();
    assert!(
        e.to_string()
            .starts_with("denied: passkey-webauthn is not built (I0313: waits for"),
        "{e}"
    );
    assert!(sink.0.is_empty());
}
