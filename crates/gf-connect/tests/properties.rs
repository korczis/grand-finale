//! Properties over any order of provider faults, repeats and host restarts.
mod support;

use gf_connect::descriptor::Runtime;
use gf_connect::emulator::{Emulator, Fault};
use gf_connect::gateway::Gateway;
use gf_connect::journal::{Journal, Memory, State};
use gf_connect::transport::{http_delivery, Response};
use gf_connect::Delivery;
use proptest::prelude::*;
use support::*;

fn fault() -> impl Strategy<Value = Fault> {
    prop_oneof![
        Just(Fault::Answer(200, vec![])),
        Just(Fault::Answer(429, vec![("retry-after", "1")])),
        Just(Fault::Answer(400, vec![])),
        Just(Fault::Answer(500, vec![])),
        Just(Fault::Answer(503, vec![])),
        Just(Fault::Refuse),
        Just(Fault::LoseAnswer),
        Just(Fault::Stall),
    ]
}

/// A step of the host: run the effect (as one of two workers), restart from what was journaled,
/// or let a person resolve a held part as the provider's records show.
#[derive(Debug, Clone)]
enum Step {
    Run(u8),
    Restart { lose_last: bool },
    Resolve,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0u8..2).prop_map(Step::Run),
        1 => any::<bool>().prop_map(|lose_last| Step::Restart { lose_last }),
        1 => Just(Step::Resolve),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, ..ProptestConfig::default() })]

    /// The provider keeps no idempotency key: whatever happens, it acts at most once for each
    /// recipient; and a confirmed part was acted on.
    #[test]
    fn a_recipient_is_never_told_twice(faults in proptest::collection::vec(fault(), 0..24), steps in proptest::collection::vec(step(), 1..16)) {
        let plan = notifying();
        let run = scenario(&plan, "silent-release");
        let id = run.trace.intents.iter().find(|i| i.kind == "simulated_notify").unwrap().effect_id.clone();
        let binding = outbound(&plan);
        let mut emulator = Emulator::new(faults);
        let mut stored = Memory::default();
        let mut clock = now(&run);
        for s in steps {
            clock += 61;
            let mut sink = Memory::default();
            let mut g = Gateway::new(&plan, Runtime::Host, Journal::load(stored.0.clone()), &mut sink);
            match s {
                Step::Run(w) => {
                    let out = g.execute(&binding, &run.log, clock, &id, &format!("w{w}"), 60, &mut emulator).unwrap();
                    prop_assert_eq!(out.parts.len(), 2);
                }
                Step::Restart { lose_last } => {
                    // The host stopped; with `lose_last` the settlement of its last send was never
                    // written, as if it stopped after the request left and before it stored the answer.
                    if lose_last && matches!(stored.0.last(), Some(gf_connect::journal::Entry::Settled { .. })) {
                        stored.0.pop();
                    }
                }
                Step::Resolve => {
                    if let Some((part, _)) = g.journal.held().into_iter().next() {
                        // The person answers as the provider's own records show.
                        let acted = emulator.acted.iter().any(|q| part.ends_with(&q.target.replace("secret:", "rcpt.").replace("-webhook", "")));
                        g.resolve(&part, acted, "operator", "checked", clock).unwrap();
                    }
                }
            }
            stored.0.extend(sink.0);
        }
        for target in ["secret:editor-webhook", "secret:lawyer-webhook"] {
            let acted = emulator.acted.iter().filter(|q| q.target == target).count();
            prop_assert!(acted <= 1, "{target} acted on {acted} times");
            let part = format!("{id}/{}", target.replace("secret:", "rcpt.").replace("-webhook", ""));
            if Journal::load(stored.0.clone()).state(&part) == State::Confirmed {
                prop_assert_eq!(acted, 1, "{} confirmed and never acted on", part);
            }
        }
    }

    /// An answer is confirmed exactly when its status is 2xx, and a status that leaves open whether
    /// the provider acted is never a failure that invites a retry.
    #[test]
    fn a_status_means_confirmed_only_when_it_is_2xx(status in 100u16..600) {
        let d = http_delivery(Ok(Response { status, headers: Default::default(), body: vec![] }));
        prop_assert_eq!(matches!(d, Delivery::Confirmed { .. }), (200..300).contains(&status));
        if (500..600).contains(&status) && status != 503 {
            prop_assert!(matches!(d, Delivery::Unknown { .. }), "{} is {:?}", status, d);
        }
        if let Delivery::Failed { error } = d {
            let unknown = matches!(error, gf_connect::ConnectorError::UnknownOutcome { .. });
            prop_assert!(!unknown);
        }
    }
}
