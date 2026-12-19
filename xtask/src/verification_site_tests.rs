//! The verification pages from the fixture run the browser tests build too (tests/e2e/verification/):
//! a test of every outcome, a missing report, a report of another commit, and the words, slugs and
//! titles the pages are named by.

use super::*;
use crate::verification::{build, context, Inputs};
use std::path::PathBuf;

const SHA: &str = "1cf574d5cd021935b8f967a43e032f89dad4b962";
const OTHER: &str = "0000000000000000000000000000000000000001";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(repo().join("tests/e2e/verification").join(name)).unwrap()
}

/// The fixture run: passed, failed, passed after retry, skipped and not run, two files measured.
fn report() -> Report {
    let env = |k: &str| match k {
        "GITHUB_RUN_ID" => Some("7".to_string()),
        "GITHUB_SERVER_URL" => Some("https://github.com".to_string()),
        "GITHUB_REPOSITORY" => Some("korczis/grand-finale".to_string()),
        "GITHUB_WORKFLOW" => Some("ci".to_string()),
        "GF_TOOLCHAIN" => Some("rustc 1.98.1".to_string()),
        _ => None,
    };
    let inputs = Inputs {
        junit: Some(fixture("junit.xml")),
        test_list: Some(fixture("test-list.json")),
        cobertura: Some(fixture("cobertura.xml")),
        llvm_json: None,
        doctests: Some("success".into()),
    };
    build(&repo(), context(&env, None, Some(SHA), 0).unwrap(), &inputs).unwrap()
}

fn assembled() -> (Registry, Vec<Page>) {
    let root = repo();
    let reg = Registry::load(&root).unwrap();
    let pages = super::super::assemble(&root, &reg).unwrap().1;
    (reg, pages)
}

/// An empty scratch folder in the shape of the site folder, for `write`.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gf-verification-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn json_at(path: PathBuf) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn slugs_are_distinct_and_plain() {
    assert_eq!(
        slugify("gf-engine::semantics::A_b"),
        "gf-engine-semantics-a-b"
    );
    assert_eq!(
        slugify("crates/gf-cli/src/main.rs"),
        "crates-gf-cli-src-main-rs"
    );
    assert_eq!(slugify("::"), "");
    assert_eq!(
        slugs(["a::b", "a/b", "::", "?"]),
        ["a-b", "a-b-2", "x", "x-2"]
    );
}

#[test]
fn titles_are_distinct_and_short() {
    let named = |v: &[(&str, &str)]| -> Vec<(String, String)> {
        v.iter()
            .map(|(n, b)| (n.to_string(), b.to_string()))
            .collect()
    };
    // A name two binaries share is told apart by its binary, a third time by its number.
    let t = titles(&named(&[
        ("it_runs", "a"),
        ("it_runs", "b"),
        ("other", "c"),
    ]));
    assert_eq!(t, ["it_runs (a)", "it_runs (b)", "other"]);
    let t = titles(&named(&[("x", "a"), ("x", "a")]));
    assert_eq!(t, ["x (a)", "x (a) 2"]);
    let long = "a".repeat(80);
    let t = titles(&named(&[(&long, "")]));
    assert_eq!(t[0].chars().count(), TITLE_MAX);
    assert!(t[0].ends_with('…'));
    // Long names that are cut to the same keep what tells them apart.
    let t = titles(&named(&[(&long, "b"), (&long, "b"), (&long, "c")]));
    assert!(t.iter().all(|x| x.chars().count() <= TITLE_MAX), "{t:?}");
    assert!(
        t[0].ends_with("… (b)") && t[1].ends_with("… (b) 2") && t[2].ends_with("… (c)"),
        "{t:?}"
    );
}

#[test]
fn a_description_shortens_its_name_to_fit() {
    let short = describe(
        "File {name}: {percent}.",
        "a.rs",
        &[("percent", "1 %".into())],
    );
    assert_eq!(short, "File a.rs: 1 %.");
    let long = describe(
        "File {name}.",
        &format!("{}::the_end", "x".repeat(400)),
        &[],
    );
    assert!(long.chars().count() <= DESC_MAX, "{}", long.chars().count());
    assert!(
        long.starts_with("File …") && long.ends_with("::the_end."),
        "{long}"
    );
    // A template that alone is too long is cut, never left over the bound.
    let over = describe(&"y".repeat(300), "n", &[]);
    assert_eq!(over.chars().count(), DESC_MAX);
}

