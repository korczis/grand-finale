//! Replies on a channel the plan challenged: e-mail, SMS, a phone notification, Telegram, Matrix
//! and a team chat. A reply counts only by its code (or, for the phone, its signature); opening,
//! delivery, reading, reactions and presence are recorded as activity or a link fetch, never as an
//! answer. Each provider's origin is checked first, and a reply from another account is refused.

use super::formats::{code_reply, parse, require_json, same, verify_hmac, SignedReply};
use super::reads;
use crate::descriptor::{Capability, Descriptor};
use crate::generated;
use crate::trial::Trial;
use crate::{ConnectorError, Context, Inbound, RawEvent, Reading};
use gf_model::plan::ResponseProof;
use gf_model::Evidence;
use serde::Deserialize;

const REPLIES: &[Capability] = &[
    Capability::Read("response"),
    Capability::Read("activity"),
    Capability::Read("malformed"),
];

fn read(evidence: Evidence, origin: impl Into<String>) -> Result<Reading, ConnectorError> {
    Ok(Reading {
        evidence,
        origin: origin.into(),
    })
}

fn malformed(what: &str, e: String) -> Result<Reading, ConnectorError> {
    read(
        Evidence::Malformed {
            reason: format!("{what}: {e}"),
        },
        what,
    )
}

fn activity(source: impl Into<String>, origin: &str) -> Result<Reading, ConnectorError> {
    read(
        Evidence::Activity {
            source: source.into(),
        },
        origin,
    )
}

/// The address inside `Name <address>`, or the whole text, trimmed and lowercased.
pub fn address(from: &str) -> String {
    let inner = match (from.rfind('<'), from.rfind('>')) {
        (Some(a), Some(b)) if a < b => &from[a + 1..b],
        _ => from,
    };
    inner.trim().to_ascii_lowercase()
}

/// Refuse a reply that does not come from the registered account.
fn from_account(ctx: &Context, given: &str) -> Result<(), ConnectorError> {
    if same(&address(given), &address(&ctx.secret("account")?)) {
        Ok(())
    } else {
        Err(ConnectorError::denied(
            "the reply does not come from the registered account",
        ))
    }
}

fn channel<'a>(ctx: &Context<'a>) -> &'a str {
    ctx.channel
        .expect("the gateway names the channel of a connector that reads channels")
}

/// What a message on the event's channel says: where every channel of typed codes ends.
fn said(ctx: &Context, text: &str) -> Evidence {
    code_reply(ctx, channel(ctx), text)
}

/// A trial whose message the reader's own application carries (ADR 0027).
fn by_message(carrier: &'static str, skipped: &'static [&'static str]) -> Option<Trial> {
    Some(Trial {
        means: "message",
        carrier,
        carries: "",
        after_silence: false,
        skipped,
        read: said,
    })
}

// --- e-mail ------------------------------------------------------------------------------------

pub const EMAIL: Descriptor = reads(
    "email-check-in",
    "transport",
    &["potvrzeni-e-mailem"],
    &[
        Capability::Read("response"),
        Capability::Read("activity"),
        Capability::Read("link_fetch"),
        Capability::Read("malformed"),
    ],
    generated::EMAIL_CHECK_IN,
    Some(ResponseProof::Code),
    true,
    64 * 1024,
);

/// An inbound-mail provider's event: a received message, or what happened to the challenge. A
/// received message carries the provider's DMARC verdict: a `From` alone can be forged by anyone.
#[derive(Deserialize)]
struct Mail {
    event: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    dmarc: String,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    text: String,
}

pub struct EmailCheckIn;

impl Inbound for EmailCheckIn {
    fn trial(&self) -> Option<Trial> {
        by_message("email", &["mail_signature", "sender_domain", "account"])
    }

    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "an inbound-mail event")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "",
            &[&event.body],
        )?;
        let mail: Mail = match parse(&event.body) {
            Ok(m) => m,
            Err(e) => return malformed("inbound mail", e),
        };
        let ch = channel(ctx);
        match mail.event.as_str() {
            "inbound" => {
                if mail.dmarc != "pass" {
                    return Err(ConnectorError::denied(format!(
                        "the mail did not pass DMARC ({}): its sender is not proven",
                        if mail.dmarc.is_empty() {
                            "no verdict"
                        } else {
                            &mail.dmarc
                        }
                    )));
                }
                from_account(ctx, &mail.from)?;
                read(
                    said(ctx, &format!("{}\n{}", mail.subject, mail.text)),
                    "inbound mail",
                )
            }
            // A mail program or a security scanner opens and follows links without the person.
            "click" => read(
                Evidence::LinkFetch { channel: ch.into() },
                "a link in the challenge was followed",
            ),
            "open" => activity("the challenge e-mail was opened", "mail event"),
            "delivered" => activity("the challenge e-mail was delivered", "mail event"),
            other => malformed("inbound mail", format!("unknown event {other}")),
        }
    }
}

