//! The channel connectors through the gateway: e-mail, SMS, a phone notification, Telegram,
//! Matrix and a team chat. Each provider's origin and sender are checked; only a code or a
//! signature answers; opening, delivery, reading and reactions stay activity.
mod support;

use gf_connect::adapters::formats::hmac_hex;
use gf_connect::descriptor::Runtime;
use gf_connect::gateway::{Gateway, Received};
use gf_connect::journal::{Journal, Memory};
use gf_connect::{Binding, ConnectorError as E, RawEvent};
use gf_engine::eval::evaluate;
use gf_model::plan::{NodeSpec, Plan};
use gf_model::time::{parse_instant, Instant, DAY, HOUR};
use gf_model::{Evidence, LogEntry};
use serde_json::json;
use support::*;

type Challenge = (u32, String, String, String);

fn first(plan: &Plan) -> Instant {
    match &plan.schedule().unwrap().spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).unwrap(),
        _ => unreachable!("schedule() returns the schedule"),
    }
}

/// The plan, an instant an hour into the first window, and the challenge then open.
fn open() -> (Plan, Instant, Challenge) {
    let plan = journalist();
    let t = first(&plan) + HOUR;
    let trace = evaluate(&plan, &[], t);
    let r = gf_engine::sim::SimResult {
        scenario: String::new(),
        log: vec![],
        trace,
        ending: String::new(),
        unmaterialized: vec![],
        failures: vec![],
    };
    let c = challenge(&r);
    (plan, t, c)
}

fn secrets() -> Vault {
    vault(&[
        ("secret:key", "provider-key"),
        ("secret:me", "Principal <principal@example.test>"),
        ("secret:tg-token", "tg-secret"),
        ("secret:tg-me", "4242"),
        ("secret:hs", "hs-secret"),
        ("secret:room", "!plan:example.test"),
        ("secret:mx-me", "@principal:example.test"),
        ("secret:chat-me", "U0PRINCIPAL"),
    ])
}

fn receive(
    plan: &Plan,
    b: &Binding,
    channel: Option<&str>,
    e: &RawEvent,
    log: &[LogEntry],
) -> Result<Evidence, E> {
    let mut sink = Memory::default();
    let vault = secrets();
    let mut g =
        Gateway::new(plan, Runtime::Host, Journal::default(), &mut sink).with_secrets(&vault);
    match g.receive(b, channel, e, log)? {
        Received::Entry(entry) => Ok(entry.evidence),
        Received::Duplicate => unreachable!("every test event is new"),
    }
}

/// How the evaluator judged the first entry of the log, as "<kind> <rule>"; empty when it did not
/// judge it at all.
fn verdict(plan: &Plan, evidence: Evidence, at: Instant) -> String {
    let log = vec![LogEntry {
        seq: 0,
        at: gf_model::time::format_instant(at),
        source: "test".into(),
        evidence,
    }];
    let trace = evaluate(plan, &log, at + HOUR);
    trace
        .events
        .iter()
        .find(|e| e.evidence == Some(0))
        .map(|e| format!("{} {}", e.kind, e.rule))
        .unwrap_or_default()
}

fn signed(id: &str, at: Instant, body: serde_json::Value) -> RawEvent {
    let body = serde_json::to_vec(&body).unwrap();
    let sig = hmac_hex(b"provider-key", &[&body]);
    with(event(id, at, body), &[("x-signature", &sig)])
}

fn mail_binding(plan: &Plan) -> Binding {
    bind(
        plan,
        "email-check-in",
        &["ch.email"],
        &[("signing_secret", "secret:key"), ("account", "secret:me")],
    )
}