#[test]
fn stretches_follow_the_hits() {
    assert_eq!(
        stretches(&[[1, 3], [2, 1], [3, 0], [5, 0], [9, 2]]),
        [(1, 2, true), (3, 5, false), (9, 9, true)]
    );
    assert!(stretches(&[]).is_empty());
}

#[test]
fn a_package_is_its_crate_or_its_first_folder() {
    assert_eq!(
        package_of("crates/gf-engine/src/eval.rs"),
        "crates/gf-engine"
    );
    assert_eq!(package_of("xtask/src/site.rs"), "xtask");
}

#[test]
fn the_status_of_a_build_says_its_state() {
    let repo_url = "https://github.com/korczis/grand-finale";
    let none = status(&SiteState::of(None, SHA), SHA, repo_url);
    assert_eq!(none["state"], "none");
    assert!(none.get("summary").is_none());
    assert_eq!(SiteState::of(None, SHA).code(), "none");

    let mismatch = status(&SiteState::of(Some(report()), OTHER), OTHER, repo_url);
    assert_eq!(mismatch["state"], "mismatch");
    assert_eq!(mismatch["tested_sha"], SHA);
    assert_eq!(mismatch["commit"], OTHER);
    assert!(
        mismatch.get("summary").is_none(),
        "another commit's figures are never shown"
    );

    let measured = status(&SiteState::of(Some(report()), SHA), SHA, repo_url);
    assert_eq!(measured["state"], "measured");
    assert_eq!(measured["summary"]["outcome"], "failed");
    let c = &measured["summary"]["counts"];
    let counts: Vec<u64> = [
        "total",
        "passed",
        "failed",
        "passed_after_retry",
        "skipped",
        "not_run",
    ]
    .iter()
    .map(|k| c[k].as_u64().unwrap())
    .collect();
    assert_eq!(counts, [6, 2, 1, 1, 1, 1]);
    // Branches nobody measured are false ("not measured"), never 100 %.
    assert_eq!(measured["summary"]["branches"], false);
    assert_eq!(measured["ratios"][3], json!(["branches", false]));
    assert_eq!(measured["bars"][1], json!(["failed", 1]));
    assert_eq!(measured["summary"]["lines"]["percent"], "66.7");
    assert_eq!(measured["rv"]["url"], format!("{repo_url}/commit/{SHA}"));
    assert_eq!(measured["rn"]["url"], format!("{repo_url}/actions/runs/7"));
    assert_eq!(measured["environment"][0]["key"], "toolchain");
    let attention: Vec<&str> = measured["attention"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["outcome"].as_str().unwrap())
        .collect();
    assert_eq!(attention.len(), 3);
    for o in ["failed", "passed_after_retry", "not_run"] {
        assert!(attention.contains(&o), "{o}");
    }
    // A rule that names the failed test reads failed.
    assert_eq!(measured["rules"]["activity-is-not-confirmation"], "failed");
}

