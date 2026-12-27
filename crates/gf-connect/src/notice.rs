//! A trial of a connector that sends private messages, in the reader's own browser (ADR 0027): the
//! message the connector would send, and whether it arrived whole.
//!
//! The given plan runs to its action over synthetic evidence, and the connector's own `prepare`
//! words the message, so the reader sends to themselves exactly what a host would send. What the
//! trial takes as given, that the plan's conditions came true, is named in every verdict.
//!
//! Pure like the rest: the random part of the plan's id and the time are given.

use crate::registry::{self, Adapter};
use crate::trial::{own_plan, valid, waits, MAX_ANSWER, RANDOM};
use crate::{Binding, ConnectorError, NoSecrets, Order, Outbound};
use gf_engine::sim::{run, Act, Scenario, SimEvent};
use gf_model::evidence::{HealthStatus, Observation};
use gf_model::plan::{Effect, NodeSpec, Plan};
use gf_model::time::Instant;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// How a connector that sends is tried without its provider.
pub struct Notice {
    /// What carries the message: how it is opened, and the words of the page.
    pub carrier: &'static str,
    /// What the plan's host does and a browser cannot, each by its code.
    pub skipped: &'static [&'static str],
}

/// What every trial of a message leaves out.
pub const SKIPPED: &[&str] = &["notice_provider", "notice_recipient", "notice_conditions"];
/// The message came back as the connector worded it.
pub const WHOLE: &str = "trial.notice_whole";
/// It came back cut or changed.
pub const CHANGED: &str = "trial.notice_changed";
/// The text is not this trial's message.
pub const OTHER: &str = "trial.notice_other";
/// How many characters of its beginning tell a damaged message from any other text.
const BEGINNING: usize = 20;
/// How long before now the trial's first cycle began: longer than any plan needs to act.
const DAYS: i64 = 120;
/// How many cycles nobody answers.
const CYCLES: u32 = 3;

fn found(id: &str) -> Option<(Notice, &'static dyn Outbound)> {
    match registry::connector_in(registry::ALL, id) {
        Ok((_, Adapter::Out(outbound))) => Some((outbound.notice()?, outbound)),
        _ => None,
    }
}

/// The trial of a built outbound connector, if it has one.
pub fn of(id: &str) -> Option<Notice> {
    found(id).map(|(notice, _)| notice)
}

/// Everything a plan waits for before it acts: healthy channels, nobody's answer, every friend's
/// word that they could not reach the person, and coordinators who agree. It lasts for several
/// cycles, because a cautious policy acts only after the second one.
fn silence(plan: &Plan) -> Scenario {
    let minutes = waits(plan).unwrap_or_default() / 60;
    let window = format!("{}d{}m", minutes / 1440, minutes % 1440);
    let healthy = plan.channels.iter().map(|c| {
        let act = Act::Health {
            channel: c.id.clone(),
            span: window.clone(),
            status: HealthStatus::Healthy,
            complete: true,
            received: None,
        };
        ("0h", act)
    });
    // The friends answer as soon as the plan asks them, which is when the window ends.
    let attest = |friend| {
        let act = Act::Attest {
            friend,
            observation: Observation::NoContact,
            tamper: None,
        };
        (window.as_str(), act)
    };
    let of_cycle: Vec<_> = healthy.chain(friends(plan).map(attest)).collect();
    let in_cycle = |cycle| {
        of_cycle.iter().map(move |(after, act)| SimEvent {
            cycle,
            after: after.to_string(),
            act: act.clone(),
            repeat: 1,
        })
    };
    let events = (0..CYCLES).flat_map(in_cycle).collect();
    Scenario {
        schema: String::new(),
        id: "trial".into(),
        title: String::new(),
        summary: String::new(),
        plan: plan.id.clone(),
        until: format!("{DAYS}d"),
        events,
        coordinators: BTreeMap::new(),
        expect: None,
    }
}

