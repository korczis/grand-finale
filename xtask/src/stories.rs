//! Every story in four lengths: a sentence, a lead, a paragraph and the parts of one A4 sheet. A
//! use case has its own in `registry/stories.toml` (I0193); an audience has it in
//! `registry/audiences.toml` (I0194). The generator refuses a story that is missing, outside its
//! lengths, harder to read than the doctrine allows, or that states what its plan and its engine
//! run do not have: a duration, the length of the hold, how many friends, nodes or ways of how
//! many decide, a challenge that arrived, or an effect without saying that it was simulated.

use super::{parse_instant, Event, Plan};
use gf_model::plan::NodeSpec;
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
pub const LIX_MAX: f64 = 40.0;
/// Word stems that turn silence into a claim about the person's life
/// (project.silence-is-not-death).
const CLAIMS_ABOUT_LIFE: [&str; 21] = [
    "zemř", "umře", "umír", "smrt", "mrtv", "mrtev", "úmrt", "zahyn", "zabit", "nežij", "pohřb",
    "pohřeb", "death", "died", "dies", "dying", "killed", "perish", "funeral", "deceased",
    "corpse",
];
/// Who a "two of three" counts, by the stems that name them in either language.
const COUNTED: [(&str, &[&str]); 3] = [
    ("friends", &["přátel", "strážc", "friend", "contact"]),
    ("nodes", &["server", "node"]),
    ("ways", &["cest", "kanál", "way", "channel"]),
];
/// Stems that would say a challenge reached the person. The plan knows only that the way to them
/// worked; whether they saw it, nobody knows.
const ARRIVED: [&str; 7] = [
    "došl", "docház", "doruč", "dorazil", "reach", "deliver", "arriv",
];