#[test]
fn every_page_of_a_run_is_named_once_and_linked_to_its_commit() {
    let (reg, pages) = assembled();
    let root = repo();
    let ctx = Ctx {
        reg: &reg,
        root: &root,
        sims: Default::default(),
        problems: vec![],
        paths: Default::default(),
    };
    let detail = details(&ctx, &pages, &report());
    // Per language: 6 tests, the run, 2 files and the coverage.
    assert_eq!(detail.len(), 2 * (6 + 1 + 2 + 1));
    assert_eq!(problems(&detail), Vec::<String>::new());
    let of = |kind: Kind, lang: &str| -> Vec<&Page> {
        detail
            .iter()
            .filter(|p| p.kind == kind && p.lang == lang)
            .collect()
    };
    let tests = of(Kind::VerificationTest, "en");
    let failed = tests
        .iter()
        .find(|p| p.extra["test"]["outcome"] == "failed")
        .unwrap();
    let slug = "gf-engine-semantics-every-fixture-scenario-meets-its-expectation";
    assert_eq!(failed.path, format!("en/verification/run/{slug}/"));
    assert_eq!(failed.alt, format!("overeni/beh/{slug}/"));
    let message = failed.extra["test"]["message"].as_str().unwrap();
    assert!(message.contains("expected paused"), "{message}");
    let src = failed.extra["source"]["url"].as_str().unwrap();
    let pinned = format!("/blob/{SHA}/crates/gf-engine/tests/semantics.rs#L");
    assert!(src.contains(&pinned), "{src}");
    assert!(!failed.extra["rules"].as_array().unwrap().is_empty());
    assert!(!failed.extra["tags"].as_array().unwrap().is_empty());
    assert_eq!(
        failed.extra["file_page"]["path"],
        "en/verification/coverage/crates-gf-engine-tests-semantics-rs/"
    );
    // Each page names the part of the report it shows, and its title the kind in its language.
    let index = |p: &Page| {
        p.extra["json"]
            .as_str()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()
            .to_string()
    };
    assert!(failed.extra["json"]
        .as_str()
        .unwrap()
        .starts_with("verification/report.json#/tests/"));
    assert_eq!(
        report().tests[index(failed).parse::<usize>().unwrap()].outcome,
        Outcome::Failed
    );
    assert!(
        failed.title.starts_with("Test result: "),
        "{}",
        failed.title
    );
    let twin = of(Kind::VerificationTest, "cs")
        .into_iter()
        .find(|p| p.path == failed.alt)
        .unwrap();
    assert!(twin.title.starts_with("Výsledek testu "), "{}", twin.title);
    // Its binary's tests in run order, itself marked once.
    let siblings = failed.extra["siblings"].as_array().unwrap();
    assert_eq!(siblings.len(), 6);
    assert_eq!(siblings.iter().filter(|x| x["me"] == true).count(), 1);
    assert_eq!(
        siblings.iter().find(|x| x["me"] == true).unwrap()["outcome"],
        "failed"
    );
    // The first has no previous, the last no next.
    assert!(tests[0].extra.get("previous").is_none() && tests[0].extra.get("next").is_some());
    assert!(tests[5].extra.get("next").is_none() && tests[5].extra.get("previous").is_some());

    let run = of(Kind::VerificationRun, "cs");
    assert_eq!(run.len(), 1);
    assert_eq!(run[0].path, "overeni/beh/");
    let filters = json!([
        "failed",
        "passed_after_retry",
        "not_run",
        "skipped",
        "passed"
    ]);
    assert_eq!(run[0].extra["filters"], filters);
    assert_eq!(run[0].extra["total"], 6);
    assert!(run[0].title.contains('6'), "{}", run[0].title);

    let files = of(Kind::VerificationFile, "en");
    let file = |path: &str| {
        files
            .iter()
            .find(|p| p.extra["file"]["path"] == path)
            .unwrap()
    };
    let eval = file("crates/gf-engine/src/eval.rs");
    assert_eq!(eval.extra["missed"].as_array().unwrap().len(), 1);
    assert_eq!(eval.extra["missed"][0]["from"], 3);
    let missed = eval.extra["missed"][0]["url"].as_str().unwrap();
    assert!(
        missed.ends_with("/crates/gf-engine/src/eval.rs#L3"),
        "{missed}"
    );
    assert!(!eval.extra["rules"].as_array().unwrap().is_empty());
    assert!(eval.title.starts_with("Coverage of "), "{}", eval.title);
    let at = index(eval).parse::<usize>().unwrap();
    assert_eq!(
        report().coverage.files[at].path,
        "crates/gf-engine/src/eval.rs"
    );
    assert_eq!(run[0].extra["json"], "verification/report.json");
    let semantics = file("crates/gf-engine/tests/semantics.rs");
    assert_eq!(semantics.extra["tests"].as_array().unwrap().len(), 6);
    assert!(semantics.extra["missed"].as_array().unwrap().is_empty());

    let cov = of(Kind::VerificationCoverage, "en");
    assert_eq!(cov[0].path, "en/verification/coverage/");
    assert_eq!(cov[0].extra["json"], "verification/report.json#/coverage");
    let ratios = cov[0].extra["ratios"].as_array().unwrap();
    let ratio = |id: &str| &ratios.iter().find(|t| t[0] == id).unwrap()[1];
    assert_eq!(
        ratio("branches"),
        &json!(false),
        "unmeasured branches are not 100 %"
    );
    assert_eq!(ratio("lines")["percent"], "66.7");
    // Functions come from the LLVM export, which this run lacks; each says why.
    assert_eq!(ratio("functions"), &json!(false));
    let unmeasured = cov[0].extra["unmeasured"].as_array().unwrap();
    let why = |id: &str| unmeasured.iter().find(|u| u["id"] == id).unwrap()["reason"].clone();
    assert!(why("branches").as_str().unwrap().contains("not 100 %"));
    assert!(why("functions").as_str().unwrap().contains("LLVM"));
    assert_eq!(unmeasured.len(), 3);
    assert_eq!(cov[0].extra["packages"].as_array().unwrap().len(), 1);
}

