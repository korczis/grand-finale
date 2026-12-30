//! A Lean theorem for every connector's rules (`formal/GrandFinale/GrandFinale/Connectors.lean`),
//! derived from its `rules.rhai`: which configurations they accept, exactly. The shared checks are
//! modelled and proved by hand in `Rules.lean`; a connector's rules are a sum of them, so its
//! theorem is written from that sum, and each case of its `config.toml` is decided by the model too.
//! Rules that do more than add up shared checks get no theorem, which the matrix of connectors
//! (`cargo xtask connectors --matrix --check`) refuses.

use crate::modules::{Case, Modules};
use std::fmt::Write;

pub const LEAN: &str = "formal/GrandFinale/GrandFinale/Connectors.lean";

/// A shared check as `Rules.lean` models it.
struct Check {
    name: &'static str,
    /// How many settings it reads.
    settings: usize,
    /// The lists of the binding it reads, for one that reads no setting.
    lists: &'static str,
    /// Whether it trims, and so takes a notion of white space.
    trims: bool,
    /// When it finds nothing: `$1` and `$2` are its settings.
    accepts: &'static str,
}

const CHECKS: [Check; 7] = [
    Check {
        name: "common",
        settings: 0,
        lists: "channels addresses",
        trims: false,
        accepts: "(channels.Nodup ∧ addresses.Nodup)",
    },
    Check {
        name: "distinct",
        settings: 2,
        lists: "",
        trims: false,
        accepts: "($1 = [] ∨ $1 ≠ $2)",
    },
    Check {
        name: "worded",
        settings: 1,
        lists: "",
        trims: true,
        accepts: "(($1 = [] ∨ trim ws $1 ≠ []) ∧ $1.length ≤ 40)",
    },
    Check {
        name: "attesters",
        settings: 1,
        lists: "",
        trims: true,
        accepts: "(people ws $1).Nodup",
    },
    Check {
        name: "source",
        settings: 1,
        lists: "",
        trims: false,
        accepts: "(∀ c ∈ $1, plain c = true)",
    },
    Check {
        name: "named",
        settings: 1,
        lists: "",
        trims: false,
        accepts:
            "($1 ≠ [] ∧ $1.length ≤ 64 ∧ (∀ c ∈ $1.head?, opens c = true) ∧ ∀ c ∈ $1.tail, follows c = true)",
    },
    Check {
        name: "one_successor",
        settings: 0,
        lists: "addresses",
        trims: false,
        accepts: "addresses.length ≤ 1",
    },
];

