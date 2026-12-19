//! The registry against the catalog: every connector of `registry/connectors/` once, with the
//! same role and direction, and every pending one with the issue that builds it.
mod support;

use gf_connect::descriptor::{Direction, Runtime};
use gf_connect::registry::{self, Adapter, Connector, ALL};
use gf_connect::{ConnectorError, CONTRACT_VERSION};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// id to (role, family, slugs) as the catalog states them.
fn catalog() -> BTreeMap<String, (String, String, Vec<String>)> {
    let mut all = BTreeMap::new();
    for entry in std::fs::read_dir(root().join("registry/connectors")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let doc: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        for c in doc["connector"].as_array().unwrap() {
            let s = |k: &str| c[k].as_str().unwrap().to_string();
            let slugs = ["slug_cs", "slug_en"]
                .iter()
                .filter_map(|k| c.get(*k))
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            assert!(
                all.insert(s("id"), (s("role"), s("family"), slugs))
                    .is_none(),
                "{} twice in the catalog",
                s("id")
            );
        }
    }
    all
}

#[test]
fn the_registry_holds_every_connector_of_the_catalog_once() {
    let catalog = catalog();
    let ids: BTreeSet<&str> = ALL.iter().map(|c| c.descriptor().id).collect();
    assert_eq!(ids.len(), ALL.len(), "an id twice in the registry");
    assert_eq!(
        ids,
        catalog.keys().map(String::as_str).collect::<BTreeSet<_>>()
    );
    for c in ALL {
        let d = c.descriptor();
        let (role, family, slugs) = &catalog[d.id];
        assert_eq!(d.role, role, "{}", d.id);
        let direction = if family == "detection" {
            Direction::Inbound
        } else {
            Direction::Outbound
        };
        assert_eq!(d.direction, direction, "{}", d.id);
        for slug in slugs.iter().filter(|s| *s != d.id) {
            assert!(
                d.aliases.contains(&slug.as_str()),
                "{} answers to {slug}",
                d.id
            );
        }
        assert_eq!(d.contract, CONTRACT_VERSION);
    }
}

#[test]
fn no_two_connectors_answer_to_one_name() {
    let mut names = BTreeMap::new();
    for c in ALL {
        let d = c.descriptor();
        for name in std::iter::once(&d.id).chain(d.aliases) {
            if let Some(other) = names.insert(*name, d.id) {
                panic!("{name} names {other} and {}", d.id);
            }
        }
    }
}

#[test]
fn a_built_connector_declares_what_it_does_and_a_pending_one_nothing() {
    for c in ALL {
        match c {
            Connector::Built {
                descriptor: d,
                adapter,
            } => {
                assert!(
                    d.config_version >= 1 && !d.capabilities.is_empty() && !d.runtimes.is_empty(),
                    "{}",
                    d.id
                );
                assert!(
                    d.limits.max_body_bytes > 0 && d.limits.per_minute > 0 && d.limits.attempts > 0,
                    "{}",
                    d.id
                );
                let reads = matches!(adapter, Adapter::In(_));
                assert_eq!(reads, d.direction == Direction::Inbound, "{}", d.id);
                // A connector that states a proof reads replies on a channel.
                assert!(d.proof.is_none() || reads && d.channels, "{}", d.id);
                assert!(reads || !d.channels, "{}: a sender names no channels", d.id);
                if d.awaits.is_empty() {
                    assert_eq!(
                        c.status(),
                        serde_json::json!({"state": "built", "operational": true, "awaits": []}),
                        "{}",
                        d.id
                    );
                } else {
                    // What it waits for is said, it claims not to be operational, and nothing
                    // runs it on a host.
                    assert_eq!(
                        c.status(),
                        serde_json::json!({"state": "built", "operational": false, "awaits": ["signed-bindings"]}),
                        "{}",
                        d.id
                    );
                    assert_eq!(d.runtimes, [Runtime::Simulator], "{}", d.id);
                }
            }
            Connector::Pending {
                descriptor: d,
                issue,
                blocker,
            } => {
                assert!(
                    d.capabilities.is_empty() && d.runtimes.is_empty() && d.settings.is_empty(),
                    "{}",
                    d.id
                );
                assert_eq!(d.config_version, 0);
                assert!(!blocker.is_empty());
                assert_eq!(c.status()["issue"], *issue);
                // The issue exists and is this connector's.
                let text = std::fs::read_to_string(
                    root().join(format!(".ai/repo/project/issues/{issue}.yaml")),
                )
                .unwrap();
                assert!(
                    text.contains(&format!("slug: \"connector-{}\"", d.id)),
                    "{issue} is not {}'s issue",
                    d.id
                );
                let waits = text.lines().find(|l| l.starts_with("depends_on:")).unwrap();
                for dep in ["I0301", "I0302", "I0303", "I0304", "I0098"] {
                    assert_eq!(
                        waits.contains(dep),
                        blocker.contains(dep),
                        "{}: {blocker} against {waits}",
                        d.id
                    );
                }
            }
        }
    }
    let built = ALL
        .iter()
        .filter(|c| matches!(c, Connector::Built { .. }))
        .count();
    assert_eq!((built, ALL.len()), (38, 60));
}

#[test]
fn a_connector_is_found_by_its_id_or_alias_and_refused_when_pending() {
    assert_eq!(
        registry::find("oznameni-tymu").unwrap().descriptor().id,
        "team-notification"
    );
    assert!(registry::find("nobody").is_none());
    assert_eq!(
        registry::connector_in(ALL, "nobody").err(),
        Some(ConnectorError::validation("no connector nobody"))
    );
    let e = registry::connector_in(ALL, "passkey-webauthn")
        .err()
        .unwrap();
    assert_eq!(e.code(), "denied");
    assert!(
        e.to_string()
            .contains("passkey-webauthn is not built (I0313"),
        "{e}"
    );
    assert!(registry::connector_in(ALL, "podepsany-webhook").is_ok());
}
