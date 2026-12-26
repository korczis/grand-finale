//! Writing generated files, or checking them for drift.

use std::path::Path;

pub fn json_pretty<T: serde::Serialize>(v: &T) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("serializes");
    s.push('\n');
    s
}

/// Writes generated files, or in check mode records every file that would change.
pub struct Out {
    pub check: bool,
    pub stale: Vec<String>,
    pub written: usize,
}

impl Out {
    pub fn new(check: bool) -> Self {
        Out {
            check,
            stale: vec![],
            written: 0,
        }
    }

    pub fn write(&mut self, root: &Path, rel: &str, content: &str) -> Result<(), String> {
        self.write_bytes(root, rel, content.as_bytes())
    }

    pub fn write_bytes(&mut self, root: &Path, rel: &str, content: &[u8]) -> Result<(), String> {
        let path = root.join(rel);
        let same = std::fs::read(&path)
            .map(|old| old == content)
            .unwrap_or(false);
        if same {
            return Ok(());
        }
        if self.check {
            self.stale.push(rel.to_string());
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{rel}: {e}"))?;
        }
        std::fs::write(&path, content).map_err(|e| format!("{rel}: {e}"))?;
        self.written += 1;
        Ok(())
    }

    /// Removes a generated file whose source is gone, or records it as stale in check mode.
    pub fn remove(&mut self, root: &Path, rel: &str) -> Result<(), String> {
        if self.check {
            self.stale.push(format!("{rel} (no longer generated)"));
            return Ok(());
        }
        std::fs::remove_file(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        self.written += 1;
        Ok(())
    }
}

/// A root of a test's own: the repository, with the folder `own` copied so that it can be broken.
/// Everything else is a link to the real one, so a test only reads it.
#[cfg(test)]
pub fn broken(name: &str, own: &str) -> std::path::PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (from, to) = (e.path(), to.join(e.file_name()));
            if from.is_dir() {
                copy(&from, &to);
            } else {
                std::fs::copy(from, to).unwrap();
            }
        }
    }
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let root = std::env::temp_dir().join(format!("gf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for e in std::fs::read_dir(repository).unwrap().flatten() {
        if e.file_name() == own {
            copy(&e.path(), &root.join(own));
        } else {
            std::os::unix::fs::symlink(e.path(), root.join(e.file_name())).unwrap();
        }
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_writes_and_removes_nothing_and_says_what_it_would() {
        let root = std::env::temp_dir().join(format!("gf-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut out = Out::new(false);
        out.write(&root, "a/b.txt", "one").unwrap();
        out.write(&root, "a/b.txt", "one").unwrap();
        assert_eq!(out.written, 1, "the same text is not written again");
        let mut check = Out::new(true);
        check.write(&root, "a/b.txt", "one").unwrap();
        check.write(&root, "a/b.txt", "two").unwrap();
        check.remove(&root, "a/b.txt").unwrap();
        assert_eq!(check.stale, ["a/b.txt", "a/b.txt (no longer generated)"]);
        let read = || std::fs::read_to_string(root.join("a/b.txt"));
        assert_eq!(read().unwrap(), "one");
        out.remove(&root, "a/b.txt").unwrap();
        assert!(read().is_err());
        assert!(out
            .remove(&root, "a/b.txt")
            .unwrap_err()
            .starts_with("a/b.txt: "));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
