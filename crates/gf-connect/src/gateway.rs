//! The one application command through which anything reaches a connector: a library call
//! today, and the CLI, API, MCP and WebMCP surfaces when they are built on it (I0300). An adapter
//! can send only with a [`Grant`], which only this gateway makes.

use crate::binding::Binding;
use crate::descriptor::{Descriptor, Runtime};
use crate::error::ConnectorError;
use crate::journal::{Entry, Journal, Sink, State};
use crate::registry::{self, Adapter, Connector};
use crate::transport::Transport;
use crate::{
    evidence_digest, sha256_hex, Challenge, Context, Delivery, Grant, NoSecrets, Order, Outbound,
    RawEvent, Secrets,
};
use gf_engine::eval::{evaluate_with, Intent, Request};
use gf_model::plan::Plan;
use gf_model::time::{format_instant, parse_instant, Instant, MINUTE};
use gf_model::validate::{validate, Report};
use gf_model::LogEntry;
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};

/// What one effect is across plan revisions: the plan, the cycle, the node and the kind. A new
/// revision changes every effect id (they hash the plan digest), and must not repeat what an
/// earlier one already sent.
pub fn operation(plan: &Plan, intent: &Intent) -> String {
    format!(
        "{}/c{}/{}/{}",
        plan.id, intent.cycle, intent.node, intent.kind
    )
}

/// The journal's key of one part: an operation and one of its recipients.
pub fn part_key(operation: &str, recipient: &str) -> String {
    format!("{operation}/{recipient}")
}

/// What `receive` did with an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    /// The next entry of the evidence log; the host appends it.
    Entry(Box<LogEntry>),
    /// The provider delivered an event it delivered before; nothing new.
    Duplicate,
}

/// What `execute` did for each recipient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub effect_id: String,
    pub parts: Vec<PartOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartOutcome {
    pub recipient: String,
    /// `None` when it was already confirmed before and nothing was sent now.
    pub sent: Option<Delivery>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<ConnectorError>,
}

pub struct Gateway<'a> {
    plan: &'a Plan,
    report: Report,
    runtime: Runtime,
    sink: &'a mut dyn Sink,
    pub journal: Journal,
    calls: BTreeMap<&'static str, VecDeque<Instant>>,
    connectors: &'static [Connector],
    secrets: &'a dyn Secrets,
}