#[test]
fn a_detail_page_with_a_bad_name_is_refused() {
    let page = |title: &str, description: &str| Page {
        kind: Kind::VerificationTest,
        lang: "en".into(),
        path: format!("en/verification/run/{title}/"),
        alt: String::new(),
        title: title.into(),
        description: description.into(),
        template: "gf/verification-test.html",
        weight: None,
        crumbs: vec![],
        social: None,
        extra: Map::new(),
        body: String::new(),
    };
    let fine = "d".repeat(60);
    assert!(problems(&[page("abc", &fine)]).is_empty());
    let long = "t".repeat(66);
    let said = problems(&[page("ab", &fine), page(&long, "short"), page("abc", &fine)]);
    assert_eq!(
        said,
        [
            "en/verification/run/ab/: a title of 2 characters".to_string(),
            format!("en/verification/run/{long}/: a title of 66 characters"),
            format!("en/verification/run/{long}/: a description of 5 characters"),
            "en/verification/run/abc/: its description is another page's too".to_string(),
        ]
    );
}

#[test]
fn a_build_writes_its_pages_and_forgets_the_last_ones() {
    let root = repo();
    let site = scratch("write");
    let stale = site.join("content/overeni/beh/old/index.md");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "old").unwrap();

    let n = write(&root, &site, &SiteState::of(Some(report()), SHA), SHA).unwrap();
    assert_eq!(n, 20);
    assert!(!stale.exists(), "a page of an earlier build is gone");
    assert_eq!(
        json_at(site.join(STATIC).join("status.json"))["state"],
        "measured"
    );
    assert!(site.join(STATIC).join("report.json").exists());
    let run = std::fs::read_to_string(site.join("content/verification/run/_index.en.md")).unwrap();
    assert!(
        run.contains("template = \"gf/verification-run.html\""),
        "{run}"
    );
    assert!(site
        .join("content/overeni/pokryti/crates-gf-engine-src-eval-rs.md")
        .exists());

    // The same folder built with a report of another commit holds no page of it.
    let n = write(&root, &site, &SiteState::of(Some(report()), OTHER), OTHER).unwrap();
    assert_eq!(n, 0);
    assert!(!site.join("content/verification/run").exists());
    assert!(!site.join(STATIC).join("report.json").exists());
    assert_eq!(
        json_at(site.join(STATIC).join("status.json"))["state"],
        "mismatch"
    );

    // A folder that cannot be cleared is an error, never a half-written site.
    std::fs::remove_dir_all(site.join(STATIC)).unwrap();
    std::fs::write(site.join(STATIC), "a file").unwrap();
    let err = write(&root, &site, &SiteState::None, SHA).unwrap_err();
    assert!(err.starts_with("static/verification: "), "{err}");
    std::fs::remove_dir_all(&site).unwrap();
}