/// Phrases that promise what the engine does not do, in words without punctuation. A cycle carries
/// out at most one effect and the effect ends the plan (`eval.rs`, `End::Effected`): nothing is
/// sent a second time, no other way steps in, and nobody is told that something failed.
const NOT_DONE: [(&str, &[&str]); 3] = [
    (
        "a retry",
        &[
            "zkusí se znovu",
            "se zkusí znovu",
            "zkouší se znovu",
            "zkusí to znovu podle pravidel",
            "is retried",
            "and retries",
            "recorded and tried again",
            "the next attempt sends",
        ],
    ),
    (
        "a fallback way",
        &[
            "může mít záložní",
            "může použít záložní",
            "může poslat oznámení i",
            "can fall back",
            "can name a fallback",
            "can use a fallback",
            "can also notify",
        ],
    ),
    (
        "a warning about a failure",
        &["upozorní lidi", "alerts the people"],
    ),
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
            also: Vec::new(),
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
    /// What else the sheet prints in the story's name: judged for truth, not for length.
    pub also: Vec<&'a str>,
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

/// The steps a printed timeline needs: what a rule proposed is left out, and equal neighbours are
/// counted once.
fn moments(steps: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for s in steps.iter().filter(|s| s["kind"] != "policy") {
        let at = &s["offset"];
        // One sheet counts those who said the same (`said`); the record names each of them.
        let label = s.get("said").unwrap_or(&s["label"]);
        match out.last_mut() {
            Some(x) if x["offset"] == *at && x["label"] == *label => {
                x["times"] = json!(x["times"].as_u64().unwrap_or(1) + 1);
            }
            _ => out.push(json!({"offset": at, "label": label, "times": 1})),
        }
    }
    out
}

pub fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Sentences: up to a full stop, a question or an exclamation mark before a space, a quote or the
/// end.
pub fn sentences(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let mut out = vec![String::new()];
    for (i, x) in c.iter().enumerate() {
        out.last_mut().expect("never empty").push(*x);
        let ends = ".?!".contains(*x)
            && c.get(i + 1)
                .is_none_or(|n| n.is_whitespace() || "\"”“".contains(*n));
        if ends {
            out.push(String::new());
        }
    }
    out.retain(|x| !words(x).is_empty());
    out
}

/// LIX: the words of a sentence plus the share of words longer than six letters.
pub fn lix(text: &str) -> f64 {
    let w = words(text);
    let long = w.iter().filter(|x| x.chars().count() > 6).count();
    let n = w.len().max(1) as f64;
    n / sentences(text).len().max(1) as f64 + 100.0 * long as f64 / n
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
    const NAMED: [(&[&str], i64); 17] = [
        (&["jeden", "jedna", "jednoho", "jednom", "jedno", "one"], 1),
        (&["dva", "dvě", "dvou", "dvěma", "two"], 2),
        (&["tři", "tří", "třem", "třech", "three"], 3),
        (&["čtyři", "čtyř", "four"], 4),
        (&["pět", "pěti", "five"], 5),
        (&["šest", "šesti", "six"], 6),
        (&["sedm", "sedmi", "seven"], 7),
        (&["osm", "osmi", "eight"], 8),
        (&["devět", "devíti", "nine"], 9),
        (&["deset", "deseti", "ten"], 10),
        (&["jedenáct", "jedenácti", "eleven"], 11),
        (&["dvanáct", "dvanácti", "twelve"], 12),
        (&["třináct", "třinácti", "thirteen"], 13),
        (&["čtrnáct", "čtrnácti", "fourteen"], 14),
        (&["patnáct", "patnácti", "fifteen"], 15),
        (&["dvacet", "dvaceti", "twenty"], 20),
        (&["třicet", "třiceti", "thirty"], 30),
    ];
    let named = NAMED.iter().find(|(all, _)| all.contains(&word));
    word.parse().ok().or(named.map(|(_, n)| *n))
}

/// A number and a unit written as one word: "24hodinová", "třídenní", "7dní".
fn compound(word: &str) -> Option<i64> {
    for (stem, minutes) in [("denn", 24 * 60), ("hodinov", 60), ("minutov", 1)] {
        if let Some((n, _)) = word.split_once(stem) {
            return number(n).map(|n| n * minutes);
        }
    }
    let digits = word.trim_start_matches(|c: char| c.is_ascii_digit());
    let n = number(&word[..word.len() - digits.len()])?;
    unit(digits).map(|u| n * u)
}

/// Every duration a text states, as it reads and in minutes: "7 dní", "seven days", "24hodinová".
fn durations(text: &str) -> Vec<(String, i64)> {
    let w = words(text);
    let mut out = Vec::new();
    for (i, x) in w.iter().enumerate() {
        if let Some(m) = compound(x) {
            out.push((x.clone(), m));
        } else if let (Some(n), Some(u)) = (number(x), w.get(i + 1).and_then(|u| unit(u))) {
            out.push((format!("{x} {}", w[i + 1]), n * u));
        }
    }
    out
}

/// Every "two of three friends" a text states: as it reads, who is counted, how many of how many.
/// The noun stands within three words of the total ("dva ze tří jejích přátel").
fn shares(text: &str) -> Vec<(String, &'static str, i64, i64)> {
    let w = words(text);
    let mut out = Vec::new();
    for i in 1..w.len() {
        if !["z", "ze", "of"].contains(&w[i].as_str()) {
            continue;
        }
        let skip = w.get(i + 1).is_some_and(|x| number(x).is_none());
        let at = i + 1 + usize::from(skip);
        let (Some(k), Some(n)) = (number(&w[i - 1]), w.get(at).and_then(|x| number(x))) else {
            continue;
        };
        let near = &w[at + 1..w.len().min(at + 4)];
        let who = near.iter().enumerate().find_map(|(j, x)| {
            let named = |(_, stems): &&(&str, &[&str])| stems.iter().any(|s| x.starts_with(s));
            COUNTED.iter().find(named).map(|(who, _)| (j, *who))
        });
        if let Some((j, who)) = who {
            out.push((w[i - 1..=at + 1 + j].join(" "), who, k, n));
        }
    }
    out
}

/// What a story of one run may state.
pub struct Truth {
    /// What the plan sets, when the scenario's own events come, and the time between any two
    /// events of the trace.
    minutes: BTreeSet<i64>,
    /// How long the plan holds before an effect.
    holds: BTreeSet<i64>,
    /// Who is counted, how many of them decide and how many there are.
    shares: BTreeSet<(&'static str, i64, i64)>,
    /// Whether the run ends in a simulated effect.
    effect: bool,
}

impl Truth {
    pub fn of(plan: &Plan, scenario: &Value, events: &[Event]) -> Truth {
        fn walk(v: &Value, out: &mut BTreeSet<i64>) {
            match v {
                Value::String(s) => out.extend(parse_span(s).map(|t| t / MINUTE)),
                Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                Value::Object(o) => o.values().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut t = Truth {
            minutes: BTreeSet::new(),
            holds: BTreeSet::new(),
            shares: BTreeSet::new(),
            effect: events.iter().any(|e| e.rule.starts_with("effect.")),
        };
        let len = |id: &str| match plan.node(id).map(|n| &n.spec) {
            Some(NodeSpec::Attestation { friends, .. }) => friends.len() as i64,
            Some(NodeSpec::Challenge { channels, .. }) => channels.len() as i64,
            _ => unreachable!("a validated plan names a challenge or an attestation here"),
        };
        for n in &plan.nodes {
            walk(&json!(n.spec), &mut t.minutes);
            match &n.spec {
                NodeSpec::Window {
                    challenge,
                    min_healthy_channels,
                    ..
                } => {
                    let k = i64::from(*min_healthy_channels);
                    t.shares.insert(("ways", k, len(challenge)));
                }
                NodeSpec::Quorum {
                    attestation,
                    threshold,
                    ..
                } => {
                    let k = i64::from(*threshold);
                    t.shares.insert(("friends", k, len(attestation)));
                }
                NodeSpec::Action {
                    coordination, hold, ..
                } => {
                    t.holds.extend(parse_span(hold).map(|s| s / MINUTE));
                    let k = i64::from(coordination.threshold);
                    let n = coordination.coordinators.len() as i64;
                    t.shares.insert(("nodes", k, n));
                }
                _ => {}
            }
        }
        for e in scenario["events"].as_array().into_iter().flatten() {
            walk(&e["after"], &mut t.minutes);
        }
        let at: Vec<i64> = events
            .iter()
            .filter_map(|e| parse_instant(&e.at).ok())
            .collect();
        for a in &at {
            t.minutes
                .extend(at.iter().map(|b| (b - a) / MINUTE).filter(|m| *m > 0));
        }
        t
    }
}

impl Truth {
    /// What a text about several runs may state: whatever one of them has.
    pub fn any(all: impl IntoIterator<Item = Truth>) -> Truth {
        let mut t = Truth {
            minutes: BTreeSet::new(),
            holds: BTreeSet::new(),
            shares: BTreeSet::new(),
            effect: false,
        };
        for x in all {
            t.minutes.extend(x.minutes);
            t.holds.extend(x.holds);
            t.shares.extend(x.shares);
            t.effect |= x.effect;
        }
        t
    }
}

/// What a text promises that the engine does not do: a retry, a fallback, a warning. One list for
/// a story, an article and a connector's own page (`connectors.rs`).
pub fn promises(all: &str) -> Vec<String> {
    let mut out = Vec::new();
    for one in sentences(all) {
        let said = format!(" {} ", words(&one).join(" "));
        for (what, phrases) in NOT_DONE {
            if phrases.iter().any(|p| said.contains(&format!(" {p} "))) {
                out.push(format!(
                    "promises {what}, which the engine does not have: '{}'",
                    one.trim()
                ));
            }
        }
    }
    out
}

/// What a text claims that the plan, its run or the doctrine does not allow: a duration, a share of
/// friends, nodes or ways, the length of the hold, a challenge said to have arrived, or a word
/// about somebody's life. One judge for a story and for an article (`articles.rs`).
pub fn claims(all: &str, truth: &Truth) -> Vec<String> {
    let mut out = Vec::new();
    let mut no = |p: String| out.push(p);
    for (said, minutes) in durations(all) {
        if !truth.minutes.contains(&minutes) {
            no(format!(
                "says '{said}', which neither the plan nor its run has"
            ));
        }
    }
    for (said, who, k, n) in shares(all) {
        if !truth.shares.contains(&(who, k, n)) {
            no(format!(
                "says '{said}', but the plan sets another share of {who}"
            ));
        }
    }
    for one in sentences(all) {
        let w = words(&one);
        let has = |stem: &str| w.iter().any(|x| x.starts_with(stem));
        let long = durations(&one);
        if (has("lhůt") || w.iter().any(|x| x == "hold"))
            && !long.is_empty()
            && !long.iter().any(|(_, m)| truth.holds.contains(m))
        {
            no(format!(
                "gives the hold a length the plan does not: '{}'",
                one.trim()
            ));
        }
        if (has("výzv") || has("challenge")) && ARRIVED.iter().any(|x| has(x)) {
            no(format!(
                "says the challenge arrived; only the way to the person is checked: '{}'",
                one.trim()
            ));
        }
    }
    for w in words(all) {
        if w == "dead" || CLAIMS_ABOUT_LIFE.iter().any(|c| w.starts_with(c)) {
            no(format!("says '{w}'; silence proves nothing about a life"));
        }
    }
    out.extend(promises(all));
    out
}

/// What is wrong with one story, in words the author can act on.
pub fn problems(t: &Told, truth: &Truth) -> Vec<String> {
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
    if sentences(t.sentence).len() != 1 {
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
    let all = [t.sentence, &whole, &t.also.join(" ")].join(" ");
    claims(&all, truth).into_iter().for_each(&mut no);
    let got = |text: &str| {
        words(text)
            .iter()
            .any(|w| w.starts_with("dostal") || w == "received")
    };
    if truth.effect && !whole.contains("simul")
        || truth.effect && got(t.paragraph) && !t.paragraph.contains("simul")
    {
        no("tells of an effect and does not say that it was simulated".into());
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

    fn truth(scenario: &str) -> Truth {
        let sim = super::super::simulate(root(), scenario).unwrap();
        Truth::of(&sim.plan, &sim.scenario_json, &sim.trace.events)
    }

    /// The problems of the archive story after one change to its Czech text.
    fn refused(change: impl Fn(&mut Text)) -> String {
        let mut s = all()
            .into_iter()
            .find(|s| s.use_case == "archive-handover")
            .unwrap();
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
    fn a_hold_and_a_share_the_plan_does_not_set_are_refused() {
        // 3 days is in the plan, as the friends' time: as the hold it is false.
        let p = refused(|t| {
            t.setup = t.setup.replace("lhůta 24 hodin", "lhůta 3 dny");
            t.course = t.course.replace("24 hodin bez", "třídenní lhůta bez");
        });
        assert_eq!(p.matches("gives the hold a length").count(), 2, "{p}");
        let p = refused(|t| t.paragraph = t.paragraph.replace("dva ze tří", "jeden ze tří"));
        assert!(
            p.contains("says 'jeden ze tří serverů', but the plan sets another share of nodes"),
            "{p}"
        );
        let s = |t: &str| {
            shares(t)
                .into_iter()
                .map(|(_, who, k, n)| (who, k, n))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            s("Two of the three nodes, dvě ze tří cest, two of three of her friends; dva z nich"),
            [("nodes", 2, 3), ("ways", 2, 3), ("friends", 2, 3)]
        );
        assert_eq!(s("jeden z mnoha, one of"), []);
    }

    #[test]
    fn a_challenge_that_arrived_and_an_effect_not_called_simulated_are_refused() {
        let p = refused(|t| t.course += " Výzva k Janě prokazatelně došla.");
        assert!(p.contains("says the challenge arrived"), "{p}");
        let p = refused(|t| t.paragraph = t.paragraph.replace("v simulaci", "podle plánu"));
        assert!(p.contains("does not say that it was simulated"), "{p}");
    }

    #[test]
    fn a_promise_the_engine_does_not_keep_is_refused() {
        for said in [
            "Selhané doručení se zkusí znovu se stejným balíčkem.",
            "The plan records it and retries under the effect's rules.",
            "Plán může mít záložní konektor, třeba SMS.",
            "The plan can fall back to an email.",
            "Žádost vyprší a plán upozorní lidi, které jsi určil.",
        ] {
            assert_eq!(promises(said).len(), 1, "{said}");
        }
        for kept in [
            "Selhané doručení dnešní verze neopakuje.",
            "Today's version does not retry a failed delivery.",
            "Cyklus se zavřel a servery to zkusily znovu ve druhém kole.",
            "The plan has no fallback way.",
        ] {
            assert_eq!(promises(kept), Vec::<String>::new(), "{kept}");
        }
        let p = refused(|t| t.limit += " Zpráva se zkusí znovu.");
        assert!(p.contains("promises a retry"), "{p}");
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
        let p = refused(|t| {
            t.limit += " Jana možná zemřela, je mrtev, or is dead; a deadline is fine."
        });
        assert!(
            p.contains("says 'zemřela'") && p.contains("says 'mrtev'") && p.contains("says 'dead'"),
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
        assert_eq!(
            d("třídenní okno, sedmidenní čekání, dvanáct dní, každodenní život"),
            [4320, 10080, 17280]
        );
    }

    #[test]
    fn the_sheet_counts_equal_moments_and_leaves_out_what_a_rule_proposed() {
        let step = |at: &str, kind: &str, rule: &str, label: &str| json!({"offset": at, "kind": kind, "engine_rule": rule, "label": label});
        // The record names who spoke; the sheet counts what was said.
        let by = |who: &str| {
            let mut s = step("+10d1h", "accepted", "ack", &format!("agrees ({who})"));
            s["said"] = json!("agrees");
            s
        };
        let m = moments(&[
            step("+7d", "policy", "policy.accepted", "rule"),
            by("A"),
            by("B"),
            step("+11d", "outcome", "coordination.round_failed", "failed"),
            step("+11d", "status", "coordination.pause", "pause"),
        ]);
        let seen: Vec<String> = m
            .iter()
            .map(|x| format!("{} {} {}", x["offset"], x["label"], x["times"]).replace('"', ""))
            .collect();
        assert_eq!(seen, ["+10d1h agrees 2", "+11d failed 1", "+11d pause 1"]);
        assert!(moments(&[]).is_empty());
    }
}