#[test]
fn an_email_reply_with_the_code_confirms_and_nothing_else_does() {
    let (plan, t, c) = open();
    let b = mail_binding(&plan);
    let code = code(&plan, "ch.email", &c);
    let reply = |text: &str| json!({"event": "inbound", "from": "<PRINCIPAL@example.test>", "subject": "Re: check-in", "text": text});
    let ok = receive(
        &plan,
        &b,
        Some("ch.email"),
        &signed(
            "m1",
            t,
            reply(&format!("I am fine. {}", code.to_uppercase())),
        ),
        &[],
    )
    .unwrap();
    assert!(matches!(&ok, Evidence::Response { proof, .. } if *proof == code));
    assert!(verdict(&plan, ok, t).starts_with("accepted"));
    // A wrong code goes to the newest challenge, and the evaluator refuses it.
    let wrong = receive(
        &plan,
        &b,
        Some("ch.email"),
        &signed("m2", t, reply("code 0123456789")),
        &[],
    )
    .unwrap();
    assert!(
        verdict(&plan, wrong, t).starts_with("rejected"),
        "a wrong code"
    );
    // A reply without a code is activity.
    let words = receive(
        &plan,
        &b,
        Some("ch.email"),
        &signed("m3", t, reply("all good")),
        &[],
    )
    .unwrap();
    assert_eq!(
        words,
        Evidence::Activity {
            source: "a message on ch.email without a code".into()
        }
    );
    // The mail program's and scanners' events.
    let ev = |kind: &str| {
        receive(
            &plan,
            &b,
            Some("ch.email"),
            &signed(kind, t, json!({"event": kind})),
            &[],
        )
        .unwrap()
    };
    assert_eq!(
        ev("click"),
        Evidence::LinkFetch {
            channel: "ch.email".into()
        }
    );
    assert_eq!(
        ev("open"),
        Evidence::Activity {
            source: "the challenge e-mail was opened".into()
        }
    );
    assert_eq!(
        ev("delivered"),
        Evidence::Activity {
            source: "the challenge e-mail was delivered".into()
        }
    );
    assert!(
        matches!(ev("bounce"), Evidence::Malformed { reason } if reason == "inbound mail: unknown event bounce")
    );
    let bad = receive(
        &plan,
        &b,
        Some("ch.email"),
        &signed("m4", t, json!({"from": "x"})),
        &[],
    )
    .unwrap();
    assert!(
        matches!(bad, Evidence::Malformed { reason } if reason.starts_with("inbound mail: missing field `event`"))
    );
}

#[test]
fn an_email_from_another_sender_or_without_the_provider_signature_is_refused() {
    let (plan, t, c) = open();
    let b = mail_binding(&plan);
    let code = code(&plan, "ch.email", &c);
    let body = json!({"event": "inbound", "from": "someone@example.test", "text": code});
    let e = receive(
        &plan,
        &b,
        Some("ch.email"),
        &signed("m1", t, body.clone()),
        &[],
    )
    .unwrap_err();
    assert_eq!(
        e,
        E::denied("the reply does not come from the registered account")
    );
    let raw = serde_json::to_vec(&body).unwrap();
    let cases = [
        (
            event("m2", t, raw.clone()),
            "the request carries no x-signature",
        ),
        (
            with(event("m3", t, raw.clone()), &[("x-signature", "zz")]),
            "x-signature is not <hex>",
        ),
        (
            with(event("m4", t, raw.clone()), &[("x-signature", "abc")]),
            "x-signature is not <hex>",
        ),
        (
            with(
                event("m5", t, raw.clone()),
                &[("x-signature", &"00".repeat(32))],
            ),
            "x-signature does not match: not the provider",
        ),
    ];
    for (ev, says) in cases {
        assert_eq!(
            receive(&plan, &b, Some("ch.email"), &ev, &[]).unwrap_err(),
            E::denied(says)
        );
    }
    // A host that cannot resolve the key refuses rather than guessing.
    let mut sink = Memory::default();
    let mut g = Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink);
    let e = g
        .receive(&b, Some("ch.email"), &signed("m6", t, body), &[])
        .unwrap_err();
    assert_eq!(
        e,
        E::Unavailable {
            why: "the host cannot resolve settings.signing_secret".into()
        }
    );
}