// --- SMS ---------------------------------------------------------------------------------------

pub const SMS: Descriptor = reads(
    "sms-check-in",
    "transport",
    &["potvrzeni-sms"],
    REPLIES,
    generated::SMS_CHECK_IN,
    Some(ResponseProof::Code),
    true,
    4 * 1024,
);

#[derive(Deserialize)]
struct Text {
    event: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    text: String,
}

pub struct SmsCheckIn;

impl Inbound for SmsCheckIn {
    fn trial(&self) -> Option<Trial> {
        by_message("sms", &["gateway_signature", "account"])
    }

    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "an SMS gateway event")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "",
            &[&event.body],
        )?;
        let sms: Text = match parse(&event.body) {
            Ok(m) => m,
            Err(e) => return malformed("SMS gateway", e),
        };
        match sms.event.as_str() {
            "inbound" => {
                from_account(ctx, &sms.from)?;
                read(said(ctx, &sms.text), "inbound SMS")
            }
            // The operator says the message reached the phone, not that anyone read it.
            "delivery_report" => activity("an SMS delivery report", "delivery report"),
            other => malformed("SMS gateway", format!("unknown event {other}")),
        }
    }
}

// --- phone notification ------------------------------------------------------------------------

pub const PUSH: Descriptor = reads(
    "mobile-push",
    "transport",
    &["mobile-push-check-in", "oznameni-v-telefonu"],
    REPLIES,
    generated::MOBILE_PUSH,
    Some(ResponseProof::Signature),
    true,
    8 * 1024,
);

/// The push relay's event: the app's signed answer, or what happened to the notification.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Push {
    event: String,
    #[serde(default)]
    response: Option<SignedReply>,
}

pub struct MobilePush;

impl Inbound for MobilePush {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a push relay event")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "",
            &[&event.body],
        )?;
        let push: Push = match parse(&event.body) {
            Ok(p) => p,
            Err(e) => return malformed("push relay", e),
        };
        match (push.event.as_str(), push.response) {
            ("response", Some(r)) => read(r.evidence(channel(ctx)), "the phone's signed answer"),
            ("delivered" | "opened", None) => {
                activity(format!("the notification was {}", push.event), "push event")
            }
            (other, _) => malformed(
                "push relay",
                format!("event {other} with or without an answer it does not carry"),
            ),
        }
    }
}

// --- Telegram ----------------------------------------------------------------------------------

pub const TELEGRAM: Descriptor = reads(
    "telegram-bot",
    "transport",
    &["telegram-bot-check-in"],
    REPLIES,
    generated::TELEGRAM_BOT,
    Some(ResponseProof::Code),
    true,
    16 * 1024,
);

