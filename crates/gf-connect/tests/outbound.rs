//! `team-notification` through the gateway: one send per recipient, the journal before and after
//! it, and every outcome a provider can give.
mod support;

use gf_connect::descriptor::Runtime;
use gf_connect::emulator::{Emulator, Fault};
use gf_connect::gateway::{Gateway, Outcome};
use gf_connect::journal::{Entry, Journal, Memory, Sink, SinkError, State};
use gf_connect::{ConnectorError, Delivery};
use gf_engine::sim::SimResult;
use gf_model::plan::Plan;
use support::*;

struct Run {
    plan: Plan,
    run: SimResult,
    id: String,
}

fn release() -> Run {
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
    Run { plan, run, id }
}

fn go(
    g: &mut Gateway,
    r: &Run,
    worker: &str,
    at: i64,
    e: &mut Emulator,
) -> Result<Outcome, ConnectorError> {
    g.execute(
        &outbound(&r.plan),
        &r.run.log,
        now(&r.run) + at,
        &r.id,
        worker,
        60,
        e,
    )
}

fn sent(o: &Outcome) -> Vec<Option<Delivery>> {
    o.parts.iter().map(|p| p.sent.clone()).collect()
}

fn refused(o: &Outcome) -> Vec<Option<String>> {
    o.parts
        .iter()
        .map(|p| p.refused.as_ref().map(|e| e.code().to_string()))
        .collect()
}

#[test]
fn each_recipient_is_told_once() {
    let r = release();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::new([Fault::Answer(200, vec![("x-provider-reference", "msg-1")])]);
    let o = go(&mut g, &r, "w1", 0, &mut e).unwrap();
    assert_eq!(
        sent(&o),
        vec![
            Some(Delivery::Confirmed {
                reference: Some("msg-1".into())
            }),
            Some(Delivery::Confirmed { reference: None })
        ]
    );
    assert_eq!(e.acted.len(), 2);
    assert_eq!(e.acted[0].target, "secret:editor-webhook");
    let text = String::from_utf8(e.acted[0].body.clone()).unwrap();
    assert!(
        text.contains("Synthetic notice: the plan acted. (plan journalist, cycle 0)"),
        "{text}"
    );
    // Again: nothing more is sent.
    assert_eq!(
        sent(&go(&mut g, &r, "w2", 10, &mut e).unwrap()),
        vec![None, None]
    );
    assert_eq!(e.received.len(), 2);
    // Each part was intended before it was settled.
    let kinds: Vec<&str> = sink
        .0
        .iter()
        .map(|x| match x {
            Entry::Intended { .. } => "intended",
            Entry::Settled { .. } => "settled",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["intended", "settled", "intended", "settled"]);
}

#[test]
fn a_lost_answer_is_held_until_a_person_resolves_it() {
    let r = release();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::new([Fault::LoseAnswer, Fault::Answer(500, vec![])]);
    let o = go(&mut g, &r, "w1", 0, &mut e).unwrap();
    assert!(matches!(o.parts[0].sent, Some(Delivery::Unknown { .. })));
    assert!(matches!(o.parts[1].sent, Some(Delivery::Unknown { ref why }) if why.contains("500")));
    // Held: nothing is sent again, however often it is asked.
    assert_eq!(
        refused(&go(&mut g, &r, "w1", 10, &mut e).unwrap()),
        vec![
            Some("unknown_outcome".into()),
            Some("unknown_outcome".into())
        ]
    );
    assert_eq!(e.received.len(), 2);
    let held = g.journal.held();
    assert_eq!(held.len(), 2);
    let editor = part(&r.plan, &r.run, "simulated_notify", "rcpt.editor");
    let lawyer = part(&r.plan, &r.run, "simulated_notify", "rcpt.lawyer");
    // The editor's provider did act; the lawyer's did not, so it is sent again, the same.
    g.resolve(
        &editor,
        true,
        "operator",
        "the message is in the channel",
        now(&r.run) + 20,
    )
    .unwrap();
    g.resolve(
        &lawyer,
        false,
        "operator",
        "nothing arrived",
        now(&r.run) + 20,
    )
    .unwrap();
    assert_eq!(g.journal.state(&editor), State::Confirmed);
    let o = go(&mut g, &r, "w1", 30, &mut e).unwrap();
    assert_eq!(
        sent(&o),
        vec![None, Some(Delivery::Confirmed { reference: None })]
    );
    assert_eq!(
        e.received[1].body, e.received[2].body,
        "the retry keeps the content"
    );
    assert_eq!(e.acted.len(), 2);
    // Only an unknown part is resolved, and by someone.
    assert!(g
        .resolve(&editor, true, "operator", "", now(&r.run))
        .unwrap_err()
        .to_string()
        .contains("not waiting"));
}

#[test]
fn a_resolution_names_who_made_it() {
    let r = release();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    go(&mut g, &r, "w1", 0, &mut Emulator::new([Fault::LoseAnswer])).unwrap();
    let part = part(&r.plan, &r.run, "simulated_notify", "rcpt.editor");
    assert_eq!(
        g.resolve(&part, true, "", "", now(&r.run)),
        Err(ConnectorError::validation("a resolution names who made it"))
    );
}

#[test]
fn a_restart_after_the_request_left_holds_the_part_instead_of_sending_twice() {
    let r = release();
    let part = part(&r.plan, &r.run, "simulated_notify", "rcpt.editor");
    // The host wrote the intent, the request may have left, and the host stopped.
    let mut first = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut first);
    go(&mut g, &r, "w1", 0, &mut Emulator::default()).unwrap();
    let digest = match &first.0[0] {
        Entry::Intended { digest, .. } => digest.clone(),
        _ => unreachable!(),
    };
    let stopped = vec![Entry::Intended {
        part: part.clone(),
        digest,
        worker: "w1".into(),
        at: now(&r.run),
    }];
    let mut sink = Memory(stopped.clone());
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::load(stopped), &mut sink);
    let mut e = Emulator::default();
    // Another worker within the lease leaves it alone.
    let o = go(&mut g, &r, "w2", 30, &mut e).unwrap();
    assert_eq!(refused(&o)[0].as_deref(), Some("transient"));
    // After the lease it is unknown, never sent again: this provider keeps no idempotency key.
    let o = go(&mut g, &r, "w2", 120, &mut e).unwrap();
    assert_eq!(refused(&o)[0].as_deref(), Some("unknown_outcome"));
    assert!(e
        .received
        .iter()
        .all(|q| q.target != "secret:editor-webhook"));
    assert!(matches!(g.journal.state(&part), State::Unknown { .. }));
}