#[test]
fn a_code_before_any_challenge_or_after_its_window_confirms_nothing() {
    let (plan, _, c) = open();
    let b = mail_binding(&plan);
    let code = code(&plan, "ch.email", &c);
    let body = json!({"event": "inbound", "from": "principal@example.test", "text": code});
    // Before the first challenge nothing was sent.
    let early = receive(
        &plan,
        &b,
        Some("ch.email"),
        &signed("m1", first(&plan) - DAY, body.clone()),
        &[],
    )
    .unwrap();
    assert_eq!(
        early,
        Evidence::Malformed {
            reason: "a code on ch.email, where no challenge was sent".into()
        }
    );
    // After the window closed, the code still names its own challenge, which the evaluator finds late.
    let late = parse_instant(&c.3).unwrap() + HOUR;
    let ev = receive(&plan, &b, Some("ch.email"), &signed("m2", late, body), &[]).unwrap();
    assert!(
        matches!(&ev, Evidence::Response { cycle, nonce, .. } if *cycle == c.0 && *nonce == c.1)
    );
    // The window ended without verified health, so the plan waits; the late code confirms nothing.
    assert_eq!(verdict(&plan, ev, late), "");
}

#[test]
fn an_sms_reply_counts_by_its_code_and_a_delivery_report_never() {
    let (plan, t, c) = open();
    let b = bind(
        &plan,
        "sms-check-in",
        &["ch.sms"],
        &[("signing_secret", "secret:key"), ("account", "secret:me")],
    );
    let code = code(&plan, "ch.sms", &c);
    let ok = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &signed(
            "s1",
            t,
            json!({"event": "inbound", "from": "principal@example.test", "text": code}),
        ),
        &[],
    )
    .unwrap();
    assert!(verdict(&plan, ok, t).starts_with("accepted"));
    let report = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &signed("s2", t, json!({"event": "delivery_report"})),
        &[],
    )
    .unwrap();
    assert_eq!(
        report,
        Evidence::Activity {
            source: "an SMS delivery report".into()
        }
    );
    let other = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &signed("s3", t, json!({"event": "x"})),
        &[],
    )
    .unwrap();
    assert!(
        matches!(other, Evidence::Malformed { reason } if reason == "SMS gateway: unknown event x")
    );
    let bad = receive(&plan, &b, Some("ch.sms"), &signed("s4", t, json!([])), &[]).unwrap();
    assert!(matches!(bad, Evidence::Malformed { .. }));
    let stranger = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &signed(
            "s5",
            t,
            json!({"event": "inbound", "from": "+420000000000", "text": code}),
        ),
        &[],
    );
    assert_eq!(stranger.unwrap_err().code(), "denied");
}

#[test]
fn a_phone_answers_by_its_signature_and_a_shown_notification_is_activity() {
    let (plan, t, c) = open();
    let b = bind(
        &plan,
        "mobile-push",
        &["ch.git"],
        &[("signing_secret", "secret:key")],
    );
    let reply: serde_json::Value = serde_json::from_slice(&answer(
        &plan,
        "ch.git",
        "key.principal",
        "key.principal",
        &c,
    ))
    .unwrap();
    let ok = receive(
        &plan,
        &b,
        Some("ch.git"),
        &signed("p1", t, json!({"event": "response", "response": reply})),
        &[],
    )
    .unwrap();
    assert!(verdict(&plan, ok, t).starts_with("accepted"));
    for kind in ["delivered", "opened"] {
        let ev = receive(
            &plan,
            &b,
            Some("ch.git"),
            &signed(kind, t, json!({"event": kind})),
            &[],
        )
        .unwrap();
        assert_eq!(
            ev,
            Evidence::Activity {
                source: format!("the notification was {kind}")
            }
        );
    }
    for (id, body) in [
        ("p2", json!({"event": "response"})),
        ("p3", json!({"event": "opened", "response": reply})),
    ] {
        let ev = receive(&plan, &b, Some("ch.git"), &signed(id, t, body), &[]).unwrap();
        assert!(
            matches!(ev, Evidence::Malformed { reason } if reason.starts_with("push relay: event"))
        );
    }
    let bad = receive(
        &plan,
        &b,
        Some("ch.git"),
        &signed("p4", t, json!({"event": "response", "extra": 1})),
        &[],
    )
    .unwrap();
    assert!(matches!(bad, Evidence::Malformed { .. }));
}

