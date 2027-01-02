//! The home page's first decision (I0432): the demonstration it opens with, the three needs it
//! starts a visitor from, the runs that show control over a plan, the questions of trust, and the
//! pilot request on GitHub. Everything is read from `registry/site.toml`; this module judges it and
//! writes the pilot's issue forms, so the site and the form never name different needs.

use serde::Deserialize;

use super::Lang;

/// The demonstration: the runs of one plan, and the one the hero's button plays.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demo {
    /// The use case whose run the hero's button plays; one of `variant`.
    pub play: String,
    pub variant: Vec<Variant>,
}

/// One run of the demonstration: what the reader chooses, and the use case that plays it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub use_case: String,
    pub cs: VariantText,
    pub en: VariantText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantText {
    /// What happens, said by the reader: "I answer the challenge".
    pub choice: String,
}

impl Variant {
    pub fn get(&self, lang: &str) -> &VariantText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

/// A need the home page starts a visitor from, and the audiences whose stories answer it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    pub id: String,
    pub audiences: Vec<String>,
    pub cs: NeedText,
    pub en: NeedText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeedText {
    pub title: String,
    pub text: String,
}

impl Need {
    pub fn get(&self, lang: &str) -> &NeedText {
        if lang == "cs" {
            &self.cs
        } else {
            &self.en
        }
    }
}

/// The use cases whose runs show what a reader keeps in hand: a late reply, an uncertain state,
/// the hold, a stand-down.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub use_cases: Vec<String>,
}

/// The questions of the trust section, by the id of their `[[faq]]`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trust {
    pub faq: Vec<String>,
}

/// The pilot request's issue form, in each language.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotText {
    /// The file name under .github/ISSUE_TEMPLATE/ the site links.
    pub form: String,
    pub name: String,
    pub about: String,
    pub issue_title: String,
    pub intro: String,
    pub need: String,
    pub other: String,
    pub situation: String,
    pub situation_hint: String,
    pub tried: String,
    pub public: String,
    pub public_ok: String,
}

pub type Pilot = Lang<PilotText>;

/// The steps that decide a run, from the challenge to its effect: what the home page explains.
pub const DECIDING: [&str; 6] = [
    "challenge.issued",
    "window.elapsed_healthy",
    "attestation.escalated",
    "quorum.met",
    "coordination.agreed",
    "effect.simulated_release",
];

/// The run the home page explains: the first use case whose run takes every deciding step. A use
/// case has a page of its own, so what the chart shows is what the link beside it opens.
pub fn explained<'a, U>(mut runs: impl Iterator<Item = (U, Vec<&'a str>)>) -> Option<U> {
    runs.find(|(_, rules)| DECIDING.iter().all(|d| rules.contains(d)))
        .map(|(u, _)| u)
}

/// A text with its count filled in: `{n:run|runs}` is the number in words and the noun in the form
/// that goes with it (Czech has three: one, two to four, five and more). `{N:...}` opens a sentence.
pub fn counted(text: &str, n: usize, lang: &str) -> String {
    let Some((before, rest)) = text.split_once("{n:").or_else(|| text.split_once("{N:")) else {
        return text.to_string();
    };
    let (forms, after) = rest.split_once('}').unwrap_or((rest, ""));
    let forms: Vec<&str> = forms.split('|').collect();
    let at = match (n, lang) {
        (1, _) => 0,
        (2..=4, _) | (_, "en") => 1,
        _ => 2,
    };
    let words = match lang {
        "cs" => ["jeden", "dva", "tři", "čtyři", "pět", "šest"],
        _ => ["one", "two", "three", "four", "five", "six"],
    };
    let word = n.checked_sub(1).and_then(|i| words.get(i));
    let mut word = word.map_or_else(|| n.to_string(), |w| w.to_string());
    if text.contains("{N:") {
        let first: String = word.chars().take(1).flat_map(char::to_uppercase).collect();
        word = format!("{first}{}", word.chars().skip(1).collect::<String>());
    }
    let noun = forms.get(at).or(forms.last()).unwrap_or(&"");
    format!("{before}{word} {noun}{after}")
}

/// What the registry knows, for judging the home page's tables without the whole registry.
pub struct Known<'a> {
    pub use_cases: &'a [&'a str],
    pub audiences: &'a [&'a str],
    pub faq: &'a [&'a str],
    /// The plan a use case's run plays.
    pub plan_of: &'a dyn Fn(&str) -> Option<String>,
    /// A question's answer in a language, to refuse one that is not plain text.
    pub answer: &'a dyn Fn(&str, &str) -> Option<String>,
}

