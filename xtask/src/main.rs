//! `cargo xtask <command>`: the repository's generators and gates.
//!
//! - `gen [--check]`: every derived file (fixture plans, schemas, docs references, wiki pages,
//!   diagrams, site data and content, the design derived from AlgoGlyph). `--check` writes nothing
//!   and fails on drift.
//! - `cards`: the social cards (SVG) of every site page into site/static/social/ (ignored);
//!   scripts/site-build.mjs rasterizes them.

mod design;
mod fixtures;
mod portrait;
mod site;
mod svg;
mod util;

use std::path::PathBuf;
use util::Out;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
            let r = fixtures::run(&root, &mut out)
                .and_then(|_| design::run(&root, &mut out))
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
        Some("cards") => site::cards(&root).map(|n| println!("cards: {n} social card(s) written")),
        _ => Err("usage: cargo xtask gen [--check] | cargo xtask cards".into()),
    };
    if let Err(e) = result {
        eprintln!("xtask: {e}");
        std::process::exit(1);
    }
}
