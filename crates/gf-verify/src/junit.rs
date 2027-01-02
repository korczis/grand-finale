//! The JUnit XML that cargo-nextest writes (`[profile.<p>.junit]`), read as untrusted data.
//!
//! Supported dialect (adapter [`ADAPTER`]), checked against cargo-nextest 0.9.154 output in
//! `fixtures/probe/junit.xml`:
//! - root `<testsuites>` with `tests`, `failures`, `errors` and `skipped` counts;
//! - one `<testsuite name="<binary id>">` per test binary;
//! - `<testcase name classname time>`, holding at most one of `<failure>`, `<error>`, `<skipped>`,
//!   plus `<flakyFailure>`/`<flakyError>` for failed attempts before a pass and
//!   `<rerunFailure>`/`<rerunError>` for failed retries after a failure;
//! - `<system-out>`, `<system-err>` and `<properties>` are skipped.
//!
//! nextest does not list an ignored test in JUnit; [`crate::inventory`] adds it from
//! `cargo nextest list`. A DOCTYPE, an entity other than the five XML ones, a nesting past
//! [`limits::XML_DEPTH`] or a file past [`limits::INPUT_BYTES`] is refused: no DTD is ever read.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::limits;
use crate::model::{Attempt, Location, Outcome, TestCase};

/// The adapter version written into [`crate::model::ProducerRun::adapter`].
pub const ADAPTER: &str = "nextest-junit/1";

/// What a JUnit file holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Junit {
    pub cases: Vec<TestCase>,
    /// The counts the root element declares: tests, failures, errors, skipped.
    pub declared: Declared,
    /// What did not add up, in words.
    pub problems: Vec<String>,
}

/// The counts a `<testsuites>` element declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Declared {
    pub tests: u64,
    pub failures: u64,
    pub errors: u64,
    pub skipped: u64,
}

/// Why a file was refused whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    NotUtf8,
    Malformed(String),
    DocType,
    Entity(String),
    TooDeep,
    TooManyCases,
    NotJunit(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::NotUtf8 => write!(f, "not UTF-8"),
            Refusal::Malformed(e) => write!(f, "not well-formed XML: {e}"),
            Refusal::DocType => write!(f, "a DOCTYPE, which is never read"),
            Refusal::Entity(e) => write!(f, "the entity &{e}; is not one of the five XML entities"),
            Refusal::TooDeep => write!(f, "nested deeper than {} elements", limits::XML_DEPTH),
            Refusal::TooManyCases => write!(f, "more test cases than the bound"),
            Refusal::NotJunit(root) => write!(f, "the root element is <{root}>, not <testsuites>"),
        }
    }
}

/// One child of a `<testcase>` that says something about an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Failure,
    Error,
    Skipped,
    FlakyFailure,
    FlakyError,
    RerunFailure,
    RerunError,
}

impl Mark {
    fn of(name: &[u8]) -> Option<Mark> {
        Some(match name {
            b"failure" => Mark::Failure,
            b"error" => Mark::Error,
            b"skipped" => Mark::Skipped,
            b"flakyFailure" => Mark::FlakyFailure,
            b"flakyError" => Mark::FlakyError,
            b"rerunFailure" => Mark::RerunFailure,
            b"rerunError" => Mark::RerunError,
            _ => return None,
        })
    }
}

/// A test case as it is being read.
#[derive(Default)]
struct Open {
    suite: String,
    name: String,
    time_ms: u64,
    marks: Vec<(Mark, u64, String)>,
}

/// Reads a nextest JUnit file. A refusal means nothing in the file is believed.
pub fn read(bytes: &[u8]) -> Result<Junit, Refusal> {
    read_at_most(bytes, limits::CASES)
}

