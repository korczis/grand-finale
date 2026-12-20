//! The simulator: synthetic evidence for a plan, driven by a scenario `grand-finale.scenario/v1`.
//!
//! The simulator plays the principal, the friends, the channel monitors and the coordinator nodes.
//! It answers only what the runtime actually published (challenges, escalations, coordination
//! rounds, read from the trace), signs with the published test keys, and appends to the log in
//! receive-time order. Every entry it produces is labeled `source: simulator`.
//!
//! The driver alternates: evaluate → materialize the earliest pending cycle's scenario events or
//! the earliest unanswered coordination round → evaluate again, until nothing is left. Scenario
//! events of one cycle are materialized before any acknowledgment of that cycle, so evidence
//! positions referenced by acknowledgments are stable.

use crate::eval::{derive_nonce, evaluate_with, Request, Trace};
use gf_model::canonical::sha256_tagged;
use gf_model::crypto::{response_code, sign_statement, test_signing_key};
use gf_model::proofs;
use gf_model::time::{format_instant, parse_instant, parse_span, Instant};
use gf_model::validate::{validate, Report};
use gf_model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCENARIO_SCHEMA: &str = "grand-finale.scenario/v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub schema: String,
    pub id: String,
    pub title: String,
    pub summary: String,
    /// Plan fixture id (file `fixtures/plans/<plan>.plan.json`).
    pub plan: String,
    /// How long after the schedule's `first` instant to simulate.
    pub until: String,
    #[serde(default)]
    pub events: Vec<SimEvent>,
    #[serde(default)]
    pub coordinators: BTreeMap<String, Behavior>,
    /// What the simulated carrier reports about each effect it is given (semantics 2). Absent:
    /// it reports nothing, as before delivery states existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<Delivery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<Expect>,
}

/// How the simulated carrier answers an effect (ADR 0019 decision 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    /// It acknowledges the delivery.
    Acknowledged,
    /// It reports a failure; a declared fallback is then acknowledged.
    Failed,
    /// It cannot say whether the delivery arrived.
    Unclear,
    /// It reports a failure, the fallback is acknowledged, and the first delivery is acknowledged
    /// late after all.
    LateAck,
}

/// One thing a simulated party does, `after` the opening of `cycle`. (Unknown fields are refused by
/// the flattened `Act`.)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimEvent {
    pub cycle: u32,
    pub after: String,
    #[serde(flatten)]
    pub act: Act,
    /// Deliver the same entry this many times (duplicates).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub repeat: u32,
}