#[test]
fn a_crash_before_the_request_left_sends_once() {
    let r = release();
    let mut sink = Memory::default();
    // Nothing was journaled: the host stopped before the intent was written.
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::default();
    go(&mut g, &r, "w1", 0, &mut e).unwrap();
    assert_eq!(e.acted.len(), 2);
}

#[test]
fn passing_failures_are_tried_again_and_end_after_the_attempts() {
    let r = release();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::new([
        Fault::Answer(429, vec![("retry-after", "30")]),
        Fault::Answer(400, vec![]),
        Fault::Answer(503, vec![]),
        Fault::Refuse,
    ]);
    let o = go(&mut g, &r, "w1", 0, &mut e).unwrap();
    assert_eq!(
        sent(&o)[0],
        Some(Delivery::Failed {
            error: ConnectorError::RateLimited {
                retry_after: Some(30)
            }
        })
    );
    assert!(matches!(
        &sent(&o)[1],
        Some(Delivery::Failed {
            error: ConnectorError::Permanent { .. }
        })
    ));
    // The lawyer's provider refused for good: it is not sent again.
    let o = go(&mut g, &r, "w1", 40, &mut e).unwrap();
    assert!(matches!(
        &sent(&o)[0],
        Some(Delivery::Failed {
            error: ConnectorError::Unavailable { .. }
        })
    ));
    assert_eq!(refused(&o)[1].as_deref(), Some("permanent"));
    let o = go(&mut g, &r, "w1", 50, &mut e).unwrap();
    assert!(matches!(
        &sent(&o)[0],
        Some(Delivery::Failed {
            error: ConnectorError::Unavailable { .. }
        })
    ));
    // Three attempts were the limit.
    let o = go(&mut g, &r, "w1", 70, &mut e).unwrap();
    let why = o.parts[0].refused.as_ref().unwrap().to_string();
    assert!(
        why.starts_with("permanent: final after 3 attempt(s)"),
        "{why}"
    );
    assert_eq!(e.acted.len(), 0);
}

#[test]
fn what_the_plan_does_not_authorize_now_is_refused() {
    let r = release();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::default();
    // Before the decisive moment the intent does not exist yet.
    let early = g
        .execute(
            &outbound(&r.plan),
            &r.run.log,
            now(&r.run) - 5 * 86_400,
            &r.id,
            "w1",
            60,
            &mut e,
        )
        .unwrap_err();
    assert!(early.to_string().contains("does not authorize"), "{early}");
    // A stand-down during the hold cancels it, whatever was decided before.
    let cancelled = scenario(&r.plan, "cancel-during-hold");
    let e2 = g
        .execute(
            &outbound(&r.plan),
            &cancelled.log,
            now(&cancelled),
            &r.id,
            "w1",
            60,
            &mut e,
        )
        .unwrap_err();
    assert_eq!(e2.code(), "denied");
    // A recipient without an approved address.
    let mut b = outbound(&r.plan);
    b.recipients.remove("rcpt.lawyer");
    let e3 = g
        .execute(&b, &r.run.log, now(&r.run), &r.id, "w1", 60, &mut e)
        .unwrap_err();
    assert_eq!(
        e3,
        ConnectorError::denied("recipient rcpt.lawyer has no approved address in the binding")
    );
    // An intent of a kind it does not execute.
    let challenge = r
        .run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_challenge")
        .unwrap();
    let e4 = g
        .execute(
            &outbound(&r.plan),
            &r.run.log,
            now(&r.run),
            &challenge.effect_id,
            "w1",
            60,
            &mut e,
        )
        .unwrap_err();
    assert_eq!(
        e4,
        ConnectorError::denied("team-notification does not execute simulated_challenge")
    );
    assert!(e.received.is_empty());
}

