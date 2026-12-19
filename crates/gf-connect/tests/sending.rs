//! The outbound connectors through the gateway: private messages, the friends' escalation and
//! publication to everyone, each in its provider's format, each only for the intents it declares,
//! with the idempotency its provider really keeps.
mod support;

use gf_connect::adapters::formats::hmac_hex;
use gf_connect::adapters::messages::{SMS_CHARACTERS, SMS_SENDER};
use gf_connect::adapters::publication::{tag, POST_CHARACTERS};
use gf_connect::descriptor::Runtime;
use gf_connect::emulator::{Emulator, Fault};
use gf_connect::gateway::{Gateway, Outcome};
use gf_connect::journal::{Entry, Journal, Memory, State};
use gf_connect::{Binding, ConnectorError as E, Delivery, NoSecrets, Order, Outbound};
use gf_engine::eval::Request as Asked;
use gf_engine::sim::SimResult;
use gf_model::plan::Plan;
use serde_json::Value;
use support::*;

struct Run {
    plan: Plan,
    run: SimResult,
}

impl Run {
    fn of(plan: Plan, scenario_name: &str) -> Run {
        let run = scenario(&plan, scenario_name);
        Run { plan, run }
    }

    fn id(&self, kind: &str) -> String {
        self.run
            .trace
            .intents
            .iter()
            .find(|i| i.kind == kind)
            .unwrap()
            .effect_id
            .clone()
    }

    fn go(
        &self,
        b: &Binding,
        kind: &str,
        at: i64,
        e: &mut Emulator,
        sink: &mut Memory,
    ) -> Result<Outcome, E> {
        let secrets = vault(&[("secret:workflow-key", "workflow-key")]);
        let mut g = Gateway::new(
            &self.plan,
            Runtime::Host,
            Journal::load(sink.0.clone()),
            sink,
        )
        .with_secrets(&secrets);
        g.execute(
            b,
            &self.run.log,
            now(&self.run) + at,
            &self.id(kind),
            "w1",
            60,
            e,
        )
    }
}

fn json(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap()
}

const PEOPLE: &[(&str, &str)] = &[
    ("rcpt.editor", "secret:editor"),
    ("rcpt.lawyer", "secret:lawyer"),
];

#[test]
fn each_private_message_goes_out_in_its_providers_format() {
    let r = Run::of(notifying(), "silent-release");
    let text = "Synthetic notice: the plan acted. (plan journalist, cycle 0)";
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str, Value);
    let cases: &[Case] = &[
        (
            "team-escalation",
            &[("prefix", "[ops]")],
            "text",
            Value::String(format!("[ops] {text}")),
        ),
        ("email-message", &[], "text", Value::String(text.into())),
        (
            "sms-retrieval-notice",
            &[],
            "text",
            Value::String(text.into()),
        ),
        (
            "secure-messenger-notice",
            &[],
            "message",
            Value::String(text.into()),
        ),
        (
            "external-workflow-webhook",
            &[("signing_secret", "secret:workflow-key")],
            "text",
            Value::String(text.into()),
        ),
    ];
    for (connector, settings, field, expected) in cases {
        let mut e = Emulator::default();
        let out = r
            .go(
                &sender(&r.plan, connector, PEOPLE, settings),
                "simulated_notify",
                0,
                &mut e,
                &mut Memory::default(),
            )
            .unwrap();
        assert!(
            out.parts
                .iter()
                .all(|p| matches!(p.sent, Some(Delivery::Confirmed { .. }))),
            "{connector}: {out:?}"
        );
        assert_eq!(e.acted.len(), 2, "{connector}");
        let body = json(&e.acted[0].body);
        assert_eq!(&body[field], expected, "{connector}");
        assert_eq!(e.acted[0].target, "secret:editor");
        assert!(e.acted[0]
            .headers
            .contains(&("idempotency-key".into(), r.id("simulated_notify"))));
    }
}

