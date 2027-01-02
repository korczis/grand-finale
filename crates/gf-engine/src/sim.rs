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
use gf_model::validate::validate;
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<Expect>,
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
    /// The principal sends the reply agreed for duress to this cycle's challenge (semantics 2).
    Duress {
        channel: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// Someone re-submits the principal's valid response, or duress reply, from an earlier cycle.
    Replay {
        channel: String,
        of_cycle: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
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
    /// A verifier's key is revoked, signed by that key or by the verifier `by` names.
    Revoke {
        verifier: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tamper: Option<String>,
    },
    /// What a coordinator (`issuer`, every one of the plan by default) says of the revocation data over
    /// [after, after + span). It is received at the end of the span, or `received` after the cycle
    /// opened; complete data is never received before its span is over.
    RevocationStatus {
        span: String,
        #[serde(default = "yes")]
        complete: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        received: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        issuer: Option<String>,
    },
    /// A listed friend corroborates a stand-down of this cycle's action.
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
    /// The states of the duress replies' tracks, in the order the replies came (semantics 2). The
    /// plan's own `state` is then what the principal sees.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub duress: Vec<String>,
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

/// Whether this step hands nothing over: at most it tells people something.
fn warns(n: &Node) -> bool {
    match &n.spec {
        NodeSpec::Action { effect, .. } => effect.class() == EffectClass::SafetyNotice,
        _ => true,
    }
}

/// Whether all this plan can do is tell people something: a safety notice hands nothing over.
pub fn only_warns(plan: &Plan) -> bool {
    plan.nodes.iter().all(warns)
}

/// How a run ended, in one word for a reader. It is the state of the plan, with three exceptions:
/// an effect that only warned people is `notified`; a plan that waits for its next cycle is named
/// by the result of the cycle it has just closed (`confirmed`, `cancelled` or `missed`), because
/// something did happen; and before its first cycle it is `scheduled`, because there is no
/// challenge to answer yet. A run with a duress reply ends as the last reply's track did, since
/// the plan itself goes on as after a confirmation. The trace and its digest do not change.
pub fn ending(plan: &Plan, trace: &Trace) -> String {
    if let Some(track) = trace.duress.last() {
        let node = track.cycle.path.last().and_then(|s| plan.node(&s.node));
        let warned = node.is_some_and(warns);
        return match track.status.state.as_str() {
            "effected" if warned => "notified".into(),
            state => state.into(),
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

/// When the plan's first cycle opens; nothing for a plan without a schedule that can be read.
pub fn first_of(plan: &Plan) -> Option<Instant> {
    plan.nodes.iter().find_map(|n| match &n.spec {
        NodeSpec::Schedule { first, .. } => parse_instant(first).ok(),
        _ => None,
    })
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
    let mut done_rounds: BTreeSet<(u32, String, u32, Option<String>)> = BTreeSet::new();
    let mut unmaterialized: BTreeMap<usize, String> = BTreeMap::new();
    let mut log;
    let mut trace;
    // Each turn plays an event, answers a round or splits a report. There are finitely many of
    // each, so the loop ends on its own and plays the scenario whole.
    loop {
        log = to_log(&mut pending);
        trace = evaluate_with(plan, &report, &log, until);
        if at_window_ends(&trace, &mut pending) {
            continue;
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
                // Help asked for twice in a cycle opens rounds of one number: their ends differ.
                Request::Round {
                    cycle,
                    action,
                    round,
                    opened_at,
                    deadline,
                    sealed,
                    ..
                } if !done_rounds.contains(&(
                    *cycle,
                    action.clone(),
                    *round,
                    sealed.then(|| deadline.clone()),
                )) =>
                {
                    Some((*cycle, parse_instant(opened_at).ok(), r.clone()))
                }
                _ => None,
            })
            // The earliest first: what its people say moves the position every later one announces.
            .min_by_key(|(c, opened, _)| (*c, *opened));
        let due = |c: &u32| next_round.as_ref().is_none_or(|(rc, ..)| c <= rc);
        // The first cycle with anything to play; the trace is read again before the next one. A
        // reply that is late for every question asked so far waits for the rest to be played,
        // which may open the question it answers; only then is it played as a late one.
        let play = |c: u32, turn: Turn| {
            let before = done_events.clone();
            let mut progressed = false;
            for (i, e) in scenario.events.iter().enumerate() {
                // Replies are given one after another: an earlier one may end the cycle, and then
                // the question a later one would answer is never asked.
                let earlier = |(j, x): (usize, &SimEvent)| {
                    x.cycle == c
                        && !before.contains(&j)
                        && matches!(x.act, Act::Confirm { .. } | Act::Duress { .. })
                        && (parse_span(&x.after).ok(), j) < (parse_span(&e.after).ok(), i)
                };
                let waits = match e.act {
                    Act::Attest { .. } | Act::Corroborate { .. } => turn < Turn::Friends,
                    Act::Confirm { .. } | Act::Duress { .. } => {
                        scenario.events.iter().enumerate().any(earlier)
                    }
                    _ => false,
                };
                if e.cycle != c || waits || done_events.contains(&i) {
                    continue;
                }
                match materialize(plan, &digest, &trace, opened[&c], e, turn) {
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
            progressed
        };
        let mut play = play;
        let cycles: Vec<u32> = cycles.into_iter().filter(due).collect();
        // An earlier cycle first, its late replies included: they decide when the next one opens.
        if cycles.iter().any(|c| {
            [Turn::InTime, Turn::Late, Turn::Friends]
                .into_iter()
                .any(|turn| play(*c, turn))
        }) {
            continue;
        }
        match next_round {
            Some((
                _,
                _,
                Request::Round {
                    cycle,
                    action,
                    round,
                    evidence_position,
                    opened_at,
                    deadline,
                    sealed,
                },
            )) => {
                let end = sealed.then(|| deadline.clone());
                done_rounds.insert((cycle, action.clone(), round, end));
                let opened_at = parse_instant(&opened_at).unwrap_or(0);
                let node = plan.node(&action).map(|n| &n.spec);
                let Some(NodeSpec::Action { coordination, .. }) = node else {
                    unreachable!("only an action opens a round")
                };
                for (j, c) in coordination.coordinators.iter().enumerate() {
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

/// What one pass over the events may play. A late reply waits for the health reports that may open
/// another question; the friends answer last, because a late reply can keep them from being asked.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd)]
enum Turn {
    InTime,
    Late,
    Friends,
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
    turn: Turn,
) -> Result<Vec<(Instant, Evidence)>, Missing> {
    let at = open + parse_span(&e.after).map_err(|x| x.0)?;
    // The question open at the time, or the last one before it; the cycle's first for a reply
    // that comes before any.
    let challenge = |cycle: u32, channel: &str| {
        let asked = trace.requests.iter().filter_map(|r| match r {
            Request::Challenge {
                cycle: c,
                nonce,
                purpose,
                channels,
                opened_at,
                expires_at,
                ..
            } if *c == cycle => Some((
                parse_instant(opened_at).expect("written by the engine"),
                nonce.clone(),
                purpose.clone(),
                expires_at.clone(),
                channels.iter().any(|c| c == channel),
            )),
            _ => None,
        });
        // A question never sent to the channel is answered there only when no other was.
        let (here, elsewhere): (Vec<_>, Vec<_>) = asked.partition(|q| q.4);
        let asked = if here.is_empty() { elsewhere } else { here };
        let open = asked.iter().rposition(|q| q.0 <= at).unwrap_or(0);
        asked.into_iter().nth(open)
    };
    let principal = plan.principal.verifier.clone();
    let response = |cycle: u32,
                    channel: &str,
                    tamper: Option<&str>,
                    duress: bool|
     -> Result<Evidence, Missing> {
        let (_, mut nonce, mut purpose, mut expires_at, _) = challenge(cycle, channel)
            .ok_or_else(|| Missing::Request(format!("no challenge was issued in cycle {cycle}")))?;
        if turn == Turn::InTime && parse_instant(&expires_at).is_ok_and(|end| end <= at) {
            return Err(Missing::Request(format!(
                "no question of cycle {cycle} is open at {}",
                format_instant(at)
            )));
        }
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
        let statement = [response_statement, duress_statement][usize::from(duress)];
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
            let (mut signer, mut issued) = (by.as_ref().unwrap_or(verifier).as_str(), at);
            match tamper.as_deref() {
                None => {}
                Some("wrong_key") => signer = "key.attacker",
                // Signed two days before it is sent, and held back.
                Some("stale") => issued = at - 2 * REVOCATION_FRESH,
                Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
            }
            let issued_at = format_instant(issued);
            let st = revoke_statement(&plan.id, verifier, &issued_at);
            Evidence::Revocation {
                verifier: verifier.clone(),
                issued_at,
                signature: sign_statement(&test_signing_key(signer), &st),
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
            // A plan without coordinators has nobody to speak for the data: nobody signs it.
            let all = (plan.verifiers.iter()).filter(|v| v.role == Role::Coordinator);
            let issuers: Vec<String> = match issuer {
                Some(one) => vec![one.clone()],
                None => all.map(|v| v.id.clone()).collect(),
            };
            let (from, to) = (format_instant(at), format_instant(to));
            let report = |issuer: String| {
                let st = revocation_status_statement(&plan.id, &issuer, &from, &to, *complete);
                let signature = sign_statement(&test_signing_key(&issuer), &st);
                Evidence::RevocationStatus {
                    issuer,
                    from: from.clone(),
                    to: to.clone(),
                    complete: *complete,
                    signature,
                }
            };
            return Ok(issuers.into_iter().map(|i| (said, report(i))).collect());
        }
        Act::Corroborate { friend, tamper } => {
            // Help asked for again asks again too: the last request made by then is answered.
            let when = |t: &str| parse_instant(t).expect("written by the engine");
            let asked = trace.requests.iter().rev().find_map(|r| match r {
                Request::Corroboration {
                    cycle,
                    action,
                    nonce,
                    opened_at,
                    expires_at,
                    ..
                } if *cycle == e.cycle && when(opened_at) <= at && at <= when(expires_at) => {
                    Some((action.clone(), nonce.clone(), expires_at.clone()))
                }
                _ => None,
            });
            let (action, mut nonce, expires_at) = asked.ok_or_else(|| {
                Missing::Request(format!(
                    "no corroboration was asked for in cycle {}",
                    e.cycle
                ))
            })?;
            let mut signer = friend.as_str();
            match tamper.as_deref() {
                None => {}
                Some("wrong_nonce") => nonce = "00000000000000000000000000000000".into(),
                Some("wrong_key") => signer = "key.attacker",
                Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
            }
            let st = corroborate_statement(digest, e.cycle, &action, &nonce, friend, &expires_at);
            Evidence::Corroboration {
                friend: friend.clone(),
                cycle: e.cycle,
                action,
                nonce,
                expires_at,
                signature: sign_statement(&test_signing_key(signer), &st),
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
            // A duress reply's track may ask the friends in a cycle that asks them too: the last one
            // asked by then is answered while it is open, or the first.
            let asked: Vec<(Option<Instant>, String, String)> = (trace.requests.iter())
                .filter_map(|r| match r {
                    Request::Escalation {
                        cycle,
                        nonce,
                        opened_at,
                        expires_at,
                        ..
                    } if *cycle == e.cycle => {
                        let when = |t: &str| parse_instant(t).expect("written by the engine");
                        let open = when(opened_at) <= at && at < when(expires_at);
                        let open = open.then(|| when(opened_at));
                        Some((open, nonce.clone(), expires_at.clone()))
                    }
                    _ => None,
                })
                .collect();
            let open = asked.iter().filter(|q| q.0.is_some());
            let (_, nonce, expires_at) = (open.max_by_key(|q| q.0))
                .or(asked.first())
                .cloned()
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
            let signer = match tamper.as_deref() {
                None => principal.clone(),
                Some("wrong_key") => "key.attacker".to_string(),
                Some(t) => return Err(Missing::Invalid(format!("unknown tamper '{t}'"))),
            };
            // Semantics 2 names a challenge of the cycle. Its nonce follows from the plan, so one
            // not issued yet can be named too; the engine refuses it until then.
            let (nonce, expires_at) = if plan.semantics() == 2 {
                let issued = challenge(cycle, "").map(|q| q.1);
                let first = plan.nodes.iter().find_map(|n| match &n.spec {
                    NodeSpec::Challenge { purpose, .. } => {
                        Some(derive_nonce(digest, cycle, &n.id, purpose))
                    }
                    _ => None,
                });
                (issued.or(first), Some(format_instant(at + CANCEL_FRESH)))
            } else {
                (None, None)
            };
            let mut ev = Evidence::Cancel {
                cycle,
                nonce,
                expires_at,
                signature: String::new(),
            };
            let (_, st) = (ev.statement(plan, digest))
                .ok_or_else(|| Missing::Invalid("the plan issues no challenge".into()))?;
            if let Evidence::Cancel { signature, .. } = &mut ev {
                *signature = sign_statement(&test_signing_key(&signer), &st);
            }
            ev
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
    let tracks: Vec<&str> = (trace.duress.iter())
        .map(|d| d.status.state.as_str())
        .collect();
    if tracks != x.duress {
        f.push(format!(
            "duress tracks: expected {:?}, got {tracks:?}",
            x.duress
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
