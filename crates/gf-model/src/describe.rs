//! A plan in plain sentences, `grand-finale.plan-in-words/v1`: when the challenge comes, what
//! counts as an answer, who can step in, what an outage does and what may be handed over. Every
//! sentence is composed from the typed plan and its edges, never from a template's text, so it
//! follows an edit and cannot promise what the plan does not say. The browser and the command line
//! call the same function with the same words.

use crate::graph::count;
use crate::plan::{
    Access, CycleResult, Effect, Node, NodeSpec, NoticeReason, Plan, ResponseProof, StandDown,
};
use crate::soonest::Soonest;
use crate::time::{format_instant, format_span, parse_instant, parse_span, HEALTH_SETTLE};
use crate::validate::Report;
use serde_json::{json, Value};

pub const SCHEMA: &str = "grand-finale.plan-in-words/v1";

/// The questions the description answers, in reading order; each has its heading `say_<id>_h`.
pub const SECTIONS: [&str; 5] = ["when", "answer", "people", "outage", "effect"];

struct Say<'a, F: Fn(&str) -> String> {
    plan: &'a Plan,
    ui: &'a F,
    /// Whether the plan can reach any effect at all.
    acts: bool,
    /// The least time to each effect, as the validator's report gives it.
    soonest: &'a [Soonest],
    /// One list of sentences per section, each with the step it is about ("" for the whole plan)
    /// and, where it speaks of a route, the steps and outcomes of that route.
    out: [Vec<Value>; SECTIONS.len()],
}

/// `report` is the validator's report of the same plan; `ui` gives the site's word for a key.
pub fn describe(plan: &Plan, report: &Report, ui: &impl Fn(&str) -> String) -> Value {
    let reached = |n: &&Node| !report.inferred.unreachable.contains(&n.id);
    let mut s = Say {
        plan,
        ui,
        acts: plan
            .nodes
            .iter()
            .filter(reached)
            .any(|n| matches!(n.spec, NodeSpec::Action { .. })),
        soonest: &report.inferred.soonest,
        out: Default::default(),
    };
    // The order a cycle takes them; a cyclic plan has none, so the plan's own order stands in.
    let order: Vec<&Node> = match report.inferred.order.len() == plan.nodes.len() {
        true => report
            .inferred
            .order
            .iter()
            .filter_map(|id| plan.node(id))
            .collect(),
        false => plan.nodes.iter().collect(),
    };
    for n in order.into_iter().filter(reached) {
        s.node(n);
    }
    if s.acts {
        // Under semantics 2 a code that comes late stops nothing: it proves nobody.
        let late = ["say_late", "say_late_signed"][usize::from(plan.semantics() > 1)];
        s.line("answer", "", late, &[]);
        s.line("effect", "", "say_simulated", &[]);
    } else {
        s.line("effect", "", "say_no_effect", &[]);
    }
    // Only a plan the validator accepts is known to keep the unknown away from every effect.
    if report.ok {
        s.line("outage", "", "say_unknown_stops", &[]);
    }
    let sections: Vec<Value> = SECTIONS
        .iter()
        .zip(&s.out)
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(id, lines)| json!({"id": id, "title": ui(&format!("say_{id}_h")), "lines": lines}))
        .collect();
    json!({
        "schema": SCHEMA,
        "plan": report.digest,
        "valid": report.ok,
        "note": if report.ok { String::new() } else { ui("say_invalid") },
        "sections": sections,
    })
}

