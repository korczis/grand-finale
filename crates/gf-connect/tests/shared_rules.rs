//! The shared checks of `modules/connectors/shared/rules.rhai`, as the sandbox runs them, against
//! what the Lean theorems say of them (`formal/GrandFinale/GrandFinale/Rules.lean`): on random
//! configurations a check finds nothing exactly when its `_accepts` theorem says so. The proofs are
//! about a model written by hand; this is what holds the model to the code beyond the stated cases.

use gf_connect::binding::Binding;
use gf_connect::modules::Module;
use gf_connect::registry;
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

/// `List.Nodup`.
fn nodup(list: &[String]) -> bool {
    list.iter().collect::<BTreeSet<_>>().len() == list.len()
}

/// The codes a sum of shared checks finds for a binding of `id`, whose settings the rules read.
fn found(id: &str, rules: &'static str, b: Binding) -> Vec<&'static str> {
    let d = registry::find(id).unwrap().descriptor();
    let m = Module {
        id: "shared",
        rules,
        refusals: &[],
    };
    m.judge(d, &b).iter().map(|p| p.code).collect()
}

fn binding(channels: &[String], addresses: &[String], settings: &[(&str, &str)]) -> Binding {
    let to = addresses.iter().enumerate();
    Binding {
        schema: String::new(),
        connector: String::new(),
        config_version: 1,
        plan_digest: String::new(),
        channels: channels.to_vec(),
        recipients: to.map(|(i, a)| (format!("r.{i:02}"), a.clone())).collect(),
        settings: settings
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// Few values, so that they often meet.
fn values() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec("[ab]{0,2}", 0..5)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn common_accepts(channels in values(), addresses in values()) {
        let codes = found("email-check-in", "fn check(c) { common(c) }", binding(&channels, &addresses, &[]));
        prop_assert_eq!(codes.is_empty(), nodup(&channels) && nodup(&addresses));
        prop_assert_eq!(codes.contains(&"channel_twice"), !nodup(&channels));
        prop_assert_eq!(codes.contains(&"shared_address"), !nodup(&addresses));
    }

    #[test]
    fn distinct_accepts(a in "[ab]{0,2}", b in "[ab]{0,2}") {
        let rules = "fn check(c) { distinct(c, \"signing_secret\", \"account\") }";
        let codes = found("email-check-in", rules, binding(&[], &[], &[("signing_secret", &a), ("account", &b)]));
        prop_assert_eq!(codes.is_empty(), a.is_empty() || a != b);
    }

    #[test]
    fn worded_accepts(words in "[ \t\u{a0}xž]{0,3}|[ xž]{36,44}") {
        let codes = found("team-notification", "fn check(c) { worded(c.prefix) }", binding(&[], &[], &[("prefix", &words)]));
        let accepted = (words.is_empty() || !words.trim().is_empty()) && words.chars().count() <= 40;
        prop_assert_eq!(codes.is_empty(), accepted, "{:?}: {:?}", words, codes);
    }

    #[test]
    fn attesters_accepts(names in "([ab ]{0,2},){0,4}[ab ]{0,2}") {
        let codes = found("trusted-friend-attestation", "fn check(c) { attesters(c.attesters) }", binding(&[], &[], &[("attesters", &names)]));
        let people: Vec<String> = names.split(',').map(|n| n.trim().to_string()).collect();
        prop_assert_eq!(codes.is_empty(), nodup(&people), "{:?}: {:?}", names, codes);
    }

    #[test]
    fn source_accepts(name in "[a-c0-2.-]{0,6}|[a-cA-C .,_ž-]{0,3}") {
        let codes = found("scheduled-heartbeat", "fn check(c) { source(c.source) }", binding(&[], &[], &[("source", &name)]));
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-';
        prop_assert_eq!(codes.is_empty(), name.chars().all(plain), "{:?}: {:?}", name, codes);
    }

    #[test]
    fn named_accepts(name in "[a-c0-2._-]{0,6}|[a-cA-C ./ž-]{0,3}|[a-c][a-c0]{61,65}") {
        let codes = found("collaborator-access", "fn check(c) { named(c.resource) }", binding(&[], &[], &[("resource", &name)]));
        let follows = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
        let accepted = name.chars().count() <= 64
            && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && name.chars().skip(1).all(follows);
        prop_assert_eq!(codes.is_empty(), accepted, "{:?}: {:?}", name, codes);
    }

    #[test]
    fn one_successor_accepts(addresses in values()) {
        let codes = found("repository-succession", "fn check(c) { one_successor(c) }", binding(&[], &addresses, &[]));
        prop_assert_eq!(codes.is_empty(), addresses.len() <= 1, "{:?}", codes);
    }
}
