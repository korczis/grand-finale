//! The probe: code with a covered path and an uncovered one, and tests of every outcome.

/// The sign of a number; no test asks about a negative one, so that branch stays unrun.
pub fn sign(n: i64) -> &'static str {
    if n > 0 {
        "positive"
    } else if n == 0 {
        "zero"
    } else {
        "negative"
    }
}

#[cfg(test)]
mod tests {
    use super::sign;

    #[test]
    fn positive_is_positive() {
        assert_eq!(sign(3), "positive");
    }

    #[test]
    fn zero_is_zero() {
        assert_eq!(sign(0), "zero");
    }

    #[test]
    fn a_failure_with_markup() {
        assert_eq!(sign(1), "<script>alert(1)</script> & \"zero\"", "the probe fails on purpose");
    }

    #[test]
    #[ignore = "the probe ignores it on purpose"]
    fn ignored_on_purpose() {}

    #[test]
    fn passes_on_the_second_attempt() {
        // A marker file in the target directory: absent on the first attempt, present on the retry.
        let marker = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/flaky-marker");
        if marker.exists() {
            std::fs::remove_file(&marker).unwrap();
        } else {
            std::fs::write(&marker, b"1").unwrap();
            panic!("first attempt fails");
        }
    }
}

/// A doctest the probe's doctest run executes.
///
/// ```
/// assert_eq!(gf_verify_probe::sign(5), "positive");
/// ```
pub fn documented() {}
