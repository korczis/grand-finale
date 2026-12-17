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