fn telegram(id: &str, at: Instant, token: &str, body: serde_json::Value) -> RawEvent {
    with(
        event(id, at, serde_json::to_vec(&body).unwrap()),
        &[("x-telegram-bot-api-secret-token", token)],
    )
}

#[test]
fn a_telegram_message_from_the_registered_account_answers_by_its_code() {
    let (plan, t, c) = open();
    let b = bind(
        &plan,
        "telegram-bot",
        &["ch.sms"],
        &[
            ("secret_token", "secret:tg-token"),
            ("account", "secret:tg-me"),
        ],
    );
    let code = code(&plan, "ch.sms", &c);
    let msg = |from: i64, text: Option<&str>| json!({"update_id": 1, "message": {"from": {"id": from}, "text": text}});
    let ok = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &telegram("u1", t, "tg-secret", msg(4242, Some(&code))),
        &[],
    )
    .unwrap();
    assert!(verdict(&plan, ok, t).starts_with("accepted"));
    let sticker = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &telegram("u2", t, "tg-secret", msg(4242, None)),
        &[],
    )
    .unwrap();
    assert_eq!(
        sticker,
        Evidence::Activity {
            source: "a Telegram message without text".into()
        }
    );
    let reaction = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &telegram("u3", t, "tg-secret", json!({"message_reaction": {}})),
        &[],
    )
    .unwrap();
    assert_eq!(
        reaction,
        Evidence::Activity {
            source: "a Telegram reaction".into()
        }
    );
    let neither = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &telegram("u4", t, "tg-secret", json!({"update_id": 4})),
        &[],
    )
    .unwrap();
    assert!(
        matches!(neither, Evidence::Malformed { reason } if reason.ends_with("neither a message nor a reaction"))
    );
    let bad = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &telegram("u5", t, "tg-secret", json!({"message": 1})),
        &[],
    )
    .unwrap();
    assert!(matches!(bad, Evidence::Malformed { .. }));
    let stranger = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &telegram("u6", t, "tg-secret", msg(7, Some(&code))),
        &[],
    );
    assert_eq!(stranger.unwrap_err().code(), "denied");
    let forged = receive(
        &plan,
        &b,
        Some("ch.sms"),
        &event(
            "u7",
            t,
            serde_json::to_vec(&msg(4242, Some(&code))).unwrap(),
        ),
        &[],
    );
    assert_eq!(
        forged.unwrap_err(),
        E::denied("the update does not carry the bot's secret token")
    );
}

fn matrix(id: &str, at: Instant, token: &str, body: serde_json::Value) -> RawEvent {
    with(
        event(id, at, serde_json::to_vec(&body).unwrap()),
        &[("authorization", &format!("Bearer {token}"))],
    )
}

