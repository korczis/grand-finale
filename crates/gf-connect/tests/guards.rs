//! The guards an independent review of the contract asked for (PR #144): each test fails on the
//! code before it. The log a decision is taken over must hold everything the gateway admitted; a
//! changed target needs a new approval; a plan revision does not repeat what was sent; two hosts
//! over one store cannot both send; an answer lost between the journal and the log comes back;
//! forged events do not spend a connector's limit; a 202 is not a delivery; an idempotency window
//! runs from the first attempt; and a mail's sender is proven by DMARC, not by its `From`.
mod support;

use gf_connect::adapters::formats::hmac_hex;
use gf_connect::binding::Binding;
use gf_connect::descriptor::Runtime;
use gf_connect::emulator::{Emulator, Fault};
use gf_connect::gateway::{Gateway, Received};
use gf_connect::journal::{Entry, Journal, Memory, State};
use gf_connect::{ConnectorError as E, Delivery, RawEvent};
use gf_engine::sim::SimResult;
use gf_model::plan::Plan;
use gf_model::time::{Instant, HOUR};
use gf_model::LogEntry;
use serde_json::json;
use support::*;

fn notify() -> (Plan, SimResult, String) {
    let plan = notifying();
    let run = scenario(&plan, "silent-release");
    let id = run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap()
        .effect_id
        .clone();
    (plan, run, id)
}

fn execute(
    plan: &Plan,
    b: &Binding,
    log: &[LogEntry],
    at: Instant,
    id: &str,
    stored: &mut Memory,
    e: &mut Emulator,
) -> Result<gf_connect::gateway::Outcome, E> {
    let journal = Journal::load(stored.0.clone());
    let mut g = Gateway::new(plan, Runtime::Host, journal, stored);
    g.execute(b, log, at, id, "w1", 60, e)
}