/// The part of a Telegram update a check-in reads.
#[derive(Deserialize)]
struct Update {
    #[serde(default)]
    message: Option<Message>,
    #[serde(default)]
    message_reaction: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Message {
    from: Sender,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct Sender {
    id: i64,
}

pub struct TelegramBot;

impl Inbound for TelegramBot {
    fn trial(&self) -> Option<Trial> {
        by_message("telegram", &["bot_token", "account"])
    }

    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a Telegram update")?;
        let token = event
            .headers
            .get("x-telegram-bot-api-secret-token")
            .map(String::as_str)
            .unwrap_or("");
        if !same(token, &ctx.secret("secret_token")?) {
            return Err(ConnectorError::denied(
                "the update does not carry the bot's secret token",
            ));
        }
        let update: Update = match parse(&event.body) {
            Ok(u) => u,
            Err(e) => return malformed("Telegram update", e),
        };
        match (update.message, update.message_reaction) {
            (Some(m), _) => {
                from_account(ctx, &m.from.id.to_string())?;
                match m.text {
                    Some(text) => read(said(ctx, &text), "Telegram message"),
                    None => activity("a Telegram message without text", "Telegram message"),
                }
            }
            (None, Some(_)) => activity("a Telegram reaction", "Telegram reaction"),
            (None, None) => malformed("Telegram update", "neither a message nor a reaction".into()),
        }
    }
}

// --- Matrix ------------------------------------------------------------------------------------

pub const MATRIX: Descriptor = reads(
    "matrix-check-in",
    "transport",
    &["potvrzeni-pres-matrix"],
    REPLIES,
    generated::MATRIX_CHECK_IN,
    Some(ResponseProof::Code),
    true,
    16 * 1024,
);

#[derive(Deserialize)]
struct RoomEvent {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    room_id: String,
    #[serde(default)]
    sender: String,
    #[serde(default)]
    content: serde_json::Value,
}

pub struct MatrixCheckIn;

impl Inbound for MatrixCheckIn {
    fn trial(&self) -> Option<Trial> {
        by_message("matrix", &["homeserver_token", "room", "account"])
    }

    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a Matrix event")?;
        let bearer = event
            .headers
            .get("authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("");
        if !same(bearer, &ctx.secret("hs_token")?) {
            return Err(ConnectorError::denied(
                "the request does not carry the homeserver's token",
            ));
        }
        let ev: RoomEvent = match parse(&event.body) {
            Ok(e) => e,
            Err(e) => return malformed("Matrix event", e),
        };
        match ev.kind.as_str() {
            "m.room.message" => {
                if !same(&ev.room_id, &ctx.secret("room")?) {
                    return Err(ConnectorError::denied(
                        "the message is not in the plan's room",
                    ));
                }
                from_account(ctx, &ev.sender)?;
                let text = ev
                    .content
                    .get("body")
                    .and_then(|b| b.as_str())
                    .unwrap_or("");
                read(said(ctx, text), "Matrix message")
            }
            "m.receipt" | "m.typing" | "m.presence" => {
                activity(format!("Matrix {}", ev.kind), "Matrix event")
            }
            other => malformed("Matrix event", format!("unknown type {other}")),
        }
    }
}

// --- team chat ---------------------------------------------------------------------------------

pub const TEAM_CHAT: Descriptor = reads(
    "team-chat-check-in",
    "transport",
    &["potvrzeni-pres-slack-a-discord", "slack-discord-check-in"],
    REPLIES,
    generated::TEAM_CHAT_CHECK_IN,
    Some(ResponseProof::Code),
    true,
    16 * 1024,
);

/// How far a signed request's own time may be from the receive time: an older one is a replay.
pub const SIGNED_REQUEST_AGE: i64 = 300;

#[derive(Deserialize)]
struct Callback {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    event: Option<ChatEvent>,
}

#[derive(Deserialize)]
struct ChatEvent {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    text: String,
}

pub struct TeamChatCheckIn;

impl Inbound for TeamChatCheckIn {
    fn trial(&self) -> Option<Trial> {
        by_message("team_chat", &["platform_signature", "account"])
    }

    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a chat platform event")?;
        let ts = event
            .headers
            .get("x-slack-request-timestamp")
            .map(String::as_str)
            .unwrap_or("");
        let sent: i64 = ts
            .parse()
            .map_err(|_| ConnectorError::denied("the request carries no timestamp"))?;
        if (event.received_at - sent).abs() > SIGNED_REQUEST_AGE {
            return Err(ConnectorError::denied(
                "the signed request is too old or too new: a replay",
            ));
        }
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-slack-signature",
            "v0=",
            &[b"v0:", ts.as_bytes(), b":", &event.body],
        )?;
        let cb: Callback = match parse(&event.body) {
            Ok(c) => c,
            Err(e) => return malformed("chat platform event", e),
        };
        match (cb.kind.as_str(), cb.event) {
            ("url_verification", _) => Err(ConnectorError::validation(
                "a handshake: the host answers it, it is no evidence",
            )),
            ("event_callback", Some(e)) if e.kind == "message" => {
                from_account(ctx, &e.user)?;
                read(said(ctx, &e.text), "chat message")
            }
            ("event_callback", Some(e)) => activity(format!("chat {}", e.kind), "chat event"),
            (kind, _) => malformed("chat platform event", format!("{kind} without an event")),
        }
    }
}