#[test]
fn a_changed_effect_needs_a_new_approval() {
    let r = release();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    go(
        &mut g,
        &r,
        "w1",
        0,
        &mut Emulator::new([Fault::Answer(503, vec![]), Fault::Answer(503, vec![])]),
    )
    .unwrap();
    let mut b = outbound(&r.plan);
    b.settings.insert("prefix".into(), "[ops]".into());
    let e = g
        .execute(
            &b,
            &r.run.log,
            now(&r.run),
            &r.id,
            "w1",
            60,
            &mut Emulator::default(),
        )
        .unwrap_err();
    assert_eq!(
        e,
        ConnectorError::denied(
            "the effect changed since it was first sent; it needs a new approval"
        )
    );
}

#[test]
fn the_prefix_is_put_before_the_notice() {
    let r = release();
    let mut b = outbound(&r.plan);
    b.settings.insert("prefix".into(), "[ops]".into());
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::default();
    g.execute(&b, &r.run.log, now(&r.run), &r.id, "w1", 60, &mut e)
        .unwrap();
    assert!(String::from_utf8_lossy(&e.acted[0].body).contains("[ops] Synthetic notice"));
}

#[test]
fn nothing_is_sent_when_the_journal_cannot_be_written() {
    struct Full;
    impl Sink for Full {
        fn append(&mut self, _: usize, _: &Entry) -> Result<(), SinkError> {
            Err(SinkError::Failed("disk full".into()))
        }
    }
    let r = release();
    let mut sink = Full;
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::default();
    let o = go(&mut g, &r, "w1", 0, &mut e).unwrap();
    assert_eq!(
        o.parts[0].refused,
        Some(ConnectorError::Unavailable {
            why: "the journal cannot be written: disk full".into()
        })
    );
    assert!(e.received.is_empty());
}

#[test]
fn a_send_is_refused_in_the_simulator_and_on_a_changed_plan() {
    let r = release();
    let mut sink = Memory::default();
    let mut e = Emulator::default();
    let mut g = Gateway::new(&r.plan, Runtime::Simulator, Journal::default(), &mut sink);
    assert_eq!(
        go(&mut g, &r, "w1", 0, &mut e).unwrap_err(),
        ConnectorError::denied("team-notification does not run in the Simulator runtime")
    );
    let other = journalist();
    let mut sink = Memory::default();
    let mut g = Gateway::new(&other, Runtime::Host, Journal::default(), &mut sink);
    assert_eq!(
        go(&mut g, &r, "w1", 0, &mut e).unwrap_err().code(),
        "denied"
    );
    assert!(e.received.is_empty());
}

#[test]
fn a_notice_too_long_or_a_node_that_does_not_notify_is_refused() {
    let r = release();
    let mut b = outbound(&r.plan);
    b.settings.insert("prefix".into(), "x".repeat(20_000));
    let command = gf_connect::Order {
        binding: &b,
        plan: &r.plan,
        trace: &r.run.trace,
        intent: r
            .run
            .trace
            .intents
            .iter()
            .find(|i| i.kind == "simulated_notify")
            .unwrap(),
        secrets: &gf_connect::NoSecrets,
    };
    let err = gf_connect::Outbound::prepare(
        &gf_connect::adapters::messages::TEAM_NOTIFICATION_SENDER,
        &command,
    )
    .unwrap_err();
    assert!(err.to_string().contains("larger than 16384"), "{err}");
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let err = g
        .execute(
            &b,
            &r.run.log,
            now(&r.run),
            &r.id,
            "w1",
            60,
            &mut Emulator::default(),
        )
        .unwrap_err();
    assert!(err.to_string().contains("longer than 200"), "{err}");
    use gf_connect::Outbound;
    let mut intent = r
        .run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap()
        .clone();
    intent.node = "nowhere".into();
    let b = outbound(&r.plan);
    let order = gf_connect::Order {
        binding: &b,
        plan: &r.plan,
        trace: &r.run.trace,
        intent: &intent,
        secrets: &gf_connect::NoSecrets,
    };
    let err = gf_connect::adapters::messages::TEAM_NOTIFICATION_SENDER
        .prepare(&order)
        .unwrap_err();
    assert_eq!(
        err,
        ConnectorError::validation("node nowhere carries no simulated_notify")
    );
}