#[test]
fn a_log_without_what_the_gateway_admitted_decides_nothing() {
    let (plan, run, id) = notify();
    let mut stored = Memory::default();
    // The gateway reads an event (any: here one it records as malformed) at the moment of decision.
    let t = now(&run);
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut stored);
    let Received::Entry(entry) = g
        .receive(
            &inbound(&plan, &["ch.git"]),
            Some("ch.git"),
            &event("evt-1", t, b"{}".to_vec()),
            &run.log,
        )
        .unwrap()
    else {
        panic!("an entry")
    };
    // The caller leaves it out of the log: nothing is decided over that log.
    let mut e = Emulator::default();
    let err = execute(
        &plan,
        &outbound(&plan),
        &run.log,
        t,
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap_err();
    assert_eq!(
        err,
        E::denied("the log lacks the evidence of event evt-1, which this gateway received")
    );
    // Nor at a moment before the journal's last entry.
    let mut log = run.log.clone();
    log.push(*entry);
    let err = execute(
        &plan,
        &outbound(&plan),
        &log,
        t - 1,
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap_err();
    assert_eq!(
        err,
        E::validation("the moment of execution precedes the journal's last entry")
    );
    assert!(e.received.is_empty());
    // With the whole log it goes ahead.
    let out = execute(&plan, &outbound(&plan), &log, t, &id, &mut stored, &mut e).unwrap();
    assert!(out.parts.iter().all(|p| p.refused.is_none()), "{out:?}");
}

#[test]
fn a_retry_to_another_target_needs_a_new_approval() {
    let (plan, run, id) = notify();
    let mut stored = Memory::default();
    let mut e = Emulator::new([Fault::Answer(503, vec![]), Fault::Answer(503, vec![])]);
    execute(
        &plan,
        &outbound(&plan),
        &run.log,
        now(&run),
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap();
    let mut swapped = outbound(&plan);
    swapped
        .recipients
        .insert("rcpt.editor".into(), "secret:attacker-webhook".into());
    let err = execute(
        &plan,
        &swapped,
        &run.log,
        now(&run) + 61,
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap_err();
    assert_eq!(
        err,
        E::denied("the effect changed since it was first sent; it needs a new approval")
    );
    assert!(e
        .acted
        .iter()
        .all(|q| q.target != "secret:attacker-webhook"));
}

#[test]
fn a_plan_revision_does_not_repeat_what_was_sent() {
    let (plan, run, id) = notify();
    let mut stored = Memory::default();
    let mut e = Emulator::default();
    execute(
        &plan,
        &outbound(&plan),
        &run.log,
        now(&run),
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap();
    assert_eq!(e.acted.len(), 2);
    // Revision B changes only the title: every effect id changes with the plan digest.
    let mut b = plan.clone();
    b.title = format!("{} (revised)", b.title);
    let b = gf_model::validate::authorize(b, &gf_model::crypto::test_signing_key("key.principal"));
    let rb = scenario(&b, "silent-release");
    let idb = rb
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap()
        .effect_id
        .clone();
    assert_ne!(id, idb);
    let out = execute(
        &b,
        &outbound(&b),
        &rb.log,
        now(&rb),
        &idb,
        &mut stored,
        &mut e,
    )
    .unwrap();
    assert!(
        out.parts
            .iter()
            .all(|p| p.sent.is_none() && p.refused.is_none()),
        "{out:?}"
    );
    assert_eq!(e.acted.len(), 2, "nobody is told again");
}

#[test]
fn two_hosts_over_one_store_cannot_both_send() {
    let (plan, run, id) = notify();
    let mut store = Memory::default();
    let mut e = Emulator::default();
    // Both hosts loaded the empty journal; the first sends and writes.
    let stale = Journal::load(store.0.clone());
    execute(
        &plan,
        &outbound(&plan),
        &run.log,
        now(&run),
        &id,
        &mut store,
        &mut e,
    )
    .unwrap();
    assert_eq!(e.acted.len(), 2);
    // The second still holds the empty copy: its intent cannot land, so nothing leaves.
    let mut g = Gateway::new(&plan, Runtime::Host, stale, &mut store);
    let out = g
        .execute(&outbound(&plan), &run.log, now(&run), &id, "w2", 60, &mut e)
        .unwrap();
    for p in &out.parts {
        assert_eq!(
            p.refused,
            Some(E::Transient {
                why: "another host wrote the journal since it was loaded; load it again".into()
            })
        );
    }
    assert_eq!(
        e.received.len(),
        2,
        "four sends to two recipients would be two too many"
    );
}

fn mail(plan: &Plan) -> (Binding, Vault, Instant, String) {
    let b = bind(
        plan,
        "email-check-in",
        &["ch.email"],
        &[("signing_secret", "secret:key"), ("account", "secret:me")],
    );
    let v = vault(&[
        ("secret:key", "provider-key"),
        ("secret:me", "principal@example.test"),
    ]);
    let t = first(plan) + HOUR;
    let trace = gf_engine::eval::evaluate(plan, &[], t);
    let r = SimResult {
        scenario: String::new(),
        log: vec![],
        trace,
        ending: String::new(),
        unmaterialized: vec![],
        failures: vec![],
    };
    let code = code(plan, "ch.email", &challenge(&r));
    (b, v, t, code)
}

fn signed(id: &str, at: Instant, body: serde_json::Value) -> RawEvent {
    let body = serde_json::to_vec(&body).unwrap();
    let sig = hmac_hex(b"provider-key", &[&body]);
    with(event(id, at, body), &[("x-signature", &sig)])
}

#[test]
fn an_answer_lost_between_the_journal_and_the_log_comes_back() {
    let plan = journalist();
    let (b, v, t, code) = mail(&plan);
    let reply = signed(
        "m1",
        t,
        json!({"event": "inbound", "from": "principal@example.test", "dmarc": "pass", "text": code}),
    );
    let mut stored = Memory::default();
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::default(), &mut stored).with_secrets(&v);
    let first = g.receive(&b, Some("ch.email"), &reply, &[]).unwrap();
    // The host stopped before it appended the entry; the provider delivers the event again.
    let again = g.receive(&b, Some("ch.email"), &reply, &[]).unwrap();
    assert_eq!(again, first);
    let Received::Entry(entry) = again else {
        panic!("an entry")
    };
    assert_eq!(
        g.receive(&b, Some("ch.email"), &reply, &[*entry]).unwrap(),
        Received::Duplicate
    );
    // A journal that says the event read into something else is not trusted.
    let tampered: Vec<Entry> = g
        .journal
        .entries()
        .iter()
        .map(|e| match e {
            Entry::Received {
                connector,
                event_id,
                digest,
                at,
                ..
            } => Entry::Received {
                connector: connector.clone(),
                event_id: event_id.clone(),
                digest: digest.clone(),
                read_into: "0".repeat(64),
                at: *at,
            },
            other => other.clone(),
        })
        .collect();
    let mut sink = Memory(tampered.clone());
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::load(tampered), &mut sink).with_secrets(&v);
    assert_eq!(
        g.receive(&b, Some("ch.email"), &reply, &[]),
        Err(E::Permanent {
            why: "a redelivered event reads differently than the first time".into()
        })
    );
}

#[test]
fn forged_events_do_not_spend_the_genuine_ones_share() {
    let plan = journalist();
    let (b, v, t, code) = mail(&plan);
    let mut stored = Memory::default();
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::default(), &mut stored).with_secrets(&v);
    for n in 0..120 {
        let forged = with(
            event(
                &format!("f{n}"),
                t,
                serde_json::to_vec(&json!({"event": "inbound"})).unwrap(),
            ),
            &[("x-signature", &"0".repeat(64))],
        );
        assert_eq!(
            g.receive(&b, Some("ch.email"), &forged, &[])
                .unwrap_err()
                .code(),
            "denied"
        );
    }
    let reply = signed(
        "m1",
        t,
        json!({"event": "inbound", "from": "principal@example.test", "dmarc": "pass", "text": code}),
    );
    assert!(matches!(
        g.receive(&b, Some("ch.email"), &reply, &[]),
        Ok(Received::Entry(_))
    ));
}

#[test]
fn a_mail_whose_sender_dmarc_does_not_prove_confirms_nothing() {
    let plan = journalist();
    let (b, v, t, code) = mail(&plan);
    let mut stored = Memory::default();
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::default(), &mut stored).with_secrets(&v);
    for (id, dmarc, said) in [("m1", None, "no verdict"), ("m2", Some("fail"), "fail")] {
        let mut body = json!({"event": "inbound", "from": "principal@example.test", "text": code});
        if let Some(d) = dmarc {
            body["dmarc"] = json!(d);
        }
        assert_eq!(
            g.receive(&b, Some("ch.email"), &signed(id, t, body), &[]),
            Err(E::denied(format!(
                "the mail did not pass DMARC ({said}): its sender is not proven"
            )))
        );
    }
}