/// One term of the sum: a shared check and the settings it reads.
type Term = (&'static Check, Vec<String>);

/// The sum `fn check(c) { ... }` returns, or nothing when it is more than a sum of shared checks.
fn terms(rules: &str) -> Option<Vec<Term>> {
    let code: String = rules
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .flat_map(|l| l.chars().filter(|c| !c.is_whitespace()))
        .collect();
    let sum = code.strip_prefix("fncheck(c){")?.strip_suffix('}')?;
    sum.split('+').map(term).collect()
}

fn term(text: &str) -> Option<Term> {
    let (name, args) = text.strip_suffix(')')?.split_once('(')?;
    let check = CHECKS.iter().find(|c| c.name == name)?;
    // The binding itself, a setting's value (`c.prefix`) or a setting's name (`"account"`).
    let settings: Vec<String> = args
        .split(',')
        .filter(|a| *a != "c")
        .map(|a| {
            a.strip_prefix("c.")
                .or_else(|| a.strip_prefix('"')?.strip_suffix('"'))
        })
        .map(|a| a.filter(|a| a.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')))
        .map(|a| a.map(str::to_string))
        .collect::<Option<_>>()?;
    (settings.len() == check.settings).then_some((check, settings))
}

/// The theorem of a connector, as the matrix and a reader name it.
pub fn theorem(id: &str) -> String {
    format!("{}_accepts", id.replace('-', "_"))
}

/// A setting as a parameter: `the_prefix`, because `prefix` is a word of Lean.
fn parameter(setting: &str) -> String {
    format!("the_{setting}")
}

fn text(s: &str) -> String {
    format!("{s:?}.toList")
}

fn list<'a>(values: impl Iterator<Item = &'a String>) -> String {
    let values: Vec<String> = values.map(|v| text(v)).collect();
    format!("[{}]", values.join(", "))
}

fn case(id: &str, trims: bool, settings: &[String], k: &Case) -> String {
    let ws = if trims { " Char.isWhitespace" } else { "" };
    let mut call = format!(
        "{}{ws} {} {}",
        id.replace('-', "_"),
        list(k.channels.iter()),
        list(k.recipients.values())
    );
    for s in settings {
        let given = k.settings.get(s).map(String::as_str).unwrap_or_default();
        let _ = write!(call, " {}", text(given));
    }
    let refused: Vec<String> = k.refused.iter().map(|r| format!(".{r}")).collect();
    format!(
        "\n/-- Case: {}. -/\nexample : {call} =\n    [{}] := by decide\n",
        k.name,
        refused.join(", ")
    )
}

/// A connector's rules in Lean, their theorem and their cases.
fn connector(id: &str, terms: &[Term], cases: &[Case]) -> String {
    let name = id.replace('-', "_");
    let trims = terms.iter().any(|(c, _)| c.trims);
    let mut settings: Vec<String> = Vec::new();
    for s in terms.iter().flat_map(|(_, s)| s) {
        if !settings.contains(s) {
            settings.push(s.clone());
        }
    }
    let own: Vec<String> = settings.iter().map(|s| parameter(s)).collect();
    let mut params = String::new();
    let mut args = String::new();
    if trims {
        params += " (ws : Char → Bool)";
        args += " ws";
    }
    params += " (channels addresses : List Text)";
    args += " channels addresses";
    if !own.is_empty() {
        let _ = write!(params, " ({} : Text)", own.join(" "));
        let _ = write!(args, " {}", own.join(" "));
    }
    let (mut sum, mut accepts, mut lemmas) = (Vec::new(), Vec::new(), vec![name.clone()]);
    if terms.len() > 1 {
        lemmas.push("List.append_eq_nil_iff".into());
    }
    for (check, read) in terms {
        let read: Vec<String> = read.iter().map(|s| parameter(s)).collect();
        let given = match check.settings {
            0 => check.lists.to_string(),
            _ if check.trims => format!("ws {}", read.join(" ")),
            _ => read.join(" "),
        };
        sum.push(format!("{} {given}", check.name));
        let mut when = check.accepts.to_string();
        for (i, r) in read.iter().enumerate() {
            when = when.replace(&format!("${}", i + 1), r);
        }
        accepts.push(when);
        let lemma = format!("{}_accepts", check.name);
        if !lemmas.contains(&lemma) {
            lemmas.push(lemma);
        }
    }
    // `++` groups to the left, and so does what it proves.
    let accepts = accepts.into_iter().reduce(|a, b| format!("({a} ∧ {b})"));
    let mut s = format!(
        "\n/-- `modules/connectors/{id}/rules.rhai`. -/\ndef {name}{params} : List Code :=\n  {}\n\n\
         /-- The configurations the rules of `{id}` accept, exactly. -/\ntheorem {}{params} :\n    \
         {name}{args} = [] ↔\n      {} := by\n  simp only [{}]\n",
        sum.join(" ++ "),
        theorem(id),
        accepts.unwrap_or_default(),
        lemmas.join(", ")
    );
    for k in cases {
        s += &case(id, trims, &settings, k);
    }
    s
}

/// `Connectors.lean`: every connector whose rules the model reads.
pub fn lean(m: &Modules) -> String {
    let mut s = String::from(
        "import GrandFinale.Rules\n\n/-!\n# The rules of every connector\n\n\
         For each built connector: its rules as a sum of the shared checks, the theorem that says which\n\
         configurations they accept, and the cases of its `config.toml`, decided by the same model.\n\
         Generated by `cargo xtask gen` from `modules/connectors/`; do not edit.\n-/\n\n\
         namespace GrandFinale.Connectors\n\nopen GrandFinale.Rules\n",
    );
    for (id, c) in &m.configs {
        if let Some(terms) = terms(&c.rules) {
            s += &connector(id, &terms, &c.cases);
        }
    }
    s + "\nend GrandFinale.Connectors\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn read(rules: &str) -> Option<Vec<(&'static str, Vec<String>)>> {
        terms(rules).map(|t| t.into_iter().map(|(c, s)| (c.name, s)).collect())
    }

    #[test]
    fn rules_are_read_as_a_sum_of_shared_checks_and_anything_else_is_not() {
        let sum = "// why\nfn check(c) {\n    common(c)\n        + distinct(c, \"a\", \"b_c\")\n        + worded(c.prefix)\n}\n";
        let settings = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            read(sum).unwrap(),
            [
                ("common", settings(&[])),
                ("distinct", settings(&["a", "b_c"])),
                ("worded", settings(&["prefix"])),
            ]
        );
        for more in [
            "let found = common(c); found",
            "common(c) + moon(c.a)",
            "common(c) + distinct(c, \"a\")",
            "common(c) + worded(c.a.b)",
            "common(c) + worded(\"a)",
            "common(c) + worded",
            "[]",
        ] {
            assert_eq!(read(&format!("fn check(c) {{ {more} }}")), None, "{more}");
        }
        assert_eq!(read("fn other(c) { common(c) }"), None);
    }

    #[test]
    fn a_theorem_says_what_the_sum_says_and_a_case_is_decided_by_it() {
        let sum = terms("fn check(c) { common(c) + distinct(c, \"key\", \"account\") }").unwrap();
        let case = Case {
            name: "one for both".into(),
            refused: vec!["same_reference".into()],
            channels: vec!["ch.one".into()],
            recipients: BTreeMap::new(),
            settings: BTreeMap::from([("key".into(), "k".into())]),
        };
        let s = connector("a-b", &sum, std::slice::from_ref(&case));
        for part in [
            "def a_b (channels addresses : List Text) (the_key the_account : Text) : List Code :=\n  common channels addresses ++ distinct the_key the_account\n",
            "theorem a_b_accepts ",
            "((channels.Nodup ∧ addresses.Nodup) ∧ (the_key = [] ∨ the_key ≠ the_account)) := by\n  simp only [a_b, List.append_eq_nil_iff, common_accepts, distinct_accepts]\n",
            "example : a_b [\"ch.one\".toList] [] \"k\".toList \"\".toList =\n    [.same_reference] := by decide",
        ] {
            assert!(s.contains(part), "{part}\nis not in\n{s}");
        }
        let one =
            terms("fn check(c) { common(c) + named(c.resource) + one_successor(c) }").unwrap();
        let s = connector("o", &one, &[]);
        assert!(
            s.contains(":=\n  common channels addresses ++ named the_resource ++ one_successor addresses\n"),
            "{s}"
        );
        assert!(s.contains("∧ addresses.length ≤ 1) := by\n"), "{s}");
        let one = terms("fn check(c) { worded(c.prefix) }").unwrap();
        let s = connector("w", &one, &[case]);
        assert!(s.contains("simp only [w, worded_accepts]"), "{s}");
        assert!(s.contains("w Char.isWhitespace [\"ch.one\".toList]"), "{s}");
    }
}