impl<'a> Gateway<'a> {
    pub fn new(
        plan: &'a Plan,
        runtime: Runtime,
        journal: Journal,
        sink: &'a mut dyn Sink,
    ) -> Gateway<'a> {
        Gateway {
            plan,
            report: validate(plan),
            runtime,
            sink,
            journal,
            calls: BTreeMap::new(),
            connectors: registry::ALL,
            secrets: &NoSecrets,
        }
    }

    /// The same gateway over other connectors: how the contract suite proves that the guard
    /// refuses what a misbehaving adapter does.
    pub fn with_connectors(mut self, connectors: &'static [Connector]) -> Gateway<'a> {
        self.connectors = connectors;
        self
    }

    /// The host's secrets, for a connector that compares a sender or verifies a provider's
    /// signature. Without them such a connector refuses every event as unverifiable.
    pub fn with_secrets(mut self, secrets: &'a dyn Secrets) -> Gateway<'a> {
        self.secrets = secrets;
        self
    }

    fn digest(&self) -> &str {
        self.report.digest.as_deref().unwrap_or("")
    }

    /// The connector of a binding, if it is built, runs here and is bound to this plan revision.
    fn open(&self, binding: &Binding) -> Result<(&'static Descriptor, Adapter), ConnectorError> {
        if !self.report.ok {
            return Err(ConnectorError::validation("the plan is not valid"));
        }
        let (d, adapter) = registry::connector_in(self.connectors, &binding.connector)?;
        if !d.runs_on(self.runtime) {
            return Err(ConnectorError::denied(format!(
                "{} does not run in the {:?} runtime",
                d.id, self.runtime
            )));
        }
        binding.check(d, self.plan, self.digest())?;
        Ok((d, adapter))
    }

    /// One call of a connector, counted against its own limit, so a flood of one connector leaves
    /// the others their share.
    fn admit(&mut self, d: &'static Descriptor, now: Instant) -> Result<(), ConnectorError> {
        let calls = self.calls.entry(d.id).or_default();
        while calls.front().is_some_and(|t| *t <= now - MINUTE) {
            calls.pop_front();
        }
        if calls.len() >= d.limits.per_minute as usize {
            return Err(ConnectorError::RateLimited {
                retry_after: calls.front().map(|t| t + MINUTE - now),
            });
        }
        calls.push_back(now);
        Ok(())
    }

    /// Read one provider event into the next entry of the evidence log. `channel` is the plan
    /// channel it came in on, for a connector that reads channels, and `None` otherwise.
    pub fn receive(
        &mut self,
        binding: &Binding,
        channel: Option<&str>,
        event: &RawEvent,
        log: &[LogEntry],
    ) -> Result<Received, ConnectorError> {
        let (d, adapter) = self.open(binding)?;
        let Adapter::In(inbound) = adapter else {
            return Err(ConnectorError::denied(format!(
                "{} sends; it reads nothing",
                d.id
            )));
        };
        match channel {
            Some(c) if !d.channels => {
                return Err(ConnectorError::validation(format!(
                    "{} reads no channel, not {c}",
                    d.id
                )))
            }
            Some(c) if !binding.channels.iter().any(|b| b == c) => {
                return Err(ConnectorError::denied(format!(
                    "{} is not bound to channel {c}",
                    d.id
                )))
            }
            None if d.channels => {
                return Err(ConnectorError::validation(format!(
                    "{} reads a channel; name it",
                    d.id
                )))
            }
            _ => {}
        }
        if event.body.len() > d.limits.max_body_bytes {
            return Err(ConnectorError::validation(format!(
                "the event is larger than {} bytes",
                d.limits.max_body_bytes
            )));
        }
        if event.event_id.is_empty() {
            return Err(ConnectorError::validation("the event has no id"));
        }
        if let Some(last) = log.last() {
            if parse_instant(&last.at).map_err(|e| ConnectorError::validation(e.0))?
                > event.received_at
            {
                return Err(ConnectorError::validation(
                    "the event was received before the last entry of the log",
                ));
            }
        }
        let digest = sha256_hex(&event.body);
        // A second delivery adds nothing, unless the host lost the entry the first one was read
        // into (it stopped between the journal and its log): then it gets the entry again.
        let again = match self.journal.received(d.id, &event.event_id) {
            Some((seen, _)) if seen != digest => {
                return Err(ConnectorError::validation(
                    "the event id was delivered before with other content",
                ))
            }
            Some((_, entry)) if log.iter().any(|l| evidence_digest(&l.evidence) == entry) => {
                return Ok(Received::Duplicate)
            }
            Some((_, entry)) => Some(entry.to_string()),
            None => None,
        };
        let challenges = evaluate_with(self.plan, &self.report, log, event.received_at)
            .requests
            .into_iter()
            .filter_map(|r| match r {
                Request::Challenge {
                    cycle,
                    nonce,
                    purpose,
                    channels,
                    expires_at,
                    ..
                } => Some(Challenge {
                    cycle,
                    nonce,
                    purpose,
                    channels,
                    expires_at,
                }),
                _ => None,
            })
            .collect();
        let ctx = Context {
            binding,
            plan: self.plan,
            plan_digest: self.digest(),
            channel,
            challenges,
            secrets: self.secrets,
        };
        // The origin is verified before the event counts against the limit, so forged events
        // cannot spend the share of the genuine ones.
        let reading = inbound.read(&ctx, event)?;
        if !d.reads(reading.evidence.kind()) {
            return Err(ConnectorError::Permanent {
                why: format!(
                    "{} read {}, which it does not declare",
                    d.id,
                    reading.evidence.kind()
                ),
            });
        }
        let read_into = evidence_digest(&reading.evidence);
        match again {
            Some(entry) if entry != read_into => {
                return Err(ConnectorError::Permanent {
                    why: "a redelivered event reads differently than the first time".into(),
                })
            }
            Some(_) => {}
            None => {
                self.admit(d, event.received_at)?;
                let entry = Entry::Received {
                    connector: d.id.into(),
                    event_id: event.event_id.clone(),
                    digest,
                    read_into,
                    at: event.received_at,
                };
                self.journal.write(self.sink, entry)?;
            }
        }
        Ok(Received::Entry(Box::new(LogEntry {
            seq: log.len() as u64,
            at: format_instant(event.received_at),
            source: format!("connector:{}", d.id),
            evidence: reading.evidence,
        })))
    }

    /// Execute one effect the plan authorizes at `now`, for every recipient of the binding.
    ///
    /// The plan is evaluated again here, at the decisive moment: an effect a stand-down cancelled,
    /// or one the plan no longer reaches, is refused, whatever was decided before. `lease` is how
    /// long another worker's unfinished send is left alone.
    #[allow(clippy::too_many_arguments)]
    pub fn execute(
        &mut self,
        binding: &Binding,
        log: &[LogEntry],
        now: Instant,
        effect_id: &str,
        worker: &str,
        lease: i64,
        transport: &mut dyn Transport,
    ) -> Result<Outcome, ConnectorError> {
        let (d, adapter) = self.open(binding)?;
        let Adapter::Out(outbound) = adapter else {
            return Err(ConnectorError::denied(format!(
                "{} reads; it sends nothing",
                d.id
            )));
        };
        // The decision is taken again over everything this gateway admitted: a log that lacks an
        // event it read (a stand-down dropped by the caller), or a moment before its last entry,
        // is refused.
        if self.journal.last_at().is_some_and(|last| now < last) {
            return Err(ConnectorError::validation(
                "the moment of execution precedes the journal's last entry",
            ));
        }
        let held: std::collections::BTreeSet<String> =
            log.iter().map(|l| evidence_digest(&l.evidence)).collect();
        if let Some((event, _)) = self.journal.admitted().find(|(_, e)| !held.contains(*e)) {
            return Err(ConnectorError::denied(format!(
                "the log lacks the evidence of event {event}, which this gateway received"
            )));
        }
        let trace = evaluate_with(self.plan, &self.report, log, now);
        let intent = trace
            .intents
            .iter()
            .find(|i| i.effect_id == effect_id)
            .ok_or_else(|| {
                ConnectorError::denied(format!(
                    "the plan does not authorize {effect_id} at this moment"
                ))
            })?;
        if !d.executes(&intent.kind) {
            return Err(ConnectorError::denied(format!(
                "{} does not execute {}",
                d.id, intent.kind
            )));
        }
        if let Some(r) = intent
            .recipients
            .iter()
            .find(|r| !binding.recipients.contains_key(*r))
        {
            return Err(ConnectorError::denied(format!(
                "recipient {r} has no approved address in the binding"
            )));
        }
        let order = Order {
            binding,
            plan: self.plan,
            trace: &trace,
            intent,
            secrets: self.secrets,
        };
        let command = outbound.prepare(&order)?;
        let operation = operation(self.plan, intent);
        let mut parts = Vec::new();
        for (i, part) in command.parts.iter().enumerate() {
            let key = part_key(&operation, &part.recipient);
            let digest = part.digest();
            if self
                .journal
                .first_intent(&key)
                .is_some_and(|(first, _)| first != digest)
            {
                return Err(ConnectorError::denied(
                    "the effect changed since it was first sent; it needs a new approval",
                ));
            }
            let result = self.send_part(
                d, outbound, &command, i, &key, &digest, now, worker, lease, transport,
            );
            parts.push(match result {
                Ok(sent) => PartOutcome {
                    recipient: part.recipient.clone(),
                    sent,
                    refused: None,
                },
                Err(e) => PartOutcome {
                    recipient: part.recipient.clone(),
                    sent: None,
                    refused: Some(e),
                },
            });
        }
        Ok(Outcome {
            effect_id: effect_id.into(),
            parts,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn send_part(
        &mut self,
        d: &'static Descriptor,
        outbound: &'static dyn Outbound,
        command: &crate::Command,
        index: usize,
        key: &str,
        digest: &str,
        now: Instant,
        worker: &str,
        lease: i64,
        transport: &mut dyn Transport,
    ) -> Result<Option<Delivery>, ConnectorError> {
        match self.journal.state(key) {
            State::Confirmed | State::Accepted => return Ok(None),
            State::Unknown { why } => {
                return Err(ConnectorError::UnknownOutcome {
                    why: format!("held until resolved: {why}"),
                })
            }
            State::Failed { error, attempts }
                if !error.retryable() || attempts >= d.limits.attempts =>
            {
                return Err(ConnectorError::Permanent {
                    why: format!("final after {attempts} attempt(s): {error}"),
                })
            }
            State::InFlight {
                worker: other, at, ..
            } if other != worker && now - at < lease => {
                return Err(ConnectorError::Transient {
                    why: format!("worker {other} is sending it"),
                })
            }
            // The request may have left. Inside the provider's idempotency window the same key
            // makes a repeat harmless; outside it, or with no window, the part is held.
            // The window runs from the first attempt: the provider keeps the key from there.
            State::InFlight { .. }
                if !d.idempotency_window.is_some_and(|w| {
                    self.journal
                        .first_intent(key)
                        .is_some_and(|(_, first)| now - first < w)
                }) =>
            {
                let why = "the host stopped after the request may have left".to_string();
                let entry = Entry::Settled {
                    part: key.into(),
                    delivery: Delivery::Unknown { why: why.clone() },
                    at: now,
                };
                self.journal.write(self.sink, entry)?;
                return Err(ConnectorError::UnknownOutcome {
                    why: format!("held until resolved: {why}"),
                });
            }
            State::New | State::Failed { .. } | State::InFlight { .. } => {}
        }
        self.admit(d, now)?;
        let intended = Entry::Intended {
            part: key.into(),
            digest: digest.into(),
            worker: worker.into(),
            at: now,
        };
        self.journal.write(self.sink, intended)?;
        let delivery = outbound.send(&Grant::new(index), command, transport);
        self.journal.write(
            self.sink,
            Entry::Settled {
                part: key.into(),
                delivery: delivery.clone(),
                at: now,
            },
        )?;
        Ok(Some(delivery))
    }

    /// A person's answer to an unknown outcome: whether the provider acted. Only an unknown part
    /// can be resolved.
    pub fn resolve(
        &mut self,
        part: &str,
        acted: bool,
        by: &str,
        note: &str,
        now: Instant,
    ) -> Result<(), ConnectorError> {
        if !matches!(self.journal.state(part), State::Unknown { .. }) {
            return Err(ConnectorError::validation(format!(
                "{part} is not waiting to be resolved"
            )));
        }
        if by.is_empty() {
            return Err(ConnectorError::validation("a resolution names who made it"));
        }
        let entry = Entry::Resolved {
            part: part.into(),
            acted,
            by: by.into(),
            note: note.into(),
            at: now,
        };
        self.journal.write(self.sink, entry)
    }
}
