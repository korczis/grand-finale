//! Every line of Rust in the repository, and with `--scripts` of the Node scripts, is run by a test (rule `project.new-code-is-proven`):
//! the tracked files, read from git, against the line counts
//! `cargo llvm-cov --lcov` or `node --test --test-reporter=lcov` wrote.
//!
//! A line without a count is no code (a comment, a type) and asks for nothing. Neither does one of
//! closing brackets alone, nor one that stops the program because nothing may reach it
//! (`unreachable!`, `panic!`): a test that ran it would have failed. What else stays unrun on
//! purpose is listed in `xtask/coverage-exempt.toml` with its reason, printed on every run; an
//! entry with the line `*` stands for a whole file no report knows, such as a build that is itself the
//! test. An entry whose line is gone or runs by now is refused, so the list only shrinks.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

const EXEMPT: &str = "xtask/coverage-exempt.toml";

/// How often each line with code ran, by the file's path from the repository's root.
type Counts = BTreeMap<String, BTreeMap<usize, u64>>;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Exemptions {
    #[serde(default)]
    exempt: Vec<Exempt>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exempt {
    file: String,
    /// The line itself, trimmed: a number would move with every edit above it.
    line: String,
    because: String,
}

/// Whether a line asks for a test at all.
fn asks(line: &str) -> bool {
    let stops = ["unreachable!(", "panic!("]
        .iter()
        .any(|m| line.contains(m));
    !stops && line.contains(char::is_alphanumeric)
}

/// The lines with code and how often each ran, from an lcov report. A file reported more than once
/// (a library and its tests) counts a line as run when any of its records ran it.
fn counts(lcov: &str, root: &Path) -> Result<Counts, String> {
    let mut out: Counts = BTreeMap::new();
    let mut file = String::new();
    for line in lcov.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            let path = Path::new(path);
            file = path
                .strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned();
        } else if let Some(da) = line.strip_prefix("DA:") {
            let bad = || format!("lcov: a line that cannot be read: {line}");
            let mut parts = da.split(',').map(str::parse::<u64>);
            let (Some(Ok(n)), Some(Ok(ran))) = (parts.next(), parts.next()) else {
                return Err(bad());
            };
            *out.entry(file.clone())
                .or_default()
                .entry(n as usize)
                .or_default() += ran;
        }
    }
    if out.is_empty() {
        return Err("the lcov report counts no line, so nothing was judged".into());
    }
    Ok(out)
}

/// What the gate says: how many lines of code it judged and which exemptions it used.
#[derive(Debug, PartialEq)]
struct Verdict {
    judged: usize,
    exempt: Vec<String>,
}