/// Why the home page's first decision cannot be shown as the registry states it.
pub fn problems(
    demo: &Demo,
    needs: &[Need],
    control: &Control,
    trust: &Trust,
    known: &Known,
) -> Vec<String> {
    let mut probs = Vec::new();
    let at = "registry/site.toml";
    // The demonstration: two runs at least, known, of one plan, and the played one among them.
    if demo.variant.len() < 2 {
        probs.push(format!(
            "{at} [demo]: one run shows no choice; name two variants at least"
        ));
    }
    let mut plans: Vec<(String, String)> = Vec::new();
    for v in &demo.variant {
        if !known.use_cases.contains(&v.use_case.as_str()) {
            probs.push(format!("{at} [demo]: unknown use case '{}'", v.use_case));
            continue;
        }
        if let Some(plan) = (known.plan_of)(&v.use_case) {
            plans.push((v.use_case.clone(), plan));
        }
        for lang in ["cs", "en"] {
            if v.get(lang).choice.trim().is_empty() {
                probs.push(format!(
                    "{at} [demo] '{}' ({lang}): incomplete translation",
                    v.use_case
                ));
            }
        }
    }
    if let Some((first, plan)) = plans.first() {
        for (u, p) in &plans[1..] {
            if p != plan {
                probs.push(format!(
                    "{at} [demo]: '{u}' plays the plan '{p}' and '{first}' the plan '{plan}'; \
                     the demonstration shows one plan"
                ));
            }
        }
    }
    if !demo.variant.iter().any(|v| v.use_case == demo.play) {
        probs.push(format!(
            "{at} [demo]: play '{}' is not one of its variants",
            demo.play
        ));
    }
    // The needs: every audience in exactly one, each known, each translated.
    let mut ids: Vec<&str> = Vec::new();
    for n in needs {
        if ids.contains(&n.id.as_str()) {
            probs.push(format!("{at} [[need]]: '{}' twice", n.id));
        }
        ids.push(&n.id);
        if n.audiences.is_empty() {
            probs.push(format!("{at} [[need]] '{}': names no audience", n.id));
        }
        for a in &n.audiences {
            if !known.audiences.contains(&a.as_str()) {
                probs.push(format!("{at} [[need]] '{}': unknown audience '{a}'", n.id));
            }
        }
        for lang in ["cs", "en"] {
            let t = n.get(lang);
            if t.title.trim().is_empty() || t.text.trim().is_empty() {
                probs.push(format!(
                    "{at} [[need]] '{}' ({lang}): incomplete translation",
                    n.id
                ));
            }
        }
    }
    for a in known.audiences {
        let holders: Vec<&str> = needs
            .iter()
            .filter(|n| n.audiences.iter().any(|x| x == a))
            .map(|n| n.id.as_str())
            .collect();
        match holders.len() {
            1 => {}
            0 => probs.push(format!(
                "{at} [[need]]: the audience '{a}' belongs to no need, so the home page never leads to it"
            )),
            _ => probs.push(format!(
                "{at} [[need]]: the audience '{a}' belongs to {}",
                holders.join(" and ")
            )),
        }
    }
    // Control and trust: known ids, and answers a card can show as they are.
    if control.use_cases.is_empty() {
        probs.push(format!("{at} [control]: names no use case"));
    }
    for u in &control.use_cases {
        if !known.use_cases.contains(&u.as_str()) {
            probs.push(format!("{at} [control]: unknown use case '{u}'"));
        }
    }
    for q in &trust.faq {
        if !known.faq.contains(&q.as_str()) {
            probs.push(format!("{at} [trust]: unknown question '{q}'"));
            continue;
        }
        for lang in ["cs", "en"] {
            if (known.answer)(q, lang).is_some_and(|a| a.contains("](")) {
                probs.push(format!(
                    "{at} [trust]: the answer to '{q}' ({lang}) carries a link, and its card shows plain text"
                ));
            }
        }
    }
    probs
}

/// A YAML scalar: a double-quoted string, whose escapes are JSON's.
fn scalar(s: &str) -> String {
    serde_json::to_string(s).expect("a string serializes")
}

