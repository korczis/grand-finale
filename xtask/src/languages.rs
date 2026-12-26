//! No Python (rule `project.no-python`): tools are Rust, rules a person reads are Rhai, what runs
//! in the browser is WASM, and only the site's build and its browser tests are JavaScript.

use std::path::Path;

/// What a tracked file may not be.
const FILES: [&str; 5] = [
    ".py",
    ".pyi",
    ".ipynb",
    "pyproject.toml",
    "requirements.txt",
];

fn is_interpreter(word: &str) -> bool {
    let name = word.rsplit('/').next().unwrap_or(word);
    ["python", "pip"].iter().any(|tool| {
        name.strip_prefix(tool)
            .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'))
    })
}

/// Whether a line starts Python: its name, then an option, a script or `install`; a shebang; or the
/// action that installs it. A word in a sentence is none of these.
fn starts(line: &str) -> bool {
    if line.contains("actions/setup-python") {
        return true;
    }
    let words: Vec<&str> = line
        .split(|c: char| c.is_whitespace() || "`\"'$();|&=".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    let shebang = line.starts_with("#!") && words.last().is_some_and(|w| is_interpreter(w));
    shebang
        || words.windows(2).any(|w| {
            is_interpreter(w[0])
                && (w[1].starts_with('-') || w[1].ends_with(".py") || w[1] == "install")
        })
}

/// Records of what was once done keep their words.
fn is_record(path: &str) -> bool {
    path.starts_with(".ai/") || path == "PROGRESS.md" || path == "xtask/src/languages.rs"
}

fn judge(path: &str, text: Option<&str>) -> Vec<String> {
    let mut found = vec![];
    if FILES.iter().any(|f| path.ends_with(f)) {
        found.push(format!("{path}: a Python file"));
    }
    if !is_record(path) {
        for (n, line) in text.unwrap_or_default().lines().enumerate() {
            if starts(line) {
                found.push(format!("{path}:{}: starts Python", n + 1));
            }
        }
    }
    found
}

/// Judges every file git tracks and answers how many it read.
pub fn check(root: &Path) -> Result<usize, String> {
    let git = std::process::Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    let listed = String::from_utf8_lossy(&git.stdout).into_owned();
    let paths: Vec<&str> = listed.split('\0').filter(|p| !p.is_empty()).collect();
    if paths.is_empty() {
        return Err("git lists no file here, so nothing was judged".into());
    }
    let found: Vec<String> = paths
        .iter()
        .filter(|path| root.join(path).exists())
        .flat_map(|path| {
            judge(
                path,
                std::fs::read_to_string(root.join(path)).ok().as_deref(),
            )
        })
        .collect();
    if found.is_empty() {
        Ok(paths.len())
    } else {
        Err(format!(
            "write it in Rust, Rhai or WASM (rule project.no-python):\n  {}",
            found.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repository_holds_no_python() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(check(root).unwrap() > 100);
        assert!(check(Path::new("/")).unwrap_err().contains("no file"));
    }

    #[test]
    fn a_file_and_a_call_are_refused_and_a_sentence_is_not() {
        assert_eq!(judge("tools/a.py", None), ["tools/a.py: a Python file"]);
        assert_eq!(judge("a/pyproject.toml", Some("")).len(), 1);
        for line in [
            "python3 check.py",
            "  run: python3 -c 'print(1)'",
            "x=\"$(python -m http.server)\"",
            "#!/usr/bin/env python3",
            "#!/usr/bin/python3.12",
            "pip3 install numpy",
            "- uses: actions/setup-python@v5",
        ] {
            assert_eq!(
                judge("ci.yml", Some(line)),
                ["ci.yml:1: starts Python"],
                "{line}"
            );
        }
        for line in [
            "The owner said no Python - ever.",
            "a client in Python or Go",
            "pipeline -x",
        ] {
            assert_eq!(judge("a.md", Some(line)), Vec::<String>::new(), "{line}");
        }
        assert!(judge(".ai/repo/x.yaml", Some("python3 check.py")).is_empty());
    }

    #[test]
    fn a_tracked_python_file_is_refused_by_name() {
        let root = std::env::temp_dir().join(format!("gf-languages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("tool.py"), "pass\n").unwrap();
        for args in [&["init", "-q"][..], &["add", "tool.py"][..]] {
            let git = std::process::Command::new("git")
                .args(args)
                .current_dir(&root)
                .status();
            assert!(git.unwrap().success());
        }
        let e = check(&root).unwrap_err();
        assert!(e.ends_with("\n  tool.py: a Python file"), "{e}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
