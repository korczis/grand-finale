//! Rust coverage from cargo-llvm-cov, read as untrusted data.
//!
//! One instrumented run is exported twice from the same profile data (adapter [`ADAPTER`],
//! checked against cargo-llvm-cov 0.9.1 output in `fixtures/probe/`):
//! - `cargo llvm-cov report --json`: the per-file summary counts of functions and regions
//!   (`llvm.coverage.json.export`, versions 2 and 3);
//! - `cargo llvm-cov report --lcov`: the count of every executable line (`DA:`), which is LLVM's
//!   own line algorithm, never re-derived here from region segments.
//!
//! Every number is an integer count; no percentage is read, averaged or stored. A file outside the
//! repository root (a dependency, the standard library) is left out and counted, never published
//! with its absolute path. Branches are never measured by this adapter, with the scope's reason:
//! stable rustc instruments none, and llvm-cov's 0 of 0 would read as measured.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::limits;
use crate::model::{Coverage, Exclusion, FileCoverage, Measurement};
use crate::paths;

/// The adapter version written into [`crate::model::ProducerRun::adapter`].
pub const ADAPTER: &str = "llvm-cov-json+lcov/1";

/// What a coverage scope keeps, declared beside the producer (registry/verification.toml).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// The target, profile and features, in words.
    pub name: String,
    /// The repository root as the producer saw it; absolute paths under it become relative.
    pub root: String,
    /// Path prefixes kept; empty keeps every file under the root.
    pub included: Vec<String>,
    pub excluded: Vec<Exclusion>,
    /// Why branches are not measured: this adapter reads no per-branch counts, and stable rustc
    /// instruments none.
    pub branches_because: String,
}

/// A coverage report and what did not add up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub coverage: Coverage,
    /// Files outside the repository root, left out by count.
    pub outside_root: usize,
    /// What the two exports do not agree on: the measurement is not whole.
    pub problems: Vec<String>,
    /// What a reader of the numbers should know; the measurement stands.
    pub notes: Vec<String>,
}

/// Why a coverage export was refused whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    NotUtf8,
    Json(String),
    NotAnExport(String),
    Lcov { line: usize, why: String },
    TooManyFiles,
    Impossible(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::NotUtf8 => write!(f, "not UTF-8"),
            Refusal::Json(e) => write!(f, "not an llvm-cov JSON export: {e}"),
            Refusal::NotAnExport(what) => write!(f, "not a supported llvm-cov export: {what}"),
            Refusal::Lcov { line, why } => write!(f, "LCOV line {line}: {why}"),
            Refusal::TooManyFiles => write!(f, "more than {} files", limits::FILES),
            Refusal::Impossible(what) => write!(f, "impossible counts: {what}"),
        }
    }
}

#[derive(Deserialize)]
struct Export {
    #[serde(rename = "type")]
    kind: String,
    version: String,
    data: Vec<Data>,
}

#[derive(Deserialize)]
struct Data {
    files: Vec<JsonFile>,
}

#[derive(Deserialize)]
struct JsonFile {
    filename: String,
    summary: Summary,
}

#[derive(Deserialize)]
struct Summary {
    lines: Count,
    functions: Count,
    regions: Count,
}

#[derive(Deserialize)]
struct Count {
    count: u64,
    covered: u64,
}

fn text(bytes: &[u8]) -> Result<&str, Refusal> {
    if bytes.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(bytes.len()));
    }
    std::str::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)
}

fn measured(c: &Count, what: &str, path: &str) -> Result<Measurement, Refusal> {
    if c.covered > c.count {
        return Err(Refusal::Impossible(format!(
            "{path}: {} of {} {what} covered",
            c.covered, c.count
        )));
    }
    Ok(Measurement::Measured {
        covered: c.covered,
        total: c.count,
    })
}