#[test]
fn a_matrix_message_in_the_plan_room_from_the_registered_account_answers_by_its_code() {
    let (plan, t, c) = open();
    let b = bind(
        &plan,
        "matrix-check-in",
        &["ch.email"],
        &[
            ("hs_token", "secret:hs"),
            ("room", "secret:room"),
            ("account", "secret:mx-me"),
        ],
    );
    let code = code(&plan, "ch.email", &c);
    let msg = |room: &str, sender: &str| json!({"type": "m.room.message", "room_id": room, "sender": sender, "content": {"msgtype": "m.text", "body": code}});
    let ok = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix(
            "x1",
            t,
            "hs-secret",
            msg("!plan:example.test", "@principal:example.test"),
        ),
        &[],
    )
    .unwrap();
    assert!(verdict(&plan, ok, t).starts_with("accepted"));
    let elsewhere = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix(
            "x2",
            t,
            "hs-secret",
            msg("!other:example.test", "@principal:example.test"),
        ),
        &[],
    );
    assert_eq!(
        elsewhere.unwrap_err(),
        E::denied("the message is not in the plan's room")
    );
    let stranger = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix(
            "x3",
            t,
            "hs-secret",
            msg("!plan:example.test", "@else:example.test"),
        ),
        &[],
    );
    assert_eq!(stranger.unwrap_err().code(), "denied");
    let typing = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix("x4", t, "hs-secret", json!({"type": "m.typing"})),
        &[],
    )
    .unwrap();
    assert_eq!(
        typing,
        Evidence::Activity {
            source: "Matrix m.typing".into()
        }
    );
    let other = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix("x5", t, "hs-secret", json!({"type": "m.room.member"})),
        &[],
    )
    .unwrap();
    assert!(
        matches!(other, Evidence::Malformed { reason } if reason == "Matrix event: unknown type m.room.member")
    );
    let bad = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix("x6", t, "hs-secret", json!({})),
        &[],
    )
    .unwrap();
    assert!(matches!(bad, Evidence::Malformed { .. }));
    let forged = receive(
        &plan,
        &b,
        Some("ch.email"),
        &matrix(
            "x7",
            t,
            "guess",
            msg("!plan:example.test", "@principal:example.test"),
        ),
        &[],
    );
    assert_eq!(
        forged.unwrap_err(),
        E::denied("the request does not carry the homeserver's token")
    );
    let bare = receive(
        &plan,
        &b,
        Some("ch.email"),
        &event("x8", t, b"{}".to_vec()),
        &[],
    );
    assert_eq!(bare.unwrap_err().code(), "denied");
}

fn chat(id: &str, at: Instant, ts: i64, body: serde_json::Value) -> RawEvent {
    let body = serde_json::to_vec(&body).unwrap();
    let ts = ts.to_string();
    let sig = format!(
        "v0={}",
        hmac_hex(b"provider-key", &[b"v0:", ts.as_bytes(), b":", &body])
    );
    with(
        event(id, at, body),
        &[
            ("x-slack-request-timestamp", &ts),
            ("x-slack-signature", &sig),
        ],
    )
}

#[test]
fn a_team_chat_reply_is_signed_by_the_platform_fresh_and_from_the_account() {
    let (plan, t, c) = open();
    let b = bind(
        &plan,
        "team-chat-check-in",
        &["ch.email"],
        &[
            ("signing_secret", "secret:key"),
            ("account", "secret:chat-me"),
        ],
    );
    let code = code(&plan, "ch.email", &c);
    let msg = |user: &str| json!({"type": "event_callback", "event": {"type": "message", "user": user, "text": format!("here {code}")}});
    let ok = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat("c1", t, t - 10, msg("U0PRINCIPAL")),
        &[],
    )
    .unwrap();
    assert!(verdict(&plan, ok, t).starts_with("accepted"));
    let replayed = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat("c2", t, t - 301, msg("U0PRINCIPAL")),
        &[],
    );
    assert_eq!(
        replayed.unwrap_err(),
        E::denied("the signed request is too old or too new: a replay")
    );
    let stranger = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat("c3", t, t, msg("U0OTHER")),
        &[],
    );
    assert_eq!(stranger.unwrap_err().code(), "denied");
    let reaction = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat(
            "c4",
            t,
            t,
            json!({"type": "event_callback", "event": {"type": "reaction_added"}}),
        ),
        &[],
    )
    .unwrap();
    assert_eq!(
        reaction,
        Evidence::Activity {
            source: "chat reaction_added".into()
        }
    );
    let hello = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat(
            "c5",
            t,
            t,
            json!({"type": "url_verification", "challenge": "x"}),
        ),
        &[],
    );
    assert_eq!(
        hello.unwrap_err(),
        E::validation("a handshake: the host answers it, it is no evidence")
    );
    let empty = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat("c6", t, t, json!({"type": "event_callback"})),
        &[],
    )
    .unwrap();
    assert!(
        matches!(empty, Evidence::Malformed { reason } if reason == "chat platform event: event_callback without an event")
    );
    let bad = receive(
        &plan,
        &b,
        Some("ch.email"),
        &chat("c7", t, t, json!({"event": 1})),
        &[],
    )
    .unwrap();
    assert!(matches!(bad, Evidence::Malformed { .. }));
    let unsigned = receive(
        &plan,
        &b,
        Some("ch.email"),
        &event("c8", t, b"{}".to_vec()),
        &[],
    );
    assert_eq!(
        unsigned.unwrap_err(),
        E::denied("the request carries no timestamp")
    );
}