/// [`read`] with another bound on the number of test cases.
pub fn read_at_most(bytes: &[u8], cases: usize) -> Result<Junit, Refusal> {
    if bytes.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(bytes.len()));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().expand_empty_elements = true;
    let mut out = Junit::default();
    let mut path: Vec<Vec<u8>> = Vec::new();
    let mut suite = String::new();
    let mut case: Option<Open> = None;
    // The mark being read: (mark, time, its message attribute, its text so far).
    let mut mark: Option<(Mark, u64, String, String)> = None;
    let mut root_seen = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|e| Refusal::Malformed(e.to_string()))?;
        match event {
            Event::Eof => break,
            Event::DocType(_) => return Err(Refusal::DocType),
            Event::Start(e) => {
                let name = e.local_name().as_ref().as_bytes().to_vec();
                if path.len() >= limits::XML_DEPTH {
                    return Err(Refusal::TooDeep);
                }
                if path.is_empty() {
                    if name != b"testsuites" {
                        return Err(Refusal::NotJunit(String::from_utf8_lossy(&name).into()));
                    }
                    root_seen = true;
                    out.declared = Declared {
                        tests: count(&e, b"tests", &mut out.problems)?,
                        failures: count(&e, b"failures", &mut out.problems)?,
                        errors: count(&e, b"errors", &mut out.problems)?,
                        skipped: count(&e, b"skipped", &mut out.problems)?,
                    };
                } else if name == b"testsuite" && path.len() == 1 {
                    suite = attr(&e, b"name")?.unwrap_or_default();
                } else if name == b"testcase" && path.len() == 2 {
                    if out.cases.len() >= cases {
                        return Err(Refusal::TooManyCases);
                    }
                    case = Some(Open {
                        suite: attr(&e, b"classname")?.unwrap_or_else(|| suite.clone()),
                        name: attr(&e, b"name")?.unwrap_or_default(),
                        time_ms: millis(attr(&e, b"time")?.as_deref(), &mut out.problems),
                        marks: Vec::new(),
                    });
                } else if path.len() == 3 && case.is_some() {
                    if let Some(m) = Mark::of(&name) {
                        let time = millis(attr(&e, b"time")?.as_deref(), &mut out.problems);
                        let message = attr(&e, b"message")?.unwrap_or_default();
                        mark = Some((m, time, message, String::new()));
                    }
                }
                path.push(name);
            }
            Event::Text(t) => {
                if let Some((_, _, _, text)) = mark.as_mut().filter(|_| path.len() == 4) {
                    push_text(text, &t.xml10_content());
                }
            }
            Event::CData(t) => {
                if let Some((_, _, _, text)) = mark.as_mut().filter(|_| path.len() == 4) {
                    push_text(text, &t);
                }
            }
            Event::GeneralRef(r) => {
                let resolved = match r.resolve_char_ref() {
                    Ok(Some(c)) => c.to_string(),
                    Ok(None) => match predefined(&r) {
                        Some(s) => s.to_string(),
                        None => return Err(Refusal::Entity(r.to_string())),
                    },
                    Err(e) => return Err(Refusal::Malformed(e.to_string())),
                };
                if let Some((_, _, _, text)) = mark.as_mut().filter(|_| path.len() == 4) {
                    push_text(text, &resolved);
                }
            }
            Event::End(_) => {
                let closed = path.pop().unwrap_or_default();
                // A mark is set only inside a test case and only for a direct child, so a close
                // at depth 3 with a mark set closes that mark.
                let closing = if path.len() == 3 { mark.take() } else { None };
                if let (Some(open), Some((m, time, message, text))) = (case.as_mut(), closing) {
                    // nextest repeats the message as the first line of the text; the message
                    // alone stands only when there is no text.
                    let said = if text.trim().is_empty() {
                        message
                    } else {
                        text
                    };
                    open.marks.push((m, time, said));
                } else if path.len() == 2 && closed == b"testcase" {
                    if let Some(open) = case.take() {
                        out.cases.push(finish(open, &mut out.problems));
                    }
                } else if path.len() == 1 && closed == b"testsuite" {
                    suite.clear();
                }
            }
            // Comments, the XML declaration, processing instructions and empty elements (expanded
            // into Start + End above) say nothing about a test.
            _ => {}
        }
    }
    if !path.is_empty() {
        return Err(Refusal::Malformed("it ends inside an element".into()));
    }
    if !root_seen {
        return Err(Refusal::NotJunit(String::new()));
    }
    reconcile(&mut out);
    Ok(out)
}

/// The five entities XML predefines; nothing else is expanded.
fn predefined(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => return None,
    })
}

/// Appends to a diagnostic while it is under the bound (a little over, so [`limits::bounded`]
/// can still say it was cut).
fn push_text(text: &mut String, more: &str) {
    if text.len() <= limits::DIAGNOSTIC_BYTES {
        text.push_str(more);
    }
}