fn one() -> u32 {
    1
}
fn is_one(v: &u32) -> bool {
    *v == 1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Act {
    /// The principal answers this cycle's challenge on a channel.
    Confirm {
        channel: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// Someone re-submits the principal's valid response (or duress reply) from an earlier cycle.
    Replay {
        channel: String,
        of_cycle: u32,
        #[serde(default, skip_serializing_if = "is_false")]
        duress: bool,
    },
    /// A mail scanner or preview bot fetches the challenge link.
    LinkFetch { channel: String },
    /// Routine activity: a commit, a scheduled post, a hashtag, a chain transaction.
    Activity { source: String },
    /// A channel monitor reports health for [after, after + span). It is received once it can be
    /// true, or later: `received` after the cycle opened. An earlier time is refused, not moved.
    Health {
        channel: String,
        span: String,
        status: HealthStatus,
        #[serde(default = "yes")]
        complete: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        received: Option<String>,
    },
    /// A friend attests for this cycle's escalation.
    Attest {
        friend: String,
        observation: Observation,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// The principal's signed stand-down, for this cycle or (`of_cycle`) one that has not opened yet.
    Cancel {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of_cycle: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// The principal's signed SOS for this cycle.
    Sos {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// The principal sends the reply agreed for duress to this cycle's challenge (semantics 2).
    Duress {
        channel: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// A verifier's key is revoked, signed by that key or (`by: principal`) by the principal.
    Revoke {
        verifier: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// The revocation feed reports for [after, after + span), received once it can be true or
    /// later, like a channel report, signed by the plan's first coordinator.
    RevocationStatus {
        span: String,
        #[serde(default = "yes")]
        complete: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        received: Option<String>,
        /// The coordinator who signs it (default: the plan's first).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        issuer: Option<String>,
    },
    /// A listed friend attests contact for a corroborated stand-down of this cycle.
    Corroborate {
        friend: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// Garbage on an input channel.
    Malformed { reason: String },
}

fn yes() -> bool {
    true
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// How a simulated coordinator node behaves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Behavior {
    /// Delay before it acknowledges a round (default 1h).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<String>,
    /// Rounds it cannot be reached in (network partition).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offline_rounds: Vec<u32>,
    /// Rounds in which it acknowledges an evidence position other than the announced one (a
    /// divided view): one fewer, or one more when the round announces 0, since no view holds fewer
    /// entries than none (I0493).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stale_rounds: Vec<u32>,
    /// Rounds in which it votes hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hold_rounds: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub state: String,
    /// Results of the cycles in order (`confirmed`, `missed`, `cancelled`, `paused`, `effected`, `pending`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycles: Vec<String>,
    /// Intent kinds and their exact counts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub intents: BTreeMap<String, usize>,
    /// Rules that must appear in the trace.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    /// Rules that must not appear.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub absent_rules: Vec<String>,
    /// The state of the duress reply's track (semantics 2), when the run opens one; the plan's
    /// own `state` is then what the principal sees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duress: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimResult {
    pub scenario: String,
    pub log: Vec<LogEntry>,
    pub trace: Trace,
    /// How the run ended, in one word for a reader: see [`ending`].
    pub ending: String,
    /// Scenario events never materialized (their cycle or request never happened), with reasons.
    pub unmaterialized: Vec<String>,
    /// Expectation failures; empty when the scenario has no expectation or meets it.
    pub failures: Vec<String>,
}

/// Whether all this plan can do is tell people something: a safety notice hands nothing over.
pub fn only_warns(plan: &Plan) -> bool {
    plan.nodes.iter().all(|n| match &n.spec {
        NodeSpec::Action { effect, .. } => effect.class() == EffectClass::SafetyNotice,
        _ => true,
    })
}

/// How a run ended, in one word for a reader. It is the state of the plan, with three exceptions:
/// an effect that only warned people is `notified`; a plan that waits for its next cycle is named
/// by the result of the cycle it has just closed (`confirmed`, `cancelled` or `missed`), because
/// something did happen; and before its first cycle it is `scheduled`, because there is no
/// challenge to answer yet. The trace and its digest do not change.
pub fn ending(plan: &Plan, trace: &Trace) -> String {
    // A duress reply's track is what such a run is about; the principal's own view goes on as
    // after a confirmation.
    if let Some(d) = &trace.duress {
        return match d.status.state.as_str() {
            "effected" if only_warns(plan) => "notified".into(),
            s => s.into(),
        };
    }
    let state = trace.status.state.as_str();
    match (state, trace.cycles.last()) {
        ("effected", _) if only_warns(plan) => "notified".into(),
        ("awaiting", None) => "scheduled".into(),
        ("awaiting", Some(cycle)) if cycle.closed_at.is_some() => cycle.result.clone(),
        _ => state.into(),
    }
}

struct Pending {
    at: Instant,
    order: u64,
    ev: Evidence,
}

pub fn parse_scenario(text: &str) -> Result<Scenario, String> {
    let s: Scenario = serde_json::from_str(text).map_err(|e| format!("scenario: {e}"))?;
    if s.schema != SCENARIO_SCHEMA {
        return Err(format!("scenario: expected {SCENARIO_SCHEMA}"));
    }
    parse_span(&s.until).map_err(|e| e.0)?;
    for e in &s.events {
        parse_span(&e.after).map_err(|x| format!("event after: {}", x.0))?;
        if e.repeat == 0 || e.repeat > 5 {
            return Err("repeat is 1..=5".into());
        }
    }
    Ok(s)
}

fn first_of(plan: &Plan) -> Option<Instant> {
    match &plan.schedule()?.spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).ok(),
        _ => None,
    }
}

/// Run a scenario to its `until` and check its expectation.
pub fn run(plan: &Plan, scenario: &Scenario) -> SimResult {
    let until = first_of(plan).unwrap_or(0) + parse_span(&scenario.until).unwrap_or(0);
    run_until(plan, scenario, until)
}

/// Run a scenario up to an absolute virtual instant.
pub fn run_until(plan: &Plan, scenario: &Scenario, until: Instant) -> SimResult {
    let report = validate(plan);
    let digest = report.digest.clone().unwrap_or_default();
    let mut pending: Vec<Pending> = Vec::new();
    let mut done_events: BTreeSet<usize> = BTreeSet::new();
    let mut done_rounds: BTreeSet<(u32, String, u32)> = BTreeSet::new();
    let mut delivered: BTreeSet<String> = BTreeSet::new();
    let mut unmaterialized: BTreeMap<usize, String> = BTreeMap::new();
    let mut log;
    let mut trace;
    let mut iterations = 0;
    loop {
        iterations += 1;
        log = to_log(&mut pending);
        trace = evaluate_with(plan, &report, &log, until);
        if iterations > 400 {
            break;
        }
        if at_window_ends(&trace, &mut pending) {
            continue;
        }
        if let Some(d) = scenario.delivery {
            if deliveries(d, &trace, &mut delivered, &mut pending) {
                continue;
            }
        }
        let opened: BTreeMap<u32, Instant> = trace
            .cycles
            .iter()
            .map(|c| (c.cycle, parse_instant(&c.opened_at).unwrap_or(0)))
            .collect();
        let cycles: BTreeSet<u32> = scenario
            .events
            .iter()
            .enumerate()
            .filter(|(i, e)| !done_events.contains(i) && opened.contains_key(&e.cycle))
            .map(|(_, e)| e.cycle)
            .collect();
        let next_round = trace
            .requests
            .iter()
            .filter_map(|r| match r {
                Request::Round {
                    cycle,
                    action,
                    round,
                    ..
                } if !done_rounds.contains(&(*cycle, action.clone(), *round)) => {
                    Some((*cycle, r.clone()))
                }
                _ => None,
            })
            .min_by_key(|(c, _)| *c);
        let mut progressed = false;
        for c in cycles
            .into_iter()
            .filter(|c| next_round.as_ref().is_none_or(|(rc, _)| c <= rc))
        {
            if progressed {
                break;
            }
            for (i, e) in scenario.events.iter().enumerate() {
                if e.cycle != c || done_events.contains(&i) {
                    continue;
                }
                match materialize(plan, &digest, &trace, opened[&c], e) {
                    Ok(evs) => {
                        done_events.insert(i);
                        unmaterialized.remove(&i);
                        progressed = true;
                        for (at, ev) in evs {
                            for rep in 0..e.repeat {
                                pending.push(Pending {
                                    at,
                                    order: (i as u64) * 8 + rep as u64,
                                    ev: ev.clone(),
                                });
                            }
                        }
                    }
                    // Waits for a request the runtime has not published yet.
                    Err(Missing::Request(why)) => {
                        unmaterialized.insert(i, why);
                    }
                    Err(Missing::Invalid(why)) => {
                        done_events.insert(i);
                        unmaterialized.insert(i, why);
                    }
                }
            }
        }
        if progressed {
            continue;
        }
        match next_round {
            Some((
                _,
                Request::Round {
                    cycle,
                    action,
                    round,
                    evidence_position,
                    opened_at,
                    deadline,
                },
            )) => {
                done_rounds.insert((cycle, action.clone(), round));
                let opened_at = parse_instant(&opened_at).unwrap_or(0);
                let coordinators = match plan.node(&action).map(|n| &n.spec) {
                    Some(NodeSpec::Action { coordination, .. }) => {
                        coordination.coordinators.clone()
                    }
                    _ => vec![],
                };
                for (j, c) in coordinators.iter().enumerate() {
                    let b = scenario.coordinators.get(c).cloned().unwrap_or_default();
                    if b.offline_rounds.contains(&round) {
                        continue;
                    }
                    let delay = b
                        .delay
                        .as_deref()
                        .and_then(|d| parse_span(d).ok())
                        .unwrap_or(3600);
                    let pos = if b.stale_rounds.contains(&round) {
                        // A divided view never agrees by accident: one fewer, or one more where
                        // the round announces 0 and there is nothing fewer (I0493).
                        evidence_position
                            .checked_sub(1)
                            .unwrap_or(evidence_position + 1)
                    } else {
                        evidence_position
                    };
                    let vote = if b.hold_rounds.contains(&round) {
                        Vote::Hold
                    } else {
                        Vote::Proceed
                    };
                    let st = ack_statement(&digest, cycle, &action, round, pos, &deadline, c, vote);
                    let signature = sign_statement(&test_signing_key(c), &st);
                    pending.push(Pending {
                        at: opened_at + delay,
                        order: 1_000_000 + (cycle as u64) * 1000 + (round as u64) * 32 + j as u64,
                        ev: Evidence::Ack {
                            coordinator: c.clone(),
                            cycle,
                            action: action.clone(),
                            round,
                            evidence_position: pos,
                            deadline: deadline.clone(),
                            vote,
                            signature,
                        },
                    });
                }
            }
            _ => break,
        }
    }
    for (i, e) in scenario.events.iter().enumerate() {
        if !done_events.contains(&i) && !unmaterialized.contains_key(&i) {
            unmaterialized.insert(
                i,
                format!("cycle {} never opened before the simulation ended", e.cycle),
            );
        }
    }
    let unmaterialized: Vec<String> = unmaterialized
        .into_iter()
        .map(|(i, w)| format!("event {i}: {w}"))
        .collect();
    let failures = scenario
        .expect
        .as_ref()
        .map(|x| check(x, &trace))
        .unwrap_or_default();
    SimResult {
        scenario: scenario.id.clone(),
        log,
        ending: ending(plan, &trace),
        trace,
        unmaterialized,
        failures,
    }
}

/// A monitor reports when a window it watches over ends, so a window shorter than a report's span
/// (a person edited the plan) still gets a true one: the report is split there, each part received
/// when its own time is over. True when one was split.
fn at_window_ends(trace: &Trace, pending: &mut Vec<Pending>) -> bool {
    let ends: BTreeSet<Instant> = trace
        .cycles
        .iter()
        .flat_map(|c| &c.deadlines)
        .filter(|(name, _)| name.ends_with(".window_end"))
        .filter_map(|(_, end)| parse_instant(end).ok())
        .collect();
    let mut parts = Vec::new();
    for p in pending.iter_mut() {
        let Evidence::ChannelHealth {
            from,
            to,
            status: HealthStatus::Healthy,
            complete: true,
            ..
        } = &mut p.ev
        else {
            continue;
        };
        let start = parse_instant(from).expect("written by the simulator");
        // A report that is late on purpose stays late.
        if parse_instant(to).ok() != Some(p.at) {
            continue;
        }
        let Some(&end) = ends.range(start + 1..p.at).next() else {
            continue;
        };
        let whole = std::mem::replace(to, format_instant(end));
        let mut rest = p.ev.clone();
        if let Evidence::ChannelHealth { from, to, .. } = &mut rest {
            *from = format_instant(end);
            *to = whole;
        }
        parts.push(Pending {
            at: p.at,
            order: p.order,
            ev: rest,
        });
        p.at = end;
    }
    let split = !parts.is_empty();
    pending.append(&mut parts);
    split
}

/// What the simulated carrier reports about every effect the trace gives that it has not answered
/// yet. True when it said something.
fn deliveries(
    d: Delivery,
    trace: &Trace,
    delivered: &mut BTreeSet<String>,
    pending: &mut Vec<Pending>,
) -> bool {
    let mut said = false;
    for (j, i) in trace.intents.iter().enumerate() {
        // A challenge is the principal's own: the carrier reports on everything else, the
        // friends' escalation notices included (they bar a publication when undelivered).
        if i.kind == "simulated_challenge" || !delivered.insert(i.effect_id.clone()) {
            continue;
        }
        let at = parse_instant(&i.at).expect("the trace's own time");
        let report = |state, after: i64| Pending {
            at: at + after,
            order: 2_000_000 + j as u64,
            ev: Evidence::Delivery {
                effect: i.effect_id.clone(),
                state,
            },
        };
        let fallback = i.kind == "simulated_fallback";
        let notice = i.kind == "simulated_escalation_notice";
        match d {
            _ if fallback => pending.push(report(DeliveryState::Acknowledged, 600)),
            Delivery::LateAck if notice => pending.push(report(DeliveryState::Failed, 600)),
            Delivery::Acknowledged => pending.push(report(DeliveryState::Acknowledged, 600)),
            Delivery::Failed => pending.push(report(DeliveryState::Failed, 600)),
            Delivery::Unclear => pending.push(report(DeliveryState::Unclear, 600)),
            Delivery::LateAck => {
                pending.push(report(DeliveryState::Failed, 600));
                pending.push(report(DeliveryState::Acknowledged, 3 * 3600));
            }
        }
        said = true;
    }
    said
}

fn to_log(pending: &mut [Pending]) -> Vec<LogEntry> {
    pending.sort_by(|a, b| a.at.cmp(&b.at).then(a.order.cmp(&b.order)));
    pending
        .iter()
        .enumerate()
        .map(|(i, p)| LogEntry {
            seq: i as u64,
            at: format_instant(p.at),
            source: "simulator".into(),
            evidence: p.ev.clone(),
        })
        .collect()
}

enum Missing {
    Request(String),
    Invalid(String),
}

impl From<String> for Missing {
    fn from(s: String) -> Self {
        Missing::Invalid(s)
    }
}

fn materialize(
    plan: &Plan,
    digest: &str,
    trace: &Trace,
    open: Instant,
    e: &SimEvent,
) -> Result<Vec<(Instant, Evidence)>, Missing> {
    let at = open + parse_span(&e.after).map_err(|x| x.0)?;
    let challenge = |cycle: u32| {
        trace.requests.iter().find_map(|r| match r {
            Request::Challenge {
                cycle: c,
                nonce,
                purpose,
                channels,
                expires_at,
                ..
            } if *c == cycle => Some((
                nonce.clone(),
                purpose.clone(),
                channels.clone(),
                expires_at.clone(),
            )),
            _ => None,
        })
    };
    let principal = plan.principal.verifier.clone();
    let response = |cycle: u32,
                    channel: &str,
                    tamper: Option<&str>,
                    duress: bool|
     -> Result<Evidence, Missing> {
        let (mut nonce, mut purpose, _, mut expires_at) = challenge(cycle)
            .ok_or_else(|| Missing::Request(format!("no challenge was issued in cycle {cycle}")))?;
        let mut stmt_digest = digest.to_string();
        // The principal answers, or the response key the channel names (ADR 0020).
        let chan = plan.channel(channel);
        let answering = plan.answering(channel).to_string();
        let mut signer = answering.clone();
        let mut ev_cycle = cycle;
        match tamper {
            None => {}
            Some("wrong_nonce") => nonce = "00000000000000000000000000000000".into(),
            Some("wrong_purpose") => purpose = "marketing".into(),
            Some("wrong_expiry") => expires_at = "2099-01-01T00:00:00Z".into(),
            Some("wrong_digest") => stmt_digest = sha256_tagged(b"another plan revision"),
            Some("wrong_key")
                if chan
                    .map(|c| c.proof)
                    .is_none_or(|p| p == ResponseProof::Code) =>
            {
                return Err(Missing::Invalid(format!(
                    "tamper wrong_key needs a channel answered with a key; {channel} carries a code"
                )));
            }
            Some("wrong_key") => signer = "key.attacker".into(),
            Some("wrong_cycle") => ev_cycle = cycle + 1,
            Some("bad_proof") => {}
            Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
        }
        let statement = if duress {
            duress_statement
        } else {
            response_statement
        };
        let st = statement(
            &plan.id,
            &stmt_digest,
            ev_cycle,
            &purpose,
            &nonce,
            channel,
            &answering,
            &expires_at,
        );
        let proof = match chan.map(|c| (c, c.proof)) {
            Some((_, ResponseProof::Code)) => response_code(&st),
            Some((
                c,
                ResponseProof::Webauthn | ResponseProof::Eip191 | ResponseProof::GitCommit,
            )) => {
                // The key of the answering verifier's algorithm, held by the signer: the person's
                // passkey, wallet or git, or an attacker's of the same kind.
                let algorithm = plan
                    .verifier(&answering)
                    .map_or("", |v| v.algorithm.as_str());
                proofs::sign_test(algorithm, &signer, c, &st).unwrap_or_default()
            }
            _ => sign_statement(&test_signing_key(&signer), &st),
        };
        let proof = if tamper == Some("bad_proof") {
            "0".repeat(proof.len())
        } else {
            proof
        };
        Ok(Evidence::Response {
            channel: channel.into(),
            cycle: ev_cycle,
            nonce,
            purpose,
            verifier: answering,
            expires_at,
            proof,
        })
    };
    let ev = match &e.act {
        Act::Confirm { channel, tamper } => response(e.cycle, channel, tamper.as_deref(), false)?,
        Act::Duress { channel, tamper } => response(e.cycle, channel, tamper.as_deref(), true)?,
        Act::Replay {
            channel,
            of_cycle,
            duress,
        } => response(*of_cycle, channel, None, *duress)?,
        Act::Revoke {
            verifier,
            by,
            tamper,
        } => {
            // `stale`: signed two days before it is sent, and held back.
            let mut issued = at;
            let signer = match (by.as_deref(), tamper.as_deref()) {
                (_, Some("wrong_key")) => "key.attacker".to_string(),
                (by, Some("stale")) => {
                    issued = at - 2 * 86_400;
                    by.map_or(verifier.clone(), |b| {
                        if b == "principal" {
                            principal.clone()
                        } else {
                            b.to_string()
                        }
                    })
                }
                (_, Some(t)) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
                (Some("principal"), None) => principal.clone(),
                (Some(other), None) => other.to_string(),
                (None, None) => verifier.clone(),
            };
            let issued_at = format_instant(issued);
            let st = revoke_statement(&plan.id, verifier, &issued_at);
            Evidence::Revocation {
                verifier: verifier.clone(),
                issued_at,
                signature: sign_statement(&test_signing_key(&signer), &st),
            }
        }
        Act::RevocationStatus {
            span,
            complete,
            received,
            issuer,
        } => {
            let to = at + parse_span(span).map_err(|x| x.0)?;
            let said = match received {
                Some(after) => open + parse_span(after).map_err(|x| x.0)?,
                None => to,
            };
            if said < to && *complete {
                return Err(Missing::Invalid(format!(
                    "complete revocation data cannot be received at {}: it is true only from {} on",
                    format_instant(said),
                    format_instant(to)
                )));
            }
            let issuer = match issuer {
                Some(i) => i.clone(),
                None => plan
                    .verifiers
                    .iter()
                    .find(|v| v.role == Role::Coordinator)
                    .map(|v| v.id.clone())
                    .ok_or_else(|| {
                        Missing::Invalid("no coordinator serves revocation data".into())
                    })?,
            };
            let (from, to) = (format_instant(at), format_instant(to));
            let st = revocation_status_statement(&plan.id, &issuer, &from, &to, *complete);
            return Ok(vec![(
                said,
                Evidence::RevocationStatus {
                    signature: sign_statement(&test_signing_key(&issuer), &st),
                    issuer,
                    from,
                    to,
                    complete: *complete,
                },
            )]);
        }
        Act::Corroborate { friend, tamper } => {
            let (action, nonce, expires_at) = trace
                .requests
                .iter()
                .find_map(|r| match r {
                    Request::Corroboration {
                        cycle,
                        action,
                        nonce,
                        expires_at,
                        ..
                    } if *cycle == e.cycle => {
                        Some((action.clone(), nonce.clone(), expires_at.clone()))
                    }
                    _ => None,
                })
                .ok_or_else(|| {
                    Missing::Request(format!(
                        "no corroboration was requested in cycle {}",
                        e.cycle
                    ))
                })?;
            let (mut n, mut signer) = (nonce, friend.clone());
            match tamper.as_deref() {
                None => {}
                Some("wrong_nonce") => n = "00000000000000000000000000000000".into(),
                Some("wrong_key") => signer = "key.attacker".into(),
                Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
            }
            let st =
                corroborate_statement(&plan.id, digest, e.cycle, &action, &n, friend, &expires_at);
            Evidence::Corroboration {
                friend: friend.clone(),
                cycle: e.cycle,
                action,
                nonce: n,
                expires_at,
                signature: sign_statement(&test_signing_key(&signer), &st),
            }
        }
        Act::LinkFetch { channel } => Evidence::LinkFetch {
            channel: channel.clone(),
        },
        Act::Activity { source } => Evidence::Activity {
            source: source.clone(),
        },
        Act::Health {
            channel,
            span,
            status,
            complete,
            received,
        } => {
            let to = at + parse_span(span).map_err(|x| x.0)?;
            let report = Evidence::ChannelHealth {
                channel: channel.clone(),
                from: format_instant(at),
                to: format_instant(to),
                status: *status,
                complete: *complete,
            };
            // A monitor says at once that something is wrong. That all was well it can say only
            // once the span is over; `at_window_ends` splits it where a window needs it earlier.
            let all_well = *status == HealthStatus::Healthy && *complete;
            let known = if all_well { to } else { at };
            let said = match received {
                Some(after) => open + parse_span(after).map_err(|x| x.0)?,
                None => known,
            };
            if said < known {
                return Err(Missing::Invalid(format!(
                    "a report on {channel} cannot be received at {}: it is true only from {} on",
                    format_instant(said),
                    format_instant(known)
                )));
            }
            return Ok(vec![(said, report)]);
        }
        Act::Attest {
            friend,
            observation,
            tamper,
        } => {
            let (nonce, expires_at) = trace
                .requests
                .iter()
                .find_map(|r| match r {
                    Request::Escalation {
                        cycle,
                        nonce,
                        expires_at,
                        ..
                    } if *cycle == e.cycle => Some((nonce.clone(), expires_at.clone())),
                    _ => None,
                })
                .ok_or_else(|| {
                    Missing::Request(format!("no escalation was opened in cycle {}", e.cycle))
                })?;
            let basis =
                sha256_tagged(format!("synthetic basis of observation by {friend}").as_bytes());
            let (mut d, mut n, mut signer, mut exp) =
                (digest.to_string(), nonce, friend.clone(), expires_at);
            match tamper.as_deref() {
                None => {}
                Some("wrong_digest") => d = sha256_tagged(b"another plan revision"),
                Some("wrong_nonce") => n = "00000000000000000000000000000000".into(),
                Some("wrong_key") => signer = "key.attacker".into(),
                Some("wrong_expiry") => exp = "2099-01-01T00:00:00Z".into(),
                Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
            }
            let st = attestation_statement(&d, e.cycle, &n, friend, *observation, &basis, &exp);
            let signature = sign_statement(&test_signing_key(&signer), &st);
            Evidence::Attestation {
                friend: friend.clone(),
                cycle: e.cycle,
                nonce: n,
                observation: *observation,
                basis_digest: basis,
                expires_at: exp,
                signature,
            }
        }
        Act::Cancel { of_cycle, tamper } => {
            let cycle = of_cycle.unwrap_or(e.cycle);
            let signer = if tamper.as_deref() == Some("wrong_key") {
                "key.attacker".to_string()
            } else {
                principal.clone()
            };
            if plan.semantics() == 2 {
                // gf.cancel/v2: the cycle's challenge nonce, and an expiry a day on.
                let (node, purpose) = plan
                    .nodes
                    .iter()
                    .find_map(|n| match &n.spec {
                        NodeSpec::Challenge { purpose, .. } => {
                            Some((n.id.clone(), purpose.clone()))
                        }
                        _ => None,
                    })
                    .ok_or_else(|| Missing::Invalid("the plan issues no challenge".into()))?;
                let nonce = derive_nonce(digest, cycle, &node, &purpose);
                let expires_at = format_instant(at + 86_400);
                let st = cancel_statement_v2(&plan.id, digest, cycle, &nonce, &expires_at);
                Evidence::Cancel {
                    cycle,
                    signature: sign_statement(&test_signing_key(&signer), &st),
                    nonce: Some(nonce),
                    expires_at: Some(expires_at),
                }
            } else {
                let st = cancel_statement(digest, cycle);
                Evidence::Cancel {
                    cycle,
                    signature: sign_statement(&test_signing_key(&signer), &st),
                    nonce: None,
                    expires_at: None,
                }
            }
        }
        Act::Sos { tamper } => {
            let (signer, cycle) = match tamper.as_deref() {
                None => (principal.clone(), e.cycle),
                Some("wrong_key") => ("key.attacker".to_string(), e.cycle),
                Some("wrong_cycle") => (principal.clone(), e.cycle + 1),
                Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
            };
            let st = sos_statement(digest, cycle);
            Evidence::Sos {
                cycle: e.cycle,
                signature: sign_statement(&test_signing_key(&signer), &st),
            }
        }
        Act::Malformed { reason } => Evidence::Malformed {
            reason: reason.clone(),
        },
    };
    Ok(vec![(at, ev)])
}

/// Check a trace against an expectation.
pub fn check(x: &Expect, trace: &Trace) -> Vec<String> {
    let mut f = Vec::new();
    if trace.status.state != x.state {
        f.push(format!(
            "state: expected {}, got {} ({})",
            x.state, trace.status.state, trace.status.reason
        ));
    }
    let track = trace.duress.as_ref().map(|d| d.status.state.as_str());
    if track != x.duress.as_deref() {
        f.push(format!(
            "duress track: expected {:?}, got {:?}",
            x.duress, track
        ));
    }
    if !x.cycles.is_empty() {
        let got: Vec<&str> = trace.cycles.iter().map(|c| c.result.as_str()).collect();
        if got != x.cycles.iter().map(String::as_str).collect::<Vec<_>>() {
            f.push(format!("cycles: expected {:?}, got {:?}", x.cycles, got));
        }
    }
    for (kind, n) in &x.intents {
        let got = trace.intents.iter().filter(|i| &i.kind == kind).count();
        if got != *n {
            f.push(format!("intents {kind}: expected {n}, got {got}"));
        }
    }
    for r in &x.rules {
        if !trace.events.iter().any(|e| &e.rule == r) {
            f.push(format!("rule {r} did not match"));
        }
    }
    for r in &x.absent_rules {
        if trace.events.iter().any(|e| &e.rule == r) {
            f.push(format!("rule {r} matched but must not"));
        }
    }
    f
}

/// Validate and return the report alongside (convenience for callers holding text).
pub fn report(plan: &Plan) -> Report {
    validate(plan)
}
