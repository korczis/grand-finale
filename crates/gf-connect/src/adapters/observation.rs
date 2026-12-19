//! Observations that are not anybody's answer: events and heartbeats (activity, which never
//! confirms), the health of a challenged channel over a window, and the coordinators'
//! acknowledgments of a decision round. A health report vouches only for time that has passed
//! when the host receives it (ADR 0016); a provider's own status page is a hint, never health.

use super::formats::{parse, require_json, verify_hmac, Acked};
use super::{reads, SIGNING_SECRET};
use crate::descriptor::{Capability, Descriptor, Field};
use crate::{ConnectorError, Context, Inbound, RawEvent, Reading};
use gf_model::evidence::HealthStatus;
use gf_model::time::{format_instant, parse_instant};
use gf_model::Evidence;
use serde::Deserialize;

fn reading(evidence: Evidence, origin: &str) -> Result<Reading, ConnectorError> {
    Ok(Reading {
        evidence,
        origin: origin.into(),
    })
}

fn malformed(what: &str, e: impl std::fmt::Display) -> Result<Reading, ConnectorError> {
    reading(
        Evidence::Malformed {
            reason: format!("{what}: {e}"),
        },
        what,
    )
}

// --- event webhook -----------------------------------------------------------------------------

pub const EVENT_WEBHOOK: Descriptor = reads(
    "event-webhook",
    "transport",
    &["generic-event-webhook", "obecny-webhook-udalosti"],
    &[Capability::Read("activity"), Capability::Read("malformed")],
    &[SIGNING_SECRET],
    None,
    false,
    16 * 1024,
);

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
}

/// Any system's event, signed with the binding's key. Even a valid one is activity.
pub struct EventWebhook;

impl Inbound for EventWebhook {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "an event")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "sha256=",
            &[&event.body],
        )?;
        match parse::<Event>(&event.body) {
            Ok(e) if !e.kind.is_empty() && e.kind.len() <= 64 => reading(
                Evidence::Activity {
                    source: format!("event {}", e.kind),
                },
                "event webhook",
            ),
            Ok(_) => malformed("event", "its type is empty or longer than 64 characters"),
            Err(e) => malformed("event", e),
        }
    }
}

// --- scheduled heartbeat -----------------------------------------------------------------------

pub const HEARTBEAT: Descriptor = reads(
    "scheduled-heartbeat",
    "evidence",
    &["pravidelny-heartbeat"],
    &[Capability::Read("activity"), Capability::Read("malformed")],
    &[
        SIGNING_SECRET,
        Field {
            name: "source",
            required: true,
            secret: false,
            about: "The name of the one source whose heartbeat this binding records.",
        },
    ],
    None,
    false,
    1024,
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Beat {
    source: String,
}

/// A device's or a job's scheduled heartbeat: activity, never a confirmation, even inside a window.
pub struct ScheduledHeartbeat;

impl Inbound for ScheduledHeartbeat {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a heartbeat")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "sha256=",
            &[&event.body],
        )?;
        let beat: Beat = match parse(&event.body) {
            Ok(b) => b,
            Err(e) => return malformed("heartbeat", e),
        };
        if Some(&beat.source) != ctx.binding.settings.get("source") {
            return Err(ConnectorError::denied(format!(
                "{} is not the registered source",
                beat.source
            )));
        }
        reading(
            Evidence::Activity {
                source: format!("heartbeat {}", beat.source),
            },
            "heartbeat",
        )
    }
}

// --- channel health ----------------------------------------------------------------------------

/// A span of time a health report covers, read and checked: it ends no later than the receive
/// time, and it is not empty.
fn span(from: &str, to: &str, received_at: i64) -> Result<(String, String), String> {
    let (a, b) = (
        parse_instant(from).map_err(|e| e.0)?,
        parse_instant(to).map_err(|e| e.0)?,
    );
    if a >= b {
        return Err(format!("the span {from} to {to} is empty"));
    }
    if b > received_at {
        return Err(format!(
            "it reports on {to}, which had not passed when it was received"
        ));
    }
    Ok((format_instant(a), format_instant(b)))
}

fn health(
    ctx: &Context,
    from: &str,
    to: &str,
    received_at: i64,
    status: HealthStatus,
    complete: bool,
    what: &str,
) -> Result<Reading, ConnectorError> {
    match span(from, to, received_at) {
        Ok((from, to)) => {
            let channel = ctx
                .channel
                .expect("the gateway names the channel of an observer")
                .to_string();
            reading(
                Evidence::ChannelHealth {
                    channel,
                    from,
                    to,
                    status,
                    complete,
                },
                what,
            )
        }
        Err(e) => malformed(what, e),
    }
}

