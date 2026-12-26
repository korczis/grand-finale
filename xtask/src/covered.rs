//! Every changed Rust line is run by a test (rule `project.new-code-is-proven`): the lines a change
//! adds or modifies, read from git, against the line counts `cargo llvm-cov --lcov` wrote.
//!
//! A line without a count is no code (a comment, a type) and asks for nothing, and neither does one
//! of closing brackets alone. What stays
//! unrun on purpose is listed in `xtask/coverage-exempt.toml` with its reason, printed on every
//! run; an entry whose line is gone or runs by now is refused, so the list only shrinks.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const EXEMPT: &str = "xtask/coverage-exempt.toml";

/// Line numbers by the file's path from the repository's root.
type Lines = BTreeMap<String, BTreeSet<usize>>;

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

/// The new side of each hunk of a `git diff --unified=0`.
fn changed(diff: &str) -> Result<Lines, String> {
    let mut out = Lines::new();
    let mut file = None;
    for line in diff.lines() {
        if let Some(path) = line.strip_prefix("+++ ") {
            file = path.strip_prefix("b/").map(str::to_string);
        } else if let Some(hunk) = line.strip_prefix("@@ ") {
            let Some(file) = &file else { continue };
            let bad = || format!("git diff: a hunk that cannot be read: {line}");
            let new = hunk.split(' ').nth(1).and_then(|h| h.strip_prefix('+'));
            let (from, count) = new
                .map(|h| h.split_once(',').unwrap_or((h, "1")))
                .ok_or_else(bad)?;
            let from: usize = from.parse().map_err(|_| bad())?;
            let count: usize = count.parse().map_err(|_| bad())?;
            out.entry(file.clone())
                .or_default()
                .extend(from..from + count);
        }
    }
    Ok(out)
}

