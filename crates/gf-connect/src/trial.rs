//! A trial of a connector in the reader's own browser (ADR 0027): a fresh challenge of a real
//! plan, and the verdict on the text the reader pastes back.
//!
//! A trial calls the reading the connector itself ends with, and skips what a browser cannot have:
//! the provider's signature and its verdict on the sender. Those steps are named in every verdict.
//! What it read is never handed out as evidence, only as a verdict, so no log can take it in.
//!
//! Pure like the rest: the random part of the plan's id and the time are given.

use crate::registry::{self, Adapter};
use crate::{Binding, Challenge, ConnectorError, Context};
use gf_engine::eval::{evaluate_with, Request, Trace};
use gf_model::crypto::test_signing_key;
use gf_model::evidence::HealthStatus;
use gf_model::plan::{NodeSpec, Plan};
use gf_model::time::{format_instant, parse_instant, parse_span, Instant};
use gf_model::validate::{authorize, validate, Report};
use gf_model::{Evidence, LogEntry};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// How a connector is tried without its provider.
pub struct Trial {
    /// `message`: the reader's own application carries the text there and back. `signature`: a key
    /// made in the reader's browser signs the challenge.
    pub means: &'static str,
    /// What carries it: how it is opened, and the words of the page.
    pub carrier: &'static str,
    /// What a signed answer travels in, `{answer}` standing for it; empty for a message.
    pub carries: &'static str,
    /// Whether the plan asks for this answer only once the person stayed silent: an attestation. The
    /// trial then starts at the end of a silent window, which is named among what it skips.
    pub after_silence: bool,
    /// What the connector checks at its provider and a browser cannot, each by its code.
    pub skipped: &'static [&'static str],
    /// The reading the connector ends with, once those checks have passed.
    pub read: fn(&Context, &str) -> Evidence,
}

/// How many characters of the random part an id carries: 128 bits in hex.
pub const RANDOM: usize = 32;
/// The engine's word on a valid answer that came after its window.
const LATE: &str = "evidence.accepted.late_confirmation";
/// The engine's word on an answer that cannot be read.
const MALFORMED: &str = "evidence.rejected.malformed";
/// The verdict on an answer that came when the plan no longer waited for one.
pub const WINDOW_OVER: &str = "trial.window_over";
/// The longest answer a trial reads.
pub const MAX_ANSWER: usize = 64 * 1024;

/// The trial of a built inbound connector, if it has one.
pub fn of(id: &str) -> Option<Trial> {
    match registry::connector_in(registry::ALL, id) {
        Ok((_, Adapter::In(inbound))) => inbound.trial(),
        _ => None,
    }
}

fn found(id: &str) -> Result<Trial, ConnectorError> {
    of(id).ok_or_else(|| ConnectorError::validation(format!("{id} has no trial in a browser")))
}

/// The trial of a connector by the means the caller can serve.
fn by(id: &str, means: &str) -> Result<Trial, ConnectorError> {
    let trial = found(id)?;
    if trial.means == means {
        return Ok(trial);
    }
    let why = format!("{id} is tried by a {}, not by a {means}", trial.means);
    Err(ConnectorError::validation(why))
}

/// A trial's own plan: the given one under an id no other trial has, its first cycle due now, and
/// authorized with the principal's public test key, which is worth nothing anywhere else.
pub(crate) fn own_plan(plan: Plan, random: &str, now: Instant) -> Result<Plan, ConnectorError> {
    let plan = fresh(plan, random, now)?;
    let key = test_signing_key(&plan.principal.verifier);
    Ok(authorize(plan, &key))
}

/// The given plan under the trial's own id, its first cycle due now, authorized by nobody.
fn fresh(mut plan: Plan, random: &str, now: Instant) -> Result<Plan, ConnectorError> {
    if random.len() != RANDOM || !random.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ConnectorError::validation(format!(
            "a trial needs {RANDOM} random hex digits"
        )));
    }
    plan.id = format!("trial-{random}");
    for n in &mut plan.nodes {
        if let NodeSpec::Schedule { first, .. } = &mut n.spec {
            *first = format_instant(now);
        }
    }
    plan.authorization = None;
    Ok(plan)
}

