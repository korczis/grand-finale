//! Bounds on untrusted producer output (ADR 0023). A file past a bound is refused with a problem,
//! never read in part and presented as whole.

/// The largest JUnit, LCOV, coverage JSON or Playwright JSON file read (64 MiB).
pub const INPUT_BYTES: usize = 64 * 1024 * 1024;
/// The deepest XML element nesting accepted; nextest writes 4 levels.
pub const XML_DEPTH: usize = 16;
/// The most test cases one file may hold.
pub const CASES: usize = 200_000;
/// The longest diagnostic kept for a test; the rest stays in the raw artifact.
pub const DIAGNOSTIC_BYTES: usize = 4096;
/// The most files one coverage report may hold.
pub const FILES: usize = 20_000;
/// The longest name (suite, test, path) accepted.
pub const NAME_BYTES: usize = 1024;

/// Room for the mark [`bounded`] leaves after a cut.
pub const CUT: usize = 32;

/// `text` cut at a character boundary to at most `max` bytes, marked when cut.
pub fn bounded(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} [cut at {max} bytes]", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_text_is_kept_and_a_long_one_is_cut_at_a_character() {
        assert_eq!(bounded("abc", 3), "abc");
        assert_eq!(bounded("abcd", 3), "abc [cut at 3 bytes]");
        // "é" is two bytes: a cut inside it moves back to its start.
        assert_eq!(bounded("aé", 2), "a [cut at 2 bytes]");
    }
}
