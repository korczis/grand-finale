//! Every story in four lengths: a sentence, a lead, a paragraph and the parts of one A4 sheet. A
//! use case has its own in `registry/stories.toml` (I0193); an audience has it in
//! `registry/audiences.toml` (I0194). The generator refuses a story that is missing, outside its
//! lengths, harder to read than the doctrine allows, or that states a duration its plan and its
//! engine run do not have.

use super::{parse_instant, Event, Plan};
use gf_model::time::{parse_span, MINUTE};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Words of each length, least and most. Czech needs fewer words than English for the same story.
const SENTENCE: (usize, usize) = (8, 30);
const PEREX: (usize, usize) = (20, 50);
const PARAGRAPH: (usize, usize) = (40, 110);
const SHEET: (usize, usize) = (130, 270);
/// The hardest a story may read (project.presentation-doctrine, line 10).
const LIX_MAX: f64 = 40.0;
/// Word stems that turn silence into a claim about the person's life
/// (project.silence-is-not-death).
const CLAIMS_ABOUT_LIFE: [&str; 13] = [
    "zemř", "umře", "umír", "smrt", "mrtv", "úmrt", "pohřb", "pohřeb", "death", "died", "dying",
    "funeral", "deceased",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryFile {
    pub story: Vec<Story>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub use_case: String,
    /// The made-up character.
    name: String,
    cs: Text,
    en: Text,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub sentence: String,
    perex: String,
    paragraph: String,
    stakes: String,
    setup: String,
    course: String,
    limit: String,
}

impl Story {
    pub fn get(&self, lang: &str) -> &Text {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }

    /// The story in one language, for the page, the sheet and the checks.
    pub fn told<'a>(&'a self, lang: &'a str) -> Told<'a> {
        let t = self.get(lang);
        let part = |key, text: &'a String| Part {
            key,
            title: key,
            text: std::slice::from_ref(text),
        };
        Told {
            at: format!("registry/stories.toml: {} ({lang})", self.use_case),
            lang,
            name: &self.name,
            sentence: &t.sentence,
            perex: &t.perex,
            paragraph: &t.paragraph,
            parts: vec![
                part("stakes", &t.stakes),
                part("setup", &t.setup),
                part("course", &t.course),
                part("limit", &t.limit),
            ],
        }
    }
}

/// One part of a sheet: its title is the site's word `sheet_<title>`; more than one text makes a
/// numbered list.
pub struct Part<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub text: &'a [String],
}

/// One story in one language, wherever the registry keeps it. The first part introduces the person.
pub struct Told<'a> {
    /// Where it is written, for the author: file, entry and language.
    pub at: String,
    pub lang: &'a str,
    pub name: &'a str,
    pub sentence: &'a str,
    pub perex: &'a str,
    pub paragraph: &'a str,
    pub parts: Vec<Part<'a>>,
}

impl Told<'_> {
    /// The three short lengths, as a page shows them.
    pub fn page(&self) -> Value {
        json!({"name": self.name, "sentence": self.sentence, "perex": self.perex,
               "paragraph": self.paragraph})
    }

    /// The A4 sheet (`gf/parts/sheet.html`): the parts are the registry's words, the moments come
    /// from the engine's run; `word` gives the site's word for a key.
    pub fn sheet(&self, steps: &[Value], word: impl Fn(&str) -> String) -> Value {
        let parts: Vec<Value> = self
            .parts
            .iter()
            .map(|p| {
                json!({"key": p.key, "title": word(&format!("sheet_{}", p.title)), "text": p.text})
            })
            .collect();
        json!({"name": self.name, "lead": self.perex, "parts": parts, "moments": moments(steps)})
    }
}