impl<F: Fn(&str) -> String> Say<'_, F> {
    fn line(&mut self, section: &str, node: &str, key: &str, vals: &[(&str, String)]) {
        let text = vals.iter().fold((self.ui)(key), |t, (k, v)| {
            t.replace(&format!("{{{k}}}"), v)
        });
        let at = SECTIONS
            .iter()
            .position(|s| *s == section)
            .expect("a listed section");
        self.out[at].push(json!({"node": node, "text": text}));
    }

    fn node(&mut self, n: &Node) {
        let id = n.id.as_str();
        match &n.spec {
            NodeSpec::Schedule { every, first } => {
                let vals = [("every", self.span(every)), ("first", self.date(first))];
                self.line("when", id, "say_schedule", &vals);
            }
            NodeSpec::Challenge { channels, .. } => {
                let vals = [("ways", self.ways(channels, None))];
                self.line("when", id, "say_challenge", &vals);
                for (proof, key) in [
                    (ResponseProof::Code, "say_proof_code"),
                    (ResponseProof::Signature, "say_proof_signature"),
                    (ResponseProof::Webauthn, "say_proof_webauthn"),
                    (ResponseProof::Eip191, "say_proof_eip191"),
                    (ResponseProof::GitCommit, "say_proof_git_commit"),
                ] {
                    let ways = self.ways(channels, Some(proof));
                    if !ways.is_empty() {
                        self.line("answer", id, key, &[("ways", ways)]);
                    }
                }
                self.line("answer", id, "say_not_an_answer", &[]);
            }
            NodeSpec::Window {
                challenge,
                duration,
                required_confirmations,
                min_healthy_channels,
                ..
            } => {
                let time = ("duration", self.span(duration));
                let many = i64::from(*required_confirmations);
                let vals = [
                    time.clone(),
                    ("n", count(many, &(self.ui)("unit_way"))),
                    ("then", self.then(id, "confirmed")),
                ];
                let key = ["say_window_more", "say_window"][usize::from(many == 1)];
                self.line("answer", id, key, &vals);
                let then = self.then(id, "elapsed");
                self.line("people", id, "say_elapsed", &[time, ("then", then)]);
                if self.plan.edge(id, "duress").is_some() {
                    let then = self.then(id, "duress");
                    self.line("people", id, "say_duress", &[("then", then)]);
                }
                if self.plan.edge(id, "sos").is_some() {
                    let then = self.then(id, "sos");
                    self.line("people", id, "say_sos", &[("then", then)]);
                }
                let all = match self.plan.node(challenge).map(|c| &c.spec) {
                    Some(NodeSpec::Challenge { channels, .. }) => channels.len(),
                    _ => 0,
                };
                let vals = [
                    ("k", min_healthy_channels.to_string()),
                    ("n", all.to_string()),
                    ("then", self.then(id, "unknown")),
                ];
                let key = ["say_healthy", "say_healthy_one"][usize::from(all == 1)];
                self.line("outage", id, key, &vals);
                let wait = self.span(&format_span(HEALTH_SETTLE));
                self.line("outage", id, "say_settle", &[("wait", wait)]);
            }
            NodeSpec::Branch { routes, .. } => {
                let mut thens: Vec<String> = Vec::new();
                for r in routes {
                    let t = self.then(id, r);
                    if !thens.contains(&t) {
                        thens.push(t);
                    }
                }
                let key = ["say_rule", "say_rule_one"][usize::from(thens.len() == 1)];
                self.line("people", id, key, &[("thens", thens.join("; "))]);
            }
            NodeSpec::Attestation {
                friends,
                duration,
                grace,
                min_grace,
                max_grace,
                contact_threshold,
            } => {
                // A rule replaces the default time within its bounds, so the bounds are what holds.
                let key = ["say_friends", "say_friends_rule"][usize::from(grace.is_some())];
                let vals = [
                    ("names", self.people(friends)),
                    ("duration", self.span(duration)),
                    ("min", self.span(min_grace)),
                    ("max", self.span(max_grace)),
                ];
                self.line("people", id, key, &vals);
                let one = usize::from(*contact_threshold == 1);
                let vals = [
                    ("n", contact_threshold.to_string()),
                    ("then", self.then(id, "contact")),
                ];
                self.line("people", id, ["say_contacts", "say_contact"][one], &vals);
                // A quorum step says itself what the other signatures do.
                let next = self.plan.edge(id, "collected").map(|e| e.to.as_str());
                let counted = next
                    .and_then(|to| self.plan.node(to))
                    .is_some_and(|x| matches!(x.spec, NodeSpec::Quorum { .. }));
                if !counted {
                    let then = self.then(id, "collected");
                    self.line("people", id, "say_collected", &[("then", then)]);
                }
            }
            NodeSpec::Quorum {
                attestation,
                threshold,
                raise,
            } => {
                let all = match self.plan.node(attestation).map(|a| &a.spec) {
                    Some(NodeSpec::Attestation { friends, .. }) => friends.len(),
                    _ => 0,
                };
                let vals = [
                    ("k", threshold.to_string()),
                    ("n", all.to_string()),
                    ("met", self.then(id, "met")),
                    ("unmet", self.then(id, "unmet")),
                ];
                self.line("people", id, "say_quorum", &vals);
                if raise.is_some() {
                    self.line("people", id, "say_quorum_rule", &[]);
                }
            }
            NodeSpec::Action {
                effect,
                coordination: c,
                hold,
                stand_down,
            } => {
                let vals = [
                    ("k", c.threshold.to_string()),
                    ("n", c.coordinators.len().to_string()),
                    ("window", self.span(&c.ack_window)),
                    ("rounds", c.rounds.to_string()),
                ];
                self.effect(id, effect);
                self.line("effect", id, "say_nodes", &vals);
                let hold_for = ("hold", self.span(hold));
                if let Some(StandDown::Corroborated { friends, threshold }) = stand_down {
                    let vals = [
                        hold_for,
                        ("k", threshold.to_string()),
                        ("names", self.people(friends)),
                    ];
                    self.line("effect", id, "say_hold_corroborated", &vals);
                } else {
                    let none = parse_span(hold) == Ok(0);
                    let key = ["say_hold", "say_no_hold"][usize::from(none)];
                    self.line("effect", id, key, &[hold_for]);
                }
                self.bound(id);
            }
            // Where a cycle ends is said by the step that leads there.
            NodeSpec::Pause { .. } | NodeSpec::Complete { .. } => {}
        }
    }

    /// The least time to the effect and what it is made of; an effect that can follow a call for
    /// help at once has no such time.
    fn bound(&mut self, id: &str) {
        let none = format_span(0);
        let Some(s) = self
            .soonest
            .iter()
            .find(|s| s.action == id && s.at_least != none)
        else {
            return;
        };
        let parts: Vec<String> = s
            .route
            .iter()
            .filter(|leg| leg.at_least != none)
            .map(|leg| {
                let key = match self.plan.node(&leg.node).map(|n| &n.spec) {
                    Some(NodeSpec::Window { .. }) => "say_part_window",
                    Some(NodeSpec::Attestation { .. }) => "say_part_people",
                    _ => "say_part_hold",
                };
                (self.ui)(key).replace("{time}", &self.span(&leg.at_least))
            })
            .collect();
        let vals = [
            ("time", self.span(&s.at_least)),
            ("parts", parts.join(", ")),
        ];
        let path: Vec<Value> = s
            .route
            .iter()
            .map(|leg| json!({"node": leg.node, "outcome": leg.on}))
            .collect();
        self.line("effect", id, "say_soonest", &vals);
        let at = SECTIONS.iter().position(|s| *s == "effect");
        let lines = &mut self.out[at.expect("a listed section")];
        lines.last_mut().expect("the line just said")["path"] = json!(path);
    }

    /// Who gets what. Every field has its sentence, so a new effect does not compile without one.
    fn effect(&mut self, id: &str, effect: &Effect) {
        let (document, to): (&str, &[String]) = match effect {
            // A delegation or state change is said of its resource, by the plan's id for it.
            Effect::GrantAccess { resource, .. }
            | Effect::TransferOwnership { resource, .. }
            | Effect::ChangeState { resource, .. } => (resource, effect.recipients()),
            Effect::SimulatedRelease {
                document,
                recipients,
            } => (document, recipients),
            Effect::SimulatedPublish { document } => (document, &[]),
            Effect::SimulatedNotify { recipients, .. }
            | Effect::SafetyNotice { recipients, .. } => ("", recipients),
        };
        // A resource is no document of the plan, even under the same id.
        let named = effect.resource().is_none();
        let label = self
            .plan
            .documents
            .iter()
            .find(|x| named && x.id == document);
        let vals = [
            (
                "document",
                self.quoted(label.map_or(document, |x| &x.label)),
            ),
            ("names", self.recipients(to)),
            ("purpose", self.quoted(effect.purpose().unwrap_or_default())),
        ];
        // Reading, changing and running a resource are three different things to hand over.
        let level = match effect {
            Effect::GrantAccess { access, .. } => match access {
                Access::Read => "_read",
                Access::Write => "_write",
                Access::Admin => "_admin",
            },
            _ => "",
        };
        let key = format!("say_{}{level}", effect_word(effect));
        self.line("effect", id, &key, &vals);
    }

    /// What follows when `node` ends with `outcome`. An outcome with no connection pauses the plan,
    /// exactly as the runtime routes it.
    fn then(&self, node: &str, outcome: &str) -> String {
        let to = self
            .plan
            .edge(node, outcome)
            .and_then(|e| self.plan.node(&e.to));
        let key = match to.map(|n| &n.spec) {
            Some(NodeSpec::Action { effect, .. }) => {
                return (self.ui)(&format!("say_then_{}", effect_word(effect)))
            }
            Some(NodeSpec::Complete { result }) => match result {
                // "With no handover" means something only in a plan that could hand something over.
                CycleResult::Confirmed if self.acts => "say_then_confirmed",
                CycleResult::Confirmed => "say_then_closed",
                CycleResult::Missed => "say_then_missed",
            },
            Some(NodeSpec::Challenge { .. }) => "say_then_challenge",
            Some(NodeSpec::Window { .. }) => "say_then_window",
            Some(NodeSpec::Branch { .. }) => "say_then_branch",
            Some(NodeSpec::Attestation { .. }) => "say_then_attestation",
            Some(NodeSpec::Quorum { .. }) => "say_then_quorum",
            Some(NodeSpec::Pause { .. } | NodeSpec::Schedule { .. }) | None => "say_then_pause",
        };
        (self.ui)(key)
    }

    /// The ways a challenge takes, each named once by its kind, all of them or one proof's only.
    fn ways(&self, channels: &[String], proof: Option<ResponseProof>) -> String {
        let mut out: Vec<String> = Vec::new();
        for c in channels.iter().filter_map(|id| self.plan.channel(id)) {
            let kind = json!(c.kind);
            let way = (self.ui)(&format!("way_{}", kind.as_str().unwrap_or_default()));
            if proof.is_none_or(|p| p == c.proof) && !out.contains(&way) {
                out.push(way);
            }
        }
        out.join(", ")
    }

    fn people(&self, ids: &[String]) -> String {
        let name = |id: &String| {
            let label = self.plan.verifier(id).map_or(id.as_str(), |v| &v.label);
            plain(label).to_string()
        };
        ids.iter().map(name).collect::<Vec<_>>().join(", ")
    }

    fn recipients(&self, ids: &[String]) -> String {
        let name = |id: &String| {
            let of = self.plan.recipients.iter().find(|r| r.id == *id);
            self.quoted(of.map_or(id.as_str(), |r| &r.label))
        };
        ids.iter().map(name).collect::<Vec<_>>().join(", ")
    }

    /// The principal's own words, marked as such in the language's quotation marks.
    fn quoted(&self, label: &str) -> String {
        (self.ui)("say_quote").replace("{text}", plain(label))
    }

    fn span(&self, s: &str) -> String {
        match parse_span(s) {
            Ok(x) if x % 86_400 == 0 && x > 0 => count(x / 86_400, &(self.ui)("say_day")),
            Ok(x) if x % 3_600 == 0 && x > 0 => count(x / 3_600, &(self.ui)("say_hour")),
            Ok(x) => count(x / 60, &(self.ui)("say_minute")),
            Err(_) => s.to_string(),
        }
    }

    /// An instant as a reader writes it; one the engine cannot read stays as it is.
    fn date(&self, s: &str) -> String {
        let Ok(t) = parse_instant(s) else {
            return s.to_string();
        };
        let iso = format_instant(t);
        let number = |r: std::ops::Range<usize>| iso[r].trim_start_matches('0').to_string();
        (self.ui)("say_date")
            .replace("{date}", &iso[..10])
            .replace("{y}", &iso[..4])
            .replace("{m}", &number(5..7))
            .replace("{d}", &number(8..10))
            .replace("{time}", &iso[11..16])
    }
}