/// Each LCOV source file's line counts, by the path it names.
fn lcov(text: &str) -> Result<BTreeMap<String, BTreeMap<u32, u64>>, Refusal> {
    let mut out: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
    let mut current: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        let bad = |why: &str| Refusal::Lcov {
            line: i + 1,
            why: why.to_string(),
        };
        if let Some(path) = line.strip_prefix("SF:") {
            if current.is_some() {
                return Err(bad("a source file starts before the last one ended"));
            }
            if out.contains_key(path) {
                return Err(bad("the same source file twice"));
            }
            if out.len() >= limits::FILES {
                return Err(Refusal::TooManyFiles);
            }
            out.insert(path.to_string(), BTreeMap::new());
            current = Some(path.to_string());
        } else if let Some(rest) = line.strip_prefix("DA:") {
            let path = current
                .as_ref()
                .ok_or_else(|| bad("a line count outside a source file"))?;
            let mut parts = rest.split(',');
            let number = parts
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .filter(|n| *n > 0);
            let hits = parts.next().and_then(|n| n.parse::<u64>().ok());
            let (Some(number), Some(hits)) = (number, hits) else {
                return Err(bad("a line count is not `DA:<line>,<count>`"));
            };
            let lines = out.get_mut(path).expect("inserted at SF");
            if lines.insert(number, hits).is_some() {
                return Err(bad("the same line counted twice"));
            }
        } else if line == "end_of_record" {
            current
                .take()
                .ok_or_else(|| bad("an end of record outside a source file"))?;
        }
        // TN, FN, FNDA, FNF, FNH, BRDA, BRF, BRH, LF and LH are read from the JSON summary.
    }
    if current.is_some() {
        return Err(Refusal::Lcov {
            line: text.lines().count(),
            why: "the last source file never ended".into(),
        });
    }
    Ok(out)
}

/// Consecutive line numbers as `[first, last]` ranges.
pub fn ranges(lines: impl IntoIterator<Item = u32>) -> Vec<[u32; 2]> {
    let mut out: Vec<[u32; 2]> = Vec::new();
    for n in lines {
        match out.last_mut() {
            Some(last) if last[1].checked_add(1) == Some(n) => last[1] = n,
            _ => out.push([n, n]),
        }
    }
    out
}

fn kept(path: &str, scope: &Scope) -> bool {
    let included =
        scope.included.is_empty() || scope.included.iter().any(|p| path.starts_with(p.as_str()));
    included
        && !scope
            .excluded
            .iter()
            .any(|e| path.starts_with(e.prefix.as_str()))
}

fn sum(files: &[FileCoverage], pick: fn(&FileCoverage) -> &Measurement) -> Measurement {
    let (mut covered, mut total) = (0u64, 0u64);
    for f in files {
        if let Measurement::Measured {
            covered: c,
            total: t,
        } = pick(f)
        {
            covered += c;
            total += t;
        }
    }
    Measurement::Measured { covered, total }
}