fn attr(e: &BytesStart, key: &[u8]) -> Result<Option<String>, Refusal> {
    for a in e.attributes() {
        let a = a.map_err(|err| Refusal::Malformed(err.to_string()))?;
        if a.key.local_name().as_ref().as_bytes() == key {
            let v = a
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|err| match err {
                    quick_xml::Error::Escape(
                        quick_xml::escape::EscapeError::UnrecognizedEntity(_, n),
                    ) => Refusal::Entity(n),
                    other => Refusal::Malformed(other.to_string()),
                })?;
            return Ok(Some(limits::bounded(&v, limits::NAME_BYTES)));
        }
    }
    Ok(None)
}

/// A count attribute; a missing one is 0 and a non-number is a problem, also read as 0.
fn count(e: &BytesStart, key: &[u8], problems: &mut Vec<String>) -> Result<u64, Refusal> {
    Ok(match attr(e, key)? {
        None => 0,
        Some(v) => v.parse().unwrap_or_else(|_| {
            problems.push(format!(
                "the root's {} is {v:?}, not a count",
                String::from_utf8_lossy(key)
            ));
            0
        }),
    })
}

/// Seconds with a fraction, as nextest writes them, to whole milliseconds rounded down.
fn millis(time: Option<&str>, problems: &mut Vec<String>) -> u64 {
    let Some(t) = time else { return 0 };
    let (whole, frac) = t.split_once('.').unwrap_or((t, ""));
    let ok = !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && frac.bytes().all(|b| b.is_ascii_digit());
    let secs = whole.parse::<u64>().ok().filter(|_| ok);
    let Some(secs) = secs else {
        problems.push(format!("a duration {t:?} is not a number of seconds"));
        return 0;
    };
    let ms: u64 = frac
        .bytes()
        .chain(std::iter::repeat(b'0'))
        .take(3)
        .fold(0, |n, b| n * 10 + u64::from(b - b'0'));
    secs.saturating_mul(1000).saturating_add(ms)
}

/// A test case from what was read: its outcome, attempts and diagnostic.
fn finish(open: Open, problems: &mut Vec<String>) -> TestCase {
    let final_marks: Vec<&(Mark, u64, String)> = open
        .marks
        .iter()
        .filter(|(m, _, _)| matches!(m, Mark::Failure | Mark::Error | Mark::Skipped))
        .collect();
    if final_marks.len() > 1 {
        problems.push(format!(
            "{}::{} has {} final results",
            open.suite,
            open.name,
            final_marks.len()
        ));
    }
    let outcome = match final_marks.first().map(|(m, _, _)| *m) {
        Some(Mark::Failure) => Outcome::Failed,
        Some(Mark::Error) => Outcome::Errored,
        Some(_) => Outcome::Skipped,
        None if open
            .marks
            .iter()
            .any(|(m, _, _)| matches!(m, Mark::FlakyFailure | Mark::FlakyError)) =>
        {
            Outcome::Flaky
        }
        None => Outcome::Passed,
    };
    let attempt = |m: Mark, ms: u64| Attempt {
        outcome: match m {
            Mark::Error | Mark::FlakyError | Mark::RerunError => Outcome::Errored,
            Mark::Skipped => Outcome::Skipped,
            _ => Outcome::Failed,
        },
        duration_ms: ms,
    };
    let mut attempts = Vec::new();
    match outcome {
        Outcome::Flaky => {
            for (m, ms, _) in open
                .marks
                .iter()
                .filter(|(m, _, _)| matches!(m, Mark::FlakyFailure | Mark::FlakyError))
            {
                attempts.push(attempt(*m, *ms));
            }
            attempts.push(Attempt {
                outcome: Outcome::Passed,
                duration_ms: open.time_ms,
            });
        }
        Outcome::Passed => attempts.push(Attempt {
            outcome: Outcome::Passed,
            duration_ms: open.time_ms,
        }),
        _ => {
            let first = final_marks
                .first()
                .map(|(m, _, _)| *m)
                .unwrap_or(Mark::Failure);
            attempts.push(attempt(first, open.time_ms));
            for (m, ms, _) in open
                .marks
                .iter()
                .filter(|(m, _, _)| matches!(m, Mark::RerunFailure | Mark::RerunError))
            {
                attempts.push(attempt(*m, *ms));
            }
        }
    }
    // The diagnostic of the final result, or of the first failed attempt of a flaky test.
    let said = final_marks.first().copied().or_else(|| {
        open.marks
            .iter()
            .find(|(m, _, _)| matches!(m, Mark::FlakyFailure | Mark::FlakyError))
    });
    let text = said
        .map(|(_, _, t)| t.trim().to_string())
        .filter(|t| !t.is_empty());
    let (reason, diagnostic) = match outcome {
        Outcome::Skipped => (
            text.or_else(|| Some("skipped by the producer".into())),
            None,
        ),
        _ => (
            None,
            text.map(|t| limits::bounded(&t, limits::DIAGNOSTIC_BYTES)),
        ),
    };
    let failed_at = diagnostic.as_deref().and_then(panic_location);
    TestCase {
        id: format!("nextest:{}::{}", open.suite, open.name),
        suite: open.suite,
        name: open.name,
        outcome,
        attempts,
        reason,
        diagnostic,
        defined_at: None,
        failed_at,
    }
}