/// The word an effect goes by in the sentences about it.
fn effect_word(effect: &Effect) -> &'static str {
    match effect {
        Effect::GrantAccess { .. } => "grant_access",
        Effect::TransferOwnership { .. } => "transfer_ownership",
        Effect::ChangeState { .. } => "make_public",
        Effect::SimulatedRelease { .. } => "release",
        Effect::SimulatedNotify { .. } => "notify",
        Effect::SimulatedPublish { .. } => "publish",
        Effect::SafetyNotice { reason, .. } => match reason {
            NoticeReason::Sos => "notice_sos",
            NoticeReason::ContactLost => "notice_contact",
            NoticeReason::Duress => "notice_duress",
        },
    }
}

/// A label without the note its author put in brackets: "Ana (synthetic friend)" is Ana.
fn plain(label: &str) -> &str {
    let name = label.split(" (").next().unwrap_or(label).trim();
    if name.is_empty() {
        label
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::validate;

    fn read(path: &str) -> Value {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        serde_json::from_str(&std::fs::read_to_string(root.join(path)).unwrap()).unwrap()
    }

    /// The description with the site's own words; a word the site lacks fails the test.
    fn said(plan: &Value, lang: &str) -> Value {
        let plan: Plan = serde_json::from_value(plan.clone()).unwrap();
        let words = read(&format!("site/static/gen/words.{lang}.json"));
        describe(&plan, &validate(&plan), &|k: &str| {
            words[k]
                .as_str()
                .unwrap_or_else(|| panic!("no word '{k}' in {lang}"))
                .to_string()
        })
    }

    fn section(d: &Value, id: &str) -> String {
        let all = d["sections"].as_array().unwrap();
        let lines = all.iter().find(|s| s["id"] == id).map(|s| &s["lines"]);
        let lines = lines.and_then(Value::as_array).into_iter().flatten();
        lines
            .map(|l| l["text"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A fixture plan after one change to the node `id`.
    fn changed(plan: &str, id: &str, change: impl Fn(&mut Value)) -> Value {
        let mut p = read(&format!("fixtures/plans/{plan}.plan.json"));
        let nodes = p["nodes"].as_array_mut().unwrap();
        change(&mut nodes.iter_mut().find(|n| n["id"] == id).unwrap()["spec"]);
        p
    }

    #[test]
    fn every_fixture_plan_answers_every_question_with_no_gap_in_both_languages() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut names: Vec<String> = std::fs::read_dir(root.join("fixtures/plans"))
            .unwrap()
            .filter_map(|f| f.unwrap().file_name().into_string().ok())
            .filter(|f| f.ends_with(".plan.json"))
            .collect();
        names.sort();
        assert!(names.len() > 4, "{names:?}");
        for name in &names {
            let plan = read(&format!("fixtures/plans/{name}"));
            for lang in ["cs", "en"] {
                let d = said(&plan, lang);
                assert_eq!(d["schema"], SCHEMA);
                assert_eq!(d["valid"], true, "{name}");
                assert_eq!(d["note"], "");
                let ids: Vec<&str> = d["sections"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| s["id"].as_str().unwrap())
                    .collect();
                assert_eq!(ids, SECTIONS, "{name}");
                for id in SECTIONS {
                    let s = section(&d, id);
                    assert!(!s.contains('{') && !s.contains('}'), "{name} {lang}: {s}");
                }
            }
        }
    }

    #[test]
    fn the_sentences_carry_the_plans_own_numbers_and_names() {
        let plan = read("fixtures/plans/family-legacy.plan.json");
        let cs = said(&plan, "cs");
        assert_eq!(
            section(&cs, "when"),
            "První výzva odejde 4. 1. 2027 v 09:00 UTC. Další následují jednou za 14 dní.\n\
             Odejde přes: e-mail, SMS, Git."
        );
        let answer = section(&cs, "answer");
        assert!(answer.contains("Na odpověď máš 7 dní. Stačí jedna platná odpověď a cyklus"));
        assert!(answer.contains("Odpověz kódem z výzvy: e-mail, SMS."));
        assert!(answer.contains("Podepiš výzvu svým klíčem: Git."));
        assert!(answer.contains("dokud účinek nenastal"));
        let people = section(&cs, "people");
        assert!(
            people.contains("Ana, Ben, Cyril. Na odpověď mají 1 den až 7 dní"),
            "{people}"
        );
        assert!(people.contains("aspoň 2 z celkem 3 podepíší"), "{people}");
        assert!(people.contains("smí tento počet zvýšit, nikdy snížit"));
        let outage = section(&cs, "outage");
        assert!(
            outage.contains("aspoň 2 z celkem 3. Jinak nejde poznat"),
            "{outage}"
        );
        assert!(
            outage.contains("po uplynutí času na odpověď čeká nejvýš 1 hodinu"),
            "{outage}"
        );
        assert!(outage.contains("Nejistota nikdy nevede k předání"));
        let effect = section(&said(&plan, "en"), "effect");
        assert!(effect.contains("a hold of 1 day runs"), "{effect}");
        assert!(
            effect.contains(
                "It cannot happen sooner than 9 days after the challenge goes out \
                 (7 days for your answer, 1 day for the answers of the people asked, 1 day of hold)."
            ),
            "{effect}"
        );
        assert!(
            effect.contains(
                "“Synthetic family archive” may be handed over. It goes to: “Synthetic brother”"
            ),
            "{effect}"
        );
        assert!(effect.contains("only a simulation"));
    }

    #[test]
    fn a_sentence_follows_the_edit_and_the_edge_not_a_template() {
        let p = changed("family-legacy", "window", |s| {
            s["duration"] = json!("10d");
            s["required_confirmations"] = json!(2);
        });
        let answer = section(&said(&p, "cs"), "answer");
        assert!(answer.contains("máš 10 dní. Platná odpověď musí přijít přes 2 různé cesty"));
        // The friends' own time and no rule; three of them have to say they reached the person.
        let p = changed("family-legacy", "friends", |s| {
            s.as_object_mut().unwrap().remove("grace");
            s["contact_threshold"] = json!(2);
        });
        let people = section(&said(&p, "en"), "people");
        assert!(people.contains("They have 3 days to answer."), "{people}");
        assert!(
            people.contains("If 2 of them sign that they reached you"),
            "{people}"
        );
        // A connection led to another step names that step.
        for (to, said_so) in [("window", "say_then_window"), ("quorum", "say_then_quorum")] {
            let mut p = read("fixtures/plans/family-legacy.plan.json");
            let edges = p["edges"].as_array_mut().unwrap();
            let unmet = edges
                .iter_mut()
                .find(|e| e["from"] == "quorum" && e["on"] == "unmet");
            unmet.unwrap()["to"] = to.into();
            let word = read("site/static/gen/words.en.json")[said_so].clone();
            let people = section(&said(&p, "en"), "people");
            assert!(people.contains(word.as_str().unwrap()), "{to}: {people}");
        }
        // A removed connection pauses the plan, and the sentence says so.
        let mut p = read("fixtures/plans/family-legacy.plan.json");
        let edges = p["edges"].as_array_mut().unwrap();
        edges.retain(|e| !(e["from"] == "quorum" && e["on"] == "unmet"));
        let people = section(&said(&p, "cs"), "people");
        assert!(
            people.contains("Když jich bude méně, plán se zastaví a počká"),
            "{people}"
        );
        // The friends' other signatures lead past the count.
        let edges = p["edges"].as_array_mut().unwrap();
        let e = edges
            .iter_mut()
            .find(|e| e["from"] == "friends" && e["on"] == "collected");
        e.unwrap()["to"] = json!("missed");
        let d = said(&p, "cs");
        let people = section(&d, "people");
        assert!(
            people.contains("bez takového podpisu, cyklus skončí jako zmeškaný"),
            "{people}"
        );
        assert!(
            !people.contains("z celkem 3 podepíší"),
            "an unreachable step is left out"
        );
        assert!(section(&d, "effect").contains("nikomu nic nepředá"));
        assert!(!section(&d, "answer").contains("dokud účinek nenastal"));
    }

    #[test]
    fn every_effect_says_who_gets_what() {
        let effect = |to: Value, hold: &str| {
            let p = changed("family-legacy", "release", |s| {
                s["effect"] = to.clone();
                s["hold"] = json!(hold);
            });
            section(&said(&p, "en"), "effect")
        };
        let to = json!(["rcpt.daughter"]);
        let e = effect(
            json!({"type": "simulated_notify", "recipients": to, "message": "x"}),
            "36h",
        );
        assert!(
            e.contains("may get a message: “Synthetic daughter”") && e.contains("36 hours"),
            "{e}"
        );
        let e = effect(
            json!({"type": "simulated_publish", "document": "doc.letter"}),
            "0m",
        );
        assert!(
            e.contains("“Synthetic personal letter” may be published, for anyone"),
            "{e}"
        );
        assert!(e.contains("There is no hold"), "{e}");
        let walk = said(&read("fixtures/plans/walk-home.plan.json"), "en");
        let e = section(&walk, "effect");
        assert!(e.contains("a verified SOS came") && e.contains("you could not be reached"));
        assert!(section(&walk, "people")
            .contains("If you send a verified SOS, the notice after your SOS"));
        assert!(section(&walk, "outage").contains("the way to you verifiably works"));
        assert!(section(&walk, "answer").contains("You have 90 minutes to answer"));
        // A plan with no effect never mentions a handover as something it avoided.
        let away = said(&read("fixtures/plans/away-for-a-while.plan.json"), "en");
        assert!(section(&away, "people").contains("and the cycle closes calmly."));
        assert!(section(&away, "effect").contains("hands nothing to anyone"));
        // Czech declines the unit after a verb: a round lasts "1 hodinu", never "1 hodina".
        let walk = said(&read("fixtures/plans/walk-home.plan.json"), "cs");
        assert!(section(&walk, "effect").contains("Jedno kolo trvá 1 hodinu"));
    }

    /// The editor describes a plan while it is being changed: what is missing or misspelt is said
    /// as it stands, the note says the plan cannot run, and no promise about the unknown is made.
    #[test]
    fn a_broken_plan_is_described_as_it_stands() {
        let mut p = changed("family-legacy", "window", |s| {
            s["challenge"] = json!("gone");
            s["duration"] = json!("soon");
        });
        p["documents"] = json!([]);
        p["nodes"][0]["spec"]["first"] = json!("tomorrow");
        let nodes = p["nodes"].as_array_mut().unwrap();
        let q = nodes.iter_mut().find(|n| n["id"] == "quorum").unwrap();
        q["spec"]["attestation"] = json!("gone");
        let d = said(&p, "en");
        assert_eq!(d["valid"], false);
        assert!(d["note"].as_str().unwrap().contains("cannot run"));
        assert!(section(&d, "when").contains("goes out on tomorrow"));
        assert!(section(&d, "answer").contains("You have soon to answer"));
        assert!(section(&d, "people").contains("at least 2 of 0"));
        assert!(section(&d, "effect").contains("“doc.archive”"));
        assert!(!section(&d, "outage").contains("never leads to a handover"));
        // A cycle in the graph has no order; the plan's own order stands in.
        let mut p = read("fixtures/plans/family-legacy.plan.json");
        let edges = p["edges"].as_array_mut().unwrap();
        let e = edges
            .iter_mut()
            .find(|e| e["from"] == "friends" && e["on"] == "contact");
        e.unwrap()["to"] = json!("challenge");
        let d = said(&p, "en");
        assert_eq!(d["valid"], false);
        assert!(section(&d, "people").contains("reached you, and a new challenge goes out"));
    }

    #[test]
    fn the_least_time_names_its_parts_and_its_route() {
        let plan = read("fixtures/plans/journalist.plan.json");
        let d = said(&plan, "cs");
        let effect = section(&d, "effect");
        assert!(
            effect.contains("Dřív než 9 dní po odeslání výzvy k tomu nemůže dojít (7 dní na tvou odpověď, 1 den na odpovědi oslovených lidí, 1 den ochranná lhůta)."),
            "{effect}"
        );
        let sections = d["sections"].as_array().unwrap();
        let routes: Vec<&Value> = sections
            .iter()
            .flat_map(|s| s["lines"].as_array().unwrap())
            .filter_map(|l| l.get("path"))
            .collect();
        assert_eq!(routes.len(), 1, "one sentence speaks of a route");
        let steps = routes[0].as_array().unwrap();
        assert_eq!(steps[0]["outcome"], "due");
        assert_eq!(
            *steps.last().unwrap(),
            json!({"node": "release", "outcome": null})
        );
        // After a call for help nothing has to be waited for, so only the other notice has a time.
        let walk = section(
            &said(&read("fixtures/plans/walk-home.plan.json"), "en"),
            "effect",
        );
        assert_eq!(walk.matches("It cannot happen sooner than").count(), 1);
        assert!(
            walk.contains(
                "sooner than 90 minutes after the challenge goes out (90 minutes for your answer)"
            ),
            "{walk}"
        );
    }

    #[test]
    fn a_label_loses_its_note_and_never_becomes_empty() {
        assert_eq!(plain("Ana (synthetic friend)"), "Ana");
        assert_eq!(plain("Ana"), "Ana");
        assert_eq!(plain(" (note)"), " (note)");
    }
}