fn friends(plan: &Plan) -> impl Iterator<Item = String> + '_ {
    plan.nodes.iter().flat_map(|n| match &n.spec {
        NodeSpec::Attestation { friends, .. } => friends.clone(),
        _ => vec![],
    })
}

/// Start a trial: the message `connector` sends once the plan acts, where `message` stands for the
/// notice the plan's author wrote.
pub fn open(
    connector: &str,
    mut plan: Plan,
    message: &str,
    random: &str,
    now: Instant,
) -> Result<Value, ConnectorError> {
    let (notice, outbound) = found(connector).ok_or_else(|| {
        ConnectorError::validation(format!("{connector} sends no message a browser can try"))
    })?;
    for n in &mut plan.nodes {
        if let NodeSpec::Action { effect, .. } = &mut n.spec {
            if let Effect::SimulatedRelease { recipients, .. } = effect {
                *effect = Effect::SimulatedNotify {
                    recipients: std::mem::take(recipients),
                    message: message.into(),
                };
            }
        }
    }
    let plan = own_plan(plan, random, now - DAYS * 86_400)?;
    valid(&plan)?;
    let trace = run(&plan, &silence(&plan)).trace;
    let intent = trace.intents.iter().find(|i| i.kind == "simulated_notify");
    let intent = intent
        .ok_or_else(|| ConnectorError::validation("the plan notifies nobody after a silence"))?;
    let to = |r: &String| (r.clone(), "the reader".to_string());
    let binding = Binding {
        schema: String::new(),
        connector: connector.into(),
        config_version: 0,
        plan_digest: trace.plan_digest.clone(),
        channels: vec![],
        recipients: intent.recipients.iter().map(to).collect(),
        settings: BTreeMap::new(),
    };
    let order = Order {
        binding: &binding,
        plan: &plan,
        trace: &trace,
        intent,
        secrets: &NoSecrets,
    };
    let command = outbound.prepare(&order);
    let command = command.expect("a valid plan's notice fits every connector (tests/sending.rs)");
    let body: Value = serde_json::from_slice(&command.parts[0].request.body).expect("own JSON");
    Ok(
        json!({"skipped": notice.skipped, "subject": body["subject"].as_str().unwrap_or_default(),
              "text": body["text"].as_str().or(body["message"].as_str())}),
    )
}

/// A text as a reader sees it: without the marks of a quoted reply and however its lines are broken.
fn plain(text: &str) -> String {
    let unquoted = |line: &str| line.trim_start_matches(['>', ' ']).to_string();
    let lines: Vec<String> = text.lines().map(unquoted).collect();
    let words: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
    words.join(" ")
}

/// The random part of the trial a text names whole.
fn trial_of(text: &str) -> Option<&str> {
    let (_, rest) = text.split_once("trial-")?;
    let id = rest.get(..RANDOM)?;
    id.bytes().all(|b| b.is_ascii_hexdigit()).then_some(id)
}

/// Judge the text a reader brought back: is it the message `sent`, whole?
pub fn judge(sent: &str, answer: &str) -> Result<Value, ConnectorError> {
    if sent.len().max(answer.len()) > MAX_ANSWER {
        return Err(ConnectorError::validation(format!(
            "the text is larger than {MAX_ANSWER} bytes"
        )));
    }
    let (sent, back) = (plain(sent), plain(answer));
    let own = trial_of(&sent)
        .ok_or_else(|| ConnectorError::validation("the message sent names no trial"))?;
    let beginning: String = sent.chars().take(BEGINNING).collect();
    let another = trial_of(&back).is_some_and(|id| id != own);
    let (outcome, rule) = match back.contains(&sent) {
        true => ("confirmed", WHOLE),
        false if back.contains(&beginning) && !another => ("refused", CHANGED),
        false => ("refused", OTHER),
    };
    Ok(json!({"outcome": outcome, "rule": rule, "skipped": SKIPPED}))
}