pub const PROVIDER_HEALTH: Descriptor = reads(
    "provider-health-observer",
    "observer",
    &["pozorovatel-zdravi-poskytovatele"],
    &[
        Capability::Read("channel_health"),
        Capability::Read("activity"),
        Capability::Read("malformed"),
    ],
    &[SIGNING_SECRET],
    None,
    true,
    4 * 1024,
);

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Probe {
    /// The host's own test messages over the span: how many it sent, how many came back, and
    /// whether it lost track of any.
    TestMessages {
        from: String,
        to: String,
        sent: u32,
        delivered: u32,
        gaps: bool,
    },
    /// What the provider says about itself.
    StatusPage { state: String },
}

/// The health of a challenged channel, from the host's test messages.
pub struct ProviderHealthObserver;

impl Inbound for ProviderHealthObserver {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a health probe")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "sha256=",
            &[&event.body],
        )?;
        match parse::<Probe>(&event.body) {
            Ok(Probe::TestMessages {
                from,
                to,
                sent,
                delivered,
                gaps,
            }) => {
                if delivered > sent {
                    return malformed(
                        "health probe",
                        format!("{delivered} delivered of {sent} sent"),
                    );
                }
                let status = match (sent, delivered) {
                    (0, _) | (_, 0) => HealthStatus::Down,
                    (s, d) if s == d => HealthStatus::Healthy,
                    _ => HealthStatus::Degraded,
                };
                health(
                    ctx,
                    &from,
                    &to,
                    event.received_at,
                    status,
                    sent > 0 && !gaps,
                    "test messages",
                )
            }
            Ok(Probe::StatusPage { state }) => reading(
                Evidence::Activity {
                    source: format!("the provider's status page says {state} (a hint)"),
                },
                "status page",
            ),
            Err(e) => malformed("health probe", e),
        }
    }
}

pub const WINDOW_OBSERVER: Descriptor = reads(
    "monitoring-window-observer",
    "observer",
    &["check-in-window-observer", "pozorovatel-okna"],
    &[
        Capability::Read("channel_health"),
        Capability::Read("malformed"),
    ],
    &[SIGNING_SECRET],
    None,
    true,
    4 * 1024,
);

/// An uptime monitor's checks of a channel over a window: how many passed, failed and were missed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checks {
    from: String,
    to: String,
    up: u32,
    down: u32,
    missed: u32,
}

/// The health of a challenged channel over a check-in window, from an outside monitor. A window
/// whose checks were missed is incomplete, so a miss in it cannot be counted as verified silence.
pub struct MonitoringWindowObserver;

impl Inbound for MonitoringWindowObserver {
    fn read(&self, ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "a monitor report")?;
        verify_hmac(
            ctx,
            event,
            "signing_secret",
            "x-signature",
            "sha256=",
            &[&event.body],
        )?;
        let c: Checks = match parse(&event.body) {
            Ok(c) => c,
            Err(e) => return malformed("monitor report", e),
        };
        let status = match (c.up, c.down) {
            (0, _) => HealthStatus::Down,
            (_, 0) => HealthStatus::Healthy,
            _ => HealthStatus::Degraded,
        };
        health(
            ctx,
            &c.from,
            &c.to,
            event.received_at,
            status,
            c.missed == 0,
            "monitor report",
        )
    }
}

// --- coordinators ------------------------------------------------------------------------------

pub const NODES: Descriptor = reads(
    "distributed-node-observation",
    "agreement",
    &["distributed-node-agreement", "shoda-nezavislych-uzlu"],
    &[Capability::Read("ack"), Capability::Read("malformed")],
    &[],
    None,
    false,
    4 * 1024,
);

/// A coordinator's signed acknowledgment of one round. The evaluator verifies the coordinator's
/// key and counts the agreement; one for another cycle, effect or round counts for nothing there.
pub struct DistributedNodeObservation;

impl Inbound for DistributedNodeObservation {
    fn read(&self, _ctx: &Context, event: &RawEvent) -> Result<Reading, ConnectorError> {
        require_json(event, "an acknowledgment")?;
        match parse::<Acked>(&event.body) {
            Ok(a) => reading(a.evidence(), "coordinator acknowledgment"),
            Err(e) => malformed("acknowledgment", e),
        }
    }
}