#[test]
fn an_email_names_the_plan_and_what_happened() {
    let r = Run::of(notifying(), "silent-release");
    let mut e = Emulator::default();
    r.go(
        &sender(&r.plan, "e-mailova-zprava", PEOPLE, &[]),
        "simulated_notify",
        0,
        &mut e,
        &mut Memory::default(),
    )
    .unwrap();
    assert_eq!(
        json(&e.acted[0].body)["subject"],
        format!("{}: notify", r.plan.title)
    );
}

#[test]
fn an_outside_workflow_gets_the_intent_as_data_signed_by_the_host() {
    let r = Run::of(notifying(), "silent-release");
    let b = sender(
        &r.plan,
        "external-workflow-webhook",
        PEOPLE,
        &[("signing_secret", "secret:workflow-key")],
    );
    let mut e = Emulator::default();
    r.go(&b, "simulated_notify", 0, &mut e, &mut Memory::default())
        .unwrap();
    let q = &e.acted[0];
    let body = json(&q.body);
    assert_eq!(
        (
            body["event"].as_str(),
            body["plan"].as_str(),
            body["cycle"].as_u64()
        ),
        (Some("simulated_notify"), Some("journalist"), Some(0))
    );
    let sig = format!("sha256={}", hmac_hex(b"workflow-key", &[&q.body]));
    assert!(
        q.headers.contains(&("x-signature".into(), sig)),
        "signed with the resolved key"
    );
    assert!(
        !format!("{:?}", q.headers).contains("workflow-key\""),
        "the key itself is not sent"
    );
    // Without the key the host cannot sign, and nothing is sent.
    let mut sink = Memory::default();
    let mut g = Gateway::new(&r.plan, Runtime::Host, Journal::default(), &mut sink);
    let mut e = Emulator::default();
    let err = g
        .execute(
            &b,
            &r.run.log,
            now(&r.run),
            &r.id("simulated_notify"),
            "w1",
            60,
            &mut e,
        )
        .unwrap_err();
    assert_eq!(
        err,
        E::Unavailable {
            why: "the host cannot resolve settings.signing_secret".into()
        }
    );
    assert!(e.received.is_empty());
}

#[test]
fn a_safety_notice_carries_only_the_words_the_engine_derives() {
    let walk: Plan =
        serde_json::from_str(&fixture("fixtures/plans/evening-walk.plan.json")).unwrap();
    let r = Run::of(walk, "evening-walk-missed");
    let people = &[
        ("rcpt.sister", "secret:sister"),
        ("rcpt.flatmate", "secret:flatmate"),
    ];
    let mut e = Emulator::default();
    r.go(
        &sender(&r.plan, "sms-retrieval-notice", people, &[]),
        "simulated_safety_notice",
        0,
        &mut e,
        &mut Memory::default(),
    )
    .unwrap();
    let text = json(&e.acted[0].body)["text"].as_str().unwrap().to_string();
    assert!(
        text.starts_with(gf_model::plan::NoticeReason::ContactLost.message()),
        "{text}"
    );
    // A team's channel is not where a safety notice goes.
    let err = r.go(
        &sender(&r.plan, "team-notification", people, &[]),
        "simulated_safety_notice",
        0,
        &mut e,
        &mut Memory::default(),
    );
    assert_eq!(
        err.unwrap_err(),
        E::denied("team-notification does not execute simulated_safety_notice")
    );
}

#[test]
fn the_longest_notice_a_valid_plan_can_word_fits_in_an_sms() {
    let mut plan = notifying();
    plan.id = format!("p{}", "x".repeat(63));
    for n in &mut plan.nodes {
        if let gf_model::plan::NodeSpec::Action {
            effect: gf_model::plan::Effect::SimulatedNotify { message, .. },
            ..
        } = &mut n.spec
        {
            *message = "\u{17e}".repeat(gf_model::validate::MAX_LABEL / 2);
        }
    }
    let plan =
        gf_model::validate::authorize(plan, &gf_model::crypto::test_signing_key("key.principal"));
    assert!(gf_model::validate::validate(&plan).ok, "a valid plan");
    let r = scenario(&plan, "silent-release");
    let intent = r
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_notify")
        .unwrap();
    let mut intent = intent.clone();
    intent.cycle = u32::MAX;
    let b = sender(&plan, "sms-retrieval-notice", PEOPLE, &[]);
    let order = Order {
        binding: &b,
        plan: &plan,
        trace: &r.trace,
        intent: &intent,
        secrets: &NoSecrets,
    };
    let c = SMS_SENDER.prepare(&order).unwrap();
    let text = json(&c.parts[0].request.body)["text"]
        .as_str()
        .unwrap()
        .chars()
        .count();
    assert!(text <= SMS_CHARACTERS, "{text} characters");
}