#[test]
fn a_run_whose_names_break_the_bounds_writes_no_page() {
    let root = repo();
    let site = scratch("bounds");
    let mut r = report();
    // Two tests of one id: their descriptions are the same, so the pages are refused.
    let twin = r.tests[0].clone();
    r.tests.push(twin);
    let err = write(&root, &site, &SiteState::of(Some(r), SHA), SHA).unwrap_err();
    assert!(err.starts_with("verification pages:"), "{err}");
    assert!(!site.join("content/verification/run").exists());
    std::fs::remove_dir_all(&site).unwrap();
}

#[test]
fn cards_name_every_detail_page_of_the_build() {
    let root = repo();
    let (reg, _) = assembled();
    let site = scratch("cards");
    assert!(cards(&site, &reg).unwrap().is_empty(), "no report, no card");
    write(&root, &site, &SiteState::of(Some(report()), SHA), SHA).unwrap();
    let all = cards(&site, &reg).unwrap();
    assert_eq!(all.len(), 2 * (6 + 2 + 2));
    let names: Vec<&str> = all.iter().map(|c| c.1.as_str()).collect();
    assert!(
        names.contains(&"verification-test-gf-engine-semantics-no-release-without-the-full-path")
    );
    assert!(names.contains(&"page-verification-run"));
    let eval = "verification-file-crates-gf-engine-src-eval-rs";
    let sub = all.iter().find(|c| c.0 == "cs" && c.1 == eval).unwrap();
    assert_eq!(sub.4, "60.0 %");
    std::fs::write(site.join(STATIC).join("report.json"), "{").unwrap();
    assert!(cards(&site, &reg).is_err());
    std::fs::remove_dir_all(&site).unwrap();
}