/// Every challenge a trace sent, oldest first.
pub(crate) fn challenges(trace: Trace) -> Vec<Challenge> {
    let of = |r| match r {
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
    };
    trace.requests.into_iter().filter_map(of).collect()
}

pub(crate) fn valid(plan: &Plan) -> Result<Report, ConnectorError> {
    let report = validate(plan);
    if report.ok {
        Ok(report)
    } else {
        Err(ConnectorError::validation("the plan is not valid"))
    }
}

/// Start a trial: its plan, and the challenge the plan sends on `channel` at this moment, with the
/// code an answer has to carry.
pub fn open(
    connector: &str,
    plan: Plan,
    channel: &str,
    random: &str,
    now: Instant,
) -> Result<Value, ConnectorError> {
    let trial = by(connector, "message")?;
    let plan = own_plan(plan, random, now)?;
    let report = valid(&plan)?;
    let sent = challenges(evaluate_with(&plan, &report, &[], now));
    let c = sent
        .iter()
        .find(|c| c.channels.iter().any(|x| x == channel))
        .ok_or_else(|| {
            ConnectorError::validation(format!("the plan sends no challenge on {channel}"))
        })?;
    let digest = report.digest.as_deref().unwrap_or_default();
    let code = crate::adapters::formats::code_of(&plan, digest, c, channel);
    Ok(
        json!({"means": trial.means, "skipped": trial.skipped, "plan": plan, "channel": channel,
              "code": code, "expires_at": c.expires_at}),
    )
}

/// How long the plan waits for the person before it asks anybody else.
pub(crate) fn waits(plan: &Plan) -> Option<i64> {
    plan.nodes.iter().find_map(|n| match &n.spec {
        NodeSpec::Window { duration, .. } => parse_span(duration).ok(),
        _ => None,
    })
}

/// What a trial takes as given before anybody is asked to attest: every channel worked for the
/// whole window, and nobody answered.
fn silence(plan: &Plan) -> Vec<LogEntry> {
    let first = plan.nodes.iter().find_map(|n| match &n.spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).ok(),
        _ => None,
    });
    let window = first.zip(waits(plan));
    let healthy = |(seq, channel): (usize, &gf_model::plan::Channel)| {
        window.map(|(from, wait)| LogEntry {
            seq: seq as u64,
            at: format_instant(from + wait),
            source: "trial:given".into(),
            evidence: Evidence::ChannelHealth {
                channel: channel.id.clone(),
                from: format_instant(from),
                to: format_instant(from + wait),
                status: HealthStatus::Healthy,
                complete: true,
            },
        })
    };
    plan.channels
        .iter()
        .enumerate()
        .filter_map(healthy)
        .collect()
}

/// A trial of an attestation: a plan whose window has just ended in silence, where the first person
/// it asks holds `public_key`, and the attestation that person has to sign.
fn open_attested(
    trial: &Trial,
    plan: Plan,
    random: &str,
    public_key: &str,
    now: Instant,
) -> Result<Value, ConnectorError> {
    let nobody =
        || ConnectorError::validation("the plan counts no agreement of people after a silence");
    // The page says that one person is not enough, so the plan has to ask for more.
    let several = |n: &gf_model::plan::Node| matches!(n.spec, NodeSpec::Quorum { threshold, .. } if threshold > 1);
    let friend = plan.nodes.iter().find_map(|n| match &n.spec {
        NodeSpec::Attestation { friends, .. } => friends.first().cloned(),
        _ => None,
    });
    let friend = friend.filter(|_| plan.nodes.iter().any(several));
    let (mut plan, friend) = (plan, friend.ok_or_else(nobody)?);
    for v in plan.verifiers.iter_mut().filter(|v| v.id == friend) {
        v.public_key = public_key.into();
    }
    let started = now - waits(&plan).ok_or_else(nobody)?;
    let plan = own_plan(plan, random, started)?;
    let report = valid(&plan)?;
    let asked = evaluate_with(&plan, &report, &silence(&plan), now).requests;
    let reply = asked.into_iter().find_map(|r| match r {
        Request::Escalation {
            cycle,
            nonce,
            expires_at,
            ..
        } => Some(json!({"friend": friend, "cycle": cycle, "nonce": nonce,
            "observation": "no_contact", "expires_at": expires_at,
            "basis_digest": format!("sha256:{}", crate::sha256_hex(b"a trial has no basis"))})),
        _ => None,
    });
    Ok(
        json!({"means": trial.means, "skipped": trial.skipped, "plan": plan, "channel": "",
              "carries": trial.carries, "reply": reply.ok_or_else(nobody)?}),
    )
}