/// Reads one instrumented run's JSON and LCOV exports under `scope`.
pub fn read(json: &[u8], lcov_bytes: &[u8], scope: &Scope) -> Result<Read, Refusal> {
    let export: Export =
        serde_json::from_str(text(json)?).map_err(|e| Refusal::Json(e.to_string()))?;
    let major = export.version.split('.').next().unwrap_or_default();
    if export.kind != "llvm.coverage.json.export" || !matches!(major, "2" | "3") {
        return Err(Refusal::NotAnExport(format!(
            "{} {}",
            export.kind, export.version
        )));
    }
    let [data] = <[Data; 1]>::try_from(export.data)
        .map_err(|d| Refusal::NotAnExport(format!("{} data entries, not 1", d.len())))?;
    if data.files.len() > limits::FILES {
        return Err(Refusal::TooManyFiles);
    }
    let mut lines = lcov(text(lcov_bytes)?)?;
    let mut problems = Vec::new();
    let mut notes = Vec::new();
    // Files whose JSON line summary differs from their LCOV line records. The LCOV records are
    // each executable line once: on this workspace they equal the distinct lines of every code
    // region, and LLVM's own line algorithm over the file's merged segments. The summary counts a
    // line once per function record that spans it (a closure inside a function, a file built as a
    // binary and as its test harness), so it is larger (29 343 against 27 255 lines, measured
    // 2026-12-19, I0450). The report counts each line once and names the difference once.
    let mut differ: Vec<String> = Vec::new();
    let mut outside_root = 0;
    let mut files = Vec::new();
    for f in data.files {
        let counted = lines.remove(&f.filename);
        let Some(path) =
            paths::under(&f.filename, &scope.root).or_else(|| paths::relative(&f.filename))
        else {
            outside_root += 1;
            continue;
        };
        if !kept(&path, scope) {
            continue;
        }
        let Some(counted) = counted else {
            problems.push(format!("{path} has a JSON summary and no LCOV line counts"));
            continue;
        };
        let hit = counted.iter().filter(|(_, h)| **h > 0).count() as u64;
        let total = counted.len() as u64;
        let summary = &f.summary.lines;
        if (summary.covered, summary.count) != (hit, total) {
            differ.push(path.clone());
        }
        files.push(FileCoverage {
            lines: Measurement::Measured {
                covered: hit,
                total,
            },
            functions: measured(&f.summary.functions, "functions", &path)?,
            regions: measured(&f.summary.regions, "regions", &path)?,
            missed: ranges(counted.iter().filter(|(_, h)| **h == 0).map(|(n, _)| *n)),
            hit: ranges(counted.iter().filter(|(_, h)| **h > 0).map(|(n, _)| *n)),
            path,
        });
    }
    if outside_root > 0 {
        notes.push(format!(
            "{outside_root} file(s) outside the repository are not counted"
        ));
    }
    if let Some(first) = differ.first() {
        notes.push(format!(
            "{} file(s), first {first}: llvm-cov's JSON line summary counts some lines more than once; each line is counted once, from LCOV",
            differ.len()
        ));
    }
    for path in lines.keys() {
        problems.push(format!(
            "LCOV counts a file the JSON summary does not hold ({} bytes of path)",
            path.len()
        ));
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    for pair in files.windows(2) {
        if pair[0].path == pair[1].path {
            return Err(Refusal::Impossible(format!(
                "{} appears twice",
                pair[0].path
            )));
        }
    }
    Ok(Read {
        coverage: Coverage {
            scope: scope.name.clone(),
            included: scope.included.clone(),
            excluded: scope.excluded.clone(),
            lines: sum(&files, |f| &f.lines),
            functions: sum(&files, |f| &f.functions),
            regions: sum(&files, |f| &f.regions),
            branches: Measurement::NotMeasured {
                because: scope.branches_because.clone(),
            },
            files,
        },
        outside_root,
        problems,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = include_str!("../fixtures/probe/coverage.json");
    const LCOV: &str = include_str!("../fixtures/probe/coverage.lcov");

    fn scope() -> Scope {
        Scope {
            name: "probe".into(),
            root: "/work/probe".into(),
            included: vec![],
            excluded: vec![],
            branches_because: "stable rustc instruments no branches".into(),
        }
    }

    fn m(covered: u64, total: u64) -> Measurement {
        Measurement::Measured { covered, total }
    }

    #[test]
    fn the_probe_reads_as_llvm_cov_wrote_it() {
        let r = read(JSON.as_bytes(), LCOV.as_bytes(), &scope()).unwrap();
        assert_eq!(r.problems, Vec::<String>::new());
        assert_eq!(r.outside_root, 0);
        let c = &r.coverage;
        assert_eq!(
            (c.lines.clone(), c.functions.clone(), c.regions.clone()),
            (m(22, 26), m(5, 7), m(29, 35))
        );
        assert_eq!(
            c.branches,
            Measurement::NotMeasured {
                because: "stable rustc instruments no branches".into()
            }
        );
        let f = &c.files[0];
        assert_eq!(f.path, "src/lib.rs");
        // The negative branch of `sign`, the ignored test, the line after a panic and the doctest's
        // function: the lines no nextest run reaches.
        assert_eq!(f.missed, vec![[10, 10], [31, 31], [35, 35], [55, 55]]);
        assert_eq!(f.hit.first(), Some(&[4, 8]));
        let hit: u32 = f.hit.iter().map(|[a, b]| b - a + 1).sum();
        assert_eq!(hit, 22);
    }

    #[test]
    fn scope_and_root_decide_which_files_count() {
        let mut s = scope();
        s.root = "/elsewhere".into();
        let r = read(JSON.as_bytes(), LCOV.as_bytes(), &s).unwrap();
        assert_eq!(
            (
                r.outside_root,
                r.coverage.files.len(),
                r.coverage.lines.clone()
            ),
            (1, 0, m(0, 0))
        );
        let mut s = scope();
        s.excluded = vec![Exclusion {
            prefix: "src/".into(),
            because: "test".into(),
        }];
        assert_eq!(
            read(JSON.as_bytes(), LCOV.as_bytes(), &s)
                .unwrap()
                .coverage
                .files
                .len(),
            0
        );
        let mut s = scope();
        s.included = vec!["crates/".into()];
        assert_eq!(
            read(JSON.as_bytes(), LCOV.as_bytes(), &s)
                .unwrap()
                .coverage
                .files
                .len(),
            0
        );
        s.included = vec!["src/".into()];
        assert_eq!(
            read(JSON.as_bytes(), LCOV.as_bytes(), &s)
                .unwrap()
                .coverage
                .files
                .len(),
            1
        );
    }

    fn export(files: &str) -> String {
        format!(
            r#"{{"type":"llvm.coverage.json.export","version":"3.1.0","data":[{{"files":[{files}]}}]}}"#
        )
    }

    fn file(name: &str, lines: (u64, u64), functions: (u64, u64)) -> String {
        format!(
            r#"{{"filename":"{name}","summary":{{"lines":{{"count":{},"covered":{}}},"functions":{{"count":{},"covered":{}}},"regions":{{"count":1,"covered":1}}}}}}"#,
            lines.1, lines.0, functions.1, functions.0
        )
    }

    #[test]
    fn exports_that_disagree_are_named() {
        let json = export(
            &[
                file("/r/d.rs", (0, 1), (0, 0)),
                file("/r/a.rs", (1, 2), (1, 1)),
                file("/r/b.rs", (0, 1), (0, 1)),
            ]
            .join(","),
        );
        let lcov = "SF:/r/a.rs\nDA:1,1\nDA:2,1\nend_of_record\nSF:/r/c.rs\nDA:1,0\nend_of_record\n\
                    SF:/r/d.rs\nDA:4,0\nend_of_record\n";
        let mut s = scope();
        s.root = "/r".into();
        let r = read(json.as_bytes(), lcov.as_bytes(), &s).unwrap();
        assert_eq!(
            r.problems,
            vec![
                "b.rs has a JSON summary and no LCOV line counts".to_string(),
                "LCOV counts a file the JSON summary does not hold (7 bytes of path)".to_string(),
            ]
        );
        assert_eq!(r.notes, ["1 file(s), first a.rs: llvm-cov's JSON line summary counts some lines more than once; each line is counted once, from LCOV"]);
        // The totals are sums of the files kept, never llvm's own totals.
        assert_eq!(r.coverage.lines, m(2, 3));
        let paths: Vec<&str> = r.coverage.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a.rs", "d.rs"]);
    }

    #[test]
    fn what_is_not_an_export_or_cannot_be_true_is_refused() {
        let s = scope();
        let refused =
            |json: &str, lcov: &str| read(json.as_bytes(), lcov.as_bytes(), &s).unwrap_err();
        assert!(matches!(refused("{", ""), Refusal::Json(_)));
        assert_eq!(
            refused(r#"{"type":"x","version":"3.0","data":[]}"#, ""),
            Refusal::NotAnExport("x 3.0".into())
        );
        assert_eq!(
            refused(
                r#"{"type":"llvm.coverage.json.export","version":"4.0","data":[]}"#,
                ""
            ),
            Refusal::NotAnExport("llvm.coverage.json.export 4.0".into())
        );
        assert_eq!(
            refused(
                r#"{"type":"llvm.coverage.json.export","version":"2.0.1","data":[]}"#,
                ""
            ),
            Refusal::NotAnExport("0 data entries, not 1".into())
        );
        let over = export(&file("/work/probe/a.rs", (0, 0), (2, 1)));
        assert_eq!(
            refused(&over, "SF:/work/probe/a.rs\nend_of_record\n"),
            Refusal::Impossible("a.rs: 2 of 1 functions covered".into())
        );
        let twice = export(
            &[
                file("/work/probe/a.rs", (0, 0), (0, 0)),
                file("a.rs", (0, 0), (0, 0)),
            ]
            .join(","),
        );
        assert_eq!(
            refused(
                &twice,
                "SF:/work/probe/a.rs\nend_of_record\nSF:a.rs\nend_of_record\n"
            ),
            Refusal::Impossible("a.rs appears twice".into())
        );
        assert_eq!(read(&[0xff], b"", &s).unwrap_err(), Refusal::NotUtf8);
        assert_eq!(
            read(&vec![b' '; limits::INPUT_BYTES + 1], b"", &s).unwrap_err(),
            Refusal::TooLarge(limits::INPUT_BYTES + 1)
        );
        let many = export(&vec![file("x", (0, 0), (0, 0)); limits::FILES + 1].join(","));
        assert_eq!(refused(&many, ""), Refusal::TooManyFiles);
        for r in [
            Refusal::TooLarge(1),
            Refusal::NotUtf8,
            Refusal::Json("j".into()),
            Refusal::NotAnExport("e".into()),
            Refusal::Lcov {
                line: 1,
                why: "w".into(),
            },
            Refusal::TooManyFiles,
            Refusal::Impossible("i".into()),
        ] {
            assert!(!r.to_string().is_empty());
        }
    }

    #[test]
    fn malformed_lcov_is_refused_with_its_line() {
        let why = |lcov: &str| lcov_refusal(lcov).to_string().replace("LCOV line ", "");
        assert_eq!(
            why("SF:a\nSF:b\n"),
            "2: a source file starts before the last one ended"
        );
        assert_eq!(
            why("SF:a\nend_of_record\nSF:a\n"),
            "3: the same source file twice"
        );
        assert_eq!(why("DA:1,1\n"), "1: a line count outside a source file");
        assert_eq!(
            why("SF:a\nDA:0,1\n"),
            "2: a line count is not `DA:<line>,<count>`"
        );
        assert_eq!(
            why("SF:a\nDA:1\n"),
            "2: a line count is not `DA:<line>,<count>`"
        );
        assert_eq!(
            why("SF:a\nDA:1,-1\n"),
            "2: a line count is not `DA:<line>,<count>`"
        );
        assert_eq!(
            why("SF:a\nDA:1,1\nDA:1,2\n"),
            "3: the same line counted twice"
        );
        assert_eq!(
            why("end_of_record\n"),
            "1: an end of record outside a source file"
        );
        assert_eq!(why("SF:a\nDA:1,1\n"), "2: the last source file never ended");
        let many: String = (0..=limits::FILES)
            .map(|i| format!("SF:{i}\nend_of_record\n"))
            .collect();
        assert_eq!(lcov(&many).unwrap_err(), Refusal::TooManyFiles);
        // Records the JSON summary already gives are skipped, and a checksum after the count is
        // allowed.
        let ok = lcov("TN:\nSF:a\nFN:1,f\nDA:3,2,abc\nLF:1\nend_of_record\n").unwrap();
        assert_eq!(ok["a"][&3], 2);
    }

    fn lcov_refusal(text: &str) -> Refusal {
        lcov(text).unwrap_err()
    }

    #[test]
    fn ranges_join_consecutive_lines_only() {
        assert_eq!(ranges([1, 2, 3, 5, 7, 8]), vec![[1, 3], [5, 5], [7, 8]]);
        assert_eq!(ranges([]), Vec::<[u32; 2]>::new());
        assert_eq!(
            ranges([u32::MAX - 1, u32::MAX]),
            vec![[u32::MAX - 1, u32::MAX]]
        );
    }
}
