//! `cargo xtask <command>`: the repository's generators and gates.
//!
//! - `gen [--check]`: every derived file (fixture plans, safety fixtures and their recorded
//!   traces, schemas, docs references, wiki pages, diagrams, site data and content). `--check` writes nothing and fails on drift.
//! - `formal [--audit]`: the invariants and threats of formal/ judged against the code, writing nothing;
//!   `gen` judges the same and derives formal/threats.json. `--audit` asks Lean for every theorem's axioms.
//! - `languages`: refuses a Python file and a line that starts Python (rule project.no-python).
//! - `covered <lcov>`: refuses a line of Rust that no test ran, from the report
//!   `cargo llvm-cov --lcov` wrote (rule project.new-code-is-proven).
//!   `gen` also writes the lists and references of the technical documents and refuses a name they
//!   give that the repository does not have (rule project.documents-are-papers).
//! - `connectors --matrix [--check [<older list>]]`: every built connector by its parts with the evidence
//!   of each; `--check` refuses one that is missing, or accepted anew in registry/connector-gaps.toml.
//! - `cards`: the social cards (SVG) of every site page into site/static/social/ (ignored);
//!   scripts/site-build.mjs rasterizes them.
//! - `articles [<family>[/<page>]...]`: what is wrong with the long texts of registry/articles/, writing
//!   nothing; `gen` refuses the same.
//! - `bench [--smoke] [--iterations <n>] [--out <path>]`: one benchmark per connector of the
//!   contract's registry, raw samples written as JSON (default `target/bench/connectors.json`); a
//!   built connector whose benchmark cannot run fails it.
//! - `verify run|collect|validate|publish`: the verification report from real producer runs
//!   (verify.rs, ADR 0023).
//! - `api [<base url>]`: the public data as a static JSON API with its OpenAPI description and the tools, into
//!   site/static/api/ (ignored).

mod bench;
mod covered;
mod fixtures;
mod formal;
mod languages;
mod modules;
mod papers;
mod portrait;
mod presence;
mod publish;
mod rule_proofs;
mod site;
mod svg;
mod table;
mod util;
mod verify;

use std::path::PathBuf;
use util::Out;

/// The workspace this run was invoked in. `cargo run` sets `CARGO_MANIFEST_DIR` at run time to
/// the invoking checkout's xtask, so with one target directory shared by several worktrees a
/// binary built in another worktree still writes into the tree that ran it; the compile-time
/// value is only the fallback for a binary started by hand.
fn root() -> PathBuf {
    root_from(std::env::var_os("CARGO_MANIFEST_DIR"))
}

fn root_from(run_time: Option<std::ffi::OsString>) -> PathBuf {
    run_time
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(root(), &args) {
        Ok(said) => println!("{said}"),
        Err(e) => {
            eprintln!("xtask: {e}");
            std::process::exit(1);
        }
    }
}

/// What a generation did, or which files a check found stale.
fn generated(out: &Out) -> Result<String, String> {
    if !out.stale.is_empty() {
        Err(format!(
            "generated files are stale (run `cargo xtask gen`):\n  {}",
            out.stale.join("\n  ")
        ))
    } else if out.check {
        Ok("gen --check: every generated file is current".into())
    } else {
        Ok(format!("gen: {} file(s) written", out.written))
    }
}