#[test]
fn a_connector_that_reads_a_channel_needs_it_and_one_that_does_not_refuses_it() {
    let (plan, t, _) = open();
    let b = mail_binding(&plan);
    let e = receive(
        &plan,
        &b,
        None,
        &signed("m1", t, json!({"event": "open"})),
        &[],
    )
    .unwrap_err();
    assert_eq!(e, E::validation("email-check-in reads a channel; name it"));
    let nodes = bind(&plan, "distributed-node-observation", &[], &[]);
    let e = receive(
        &plan,
        &nodes,
        Some("ch.email"),
        &event("n1", t, b"{}".to_vec()),
        &[],
    )
    .unwrap_err();
    assert_eq!(
        e,
        E::validation("distributed-node-observation reads no channel, not ch.email")
    );
    // A binding that names channels for a connector that reads none, or none for one that does.
    let mut wrong = nodes.clone();
    wrong.channels = vec!["ch.email".into()];
    let e = receive(&plan, &wrong, None, &event("n2", t, b"{}".to_vec()), &[]).unwrap_err();
    assert_eq!(
        e,
        E::validation("a binding of distributed-node-observation names no channels")
    );
}

#[test]
fn a_host_that_cannot_resolve_the_account_or_room_refuses_instead_of_guessing() {
    let (plan, t, c) = open();
    let code = code(&plan, "ch.email", &c);
    let partial = vault(&[("secret:key", "provider-key"), ("secret:hs", "hs-secret")]);
    let mut sink = Memory::default();
    let mut g =
        Gateway::new(&plan, Runtime::Host, Journal::default(), &mut sink).with_secrets(&partial);
    let mail = signed(
        "m1",
        t,
        json!({"event": "inbound", "from": "principal@example.test", "text": code}),
    );
    let e = g
        .receive(&mail_binding(&plan), Some("ch.email"), &mail, &[])
        .unwrap_err();
    assert_eq!(
        e,
        E::Unavailable {
            why: "the host cannot resolve settings.account".into()
        }
    );
    let b = bind(
        &plan,
        "matrix-check-in",
        &["ch.email"],
        &[
            ("hs_token", "secret:hs"),
            ("room", "secret:room"),
            ("account", "secret:mx-me"),
        ],
    );
    let msg = matrix(
        "x1",
        t,
        "hs-secret",
        json!({"type": "m.room.message", "room_id": "!plan:example.test", "sender": "@p:example.test", "content": {}}),
    );
    let e = g.receive(&b, Some("ch.email"), &msg, &[]).unwrap_err();
    assert_eq!(
        e,
        E::Unavailable {
            why: "the host cannot resolve settings.room".into()
        }
    );
}

#[test]
fn a_signature_cut_inside_a_character_is_not_hex() {
    let (plan, t, _) = open();
    let e = with(
        event("m1", t, b"{}".to_vec()),
        &[("x-signature", "a\u{e9}0")],
    );
    let got = receive(&plan, &mail_binding(&plan), Some("ch.email"), &e, &[]).unwrap_err();
    assert_eq!(got, E::denied("x-signature is not <hex>"));
}

#[test]
fn a_setting_the_binding_does_not_hold_is_refused_by_name() {
    let plan = journalist();
    let b = bind(&plan, "email-check-in", &["ch.email"], &[]);
    let ctx = gf_connect::Context {
        binding: &b,
        plan: &plan,
        plan_digest: "",
        channel: Some("ch.email"),
        challenges: vec![],
        secrets: &gf_connect::NoSecrets,
    };
    assert_eq!(
        ctx.secret("account").unwrap_err(),
        E::validation("settings.account is not set")
    );
}