#[test]
fn friends_are_asked_with_the_escalation_they_answer() {
    let r = Run::of(journalist(), "silent-release");
    let friends = &[
        ("friend.ana", "secret:ana"),
        ("friend.ben", "secret:ben"),
        ("friend.cyril", "secret:cyril"),
    ];
    let mut e = Emulator::default();
    let out = r
        .go(
            &sender(&r.plan, "nouzova-eskalace", friends, &[]),
            "simulated_escalation_notice",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap();
    assert_eq!(out.parts.len(), 3);
    let nonce = r.run.trace.requests.iter().find_map(|q| match q {
        Asked::Escalation { nonce, .. } => Some(nonce.clone()),
        _ => None,
    });
    let body = json(&e.acted[0].body);
    assert_eq!(body["attest"]["nonce"].as_str(), nonce.as_deref());
    assert_eq!(body["attest"]["plan_digest"], r.run.trace.plan_digest);
    assert!(body["text"]
        .as_str()
        .unwrap()
        .starts_with("Have you been able to reach"));
    // No escalation open for the cycle: refused before anything is sent.
    let mut intent = r
        .run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_escalation_notice")
        .unwrap()
        .clone();
    intent.cycle = 9;
    let b = sender(&r.plan, "emergency-escalation", friends, &[]);
    let order = Order {
        binding: &b,
        plan: &r.plan,
        trace: &r.run.trace,
        intent: &intent,
        secrets: &NoSecrets,
    };
    let err = gf_connect::adapters::messages::ESCALATION_SENDER
        .prepare(&order)
        .unwrap_err();
    assert_eq!(
        err,
        E::validation("no escalation is open for cycle 9 at friends")
    );
}

// --- publication -------------------------------------------------------------------------------

fn public(plan: &Plan, connector: &str) -> Binding {
    sender(plan, connector, &[], &[("target", "secret:site")])
}

#[test]
fn each_publication_goes_out_in_its_providers_format_to_its_target_only() {
    let r = Run::of(publishing(), "silent-release");
    let cases = [
        ("github-release", "POST", "application/json", "tag_name"),
        ("pages-publication", "PUT", "application/json", "path"),
        ("static-website", "PUT", "text/html", ""),
        ("blog-post", "POST", "application/json", "properties"),
        ("social-post", "POST", "application/json", "status"),
        ("public-document", "PUT", "application/json", "document"),
        (
            "public-evidence-archive",
            "POST",
            "application/json",
            "metadata",
        ),
    ];
    for (connector, method, content_type, field) in cases {
        let mut e = Emulator::default();
        let out = r
            .go(
                &public(&r.plan, connector),
                "simulated_publish",
                0,
                &mut e,
                &mut Memory::default(),
            )
            .unwrap();
        assert_eq!(out.parts.len(), 1, "{connector}");
        assert_eq!(out.parts[0].recipient, "public");
        assert!(
            matches!(out.parts[0].sent, Some(Delivery::Confirmed { .. })),
            "{connector}: {out:?}"
        );
        let q = &e.acted[0];
        assert_eq!(
            (q.method, q.target.as_str()),
            (method, "secret:site"),
            "{connector}"
        );
        assert!(
            q.headers
                .contains(&("content-type".into(), content_type.into())),
            "{connector}"
        );
        let text = String::from_utf8(q.body.clone()).unwrap();
        assert!(
            text.contains("doc.dossier") && text.contains("Synthetic dossier"),
            "{connector}: {text}"
        );
        if !field.is_empty() {
            assert!(json(&q.body).get(field).is_some(), "{connector}: {text}");
        }
    }
}

#[test]
fn a_page_escapes_what_it_is_given() {
    let mut plan = publishing();
    plan.documents[0].label = "Synthetic <b>\"dossier\"</b> & more".into();
    let plan =
        gf_model::validate::authorize(plan, &gf_model::crypto::test_signing_key("key.principal"));
    let r = Run::of(plan, "silent-release");
    let mut e = Emulator::default();
    r.go(
        &public(&r.plan, "static-website"),
        "simulated_publish",
        0,
        &mut e,
        &mut Memory::default(),
    )
    .unwrap();
    let html = String::from_utf8(e.acted[0].body.clone()).unwrap();
    assert!(
        html.contains("Synthetic &lt;b&gt;&quot;dossier&quot;&lt;/b&gt; &amp; more")
            && !html.contains("<b>"),
        "{html}"
    );
}

#[test]
fn a_post_too_long_for_the_network_is_refused_never_cut() {
    let mut plan = publishing();
    plan.documents[0].label = "x".repeat(POST_CHARACTERS);
    let plan =
        gf_model::validate::authorize(plan, &gf_model::crypto::test_signing_key("key.principal"));
    let r = Run::of(plan, "silent-release");
    let err = r.go(
        &public(&r.plan, "social-post"),
        "simulated_publish",
        0,
        &mut Emulator::default(),
        &mut Memory::default(),
    );
    assert_eq!(
        err.unwrap_err(),
        E::validation(format!(
            "the post is longer than {POST_CHARACTERS} characters"
        ))
    );
}

#[test]
fn a_release_whose_tag_exists_was_published_and_any_other_refusal_was_not() {
    let r = Run::of(publishing(), "silent-release");
    let exists = Fault::Answer(422, vec![]);
    let mut e = Emulator::new([exists]);
    e.answer_body = br#"{"message":"Validation Failed","errors":[{"code":"already_exists","field":"tag_name"}]}"#.to_vec();
    let out = r
        .go(
            &public(&r.plan, "github-release"),
            "simulated_publish",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap();
    assert_eq!(
        out.parts[0].sent,
        Some(Delivery::Confirmed { reference: None })
    );
    let mut e = Emulator::new([Fault::Answer(422, vec![])]);
    let out = r
        .go(
            &public(&r.plan, "github-release"),
            "simulated_publish",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap();
    assert!(matches!(
        &out.parts[0].sent,
        Some(Delivery::Failed {
            error: E::Permanent { .. }
        })
    ));
    let b = public(&r.plan, "github-release");
    let intent = r
        .run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_publish")
        .unwrap();
    let order = Order {
        binding: &b,
        plan: &r.plan,
        trace: &r.run.trace,
        intent,
        secrets: &NoSecrets,
    };
    assert_eq!(
        tag(&order),
        format!("gf-journalist-c0-{}", &intent.effect_id[..12])
    );
}

#[test]
fn content_addressed_storage_confirms_only_the_bytes_it_was_sent() {
    let r = Run::of(publishing(), "silent-release");
    let send = |faults: Vec<Fault>| {
        let mut e = Emulator::new(faults);
        e.echo_digest = true;
        r.go(
            &public(&r.plan, "content-addressed-storage"),
            "simulated_publish",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap()
        .parts[0]
            .sent
            .clone()
    };
    let ok = send(vec![]);
    assert!(
        matches!(&ok, Some(Delivery::Confirmed { reference: Some(x) }) if x.starts_with("sha256:")),
        "{ok:?}"
    );
    let other = send(vec![Fault::Answer(201, vec![("x-content-sha256", "00")])]);
    assert_eq!(
        other,
        Some(Delivery::Failed {
            error: E::Permanent {
                why: "the store holds other content than was sent".into()
            }
        })
    );
    let mut e = Emulator::default();
    let silent = r
        .go(
            &public(&r.plan, "content-addressed-storage"),
            "simulated_publish",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap();
    assert_eq!(
        silent.parts[0].sent,
        Some(Delivery::Unknown {
            why: "the store did not say what it holds".into()
        })
    );
    let refused = send(vec![Fault::Answer(500, vec![])]);
    assert!(matches!(refused, Some(Delivery::Unknown { .. })));
}

#[test]
fn a_lost_answer_is_repeated_only_inside_the_providers_idempotency_window() {
    let r = Run::of(publishing(), "silent-release");
    let key = part(&r.plan, &r.run, "simulated_publish", "public");
    for (connector, after, resent) in [
        ("social-post", 120, true),
        ("social-post", 3700, false),
        ("pages-publication", 30 * 86_400, true),
        ("blog-post", 120, false),
    ] {
        // A first send was intended, and the host stopped before it stored the answer.
        let mut first = Memory::default();
        r.go(
            &public(&r.plan, connector),
            "simulated_publish",
            0,
            &mut Emulator::new([Fault::Stall]),
            &mut first,
        )
        .unwrap();
        let Entry::Intended { digest, .. } = &first.0[0] else {
            panic!("intended first")
        };
        let mut sink = Memory(vec![Entry::Intended {
            part: key.clone(),
            digest: digest.clone(),
            worker: "w1".into(),
            at: now(&r.run),
        }]);
        let mut e = Emulator::default();
        let out = r
            .go(
                &public(&r.plan, connector),
                "simulated_publish",
                after,
                &mut e,
                &mut sink,
            )
            .unwrap();
        assert_eq!(
            e.received.len(),
            usize::from(resent),
            "{connector} after {after} s"
        );
        if !resent {
            assert_eq!(
                out.parts[0].refused.as_ref().map(E::code),
                Some("unknown_outcome"),
                "{connector}"
            );
            assert!(matches!(
                Journal::load(sink.0).state(&key),
                State::Unknown { .. }
            ));
        }
    }
}

#[test]
fn a_publication_and_a_private_message_are_authorized_apart() {
    let r = Run::of(publishing(), "silent-release");
    let mut e = Emulator::default();
    let err = r.go(
        &sender(&r.plan, "team-notification", PEOPLE, &[]),
        "simulated_publish",
        0,
        &mut e,
        &mut Memory::default(),
    );
    assert_eq!(
        err.unwrap_err(),
        E::denied("team-notification does not execute simulated_publish")
    );
    let n = Run::of(notifying(), "silent-release");
    let err = n.go(
        &public(&n.plan, "blog-post"),
        "simulated_notify",
        0,
        &mut e,
        &mut Memory::default(),
    );
    assert_eq!(
        err.unwrap_err(),
        E::denied("blog-post does not execute simulated_notify")
    );
    // A public binding names no one, and a private one names someone.
    let named = sender(&r.plan, "blog-post", PEOPLE, &[("target", "secret:site")]);
    let err = r
        .go(
            &named,
            "simulated_publish",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap_err();
    assert_eq!(
        err,
        E::validation("blog-post publishes to everyone: its binding names no recipients")
    );
    let nobody = sender(&n.plan, "email-message", &[], &[]);
    let err = n
        .go(
            &nobody,
            "simulated_notify",
            0,
            &mut e,
            &mut Memory::default(),
        )
        .unwrap_err();
    assert_eq!(
        err,
        E::validation("an outbound binding names its recipients")
    );
    assert!(e.received.is_empty());
}

#[test]
fn a_publication_needs_a_document_the_plan_holds() {
    let r = Run::of(publishing(), "silent-release");
    let b = public(&r.plan, "public-document");
    let mut intent = r
        .run
        .trace
        .intents
        .iter()
        .find(|i| i.kind == "simulated_publish")
        .unwrap()
        .clone();
    let publisher = &gf_connect::adapters::publication::PUBLIC_DOCUMENT_PUBLISHER;
    intent.document = Some("doc.nothing".into());
    let order = Order {
        binding: &b,
        plan: &r.plan,
        trace: &r.run.trace,
        intent: &intent,
        secrets: &NoSecrets,
    };
    assert_eq!(
        publisher.prepare(&order).unwrap_err(),
        E::validation("no document doc.nothing in the plan")
    );
    intent.document = None;
    let order = Order {
        binding: &b,
        plan: &r.plan,
        trace: &r.run.trace,
        intent: &intent,
        secrets: &NoSecrets,
    };
    assert_eq!(
        publisher.prepare(&order).unwrap_err(),
        E::validation(format!("{} names no document", intent.effect_id))
    );
}
