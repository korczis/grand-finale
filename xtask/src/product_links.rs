//! The product's declared links, read from the registries and joined to one run's results:
//! a rule names its source, function, test and test files (`registry/rules.toml`), an invariant
//! its Lean theorem and Rust tests (`formal/invariants.toml`), a feature its rules
//! (`registry/features.toml`). A declared test no result of this run matches is `missing`, never
//! `not_run` or passed: the run cannot tell a test it skipped from one that no longer exists.

use super::{Outcome, TestResult};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The workspace's packages, by name, with their directories.
pub struct Workspace {
    root: PathBuf,
    packages: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Manifest {
    workspace: Option<Members>,
    package: Option<Package>,
}
#[derive(Deserialize)]
struct Members {
    members: Vec<String>,
}
#[derive(Deserialize)]
struct Package {
    name: String,
}

fn read_toml<T: for<'de> Deserialize<'de>>(root: &Path, rel: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
    toml::from_str(&text).map_err(|e| format!("{rel}: {e}"))
}

/// The line (1-based) where `file` defines `fn <name>`, if it does.
fn defines(file: &Path, name: &str) -> Option<u32> {
    let text = std::fs::read_to_string(file).ok()?;
    let needle = format!("fn {name}");
    text.lines()
        .position(|l| {
            l.match_indices(&needle).any(|(i, _)| {
                let before = l[..i].chars().next_back();
                let after = l[i + needle.len()..].chars().next();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    && matches!(after, Some('(') | Some('<'))
            })
        })
        .map(|i| i as u32 + 1)
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

impl Workspace {
    pub fn load(root: &Path) -> Result<Workspace, String> {
        let top: Manifest = read_toml(root, "Cargo.toml")?;
        let members = top.workspace.ok_or("Cargo.toml: no [workspace]")?.members;
        let mut packages = BTreeMap::new();
        for dir in members {
            let m: Manifest = read_toml(root, &format!("{dir}/Cargo.toml"))?;
            let name = m
                .package
                .ok_or_else(|| format!("{dir}/Cargo.toml: no [package]"))?
                .name;
            packages.insert(name, dir);
        }
        Ok(Workspace {
            root: root.to_path_buf(),
            packages,
        })
    }

    /// The file and line of a test, from nextest's binary id and the test's path: the files its
    /// module path names first, then the one file of the package that defines it.
    pub fn locate(&self, binary: &str, name: &str) -> Option<(String, Option<u32>)> {
        let (package, kind) = match binary.split_once("::") {
            Some((p, k)) => (p, Some(k)),
            None => (binary, None),
        };
        let dir = self.packages.get(package)?;
        let mut path: Vec<&str> = name.split("::").collect();
        let func = path.pop().expect("split gives one part");
        let mut candidates: Vec<String> = Vec::new();
        match kind {
            Some(k) if !k.contains('/') => {
                candidates.push(format!("tests/{k}.rs"));
                candidates.push(format!("tests/{k}/main.rs"));
            }
            Some(k) => {
                let bin = k.rsplit('/').next().expect("split gives one part");
                candidates.push(format!("src/bin/{bin}.rs"));
                candidates.push("src/main.rs".into());
            }
            None => {}
        }
        for k in (1..=path.len()).rev() {
            let m = path[..k].join("/");
            candidates.push(format!("src/{m}.rs"));
            candidates.push(format!("src/{m}/mod.rs"));
        }
        candidates.push("src/lib.rs".into());
        candidates.push("src/main.rs".into());
        let pkg = self.root.join(dir);
        let rel = |p: &Path| {
            p.strip_prefix(&self.root)
                .expect("inside the root")
                .to_string_lossy()
                .replace('\\', "/")
        };
        for c in &candidates {
            let file = pkg.join(c);
            if let Some(line) = defines(&file, func) {
                return Some((rel(&file), Some(line)));
            }
        }
        let mut all = Vec::new();
        rust_files(&pkg, &mut all);
        let found: Vec<(PathBuf, u32)> = all
            .into_iter()
            .filter_map(|f| defines(&f, func).map(|l| (f, l)))
            .collect();
        match found.as_slice() {
            [(f, l)] => Some((rel(f), Some(*l))),
            _ => None,
        }
    }
}

/// One test reference as a registry writes it, with the results it matched.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Declared {
    /// As written: `<file>::<fn>`, a test file, or a bare test function.
    pub reference: String,
    /// The ids of the results it matched.
    pub tests: Vec<String>,
    pub outcome: Outcome,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RuleLink {
    pub id: String,
    pub status: String,
    pub source: String,
    pub function: Option<String>,
    pub declared: Vec<Declared>,
    /// Fixture scenarios the rule names (its test files and its accepted and refused runs).
    pub scenarios: Vec<String>,
    pub outcome: Outcome,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InvariantLink {
    pub id: String,
    /// The Lean theorem. A proof is about the model: it never makes a capability operational.
    pub theorem: String,
    pub status: String,
    /// Whether the registry records a part no test exercises.
    pub known_gap: bool,
    pub declared: Vec<Declared>,
    pub scenarios: Vec<String>,
    pub outcome: Outcome,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FeatureLink {
    pub id: String,
    pub status: String,
    pub rules: Vec<String>,
    pub outcome: Outcome,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Links {
    pub rules: Vec<RuleLink>,
    pub invariants: Vec<InvariantLink>,
    pub features: Vec<FeatureLink>,
}

#[derive(Deserialize)]
struct Rules {
    rule: Vec<Rule>,
}
#[derive(Deserialize)]
struct Rule {
    id: String,
    status: String,
    source: String,
    function: Option<String>,
    test: Option<String>,
    tests: Vec<String>,
    accepts: Option<Example>,
    refuses: Option<Example>,
}
#[derive(Deserialize)]
struct Example {
    scenario: String,
}
#[derive(Deserialize)]
struct Features {
    feature: Vec<Feature>,
}
#[derive(Deserialize)]
struct Feature {
    id: String,
    status: String,
    rules: Vec<String>,
}
#[derive(Deserialize)]
struct Invariants {
    invariant: Vec<Invariant>,
}
#[derive(Deserialize)]
struct Invariant {
    id: String,
    theorem: String,
    status: String,
    rust_tests: Vec<String>,
    scenarios: Vec<String>,
    gap: Option<String>,
}

fn last(name: &str) -> &str {
    name.rsplit("::").next().expect("split gives one part")
}

/// The scenario id of a fixture path (`fixtures/scenarios/<id>.scenario.json`).
fn scenario_id(path: &str) -> Option<String> {
    let file = path.rsplit('/').next()?;
    file.strip_suffix(".scenario.json").map(String::from)
}

impl Links {
    /// The registries under `root` joined to `tests`. Without a test report (`measured` false)
    /// every declared reference is missing, never not run.
    pub fn derive(root: &Path, tests: &[TestResult], measured: bool) -> Result<Links, String> {
        let declare = |reference: &str, matches: &dyn Fn(&TestResult) -> bool| {
            let hit: Vec<&TestResult> = tests.iter().filter(|t| matches(t)).collect();
            let outcome = if !measured || hit.is_empty() {
                Outcome::Missing
            } else {
                Outcome::combine(hit.iter().map(|t| t.outcome))
            };
            Declared {
                reference: reference.to_string(),
                tests: hit.iter().map(|t| t.id.clone()).collect(),
                outcome,
            }
        };
        let in_file = |f: &str| {
            let f = f.to_string();
            move |t: &TestResult| t.file.as_deref() == Some(f.as_str())
        };

        let rules: Rules = read_toml(root, "registry/rules.toml")?;
        let mut rule_links = Vec::new();
        for r in rules.rule {
            let mut declared = Vec::new();
            if let Some(test) = &r.test {
                let (file, func) = test.rsplit_once("::").unwrap_or(("", test));
                let file_match = in_file(file);
                let named = |t: &TestResult| file.is_empty() || file_match(t);
                declared.push(declare(test, &|t| named(t) && last(&t.name) == func));
            }
            let mut scenarios = Vec::new();
            for t in &r.tests {
                if t.ends_with(".rs") {
                    declared.push(declare(t, &in_file(t)));
                } else if let Some(s) = scenario_id(t) {
                    scenarios.push(s);
                }
            }
            for e in r.accepts.iter().chain(r.refuses.iter()) {
                scenarios.push(e.scenario.clone());
            }
            scenarios.sort();
            scenarios.dedup();
            let outcome = Outcome::combine(declared.iter().map(|d| d.outcome));
            rule_links.push(RuleLink {
                id: r.id,
                status: r.status,
                source: r.source,
                function: r.function,
                declared,
                scenarios,
                outcome,
            });
        }

        let invariants: Invariants = read_toml(root, "formal/invariants.toml")?;
        let invariant_links = invariants
            .invariant
            .into_iter()
            .map(|i| {
                let declared: Vec<Declared> = i
                    .rust_tests
                    .iter()
                    .map(|f| declare(f, &|t| last(&t.name) == f.as_str()))
                    .collect();
                InvariantLink {
                    outcome: Outcome::combine(declared.iter().map(|d| d.outcome)),
                    id: i.id,
                    theorem: i.theorem,
                    status: i.status,
                    known_gap: i.gap.is_some(),
                    declared,
                    scenarios: i.scenarios,
                }
            })
            .collect();

        let features: Features = read_toml(root, "registry/features.toml")?;
        let feature_links = features
            .feature
            .into_iter()
            .map(|f| FeatureLink {
                outcome: Outcome::combine(
                    rule_links
                        .iter()
                        .filter(|r| f.rules.contains(&r.id))
                        .map(|r| r.outcome),
                ),
                id: f.id,
                status: f.status,
                rules: f.rules,
            })
            .collect();

        Ok(Links {
            rules: rule_links,
            invariants: invariant_links,
            features: feature_links,
        })
    }

    /// Every declared reference no result of a measured run matched, as `<kind>:<id>:<reference>`;
    /// none when nothing was measured, since then no reference could match.
    pub fn unmatched(&self, measured: bool) -> Vec<String> {
        if !measured {
            return vec![];
        }
        let rules = self.rules.iter().map(|r| ("rule", &r.id, &r.declared));
        let invariants = self
            .invariants
            .iter()
            .map(|i| ("invariant", &i.id, &i.declared));
        rules
            .chain(invariants)
            .flat_map(|(kind, id, declared)| {
                declared
                    .iter()
                    .filter(|d| d.tests.is_empty())
                    .map(move |d| format!("{kind}:{id}:{}", d.reference))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    /// A scratch workspace: one library with an inline test module, a `#[path]` module, an
    /// integration test, a binary, and two files defining the same function.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("gf-verification-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files: [(&str, &str); 10] = [
            ("Cargo.toml", "[workspace]\nmembers = [\"lib\", \"tool\"]\n"),
            ("lib/Cargo.toml", "[package]\nname = \"lib-a\"\n"),
            ("lib/src/lib.rs", "mod eval;\n#[test]\nfn top() {}\n"),
            (
                "lib/src/eval.rs",
                "mod tests {\n    #[test]\n    fn checks_it() {}\n    fn checks_it_too() {}\n}\n",
            ),
            ("lib/src/other.rs", "fn twice() {}\n"),
            ("lib/src/again.rs", "fn twice() {}\nfn moved<T>() {}\n"),
            ("lib/tests/semantics.rs", "\n\n#[test]\nfn holds() {}\n"),
            ("lib/tests/suite/main.rs", "#[test]\nfn in_dir() {}\n"),
            ("tool/Cargo.toml", "[package]\nname = \"tool\"\n"),
            (
                "tool/src/main.rs",
                "#[path = \"site.rs\"]\nmod site;\nfn main() {}\n",
            ),
        ];
        for (rel, text) in files {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        std::fs::write(dir.join("tool/src/site.rs"), "fn renders() {}\n").unwrap();
        dir
    }

    #[test]
    fn a_test_is_found_by_its_binary_and_module_path() {
        let dir = scratch("locate");
        let w = Workspace::load(&dir).unwrap();
        let at = |b: &str, n: &str| w.locate(b, n);
        assert_eq!(
            at("lib-a", "eval::tests::checks_it"),
            Some(("lib/src/eval.rs".into(), Some(3)))
        );
        assert_eq!(at("lib-a", "top"), Some(("lib/src/lib.rs".into(), Some(3))));
        assert_eq!(
            at("lib-a::semantics", "holds"),
            Some(("lib/tests/semantics.rs".into(), Some(4)))
        );
        assert_eq!(
            at("lib-a::suite", "in_dir"),
            Some(("lib/tests/suite/main.rs".into(), Some(2)))
        );
        assert_eq!(
            at("tool::bin/tool", "main"),
            Some(("tool/src/main.rs".into(), Some(3)))
        );
        // A #[path] module is not where its module path says: the one file that defines it is.
        assert_eq!(
            at("tool::bin/tool", "site::sub::tests::renders"),
            Some(("tool/src/site.rs".into(), Some(1)))
        );
        assert_eq!(
            at("lib-a", "x::moved"),
            Some(("lib/src/again.rs".into(), Some(2)))
        );
        // Two files define it, or none does, or the package is unknown: unresolved.
        assert_eq!(at("lib-a", "twice"), None);
        assert_eq!(at("lib-a", "absent"), None);
        assert_eq!(at("nobody", "x"), None);
        // `fn checks_it` is not found inside `fn checks_it_too`, nor inside another name.
        assert_eq!(defines(&dir.join("lib/src/eval.rs"), "checks_it"), Some(3));
        assert_eq!(defines(&dir.join("lib/src/eval.rs"), "it"), None);
        assert_eq!(defines(&dir.join("missing.rs"), "x"), None);
        let mut none = Vec::new();
        rust_files(&dir.join("missing"), &mut none);
        assert!(none.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_workspace_without_members_or_packages_is_refused() {
        let dir = scratch("bad");
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        assert_eq!(
            Workspace::load(&dir).err().unwrap(),
            "Cargo.toml: no [workspace]"
        );
        std::fs::write(dir.join("Cargo.toml"), "[workspace]\nmembers = [\"lib\"]\n").unwrap();
        std::fs::write(dir.join("lib/Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        assert_eq!(
            Workspace::load(&dir).err().unwrap(),
            "lib/Cargo.toml: no [package]"
        );
        std::fs::write(dir.join("Cargo.toml"), "not toml =").unwrap();
        assert!(Workspace::load(&dir)
            .err()
            .unwrap()
            .starts_with("Cargo.toml: "));
        std::fs::remove_file(dir.join("Cargo.toml")).unwrap();
        assert!(Workspace::load(&dir)
            .err()
            .unwrap()
            .starts_with("Cargo.toml: "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn this_repository_resolves_the_test_a_rule_names() {
        let w = Workspace::load(&repo()).unwrap();
        let (file, line) = w
            .locate("gf-engine::semantics", "no_release_without_the_full_path")
            .unwrap();
        assert_eq!(file, "crates/gf-engine/tests/semantics.rs");
        assert!(line.unwrap() > 1);
    }

    fn result(id: &str, file: &str, outcome: Outcome) -> TestResult {
        let (binary, name) = id.split_once("::").unwrap();
        TestResult {
            id: id.into(),
            binary: binary.into(),
            name: name.into(),
            package: binary.into(),
            file: Some(file.into()),
            line: Some(1),
            outcome,
            duration_seconds: None,
            retries: 0,
            message: None,
        }
    }

    #[test]
    fn the_registries_are_joined_to_the_results() {
        let file = "crates/gf-engine/tests/semantics.rs";
        let tests = vec![
            result(
                "gf-engine::no_release_without_the_full_path",
                file,
                Outcome::Failed,
            ),
            result(
                "gf-engine::every_fixture_scenario_meets_its_expectation",
                file,
                Outcome::Passed,
            ),
        ];
        let links = Links::derive(&repo(), &tests, true).unwrap();
        let rule = links
            .rules
            .iter()
            .find(|r| r.id == "deliberate-confirmation")
            .unwrap();
        assert_eq!(
            rule.declared[0].reference,
            format!("{file}::no_release_without_the_full_path")
        );
        assert_eq!(rule.declared[0].outcome, Outcome::Failed);
        assert_eq!(rule.declared[1].tests.len(), 2);
        assert_eq!(rule.outcome, Outcome::Failed);
        assert!(rule.scenarios.contains(&"timely-confirmation".to_string()));
        assert!(rule.scenarios.contains(&"forged-and-replayed".to_string()));
        let inv = links.invariants.iter().find(|i| i.id == "INV-002").unwrap();
        assert_eq!(inv.outcome, Outcome::Failed);
        assert!(!inv.theorem.is_empty());
        let unmatched = links.invariants.iter().find(|i| i.id == "INV-001").unwrap();
        assert_eq!(unmatched.declared[0].outcome, Outcome::Missing);
        assert!(unmatched.declared[0].tests.is_empty());
        assert!(links.unmatched(true).contains(
            &"invariant:INV-001:runtime_invariant_r1_holds_even_if_validation_is_bypassed"
                .to_string()
        ));
        let feature = links
            .features
            .iter()
            .find(|f| f.id == "regular-challenges")
            .unwrap();
        assert_eq!(feature.outcome, Outcome::Failed);
        assert!(links.invariants.iter().any(|i| i.known_gap));
    }

    #[test]
    fn without_a_test_report_every_declared_test_is_missing() {
        let links = Links::derive(&repo(), &[], false).unwrap();
        assert!(links
            .rules
            .iter()
            .flat_map(|r| &r.declared)
            .all(|d| d.outcome == Outcome::Missing));
        assert!(links.unmatched(false).is_empty());
        assert!(
            !links.unmatched(true).is_empty(),
            "every reference is unmatched by no result"
        );
        let declared = links.rules.iter().filter(|r| !r.declared.is_empty());
        assert!(declared.clone().count() > 0);
        assert!(declared.into_iter().all(|r| r.outcome == Outcome::Missing));
    }

    #[test]
    fn a_missing_registry_is_refused() {
        let dir = scratch("registry");
        assert!(Links::derive(&dir, &[], true)
            .unwrap_err()
            .starts_with("registry/rules.toml: "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rule_without_a_named_test_declares_only_its_files() {
        let dir = scratch("minimal");
        let write = |rel: &str, text: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write(
            "registry/rules.toml",
            "[[rule]]\nid = \"r\"\nstatus = \"proposed\"\nsource = \"lib/src/lib.rs\"\ntests = [\"lib/src/lib.rs\", \"notes.md\"]\n\n[[rule]]\nid = \"bare\"\nstatus = \"simulated\"\nsource = \"lib/src/lib.rs\"\ntest = \"top\"\ntests = []\n",
        );
        write("formal/invariants.toml", "invariant = []\n");
        write(
            "registry/features.toml",
            "[[feature]]\nid = \"f\"\nstatus = \"design\"\nrules = [\"r\"]\n",
        );
        let top = TestResult {
            file: Some("lib/src/lib.rs".into()),
            ..result("lib-a::top", "lib/src/lib.rs", Outcome::Passed)
        };
        let links = Links::derive(&dir, &[top], true).unwrap();
        assert_eq!(links.rules[0].declared.len(), 1);
        assert_eq!(links.rules[0].declared[0].reference, "lib/src/lib.rs");
        assert_eq!(links.rules[0].outcome, Outcome::Passed);
        assert!(links.rules[0].scenarios.is_empty());
        // A test named without its file matches by its name alone.
        assert_eq!(links.rules[1].declared[0].outcome, Outcome::Passed);
        assert_eq!(links.features[0].outcome, Outcome::Passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_scenario_id_comes_from_its_fixture_path() {
        assert_eq!(
            scenario_id("fixtures/scenarios/a.scenario.json").as_deref(),
            Some("a")
        );
        assert_eq!(scenario_id("fixtures/plans/a.json"), None);
    }
}