/// `panicked at <path>:<line>:<column>` in a Rust panic message, when the path is relative.
pub fn panic_location(text: &str) -> Option<Location> {
    let rest = &text[text.find("panicked at ")? + "panicked at ".len()..];
    let spot = rest.split(['\n', ' ']).next()?.trim_end_matches(':');
    let mut parts = spot.rsplitn(3, ':');
    let _column = parts.next()?.parse::<u32>().ok()?;
    let line = parts.next()?.parse::<u32>().ok()?;
    let path = parts.next()?;
    crate::paths::relative(path).map(|path| Location { path, line })
}

/// Compares the declared counts with the cases read and names each difference.
fn reconcile(out: &mut Junit) {
    let n = |o: Outcome| out.cases.iter().filter(|c| c.outcome == o).count() as u64;
    let read = [
        ("tests", out.declared.tests, out.cases.len() as u64),
        ("failures", out.declared.failures, n(Outcome::Failed)),
        ("errors", out.declared.errors, n(Outcome::Errored)),
        ("skipped", out.declared.skipped, n(Outcome::Skipped)),
    ];
    for (what, declared, found) in read {
        if declared != found {
            out.problems.push(format!(
                "the root declares {declared} {what}, the file holds {found}"
            ));
        }
    }
    let mut ids: Vec<&str> = out.cases.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    for pair in ids.windows(2) {
        if pair[0] == pair[1] {
            out.problems
                .push(format!("{} appears more than once", pair[0]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE: &str = include_str!("../fixtures/probe/junit.xml");

    fn case<'a>(j: &'a Junit, name: &str) -> &'a TestCase {
        j.cases.iter().find(|c| c.name == name).unwrap()
    }

    #[test]
    fn the_probe_reads_as_nextest_wrote_it() {
        let j = read(PROBE.as_bytes()).unwrap();
        assert_eq!(j.problems, Vec::<String>::new());
        assert_eq!(
            j.declared,
            Declared {
                tests: 4,
                failures: 1,
                errors: 0,
                skipped: 0
            }
        );
        assert_eq!(j.cases.len(), 4);
        let pass = case(&j, "tests::positive_is_positive");
        assert_eq!(
            pass.id,
            "nextest:gf-verify-probe::tests::positive_is_positive"
        );
        assert_eq!(pass.outcome, Outcome::Passed);
        assert_eq!(
            pass.attempts,
            vec![Attempt {
                outcome: Outcome::Passed,
                duration_ms: 18
            }]
        );
        let flaky = case(&j, "tests::passes_on_the_second_attempt");
        assert_eq!(flaky.outcome, Outcome::Flaky);
        assert_eq!(
            flaky.attempts,
            vec![
                Attempt {
                    outcome: Outcome::Failed,
                    duration_ms: 18
                },
                Attempt {
                    outcome: Outcome::Passed,
                    duration_ms: 19
                }
            ]
        );
        assert!(flaky
            .diagnostic
            .as_deref()
            .unwrap()
            .contains("first attempt fails"));
        // The captured output nested in the mark is not part of its diagnostic.
        assert!(!flaky
            .diagnostic
            .as_deref()
            .unwrap()
            .contains("running 1 test"));
        let failed = case(&j, "tests::a_failure_with_markup");
        assert_eq!(failed.outcome, Outcome::Failed);
        assert_eq!(failed.attempts.len(), 2);
        assert!(failed.attempts.iter().all(|a| a.outcome == Outcome::Failed));
        // The markup is text: unescaped once, never interpreted.
        assert!(failed
            .diagnostic
            .as_deref()
            .unwrap()
            .contains("<script>alert(1)</script> & \\\"zero\\\""));
        assert_eq!(
            failed.failed_at,
            Some(Location {
                path: "src/lib.rs".into(),
                line: 30
            })
        );
    }

    fn wrap(cases: &str, counts: &str) -> String {
        format!("<?xml version=\"1.0\"?><testsuites {counts}><testsuite name=\"s\">{cases}</testsuite></testsuites>")
    }

    #[test]
    fn errors_skips_and_retried_errors_keep_their_kind() {
        let x = wrap(
            "<testcase name=\"e\" classname=\"s\" time=\"1.5\"><error message=\"m\">boom</error>\
             <rerunError time=\"0.25\">again</rerunError></testcase>\
             <testcase name=\"k\" classname=\"s\"><skipped message=\"not here\"/></testcase>\
             <testcase name=\"q\" classname=\"s\"><skipped/></testcase>\
             <testcase name=\"f\" classname=\"s\"><flakyError time=\"2\">x</flakyError></testcase>\
             <testcase name=\"c\" classname=\"s\"><failure><![CDATA[in <cdata>]]></failure></testcase>\
             <testcase name=\"o\" classname=\"s\"><failure message=\"only the message\"/></testcase>",
            "tests=\"6\" failures=\"2\" errors=\"1\" skipped=\"2\"",
        );
        let j = read(x.as_bytes()).unwrap();
        assert_eq!(j.problems, Vec::<String>::new());
        let e = case(&j, "e");
        assert_eq!(e.outcome, Outcome::Errored);
        assert_eq!(
            e.attempts,
            vec![
                Attempt {
                    outcome: Outcome::Errored,
                    duration_ms: 1500
                },
                Attempt {
                    outcome: Outcome::Errored,
                    duration_ms: 250
                }
            ]
        );
        assert_eq!(e.diagnostic.as_deref(), Some("boom"));
        assert_eq!(
            case(&j, "o").diagnostic.as_deref(),
            Some("only the message")
        );
        assert_eq!(case(&j, "k").reason.as_deref(), Some("not here"));
        assert_eq!(
            case(&j, "q").reason.as_deref(),
            Some("skipped by the producer")
        );
        assert_eq!(case(&j, "q").attempts[0].outcome, Outcome::Skipped);
        assert_eq!(case(&j, "f").outcome, Outcome::Flaky);
        assert_eq!(
            case(&j, "f").attempts[0],
            Attempt {
                outcome: Outcome::Errored,
                duration_ms: 2000
            }
        );
        assert_eq!(case(&j, "c").diagnostic.as_deref(), Some("in <cdata>"));
    }

    #[test]
    fn a_file_cut_after_a_whole_case_is_refused() {
        let cut = PROBE.find("</testcase>").unwrap() + "</testcase>".len();
        let why = read(&PROBE.as_bytes()[..cut]).unwrap_err();
        assert_eq!(why, Refusal::Malformed("it ends inside an element".into()));
    }

    #[test]
    fn counts_that_disagree_and_doubled_cases_are_named() {
        let x = wrap(
            "<testcase name=\"a\"/><testcase name=\"a\"/><testcase name=\"b\"><failure/><error/></testcase>",
            "tests=\"9\" failures=\"x\"",
        );
        let j = read(x.as_bytes()).unwrap();
        assert!(
            j.problems.iter().any(|p| p.contains("failures is \"x\"")),
            "{:?}",
            j.problems
        );
        assert!(j
            .problems
            .iter()
            .any(|p| p == "the root declares 9 tests, the file holds 3"));
        assert!(j
            .problems
            .iter()
            .any(|p| p == "nextest:s::a appears more than once"));
        assert!(j.problems.iter().any(|p| p == "s::b has 2 final results"));
        // The suite is the classname when given, else the enclosing suite.
        assert_eq!(j.cases[0].suite, "s");
    }

    #[test]
    fn a_duration_that_is_not_seconds_is_a_problem() {
        for (t, ms) in [("0.0005", 0), ("3", 3000), ("12.3456", 12345)] {
            let j = read(
                wrap(
                    &format!("<testcase name=\"a\" time=\"{t}\"/>"),
                    "tests=\"1\"",
                )
                .as_bytes(),
            )
            .unwrap();
            assert_eq!(j.cases[0].attempts[0].duration_ms, ms, "{t}");
        }
        for t in ["-1", "1e3", ".5", "x"] {
            let j = read(
                wrap(
                    &format!("<testcase name=\"a\" time=\"{t}\"/>"),
                    "tests=\"1\"",
                )
                .as_bytes(),
            )
            .unwrap();
            assert!(
                j.problems
                    .iter()
                    .any(|p| p.contains("not a number of seconds")),
                "{t}"
            );
        }
    }

    #[test]
    fn what_is_not_junit_or_not_safe_is_refused_whole() {
        let refused = |x: &str| read(x.as_bytes()).unwrap_err();
        assert_eq!(refused("<coverage/>"), Refusal::NotJunit("coverage".into()));
        assert_eq!(refused(""), Refusal::NotJunit(String::new()));
        assert_eq!(
            refused("<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]><testsuites/>"),
            Refusal::DocType
        );
        assert_eq!(
            refused(&wrap(
                "<testcase name=\"a\"><failure>&e;</failure></testcase>",
                ""
            )),
            Refusal::Entity("e".into())
        );
        assert_eq!(
            refused(&wrap("<testcase name=\"&e;\"/>", "")),
            Refusal::Entity("e".into())
        );
        assert!(matches!(
            refused("<testsuites><testsuite></testsuites>"),
            Refusal::Malformed(_)
        ));
        assert!(matches!(
            refused(&wrap(
                "<testcase name=\"a\"><failure>&#xZZ;</failure></testcase>",
                ""
            )),
            Refusal::Malformed(_)
        ));
        assert!(matches!(
            refused("<testsuites a=\"1\" a=\"2\"/>"),
            Refusal::Malformed(_)
        ));
        assert!(matches!(
            refused(&wrap("<testcase name=\"&#xZZ;\"/>", "")),
            Refusal::Malformed(_)
        ));
        let three = wrap(
            "<testcase name=\"a\"/><testcase name=\"b\"/><testcase name=\"c\"/>",
            "",
        );
        assert_eq!(
            read_at_most(three.as_bytes(), 2).unwrap_err(),
            Refusal::TooManyCases
        );
        assert_eq!(read_at_most(three.as_bytes(), 3).unwrap().cases.len(), 3);
        assert_eq!(read(&[0xff, 0xfe]).unwrap_err(), Refusal::NotUtf8);
        let deep = format!(
            "<testsuites>{}{}</testsuites>",
            "<x>".repeat(20),
            "</x>".repeat(20)
        );
        assert_eq!(refused(&deep), Refusal::TooDeep);
        assert_eq!(
            read(&vec![b' '; limits::INPUT_BYTES + 1]).unwrap_err(),
            Refusal::TooLarge(limits::INPUT_BYTES + 1)
        );
        for r in [
            Refusal::TooLarge(1),
            Refusal::NotUtf8,
            Refusal::Malformed("m".into()),
            Refusal::DocType,
            Refusal::Entity("e".into()),
            Refusal::TooDeep,
            Refusal::TooManyCases,
            Refusal::NotJunit("r".into()),
        ] {
            assert!(!r.to_string().is_empty());
        }
    }

    #[test]
    fn character_references_and_the_five_entities_are_text() {
        let j = read(wrap("<testcase name=\"a\"><failure>&#60;b&#x3e; &amp;&lt;&gt;&quot;&apos;</failure></testcase>", "tests=\"1\" failures=\"1\"").as_bytes()).unwrap();
        assert_eq!(j.cases[0].diagnostic.as_deref(), Some("<b> &<>\"'"));
    }

    #[test]
    fn a_long_diagnostic_is_cut_and_says_so() {
        let long = "x".repeat(limits::DIAGNOSTIC_BYTES * 3);
        let j = read(
            wrap(
                &format!("<testcase name=\"a\"><failure>{long}</failure></testcase>"),
                "tests=\"1\" failures=\"1\"",
            )
            .as_bytes(),
        )
        .unwrap();
        assert!(j.cases[0]
            .diagnostic
            .as_deref()
            .unwrap()
            .ends_with(&format!("[cut at {} bytes]", limits::DIAGNOSTIC_BYTES)));
    }

    #[test]
    fn a_panic_location_is_read_only_when_it_is_a_relative_path() {
        assert_eq!(
            panic_location("thread 'x' panicked at crates/a/src/b.rs:12:5:\nboom"),
            Some(Location {
                path: "crates/a/src/b.rs".into(),
                line: 12
            })
        );
        assert_eq!(panic_location("panicked at /home/user/x.rs:1:1"), None);
        assert_eq!(panic_location("panicked at nowhere"), None);
        assert_eq!(panic_location("no panic"), None);
        assert_eq!(panic_location("panicked at a.rs:x:1"), None);
    }
}