#[test]
fn invariants_are_read_or_refused() {
    let dir = scratch("invariants");
    let file = "formal/invariants.toml: ";
    assert!(invariants(&dir).unwrap_err().starts_with(file));
    std::fs::create_dir_all(dir.join("formal")).unwrap();
    std::fs::write(dir.join("formal/invariants.toml"), "invariant = 1").unwrap();
    assert!(invariants(&dir).unwrap_err().starts_with(file));
    assert!(invariants(&repo()).unwrap().iter().any(|i| i.gap.is_some()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_overview_names_every_rule_feature_and_invariant() {
    let (reg, pages) = assembled();
    let overview = |lang: &str| {
        pages
            .iter()
            .find(|p| p.kind == Kind::Verification && p.lang == lang)
            .unwrap()
    };
    let cs = overview("cs");
    assert_eq!(cs.path, "overeni/");
    assert_eq!(cs.alt, "en/verification/");
    assert_eq!(cs.extra["json"], "verification/status.json");
    assert_eq!(cs.extra["rules"].as_array().unwrap().len(), reg.rules.len());
    let features = cs.extra["features"].as_array().unwrap();
    assert_eq!(features.len(), reg.features.len());
    let invs = cs.extra["invariants"].as_array().unwrap();
    assert!(invs.iter().any(|i| i["gap"].is_string()));
    // The Czech page reads the Czech title of an invariant.
    assert_ne!(
        invs[0]["title"],
        overview("en").extra["invariants"][0]["title"]
    );
    let tags = cs.extra["tags"].as_array().unwrap();
    assert!(!tags.is_empty(), "the overview inherits topics");
}

#[test]
fn every_rule_and_use_case_says_what_the_run_said_of_its_tests() {
    let (reg, _) = assembled();
    let root = repo();
    let ctx = Ctx {
        reg: &reg,
        root: &root,
        sims: Default::default(),
        problems: vec![],
        paths: Default::default(),
    };
    let r = report();
    let b = behaviour(&ctx, &r).unwrap();
    let rules = b["rules"].as_object().unwrap();
    assert_eq!(rules.len(), reg.rules.len());
    // The rule the fixture's failed scenario test backs reads failed, its test page linked.
    let rule = &rules["activity-is-not-confirmation"];
    assert_eq!(rule["outcome"], "failed");
    let named = &rule["declared"][0];
    assert_eq!(named["total"], 1);
    assert_eq!(
        named["from"],
        json!([{"kind": "rule", "id": "activity-is-not-confirmation"}])
    );
    let slug = "gf-engine-semantics-every-fixture-scenario-meets-its-expectation";
    assert_eq!(
        named["tests"][0]["path"]["en"],
        format!("en/verification/run/{slug}/")
    );
    assert_eq!(
        named["tests"][0]["path"]["cs"],
        format!("overeni/beh/{slug}/")
    );
    let source = rule["source"]["url"].as_str().unwrap();
    assert!(
        source.contains(&format!("/blob/{SHA}/crates/gf-engine/src/eval.rs")),
        "{source}"
    );
    assert!(!rule["simulations"].as_array().unwrap().is_empty());
    // A reference no result matched is missing, never passed.
    let unmatched: Vec<&Value> = rules
        .values()
        .flat_map(|v| v["declared"].as_array().unwrap())
        .filter(|d| d["total"] == 0)
        .collect();
    assert!(!unmatched.is_empty());
    assert!(unmatched.iter().all(|d| d["outcome"] == "missing"));
    // A use case lists each reference once, naming every rule and invariant that declared it.
    let cases = b["cases"].as_object().unwrap();
    assert!(!cases.is_empty());
    for case in cases.values() {
        let refs: Vec<&Value> = case["declared"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| &d["reference"])
            .collect();
        let mut unique = refs.clone();
        unique.dedup();
        assert_eq!(refs.len(), unique.len());
        assert!(case["declared"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| !d["from"].as_array().unwrap().is_empty()));
    }
    assert!(cases.values().any(
        |c| c["declared"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["from"].as_array().unwrap().len() > 1)
    ));
    assert!(rules
        .values()
        .chain(cases.values())
        .any(|v| !v["gaps"].as_array().unwrap().is_empty()));
}

#[test]
fn a_reference_with_many_results_counts_them_and_opens_the_run() {
    let (reg, _) = assembled();
    let root = repo();
    let ctx = Ctx {
        reg: &reg,
        root: &root,
        sims: Default::default(),
        problems: vec![],
        paths: Default::default(),
    };
    let mut r = report();
    let reference = r.links.rules[0].declared[0].reference.clone();
    // Seven results under one reference: counted, not named; all of one binary, so the run opens
    // filtered to it.
    for n in 0..7 {
        let mut t = r.tests[0].clone();
        t.id = format!("{}::extra_{n}", t.binary);
        t.name = format!("extra_{n}");
        r.links.rules[0].declared[0].tests.push(t.id.clone());
        r.tests.push(t);
    }
    r.links.rules[0].declared[0]
        .tests
        .retain(|id| id.contains("::extra_"));
    let b = behaviour(&ctx, &r).unwrap();
    let rule = &b["rules"][&r.links.rules[0].id];
    let d = rule["declared"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["reference"] == reference)
        .unwrap();
    assert_eq!(d["total"], 7);
    assert_eq!(d["tests"], json!([]));
    assert_eq!(d["q"], r.tests[0].binary);
    let counted: u64 = d["counts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c[1].as_u64().unwrap())
        .sum();
    assert_eq!(counted, 7);
    // Results of two binaries name no one binary to filter by.
    r.tests.last_mut().unwrap().binary = "other::binary".into();
    let b = behaviour(&ctx, &r).unwrap();
    let rule = &b["rules"][&r.links.rules[0].id];
    let d = rule["declared"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["reference"] == reference)
        .unwrap();
    assert_eq!(d["q"], Value::Null);
    // A use case no rule or invariant declares a test for reads missing, never passed.
    let mut bare = report();
    bare.links.rules.clear();
    bare.links.invariants.clear();
    let b = behaviour(&ctx, &bare).unwrap();
    let cases = b["cases"].as_object().unwrap();
    assert_eq!(cases.len(), reg.use_cases.len());
    assert!(cases
        .values()
        .all(|c| c["outcome"] == "missing" && c["declared"] == json!([])));
    // A broken invariants registry is refused.
    let dir = scratch("behaviour");
    let ctx = Ctx { root: &dir, ..ctx };
    assert!(behaviour(&ctx, &r)
        .unwrap_err()
        .starts_with("formal/invariants.toml"));
    std::fs::remove_dir_all(&dir).unwrap();
}
