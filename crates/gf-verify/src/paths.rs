//! Source paths from producer output, made repository-relative or refused.
//!
//! A producer writes absolute paths of the machine it ran on (a home directory, a runner's work
//! folder). None of them reaches a report: a path inside the repository root becomes relative, and
//! any other path is dropped and counted, never published.

use crate::limits;

/// `path` as a repository-relative path, or `None` when it is absolute, climbs with `..`, holds an
/// empty, `.` or backslash segment, a control character, or is longer than [`limits::NAME_BYTES`].
pub fn relative(path: &str) -> Option<String> {
    if path.is_empty()
        || path.len() > limits::NAME_BYTES
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path.chars().any(char::is_control)
    {
        return None;
    }
    if path
        .split('/')
        .any(|seg| seg.is_empty() || seg == "." || seg == "..")
    {
        return None;
    }
    Some(path.to_string())
}

/// An absolute `path` under `root` as a relative path; `None` outside it or when not valid.
pub fn under(path: &str, root: &str) -> Option<String> {
    let root = root.trim_end_matches('/');
    if root.is_empty() {
        return None;
    }
    let rest = path.strip_prefix(root)?.strip_prefix('/')?;
    relative(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_relative_path_is_kept() {
        assert_eq!(
            relative("crates/gf-engine/src/lib.rs").as_deref(),
            Some("crates/gf-engine/src/lib.rs")
        );
    }

    #[test]
    fn anything_that_could_leave_the_repository_or_hide_is_refused() {
        for bad in [
            "",
            "/etc/passwd",
            "../secret",
            "a/../../b",
            "a//b",
            "./a",
            "a\\b",
            "C:/x",
            "a\nb",
            "a/./b",
        ] {
            assert_eq!(relative(bad), None, "{bad:?}");
        }
        assert_eq!(relative(&"a".repeat(limits::NAME_BYTES + 1)), None);
    }

    #[test]
    fn an_absolute_path_is_made_relative_only_under_the_root() {
        assert_eq!(
            under("/work/repo/src/lib.rs", "/work/repo/").as_deref(),
            Some("src/lib.rs")
        );
        assert_eq!(under("/work/repository/src/lib.rs", "/work/repo"), None);
        assert_eq!(under("/home/user/.cargo/registry/x.rs", "/work/repo"), None);
        assert_eq!(under("/work/repo/../etc", "/work/repo"), None);
        assert_eq!(under("/x", ""), None);
    }
}