/// The steps a printed timeline needs: what a rule proposed is left out, equal neighbours are
/// counted once, and a pause for lack of agreement stands where the rounds end. The engine names
/// that pause at the action's start, before the rounds it speaks of (I0187).
fn moments(steps: &[Value]) -> Vec<Value> {
    let pause = |s: &&Value| s["engine_rule"] == "coordination.pause";
    let last = steps.last().map_or(Value::Null, |s| s["offset"].clone());
    let mut out: Vec<Value> = Vec::new();
    let shown = steps.iter().filter(|s| s["kind"] != "policy" && !pause(s));
    for s in shown.chain(steps.iter().filter(pause)) {
        let at = if pause(&s) { &last } else { &s["offset"] };
        match out.last_mut() {
            Some(x) if x["offset"] == *at && x["label"] == s["label"] => {
                x["times"] = json!(x["times"].as_u64().unwrap_or(1) + 1);
            }
            _ => out.push(json!({"offset": at, "label": s["label"], "times": 1})),
        }
    }
    out
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Sentences: a full stop, a question or an exclamation mark before a space, a quote or the end.
fn sentences(text: &str) -> usize {
    let c: Vec<char> = text.chars().collect();
    (0..c.len())
        .filter(|&i| {
            ".?!".contains(c[i])
                && c.get(i + 1)
                    .is_none_or(|n| n.is_whitespace() || "\"”“".contains(*n))
        })
        .count()
}

/// LIX: the words of a sentence plus the share of words longer than six letters.
fn lix(text: &str) -> f64 {
    let w = words(text);
    let long = w.iter().filter(|x| x.chars().count() > 6).count();
    let n = w.len().max(1) as f64;
    n / sentences(text).max(1) as f64 + 100.0 * long as f64 / n
}

/// The minutes of one unit of time in either language.
fn unit(word: &str) -> Option<i64> {
    const DAYS: [&str; 9] = [
        "den", "dny", "dní", "dnů", "dnech", "dni", "dne", "day", "days",
    ];
    if DAYS.contains(&word) {
        Some(24 * 60)
    } else if word.starts_with("hodin") || word.starts_with("hour") {
        Some(60)
    } else if word.starts_with("minut") {
        Some(1)
    } else if word.starts_with("týd") || word.starts_with("week") {
        Some(7 * 24 * 60)
    } else {
        None
    }
}

fn number(word: &str) -> Option<i64> {
    const NAMED: [(&[&str], i64); 11] = [
        (&["jeden", "jedna", "jednoho", "jednom", "one"], 1),
        (&["dva", "dvě", "dvou", "dvěma", "two"], 2),
        (&["tři", "tří", "třem", "třech", "three"], 3),
        (&["čtyři", "čtyř", "four"], 4),
        (&["pět", "pěti", "five"], 5),
        (&["šest", "šesti", "six"], 6),
        (&["sedm", "sedmi", "seven"], 7),
        (&["osm", "osmi", "eight"], 8),
        (&["devět", "devíti", "nine"], 9),
        (&["deset", "deseti", "ten"], 10),
        (&["čtrnáct", "čtrnácti", "fourteen"], 14),
    ];
    let named = NAMED.iter().find(|(all, _)| all.contains(&word));
    word.parse().ok().or(named.map(|(_, n)| *n))
}

/// Every duration a text states, as it reads and in minutes: "7 dní", "seven days", "24hodinová".
fn durations(text: &str) -> Vec<(String, i64)> {
    let w = words(text);
    let mut out = Vec::new();
    for (i, x) in w.iter().enumerate() {
        let digits = x.len() - x.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && digits < x.len() {
            if let (Some(n), Some(u)) = (number(&x[..digits]), unit(&x[digits..])) {
                out.push((x.clone(), n * u));
            }
        }
        if let (Some(n), Some(u)) = (number(x), w.get(i + 1).and_then(|u| unit(u))) {
            out.push((format!("{x} {}", w[i + 1]), n * u));
        }
    }
    out
}

/// Every duration a story of this run may state: what the plan sets, when the scenario's own
/// events come, and the time between any two events of the trace.
pub fn true_durations(plan: &Plan, scenario: &Value, events: &[Event]) -> BTreeSet<i64> {
    fn walk(v: &Value, out: &mut BTreeSet<i64>) {
        match v {
            Value::String(s) => out.extend(parse_span(s).map(|t| t / MINUTE)),
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => o.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    for n in &plan.nodes {
        walk(&json!(n.spec), &mut out);
    }
    for e in scenario["events"].as_array().into_iter().flatten() {
        walk(&e["after"], &mut out);
    }
    let at: Vec<i64> = events
        .iter()
        .filter_map(|e| parse_instant(&e.at).ok())
        .collect();
    for a in &at {
        out.extend(at.iter().map(|b| (b - a) / MINUTE).filter(|m| *m > 0));
    }
    out
}

/// What is wrong with one story, in words the author can act on.
pub fn problems(t: &Told, truth: &BTreeSet<i64>) -> Vec<String> {
    let mut out = Vec::new();
    let mut no = |p: String| out.push(format!("{}: {p}", t.at));
    let parts: Vec<String> = t.parts.iter().map(|p| p.text.join(" ")).collect();
    let sheet = parts.join(" ");
    let whole = [t.perex, t.paragraph, &sheet].join(" ");
    for (part, text, (least, most)) in [
        ("sentence", t.sentence, SENTENCE),
        ("perex", t.perex, PEREX),
        ("paragraph", t.paragraph, PARAGRAPH),
        ("sheet", &sheet, SHEET),
    ] {
        let n = words(text).len();
        if n < least || n > most {
            no(format!("the {part} has {n} words, not {least} to {most}"));
        }
    }
    if sentences(t.sentence) != 1 {
        no("the sentence is not one sentence".into());
    }
    let hard = lix(&whole);
    if hard > LIX_MAX {
        no(format!("reads at LIX {hard:.0}, over {LIX_MAX:.0}"));
    }
    let made_up = if t.lang == "cs" {
        "vymyšlen"
    } else {
        "made-up"
    };
    if !parts[0].contains(t.name) || !parts[0].contains(made_up) {
        no(format!(
            "the stakes do not introduce {} as {made_up}",
            t.name
        ));
    }
    let all = format!("{} {whole}", t.sentence);
    for (said, minutes) in durations(&all) {
        if !truth.contains(&minutes) {
            no(format!(
                "says '{said}', which neither the plan nor its run has"
            ));
        }
    }
    for w in words(&all) {
        if w == "dead" || CLAIMS_ABOUT_LIFE.iter().any(|c| w.starts_with(c)) {
            no(format!("says '{w}'; silence proves nothing about a life"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    fn all() -> Vec<Story> {
        let text = std::fs::read_to_string(root().join("registry/stories.toml")).unwrap();
        toml::from_str::<StoryFile>(&text).unwrap().story
    }

    fn truth(scenario: &str) -> BTreeSet<i64> {
        let sim = super::super::simulate(root(), scenario).unwrap();
        true_durations(&sim.plan, &sim.scenario_json, &sim.trace.events)
    }

    /// The problems of the archive story after one change to its Czech text.
    fn refused(change: impl Fn(&mut Text)) -> String {
        let mut s = all().remove(0);
        change(&mut s.cs);
        problems(&s.told("cs"), &truth("family-archive-handover")).join("\n")
    }

    #[test]
    fn the_archive_story_is_accepted_as_it_stands() {
        assert_eq!(refused(|_| {}), "");
    }

    #[test]
    fn a_duration_the_run_does_not_have_is_refused() {
        let p = refused(|t| t.limit += " Trvá to 5 dní a pak devět hodin.");
        assert!(
            p.contains("says '5 dní'") && p.contains("says 'devět hodin'"),
            "{p}"
        );
        let p = refused(|t| t.limit += " Běží 36hodinová lhůta.");
        assert!(p.contains("says '36hodinová'"), "{p}");
    }

    #[test]
    fn a_length_outside_its_limits_is_refused() {
        let p = refused(|t| t.sentence = "Jana mlčí. Plán čeká.".into());
        assert!(
            p.contains("the sentence has 4 words") && p.contains("not one sentence"),
            "{p}"
        );
        let p = refused(|t| t.course = t.course.repeat(3));
        assert!(p.contains("the sheet has"), "{p}");
    }

    #[test]
    fn hard_text_an_unnamed_person_and_a_claim_about_life_are_refused() {
        let p = refused(|t| t.setup = "Nejneobyčejnější ".repeat(40));
        assert!(p.contains("over 40"), "{p}");
        let p = refused(|t| t.stakes = t.stakes.replace("vymyšlená", "jistá"));
        assert!(p.contains("do not introduce Jana"), "{p}");
        let p = refused(|t| t.limit += " Jana možná zemřela, or is dead; a deadline is fine.");
        assert!(
            p.contains("says 'zemřela'") && p.contains("says 'dead'"),
            "{p}"
        );
        assert!(!p.contains("deadline"), "{p}");
    }

    #[test]
    fn units_and_numbers_are_read_in_both_languages() {
        let d = |t: &str| durations(t).into_iter().map(|(_, m)| m).collect::<Vec<_>>();
        assert_eq!(
            d("after 90 minutes, two weeks and 24-hour hold"),
            [90, 20160, 1440]
        );
        assert_eq!(d("za dva týdny, 3 přátelé, 7 dní"), [20160, 10080]);
        assert_eq!(d("one day later, seven friends"), [1440]);
    }

    #[test]
    fn the_sheet_counts_equal_moments_and_puts_the_pause_after_the_rounds() {
        let step = |at: &str, kind: &str, rule: &str, label: &str| json!({"offset": at, "kind": kind, "engine_rule": rule, "label": label});
        let m = moments(&[
            step("+7d", "policy", "policy.accepted", "rule"),
            step("+10d", "status", "coordination.pause", "pause"),
            step("+10d1h", "accepted", "ack", "agrees"),
            step("+10d1h", "accepted", "ack", "agrees"),
            step("+11d", "outcome", "coordination.round_failed", "failed"),
        ]);
        let seen: Vec<String> = m
            .iter()
            .map(|x| format!("{} {} {}", x["offset"], x["label"], x["times"]).replace('"', ""))
            .collect();
        assert_eq!(seen, ["+10d1h agrees 2", "+11d failed 1", "+11d pause 1"]);
        assert!(moments(&[]).is_empty());
    }
}