/// `files` are the files git tracks, `source` tells which of them a report must know, and `read` gives the text of one.
fn judge(
    files: &[&str],
    counts: &Counts,
    exempt: &[Exempt],
    source: impl Fn(&str) -> bool,
    read: impl Fn(&str) -> Option<String>,
) -> Result<Verdict, String> {
    let text = |file: &str, n: usize| -> String {
        let all = read(file).unwrap_or_default();
        all.lines()
            .nth(n - 1)
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let mut found = vec![];
    let mut said = vec![];
    for e in exempt {
        let of_file = counts.get(&e.file);
        let whole = e.line == "*" && of_file.is_none() && files.contains(&e.file.as_str());
        let unrun = of_file.is_some_and(|c| {
            c.iter()
                .any(|(n, ran)| *ran == 0 && text(&e.file, *n) == e.line)
        });
        if e.because.trim().is_empty() {
            found.push(format!("{EXEMPT}: {}: '{}' has no reason", e.file, e.line));
        } else if !unrun && !whole {
            found.push(format!(
                "{EXEMPT}: {}: '{}' runs or is gone; take the entry out",
                e.file, e.line
            ));
        } else {
            said.push(format!("exempt: {}: '{}': {}", e.file, e.line, e.because));
        }
    }
    let mut judged = 0;
    for &file in files {
        let Some(of_file) = counts.get(file) else {
            // A test's own file is not measured; a source file with code that no build measured is
            // a gap that would otherwise look like a pass.
            let whole = exempt.iter().any(|e| e.file == file && e.line == "*");
            if source(file) && !whole {
                found.push(format!("{file}: the report does not know this file"));
            }
            continue;
        };
        for (n, ran) in of_file {
            let line = text(file, *n);
            if !asks(&line) {
                continue;
            }
            judged += 1;
            if *ran == 0 && !exempt.iter().any(|e| e.file == file && e.line == line) {
                found.push(format!("{file}:{n}: no test ran: {line}"));
            }
        }
    }
    if found.is_empty() {
        Ok(Verdict {
            judged,
            exempt: said,
        })
    } else {
        Err(format!(
            "{} finding(s) (rule project.new-code-is-proven):\n  {}",
            found.len(),
            found.join("\n  ")
        ))
    }
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// `covered [--scripts] <lcov file>`: judges every Rust file, or every script of `scripts/`, that git
/// tracks or is about to.
pub fn check(root: &Path, args: &[String]) -> Result<String, String> {
    let (scripts, report) = match args {
        [report] => (false, report),
        [flag, report] if flag == "--scripts" => (true, report),
        _ => return Err("covered needs an lcov file".into()),
    };
    let glob = if scripts {
        ":(glob)scripts/*.mjs"
    } else {
        "*.rs"
    };
    let lcov = std::fs::read_to_string(root.join(report)).map_err(|e| format!("{report}: {e}"))?;
    let mut list = match std::fs::read_to_string(root.join(EXEMPT)) {
        Ok(text) => toml::from_str::<Exemptions>(&text).map_err(|e| format!("{EXEMPT}: {e}"))?,
        Err(_) => Exemptions::default(),
    };
    list.exempt.retain(|e| e.file.ends_with(".mjs") == scripts);
    let known = ["ls-files", "--cached", "--others", "--exclude-standard"];
    let files = git(root, &[&known[..], &["--", glob]].concat())?;
    let files: Vec<&str> = files.lines().collect();
    let read = |f: &str| std::fs::read_to_string(root.join(f)).ok();
    let source = |f: &str| match scripts {
        true => !f.ends_with(".test.mjs"),
        // A file of types has no code to run.
        false => f.contains("/src/") && read(f).is_some_and(|t| t.contains("fn ")),
    };
    let v = judge(&files, &counts(&lcov, root)?, &list.exempt, source, read)?;
    let mut said = v.exempt;
    said.push(format!(
        "covered: every one of {} line(s) of code ran in a test",
        v.judged
    ));
    Ok(said.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "crates/a/src/lib.rs";
    const SOURCE: &str = "fn one() {\n    two();\n    three();\n}\n";

    fn report(ran: [u64; 3]) -> Counts {
        let lcov = format!(
            "SF:/r/{FILE}\nDA:1,{}\nDA:2,{}\nDA:3,{}\nDA:4,0\nend_of_record\n",
            ran[0], ran[1], ran[2]
        );
        counts(&lcov, Path::new("/r")).unwrap()
    }

    fn exempt(line: &str, because: &str) -> Vec<Exempt> {
        vec![Exempt {
            file: FILE.into(),
            line: line.into(),
            because: because.into(),
        }]
    }

    fn verdict(ran: [u64; 3], ex: &[Exempt], text: &str) -> Result<Verdict, String> {
        judge(&[FILE], &report(ran), ex, |_| true, |_| Some(text.into()))
    }

    #[test]
    fn a_report_is_read_and_an_empty_or_broken_one_judges_nothing() {
        let twice = "SF:/r/a.rs\nDA:1,0\nDA:2,0\nSF:/r/a.rs\nDA:1,3\nSF:/other/b.rs\nDA:1,1\n";
        let c = counts(twice, Path::new("/r")).unwrap();
        assert_eq!(c["a.rs"], [(1, 3), (2, 0)].into());
        assert!(c.contains_key("/other/b.rs"));
        assert!(counts("", Path::new("/r")).unwrap_err().contains("no line"));
        let e = counts("SF:/r/a.rs\nDA:1\n", Path::new("/r")).unwrap_err();
        assert!(e.contains("DA:1"), "{e}");
    }

    #[test]
    fn a_line_no_test_ran_is_refused_by_file_and_line() {
        let ok = verdict([1, 1, 1], &[], SOURCE).unwrap();
        assert_eq!((ok.judged, ok.exempt.len()), (3, 0), "line 4 is a bracket");
        let e = verdict([1, 0, 1], &[], SOURCE).unwrap_err();
        assert!(e.contains(&format!("{FILE}:2: no test ran: two();")), "{e}");
        assert!(e.starts_with("1 finding(s)"), "{e}");
    }

    #[test]
    fn a_line_that_only_stops_the_program_asks_for_no_test() {
        for stop in ["_ => unreachable!(),", "Ok(_) => panic!(\"accepted\"),"] {
            let text = SOURCE.replace("two();", stop);
            assert_eq!(verdict([1, 0, 1], &[], &text).unwrap().judged, 2);
        }
    }

    #[test]
    fn an_exemption_needs_a_reason_and_leaves_when_its_line_runs() {
        let because = exempt("two();", "needs a disk that fails");
        let ok = verdict([1, 0, 1], &because, SOURCE).unwrap();
        assert!(ok.exempt[0].contains("needs a disk that fails"));
        let e = verdict([1, 0, 1], &exempt("two();", " "), SOURCE).unwrap_err();
        assert!(e.contains("has no reason"), "{e}");
        for (ran, line) in [([1, 1, 1], "two();"), ([1, 0, 1], "four();")] {
            let e = verdict(ran, &exempt(line, "why"), SOURCE).unwrap_err();
            assert!(e.contains("runs or is gone"), "{e}");
        }
        let elsewhere = judge(
            &[],
            &Counts::new(),
            &exempt("two();", "why"),
            |_| true,
            |_| None,
        );
        assert!(elsewhere.unwrap_err().contains("runs or is gone"));
    }

    #[test]
    fn a_source_file_the_report_does_not_know_is_a_gap() {
        let new = "crates/b/src/new.rs";
        let of = |ex: &[Exempt], source: bool| {
            judge(&[new], &report([1, 1, 1]), ex, |_| source, |_| None)
        };
        let e = of(&[], true).unwrap_err();
        assert!(e.contains("does not know this file"), "{e}");
        assert_eq!(of(&[], false).unwrap().judged, 0);
        // A whole file may be exempt while no report knows it, and not a day longer.
        let whole = |file: &str| {
            let mut e = exempt("*", "the build is its test");
            e[0].file = file.into();
            e
        };
        assert!(of(&whole(new), true).unwrap().exempt[0].contains("the build is its test"));
        let known = judge(
            &[FILE],
            &report([1, 1, 1]),
            &whole(FILE),
            |_| true,
            |_| None,
        );
        assert!(known.unwrap_err().contains("runs or is gone"));
    }

    /// Over a repository of its own, where a file nobody has added yet is judged too.
    #[test]
    fn a_tree_is_judged_whole() {
        let root = std::env::temp_dir().join(format!("gf-covered-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("crates/a/src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(root.join("xtask")).unwrap();
        std::fs::write(src.join("lib.rs"), SOURCE).unwrap();
        let args = ["c.lcov".to_string()];
        assert!(check(&root, &args).unwrap_err().starts_with("c.lcov: "));
        let lcov = |ran: u8| {
            let sf = src.join("lib.rs");
            let text = format!("SF:{}\nDA:1,1\nDA:2,{ran}\nDA:3,1\n", sf.display());
            std::fs::write(root.join("c.lcov"), text).unwrap();
        };
        lcov(1);
        let e = check(&root, &args).unwrap_err();
        assert!(e.contains("git ls-files: "), "no repository: {e}");
        git(&root, &["init", "-q"]).unwrap();
        assert!(check(&root, &args).unwrap().contains("3 line(s)"));
        lcov(0);
        let e = check(&root, &args).unwrap_err();
        assert!(e.contains("lib.rs:2: no test ran"), "{e}");
        let list = "[[exempt]]\nfile = \"crates/a/src/lib.rs\"\nline = \"two();\"\nbecause = \"planted\"\n";
        std::fs::write(root.join(EXEMPT), list).unwrap();
        assert!(check(&root, &args).unwrap().contains("planted"));
        // The scripts are judged by their own report, and only by theirs.
        std::fs::create_dir_all(root.join("scripts/vendor")).unwrap();
        for f in ["a.mjs", "a.test.mjs", "vendor/b.mjs"] {
            std::fs::write(root.join("scripts").join(f), "one();\n").unwrap();
        }
        std::fs::write(src.join("types.rs"), "struct A;").unwrap();
        assert!(
            check(&root, &args).is_ok(),
            "a script or a file of types is not asked for"
        );
        let scripts = ["--scripts".to_string(), "s.lcov".to_string()];
        std::fs::write(root.join("s.lcov"), "SF:scripts/other.mjs\nDA:1,1\n").unwrap();
        let e = check(&root, &scripts).unwrap_err();
        assert!(
            e.starts_with("1 finding(s)") && e.contains("scripts/a.mjs: the report"),
            "{e}"
        );
        std::fs::write(root.join("s.lcov"), "SF:scripts/a.mjs\nDA:1,1\n").unwrap();
        assert!(check(&root, &scripts).unwrap().contains("1 line(s)"));
        std::fs::write(root.join(EXEMPT), "exempt = 1").unwrap();
        assert!(check(&root, &args).unwrap_err().contains(EXEMPT));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