/// One command, by its name and arguments.
fn run(root: PathBuf, args: &[String]) -> Result<String, String> {
    let check = args.iter().any(|a| a == "--check");
    match args.first().map(String::as_str) {
        Some("gen") => {
            let mut out = Out::new(check);
            let r = formal::run(&root, &mut out)
                .and_then(|_| modules::write(&root, &mut out))
                .and_then(|_| fixtures::run(&root, &mut out))
                .and_then(|_| fixtures::safety(&root, &mut out))
                .and_then(|_| site::run(&root, &mut out))
                .and_then(|_| papers::run(&root, &mut out));
            r.and_then(|_| generated(&out))
        }
        Some("formal") => {
            let audit = args.iter().any(|a| a == "--audit");
            let json = args.iter().position(|a| a == "--json");
            let json = json.and_then(|i| args.get(i + 1)).map(std::path::Path::new);
            formal::report(&root, audit.then_some("lake"), json)
        }
        Some("languages") => languages::check(&root)
            .map(|n| format!("languages: no Python in {n} tracked files")),
        Some("bench") => bench::main(&root, &args[1..]),
        Some("covered") => covered::check(&root, &args[1..]),
        Some("connectors") => site::parts(&root, &args[1..]),
        Some("cards") => site::cards(&root).map(|n| format!("cards: {n} social card(s) written")),
        Some("articles") => site::articles(&root, &args[1..])
            .map(|_| "articles: every text meets the bar".into()),
        Some("api") => site::api(&root, args.get(1).map(String::as_str))
            .map(|n| format!("api: {n} document(s) written")),
        Some("verify") => verify::main(&root, &args[1..]),
        _ => Err(
            "usage: cargo xtask gen [--check] | cargo xtask bench [--smoke] [--iterations <n>] [--out <path>] | cargo xtask formal [--audit] [--json <path>] | cargo xtask verify <run|collect|validate|publish> | cargo xtask languages | cargo xtask covered <lcov> | cargo xtask connectors --matrix [--check [<older list>]] | cargo xtask articles [<family>[/<page>]...] | cargo xtask cards | cargo xtask api [<base url>]"
                .into(),
        ),
    }
}

#[cfg(test)]
mod root_tests {
    use super::{generated, root, root_from, run};
    use crate::util::Out;
    use std::path::PathBuf;

    #[test]
    fn a_command_answers_and_an_unknown_one_says_what_there_is() {
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            run(root(), &args)
        };
        assert!(run(&["languages"]).unwrap().contains("no Python in "));
        let gen = run(&["gen", "--check"]).unwrap();
        assert!(gen.ends_with("every generated file is current"));
        assert!(run(&["formal"]).unwrap().starts_with("formal: "));
        assert!(run(&["connectors", "--matrix", "--check"])
            .unwrap()
            .contains(" parts each"));
        assert!(run(&["articles", "features"]).unwrap().contains("the bar"));
        assert!(run(&["covered"])
            .unwrap_err()
            .contains("needs an lcov file"));
        assert_eq!(
            run(&["bench", "--fast"]).unwrap_err(),
            "bench: unknown argument --fast"
        );
        for args in [&[][..], &["dance"][..]] {
            assert!(run(args).unwrap_err().starts_with("usage: cargo xtask gen"));
        }
    }

    #[test]
    fn a_generation_says_what_it_wrote_and_a_check_what_is_stale() {
        let mut out = Out::new(false);
        out.written = 3;
        assert_eq!(generated(&out).unwrap(), "gen: 3 file(s) written");
        let mut out = Out::new(true);
        out.stale.push("a.md".into());
        let e = generated(&out).unwrap_err();
        assert!(
            e.contains("cargo xtask gen") && e.ends_with("\n  a.md"),
            "{e}"
        );
    }

    /// The site's API and its cards go below the root they are asked for.
    #[test]
    fn the_api_and_the_cards_are_written_below_the_root() {
        let root = crate::util::broken("written", "site");
        for (name, file) in [
            ("api", "site/static/api"),
            ("cards", "site/static/social/en"),
        ] {
            let _ = std::fs::remove_dir_all(root.join(file));
            let said = run(root.clone(), &[name.to_string()]).unwrap();
            assert!(said.starts_with(name) && !said.contains(" 0 "), "{said}");
            assert!(root.join(file).is_dir(), "{file}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_run_time_manifest_dir_wins_over_the_compiled_one() {
        let other = std::ffi::OsString::from("/elsewhere/checkout/xtask");
        assert_eq!(root_from(Some(other)), PathBuf::from("/elsewhere/checkout"));
        assert_eq!(
            root_from(None),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
        );
    }
}
