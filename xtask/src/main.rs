//! `cargo xtask <command>`: the repository's generators and gates.
//!
//! - `gen [--check]`: every derived file (fixture plans, safety fixtures and their recorded
//!   traces, schemas, docs references, wiki pages, diagrams, site data and content). `--check` writes nothing and fails on drift.
//! - `formal [--audit]`: the invariants and threats of formal/ judged against the code, writing nothing;
//!   `gen` judges the same and derives formal/threats.json. `--audit` asks Lean for every theorem's axioms.
//! - `languages`: refuses a Python file and a line that starts Python (rule project.no-python).
//! - `cards`: the social cards (SVG) of every site page into site/static/social/ (ignored);
//!   scripts/site-build.mjs rasterizes them.
//! - `articles [<family>[/<page>]...]`: what is wrong with the long texts of registry/articles/, writing
//!   nothing; `gen` refuses the same.
//! - `api [<base url>]`: the public data as a static JSON API with its OpenAPI description and the tools, into
//!   site/static/api/ (ignored).

mod fixtures;
mod formal;
mod languages;
mod modules;
mod portrait;
mod presence;
mod scene;
mod site;
mod svg;
mod table;
mod util;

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
    let check = args.iter().any(|a| a == "--check");
    let root = root();
    let result = match args.first().map(String::as_str) {
        Some("gen") => {
            let mut out = Out::new(check);
            let r = formal::run(&root, &mut out)
                .and_then(|_| modules::write(&root, &mut out))
                .and_then(|_| fixtures::run(&root, &mut out))
                .and_then(|_| fixtures::safety(&root, &mut out))
                .and_then(|_| site::run(&root, &mut out));
            r.and_then(|_| {
                if check && !out.stale.is_empty() {
                    Err(format!(
                        "generated files are stale (run `cargo xtask gen`):\n  {}",
                        out.stale.join("\n  ")
                    ))
                } else {
                    if !check {
                        println!("gen: {} file(s) written", out.written);
                    } else {
                        println!("gen --check: every generated file is current");
                    }
                    Ok(())
                }
            })
        }
        Some("formal") => formal::report(&root, args.iter().any(|a| a == "--audit"))
            .map(|said| println!("{said}")),
        Some("languages") => languages::check(&root)
            .map(|n| println!("languages: no Python in {n} tracked files")),
        Some("cards") => site::cards(&root).map(|n| println!("cards: {n} social card(s) written")),
        Some("articles") => site::articles(&root, &args[1..])
            .map(|_| println!("articles: every text meets the bar")),
        Some("api") => site::api(&root, args.get(1).map(String::as_str))
            .map(|n| println!("api: {n} document(s) written")),
        _ => Err(
            "usage: cargo xtask gen [--check] | cargo xtask formal [--audit] | cargo xtask languages | cargo xtask articles [<family>[/<page>]...] | cargo xtask cards | cargo xtask api [<base url>]"
                .into(),
        ),
    };
    if let Err(e) = result {
        eprintln!("xtask: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod root_tests {
    use super::root_from;
    use std::path::PathBuf;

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
