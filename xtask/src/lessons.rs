//! The question a lesson ends with: answers to choose from, each with its reason, and the engine
//! step that decides it. The right answer is never only asserted: the generator finds the named
//! rule in the recorded trace of the named use case, or refuses the lesson.

use gf_engine::eval::Event;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    #[serde(default)]
    pub right: bool,
    pub cs: ChoiceText,
    pub en: ChoiceText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceText {
    pub text: String,
    pub why: String,
}

impl Choice {
    pub fn get(&self, lang: &str) -> &ChoiceText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

/// Where the engine shows the right answer: a use case and the rule id of the deciding step.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub use_case: String,
    pub engine_rule: String,
}

/// The number (from 1) of the step that decides the question: the first one with the proof's rule.
pub fn deciding_step(proof: &Proof, events: &[Event]) -> Option<usize> {
    events
        .iter()
        .position(|e| e.rule == proof.engine_rule)
        .map(|i| i + 1)
}

/// What is wrong with a lesson's question. `events` is the trace of the proof's use case, or
/// nothing when there is no such use case.
pub fn problems(choices: &[Choice], proof: &Proof, events: Option<&[Event]>) -> Vec<String> {
    let mut out = Vec::new();
    if choices.len() < 3 {
        out.push(format!(
            "a question needs at least three answers, it has {}",
            choices.len()
        ));
    }
    let right = choices.iter().filter(|c| c.right).count();
    if right != 1 {
        out.push(format!("exactly one answer is right, {right} are marked"));
    }
    for (i, c) in choices.iter().enumerate() {
        for lang in ["cs", "en"] {
            let t = c.get(lang);
            if t.text.trim().is_empty() || t.why.trim().is_empty() {
                out.push(format!(
                    "answer {} ({lang}) needs its text and its reason",
                    i + 1
                ));
            }
        }
    }
    match events {
        None => out.push(format!("unknown use_case '{}' in proof", proof.use_case)),
        Some(events) if deciding_step(proof, events).is_none() => out.push(format!(
            "the trace of '{}' has no step decided by '{}'",
            proof.use_case, proof.engine_rule
        )),
        Some(_) => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(right: bool, why: &str) -> Choice {
        let text = |t: &str| ChoiceText {
            text: t.into(),
            why: why.into(),
        };
        Choice {
            right,
            cs: text("Ne"),
            en: text("No"),
        }
    }

    fn event(rule: &str) -> Event {
        Event {
            at: "2027-01-04T09:00:00Z".into(),
            cycle: Some(0),
            node: None,
            kind: "outcome".into(),
            rule: rule.into(),
            detail: String::new(),
            evidence: None,
            sealed: false,
        }
    }

    fn trace() -> Vec<Event> {
        vec![event("schedule.due"), event("window.unknown_observation")]
    }

    fn proof(rule: &str) -> Proof {
        Proof {
            use_case: "contact-outage".into(),
            engine_rule: rule.into(),
        }
    }

    #[test]
    fn a_question_the_engine_decides_passes() {
        let choices = [choice(false, "a"), choice(true, "b"), choice(false, "c")];
        let (proof, trace) = (proof("window.unknown_observation"), trace());
        assert_eq!(deciding_step(&proof, &trace), Some(2));
        assert!(problems(&choices, &proof, Some(&trace)).is_empty());
    }

    #[test]
    fn a_question_without_its_proof_is_refused() {
        let choices = [choice(true, "a"), choice(false, "b"), choice(false, "c")];
        let trace = trace();
        let other = problems(&choices, &proof("quorum.met"), Some(&trace));
        assert!(other[0].contains("no step decided by 'quorum.met'"));
        let missing = problems(&choices, &proof("quorum.met"), None);
        assert!(missing[0].contains("unknown use_case 'contact-outage'"));
    }

    #[test]
    fn answers_without_a_reason_or_without_one_right_are_refused() {
        let trace = trace();
        let p = proof("window.unknown_observation");
        let two_right = [choice(true, "a"), choice(true, " ")];
        let found = problems(&two_right, &p, Some(&trace)).join("; ");
        assert!(found.contains("at least three answers, it has 2"));
        assert!(found.contains("exactly one answer is right, 2 are marked"));
        assert!(found.contains("answer 2 (cs) needs its text and its reason"));
        assert!(found.contains("answer 2 (en) needs its text and its reason"));
    }
}