/// The pilot request's GitHub issue form in one language: its intro, the needs of the home page as
/// a choice, the situation, what the demo left unclear and the consent that it is public.
/// `demo` is the address of the run the home page plays.
pub fn issue_form(p: &PilotText, needs: &[&str], demo: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Generated by `cargo xtask gen` from registry/site.toml ([pilot], [[need]]); edit the registry,\n\
         # not this file. The pilot request the home page links (I0432, ADR 0022). The site itself\n\
         # collects nothing.\n\
         name: {}\ndescription: {}\ntitle: {}\nbody:\n",
        scalar(&p.name),
        scalar(&p.about),
        scalar(&p.issue_title)
    ));
    out.push_str(&format!(
        "  - type: markdown\n    attributes:\n      value: {}\n",
        scalar(&p.intro)
    ));
    out.push_str(&format!(
        "  - type: dropdown\n    id: need\n    attributes:\n      label: {}\n      options:\n",
        scalar(&p.need)
    ));
    for n in needs.iter().copied().chain([p.other.as_str()]) {
        out.push_str(&format!("        - {}\n", scalar(n)));
    }
    out.push_str("    validations:\n      required: true\n");
    out.push_str(&format!(
        "  - type: textarea\n    id: situation\n    attributes:\n      label: {}\n      description: {}\n    validations:\n      required: true\n",
        scalar(&p.situation),
        scalar(&p.situation_hint)
    ));
    out.push_str(&format!(
        "  - type: textarea\n    id: tried\n    attributes:\n      label: {}\n      description: {}\n",
        scalar(&p.tried),
        scalar(demo)
    ));
    out.push_str(&format!(
        "  - type: checkboxes\n    id: public\n    attributes:\n      label: {}\n      options:\n        - label: {}\n          required: true\n",
        scalar(&p.public),
        scalar(&p.public_ok)
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> VariantText {
        VariantText { choice: s.into() }
    }

    fn variant(u: &str) -> Variant {
        Variant {
            use_case: u.into(),
            cs: text("volba"),
            en: text("choice"),
        }
    }

    fn need(id: &str, audiences: &[&str]) -> Need {
        let t = || NeedText {
            title: "t".into(),
            text: "x".into(),
        };
        Need {
            id: id.into(),
            audiences: audiences.iter().map(|a| a.to_string()).collect(),
            cs: t(),
            en: t(),
        }
    }

    fn judge(demo: &Demo, needs: &[Need], control: &[&str], trust: &[&str]) -> Vec<String> {
        let plan_of = |u: &str| Some(if u == "other-plan" { "b" } else { "a" }.to_string());
        let answer =
            |q: &str, _: &str| Some(if q == "linked" { "[x](out:y)" } else { "plain" }.to_string());
        let known = Known {
            use_cases: &["a", "b", "c", "other-plan"],
            audiences: &["p", "q"],
            faq: &["ready", "linked"],
            plan_of: &plan_of,
            answer: &answer,
        };
        problems(
            demo,
            needs,
            &Control {
                use_cases: control.iter().map(|s| s.to_string()).collect(),
            },
            &Trust {
                faq: trust.iter().map(|s| s.to_string()).collect(),
            },
            &known,
        )
    }

    fn demo(play: &str, variants: &[&str]) -> Demo {
        Demo {
            play: play.into(),
            variant: variants.iter().map(|u| variant(u)).collect(),
        }
    }

    #[test]
    fn a_whole_home_page_passes() {
        let needs = [need("one", &["p"]), need("two", &["q"])];
        assert_eq!(
            judge(&demo("b", &["a", "b"]), &needs, &["c"], &["ready"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_registry_passes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let reg = super::super::Registry::load(&root).expect("registry");
        let s = &reg.site;
        assert!(s.demo.variant.len() >= 2);
        assert_eq!(s.need.len(), 3, "the home page starts from three needs");
        let every: usize = s.need.iter().map(|n| n.audiences.len()).sum();
        assert_eq!(every, reg.audiences.len());
    }

    #[test]
    fn a_demonstration_of_two_plans_or_one_run_is_refused() {
        let needs = [need("one", &["p", "q"])];
        let p = judge(&demo("a", &["a", "other-plan"]), &needs, &["c"], &["ready"]);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("the demonstration shows one plan"), "{p:?}");
        let p = judge(&demo("a", &["a"]), &needs, &["c"], &["ready"]);
        assert!(p[0].contains("one run shows no choice"), "{p:?}");
    }

    #[test]
    fn an_unknown_variant_or_a_play_outside_them_is_refused() {
        let needs = [need("one", &["p", "q"])];
        let p = judge(&demo("x", &["a", "nope"]), &needs, &["c"], &["ready"]);
        assert_eq!(
            p,
            vec![
                "registry/site.toml [demo]: unknown use case 'nope'".to_string(),
                "registry/site.toml [demo]: play 'x' is not one of its variants".to_string(),
            ]
        );
    }

    #[test]
    fn a_choice_missing_a_language_is_refused() {
        let mut d = demo("a", &["a", "b"]);
        d.variant[1].en.choice = " ".into();
        let p = judge(&d, &[need("one", &["p", "q"])], &["c"], &["ready"]);
        assert_eq!(
            p,
            vec!["registry/site.toml [demo] 'b' (en): incomplete translation".to_string()]
        );
    }

    #[test]
    fn every_audience_belongs_to_exactly_one_need() {
        let d = demo("a", &["a", "b"]);
        let p = judge(&d, &[need("one", &["p"])], &["c"], &["ready"]);
        assert_eq!(p.len(), 1);
        assert!(p[0].contains("'q' belongs to no need"), "{p:?}");
        let p = judge(
            &d,
            &[need("one", &["p", "q"]), need("two", &["q", "r"])],
            &["c"],
            &["ready"],
        );
        assert!(
            p.iter().any(|x| x.contains("'q' belongs to one and two")),
            "{p:?}"
        );
        assert!(
            p.iter().any(|x| x.contains("unknown audience 'r'")),
            "{p:?}"
        );
    }

    #[test]
    fn the_explained_run_is_the_first_that_takes_every_deciding_step() {
        let all = DECIDING.to_vec();
        let runs = [
            ("short", all[..5].to_vec()),
            ("whole", all.clone()),
            ("later", all),
        ];
        assert_eq!(explained(runs.clone().into_iter()), Some("whole"));
        assert_eq!(explained(runs.into_iter().take(1)), None);
    }

    #[test]
    fn a_count_is_said_in_words_with_its_noun() {
        let cs = "Plán, {n:průběh|průběhy|průběhů}.";
        for (n, said) in [
            (1, "Plán, jeden průběh."),
            (3, "Plán, tři průběhy."),
            (5, "Plán, pět průběhů."),
            (12, "Plán, 12 průběhů."),
            (0, "Plán, 0 průběhů."),
        ] {
            assert_eq!(counted(cs, n, "cs"), said);
        }
        let en = "{N:starting point|starting points}. Each";
        assert_eq!(counted(en, 1, "en"), "One starting point. Each");
        assert_eq!(counted(en, 7, "en"), "7 starting points. Each");
        assert_eq!(counted("No count", 3, "en"), "No count");
    }

    #[test]
    fn a_need_twice_empty_or_untranslated_is_refused() {
        let d = demo("a", &["a", "b"]);
        let mut half = need("two", &[]);
        half.cs.text = String::new();
        let p = judge(
            &d,
            &[need("one", &["p", "q"]), need("one", &[]), half],
            &["c"],
            &["ready"],
        );
        assert!(p.iter().any(|x| x.contains("'one' twice")), "{p:?}");
        assert!(
            p.iter().any(|x| x.contains("'two': names no audience")),
            "{p:?}"
        );
        assert!(
            p.iter()
                .any(|x| x.contains("'two' (cs): incomplete translation")),
            "{p:?}"
        );
    }

    #[test]
    fn unknown_control_runs_and_questions_are_refused() {
        let d = demo("a", &["a", "b"]);
        let needs = [need("one", &["p", "q"])];
        let p = judge(&d, &needs, &[], &["nope", "linked"]);
        assert_eq!(
            p,
            vec![
                "registry/site.toml [control]: names no use case".to_string(),
                "registry/site.toml [trust]: unknown question 'nope'".to_string(),
                "registry/site.toml [trust]: the answer to 'linked' (cs) carries a link, and its card shows plain text".to_string(),
                "registry/site.toml [trust]: the answer to 'linked' (en) carries a link, and its card shows plain text".to_string(),
            ]
        );
        let p = judge(&d, &needs, &["zzz"], &["ready"]);
        assert_eq!(
            p,
            vec!["registry/site.toml [control]: unknown use case 'zzz'".to_string()]
        );
    }

    #[test]
    fn the_issue_form_offers_every_need_and_quotes_what_it_says() {
        let p = PilotText {
            form: "pilot.yml".into(),
            name: "I want a pilot".into(),
            about: "About: \"quoted\"".into(),
            issue_title: "Pilot: ".into(),
            intro: "**Public.**\n\nSecond".into(),
            need: "What do you need?".into(),
            other: "Something else".into(),
            situation: "Which?".into(),
            situation_hint: "Hint".into(),
            tried: "Tried?".into(),
            public: "Before".into(),
            public_ok: "I know".into(),
        };
        let y = issue_form(&p, &["Need one", "Need two"], "https://example.org/demo/");
        assert!(y.contains("name: \"I want a pilot\"\n"), "{y}");
        assert!(
            y.contains("description: \"About: \\\"quoted\\\"\"\n"),
            "{y}"
        );
        assert!(y.contains("value: \"**Public.**\\n\\nSecond\"\n"), "{y}");
        assert!(y.contains(
            "        - \"Need one\"\n        - \"Need two\"\n        - \"Something else\"\n"
        ));
        assert!(
            y.contains("description: \"https://example.org/demo/\"\n"),
            "{y}"
        );
        assert!(
            y.contains("        - label: \"I know\"\n          required: true\n"),
            "{y}"
        );
        assert!(!y.contains("email"), "the form asks for no e-mail");
    }
}