/// Start a trial by a signature: the trial's own plan with `public_key` as the person's key. Only
/// the browser holds the other half, so it authorizes the plan and signs the answer itself, over
/// the texts `gf_model` gives for both; `carries` is what the signed answer travels in. An
/// attestation is asked of a friend, so there the key is the friend's and `reply` what they sign.
pub fn open_signed(
    connector: &str,
    plan: Plan,
    channel: &str,
    random: &str,
    public_key: &str,
    now: Instant,
) -> Result<Value, ConnectorError> {
    let trial = by(connector, "signature")?;
    if trial.after_silence {
        return open_attested(&trial, plan, random, public_key, now);
    }
    let mut plan = fresh(plan, random, now)?;
    let person = plan.principal.verifier.clone();
    for v in plan.verifiers.iter_mut().filter(|v| v.id == person) {
        v.public_key = public_key.into();
    }
    valid(&plan)?;
    Ok(
        json!({"means": trial.means, "skipped": trial.skipped, "plan": plan, "channel": channel,
              "carries": trial.carries}),
    )
}

/// Judge the text a reader brought back at `now`: read by the connector's own code, then decided by
/// the engine, as an answer received at that moment.
pub fn judge(
    connector: &str,
    plan: &Plan,
    channel: &str,
    answer: &str,
    now: Instant,
) -> Result<Value, ConnectorError> {
    let trial = found(connector)?;
    if answer.len() > MAX_ANSWER {
        return Err(ConnectorError::validation(format!(
            "the answer is larger than {MAX_ANSWER} bytes"
        )));
    }
    let report = valid(plan)?;
    let digest = report.digest.as_deref().unwrap_or_default();
    let binding = Binding {
        schema: String::new(),
        connector: connector.into(),
        config_version: 0,
        plan_digest: digest.into(),
        channels: vec![channel.into()],
        recipients: BTreeMap::new(),
        settings: BTreeMap::new(),
    };
    let ctx = Context {
        binding: &binding,
        plan,
        plan_digest: digest,
        channel: Some(channel),
        challenges: challenges(evaluate_with(plan, &report, &[], now)),
        secrets: &crate::NoSecrets,
    };
    let mut log = match trial.after_silence {
        true => silence(plan),
        false => vec![],
    };
    let seq = log.len() as u64;
    let entry = LogEntry {
        seq,
        at: format_instant(now),
        source: format!("trial:{connector}"),
        evidence: (trial.read)(&ctx, answer),
    };
    let read = entry.evidence.kind();
    log.push(entry);
    let trace = evaluate_with(plan, &report, &log, now);
    let said = trace.events.iter().rev().find(|e| e.evidence == Some(seq));
    // A valid answer after the window still stands the cycle down, and confirms nothing. Later yet,
    // without a report on its channels, the plan is left waiting and says nothing about an answer.
    let (outcome, rule, detail) = match said {
        Some(e) if e.rule == LATE => ("late", LATE, e.detail.as_str()),
        Some(e) if e.kind == "accepted" => ("confirmed", e.rule.as_str(), e.detail.as_str()),
        Some(e) => ("refused", e.rule.as_str(), e.detail.as_str()),
        // While it waits for friends the plan says nothing about an answer it cannot read.
        None if read == "malformed" => ("refused", MALFORMED, "the answer cannot be read"),
        None => (
            "late",
            WINDOW_OVER,
            "the window ended before the answer came",
        ),
    };
    Ok(
        json!({"outcome": outcome, "read": read, "rule": rule, "detail": detail,
              "skipped": trial.skipped}),
    )
}