/// The lines with code and how often each ran, from an lcov report. A file reported more than once
/// (a library and its tests) counts a line as run when any of its records ran it.
fn counts(lcov: &str, root: &Path) -> Result<BTreeMap<String, BTreeMap<usize, u64>>, String> {
    let mut out: BTreeMap<String, BTreeMap<usize, u64>> = BTreeMap::new();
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

/// What the gate says: how many changed lines of code it judged and which exemptions it used.
#[derive(Debug, PartialEq)]
struct Verdict {
    judged: usize,
    exempt: Vec<String>,
}

/// `read` gives a file's text in the tree being judged.
fn judge(
    changed: &Lines,
    counts: &BTreeMap<String, BTreeMap<usize, u64>>,
    exempt: &[Exempt],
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
        let unrun = of_file.is_some_and(|c| {
            c.iter()
                .any(|(n, ran)| *ran == 0 && text(&e.file, *n) == e.line)
        });
        if e.because.trim().is_empty() {
            found.push(format!("{EXEMPT}: {}: '{}' has no reason", e.file, e.line));
        } else if !unrun {
            found.push(format!(
                "{EXEMPT}: {}: '{}' runs or is gone; take the entry out",
                e.file, e.line
            ));
        } else {
            said.push(format!("exempt: {}: '{}': {}", e.file, e.line, e.because));
        }
    }
    let mut judged = 0;
    for (file, lines) in changed {
        let Some(of_file) = counts.get(file) else {
            // A test's own file is not measured; a source file with code that no build measured is
            // a gap that would otherwise look like a pass.
            let source = file.contains("/src/");
            if source && read(file).is_some_and(|t| t.contains("fn ")) {
                found.push(format!("{file}: the report does not know this file"));
            }
            continue;
        };
        for n in lines {
            let Some(ran) = of_file.get(n) else { continue };
            let line = text(file, *n);
            // A line of closing brackets says nothing of its own; its count is the error path of
            // the call above it. The browser gate (tests/e2e/coverage.mjs) reads it the same way.
            if !line.contains(char::is_alphanumeric) {
                continue;
            }
            judged += 1;
            if *ran == 0 && !exempt.iter().any(|e| e.file == *file && e.line == line) {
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

/// `covered <lcov file> <base>`: judges what the tree changed since it left `base`.
pub fn check(root: &Path, args: &[String]) -> Result<String, String> {
    let [report, base] = args else {
        return Err("covered needs an lcov file and the revision to compare with".into());
    };
    let lcov = std::fs::read_to_string(root.join(report)).map_err(|e| format!("{report}: {e}"))?;
    let from = git(root, &["merge-base", base, "HEAD"])?;
    let diff = git(
        root,
        &[
            "diff",
            "--unified=0",
            "--no-color",
            "--no-ext-diff",
            from.trim(),
            "--",
            "*.rs",
        ],
    )?;
    let list = match std::fs::read_to_string(root.join(EXEMPT)) {
        Ok(text) => toml::from_str::<Exemptions>(&text).map_err(|e| format!("{EXEMPT}: {e}"))?,
        Err(_) => Exemptions::default(),
    };
    let v = judge(&changed(&diff)?, &counts(&lcov, root)?, &list.exempt, |f| {
        std::fs::read_to_string(root.join(f)).ok()
    })?;
    let mut said = v.exempt;
    said.push(format!(
        "covered: every one of {} changed line(s) of code ran in a test",
        v.judged
    ));
    Ok(said.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &str = "diff --git a/crates/a/src/lib.rs b/crates/a/src/lib.rs\n--- a/crates/a/src/lib.rs\n+++ b/crates/a/src/lib.rs\n@@ -1 +1,2 @@ fn x\n+one\n+two\n@@ -9,2 +8,0 @@\n-gone\n@@ -20 +19 @@\n+three\ndiff --git a/old.rs b/old.rs\n--- a/old.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n";
    const SOURCE: &str = "fn one() {\n    two();\n    three();\n}\n";

    fn lines(file: &str, n: &[usize]) -> Lines {
        [(file.to_string(), n.iter().copied().collect())].into()
    }

    fn report(ran: [u64; 3]) -> BTreeMap<String, BTreeMap<usize, u64>> {
        let lcov = format!(
            "SF:/r/crates/a/src/lib.rs\nDA:1,{}\nDA:2,{}\nDA:3,{}\nend_of_record\n",
            ran[0], ran[1], ran[2]
        );
        counts(&lcov, Path::new("/r")).unwrap()
    }

    fn exempt(line: &str, because: &str) -> Vec<Exempt> {
        vec![Exempt {
            file: "crates/a/src/lib.rs".into(),
            line: line.into(),
            because: because.into(),
        }]
    }

    fn verdict(changed: &Lines, ran: [u64; 3], ex: &[Exempt]) -> Result<Verdict, String> {
        judge(changed, &report(ran), ex, |_| Some(SOURCE.into()))
    }

    #[test]
    fn a_diff_gives_the_lines_of_its_new_side() {
        let c = changed(DIFF).unwrap();
        assert_eq!(c, lines("crates/a/src/lib.rs", &[1, 2, 19]));
        for bad in ["@@ -1 @@", "@@ -1 +x @@", "@@ -1 +1,y @@"] {
            let e = changed(&format!("+++ b/a.rs\n{bad}\n")).unwrap_err();
            assert!(e.contains("cannot be read"), "{e}");
        }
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
    fn a_changed_line_no_test_ran_is_refused_by_file_and_line() {
        let c = lines("crates/a/src/lib.rs", &[1, 2, 4]);
        let ok = verdict(&c, [1, 1, 0], &[]).unwrap();
        assert_eq!((ok.judged, ok.exempt.len()), (2, 0), "line 4 is no code");
        let e = verdict(&c, [1, 0, 0], &[]).unwrap_err();
        assert!(
            e.contains("crates/a/src/lib.rs:2: no test ran: two();"),
            "{e}"
        );
        assert!(!e.contains(":3:"), "line 3 did not change: {e}");
    }

    #[test]
    fn an_exemption_needs_a_reason_and_leaves_when_its_line_runs() {
        let c = lines("crates/a/src/lib.rs", &[2]);
        let ok = verdict(&c, [1, 0, 1], &exempt("two();", "needs a disk that fails")).unwrap();
        assert!(ok.exempt[0].contains("needs a disk that fails"));
        let e = verdict(&c, [1, 0, 1], &exempt("two();", " ")).unwrap_err();
        assert!(e.contains("has no reason"), "{e}");
        for (ran, line) in [([1, 1, 1], "two();"), ([1, 0, 1], "four();")] {
            let e = verdict(&c, ran, &exempt(line, "why")).unwrap_err();
            assert!(e.contains("runs or is gone"), "{e}");
        }
        let elsewhere = judge(
            &Lines::new(),
            &BTreeMap::new(),
            &exempt("two();", "why"),
            |_| None,
        );
        assert!(elsewhere.unwrap_err().contains("runs or is gone"));
    }

    #[test]
    fn a_source_file_the_report_does_not_know_is_a_gap() {
        let c = lines("crates/b/src/new.rs", &[1]);
        let e = verdict(&c, [1, 1, 1], &[]).unwrap_err();
        assert!(e.contains("does not know this file"), "{e}");
        // A closing bracket is judged with the call it ends.
        let bracket = judge(
            &lines("crates/a/src/lib.rs", &[2]),
            &report([1, 0, 1]),
            &[],
            |_| Some("fn one() {\n    )?;\n".into()),
        );
        assert_eq!(bracket.unwrap().judged, 0);
        // A file of types has no code to run, and a test's own file is not measured.
        let types = judge(&c, &report([1, 1, 1]), &[], |_| Some("struct A;".into()));
        assert_eq!(types.unwrap().judged, 0);
        assert!(verdict(&lines("crates/b/tests/t.rs", &[1]), [1, 1, 1], &[]).is_ok());
    }

    /// Over a repository of its own: one commit, then a change on top of it.
    #[test]
    fn a_tree_is_judged_against_the_revision_it_left() {
        let root = std::env::temp_dir().join(format!("gf-covered-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("crates/a/src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(root.join("xtask")).unwrap();
        let run = |args: &[&str]| git(&root, args).unwrap();
        run(&["init", "-q"]);
        std::fs::write(src.join("lib.rs"), "fn one() {\n}\n").unwrap();
        run(&["add", "."]);
        run(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.org",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-qm",
            "one",
        ]);
        std::fs::write(src.join("lib.rs"), SOURCE).unwrap();
        let lcov = |ran: u8| {
            let sf = src.join("lib.rs");
            let text = format!("SF:{}\nDA:1,1\nDA:2,{ran}\nDA:3,1\n", sf.display());
            std::fs::write(root.join("c.lcov"), text).unwrap();
        };
        let args = |base: &str| ["c.lcov".to_string(), base.to_string()];
        lcov(1);
        assert!(check(&root, &args("HEAD"))
            .unwrap()
            .contains("2 changed line(s)"));
        lcov(0);
        let e = check(&root, &args("HEAD")).unwrap_err();
        assert!(e.contains("lib.rs:2: no test ran"), "{e}");
        let list = "[[exempt]]\nfile = \"crates/a/src/lib.rs\"\nline = \"two();\"\nbecause = \"planted\"\n";
        std::fs::write(root.join(EXEMPT), list).unwrap();
        assert!(check(&root, &args("HEAD")).unwrap().contains("planted"));
        std::fs::write(root.join(EXEMPT), "exempt = 1").unwrap();
        assert!(check(&root, &args("HEAD")).unwrap_err().contains(EXEMPT));
        assert!(check(&root, &args("nowhere"))
            .unwrap_err()
            .starts_with("git merge-base"));
        assert!(check(&root, &["none.lcov".into(), "HEAD".into()])
            .unwrap_err()
            .contains("none.lcov"));
        assert!(check(&root, &[])
            .unwrap_err()
            .contains("needs an lcov file"));
        assert!(git(&root.join("nowhere"), &["status"])
            .unwrap_err()
            .starts_with("git: "));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