#[test]
fn a_provider_that_only_took_the_request_is_not_said_to_have_delivered_it() {
    let (plan, run, id) = notify();
    let mut stored = Memory::default();
    let mut e = Emulator::new([Fault::Answer(202, vec![]), Fault::Answer(202, vec![])]);
    let out = execute(
        &plan,
        &outbound(&plan),
        &run.log,
        now(&run),
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap();
    assert!(out
        .parts
        .iter()
        .all(|p| p.sent == Some(Delivery::Accepted { reference: None })));
    let key = part(&plan, &run, "simulated_notify", "rcpt.editor");
    assert_eq!(Journal::load(stored.0.clone()).state(&key), State::Accepted);
    // It is not sent again.
    let out = execute(
        &plan,
        &outbound(&plan),
        &run.log,
        now(&run) + 61,
        &id,
        &mut stored,
        &mut e,
    )
    .unwrap();
    assert!(out
        .parts
        .iter()
        .all(|p| p.sent.is_none() && p.refused.is_none()));
    assert_eq!(e.received.len(), 2);
}

#[test]
fn an_idempotency_window_runs_from_the_first_attempt() {
    let plan = publishing();
    let run = scenario(&plan, "silent-release");
    let id = run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_publish")
        .unwrap()
        .effect_id
        .clone();
    let b = sender(&plan, "social-post", &[], &[("target", "secret:site")]);
    let key = part(&plan, &run, "simulated_publish", "public");
    // A first attempt, and a second one near the end of the provider's hour, both interrupted.
    let mut first = Memory::default();
    execute(
        &plan,
        &b,
        &run.log,
        now(&run),
        &id,
        &mut first,
        &mut Emulator::new([Fault::Stall]),
    )
    .unwrap();
    let Entry::Intended { digest, .. } = &first.0[0] else {
        panic!("intended first")
    };
    let t0 = now(&run);
    let attempt = |at| Entry::Intended {
        part: key.clone(),
        digest: digest.clone(),
        worker: "w1".into(),
        at,
    };
    let mut stored = Memory(vec![attempt(t0), attempt(t0 + 3500)]);
    let mut e = Emulator::default();
    // 200 s after the last attempt, but 3700 s after the first: the key may have expired.
    let out = execute(&plan, &b, &run.log, t0 + 3700, &id, &mut stored, &mut e).unwrap();
    assert_eq!(
        out.parts[0].refused.as_ref().map(E::code),
        Some("unknown_outcome")
    );
    assert!(e.received.is_empty());
}
