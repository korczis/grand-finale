//! `cargo xtask verify bench`: how long each stage of the reporting path takes on the inputs of a
//! real run, plus a synthetic JUnit file of a size no real run here has reached yet.
//!
//! A diagnostic, never a gate: timings on a shared runner are noise, so nothing here fails on a
//! number. It prints and writes `bench.json` with the inputs' sizes, counts and digest, the
//! iterations, and min, median, p95 and max per stage. Memory is not measured (no allocator hook
//! is installed); the input and output byte sizes stand in for it.

use std::path::Path;
use std::time::Instant;

use gf_model::canonical;
use gf_verify::model::Report;
use gf_verify::{coverage, judge, junit, markdown, playwright, validate};
use serde::Serialize;

use super::{matrix, read_report, scope};

/// One timed stage.
#[derive(Serialize)]
pub struct Stage {
    pub name: String,
    /// Bytes the stage reads.
    pub input_bytes: u64,
    /// What it holds: test cases, files, runs.
    pub items: u64,
    pub iterations: u32,
    pub min_us: u64,
    pub median_us: u64,
    pub p95_us: u64,
    pub max_us: u64,
}

/// The whole measurement.
#[derive(Serialize)]
pub struct Bench {
    pub schema: &'static str,
    /// `sha256:` over every input in a fixed order, so two results speak of the same data.
    pub dataset: String,
    pub platform: String,
    pub cpus: usize,
    pub profile: &'static str,
    pub stages: Vec<Stage>,
}

/// Microseconds of each of `n` calls of `f`, sorted.
fn time<T>(n: u32, mut f: impl FnMut() -> T) -> Vec<u64> {
    let mut all: Vec<u64> = (0..n)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(f());
            t.elapsed().as_micros() as u64
        })
        .collect();
    all.sort_unstable();
    all
}

/// The stage's figures from its sorted timings.
pub fn stage(name: &str, input_bytes: u64, items: u64, sorted: &[u64]) -> Stage {
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    Stage {
        name: name.into(),
        input_bytes,
        items,
        iterations: sorted.len() as u32,
        min_us: sorted[0],
        median_us: at(0.5),
        p95_us: at(0.95),
        max_us: sorted[sorted.len() - 1],
    }
}

/// A nextest-shaped JUnit file of `n` passing cases spread over 50 binaries.
pub fn synthetic_junit(n: usize) -> Vec<u8> {
    let mut x = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"nextest-run\" tests=\"{n}\" failures=\"0\" errors=\"0\" time=\"1.0\">\n"
    );
    let per = n.div_ceil(50);
    for b in 0..50 {
        let count = per.min(n.saturating_sub(b * per));
        if count == 0 {
            break;
        }
        x.push_str(&format!(
            "<testsuite name=\"crate-{b}::bin\" tests=\"{count}\" disabled=\"0\" errors=\"0\" failures=\"0\">\n"
        ));
        for i in 0..count {
            x.push_str(&format!(
                "<testcase name=\"module_{}::a_case_named_{i}\" classname=\"crate-{b}::bin\" timestamp=\"2026-12-19T00:00:00.000+00:00\" time=\"0.001\"></testcase>\n",
                i % 40
            ));
        }
        x.push_str("</testsuite>\n");
    }
    x.push_str("</testsuites>\n");
    x.into_bytes()
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| {
        format!(
            "{}: {e}; run `cargo xtask verify run` first",
            path.display()
        )
    })
}

/// Measures every stage `n` times over the run in `out` (its `raw/` and `report.json`).
pub fn measure(root: &Path, out: &Path, n: u32, synthetic_cases: usize) -> Result<Bench, String> {
    let raw = out.join("raw");
    let junit_xml = read(&raw.join("rust/junit.xml"))?;
    let cov_json = read(&raw.join("rust/coverage.json"))?;
    let cov_lcov = read(&raw.join("rust/coverage.lcov"))?;
    let pw = read(&raw.join("browser/playwright.json"))?;
    let report_bytes = read(&out.join("report.json"))?;
    let report: Report = read_report(&out.join("report.json").to_string_lossy())?;
    let big = synthetic_junit(synthetic_cases);
    let (m, _) = matrix(root)?;
    let scope = scope(root, &m);
    let root_text = root.to_string_lossy().to_string();

    let mut all = Vec::new();
    for part in [&junit_xml, &cov_json, &cov_lcov, &pw, &report_bytes, &big] {
        all.extend_from_slice(canonical::sha256_tagged(part).as_bytes());
    }
    let len = |b: &[u8]| b.len() as u64;
    let cases = junit::read(&junit_xml)
        .map_err(|e| e.to_string())?
        .cases
        .len() as u64;
    let files = coverage::read(&cov_json, &cov_lcov, &scope)
        .map_err(|e| e.to_string())?
        .coverage
        .files
        .len() as u64;
    let pw_cases = playwright::read(&pw, &root_text)
        .map_err(|e| e.to_string())?
        .cases
        .len() as u64;
    let runs = report.runs.len() as u64;
    let judgement = judge::judge(&report);
    let digest = validate::digest(&report)?;
    let stages = vec![
        stage(
            "junit: real nextest run",
            len(&junit_xml),
            cases,
            &time(n, || junit::read(&junit_xml)),
        ),
        stage(
            "junit: synthetic",
            len(&big),
            synthetic_cases as u64,
            &time(n, || junit::read(&big)),
        ),
        stage(
            "coverage: JSON and LCOV of one instrumented run",
            len(&cov_json) + len(&cov_lcov),
            files,
            &time(n, || coverage::read(&cov_json, &cov_lcov, &scope)),
        ),
        stage(
            "playwright: JSON reporter",
            len(&pw),
            pw_cases,
            &time(n, || playwright::read(&pw, &root_text)),
        ),
        stage(
            "validate: the whole report",
            len(&report_bytes),
            runs,
            &time(n, || validate::validate(&report)),
        ),
        stage(
            "digest: canonical JSON and SHA-256",
            len(&report_bytes),
            runs,
            &time(n, || validate::digest(&report)),
        ),
        stage(
            "judge: the verdict",
            len(&report_bytes),
            runs,
            &time(n, || judge::judge(&report)),
        ),
        stage(
            "markdown: the job summary",
            len(&report_bytes),
            runs,
            &time(n, || {
                markdown::summary(&report, &judgement, &digest, None, None)
            }),
        ),
    ];
    Ok(Bench {
        schema: "grand-finale.verification-bench/v1",
        dataset: canonical::sha256_tagged(&all),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        cpus: std::thread::available_parallelism().map_or(1, |p| p.get()),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        stages,
    })
}

/// The measurement as a Markdown table.
pub fn table(b: &Bench) -> String {
    let ms = |us: u64| format!("{}.{:03}", us / 1000, us % 1000);
    let mut s = format!(
        "Dataset {}, {} with {} CPUs, {} build.\n\n| Stage | Input bytes | Items | Iterations | Min ms | Median ms | p95 ms | Max ms |\n|---|---:|---:|---:|---:|---:|---:|---:|\n",
        b.dataset, b.platform, b.cpus, b.profile
    );
    for st in &b.stages {
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            st.name,
            st.input_bytes,
            st.items,
            st.iterations,
            ms(st.min_us),
            ms(st.median_us),
            ms(st.p95_us),
            ms(st.max_us)
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_reads_its_quantiles_from_sorted_timings() {
        let sorted: Vec<u64> = (1..=20).collect();
        let s = stage("x", 3, 4, &sorted);
        assert_eq!((s.min_us, s.median_us, s.p95_us, s.max_us), (1, 11, 19, 20));
        assert_eq!(s.iterations, 20);
        assert_eq!(time(3, || 1).len(), 3);
    }

    #[test]
    fn the_synthetic_file_is_a_junit_file_the_adapter_reads_whole() {
        for n in [1, 49, 50, 1001] {
            let j = junit::read(&synthetic_junit(n)).unwrap();
            assert_eq!(j.cases.len(), n, "{n}");
            assert!(j.problems.is_empty(), "{:?}", j.problems);
        }
    }

    #[test]
    fn the_table_names_every_stage_in_milliseconds() {
        let b = Bench {
            schema: "s",
            dataset: "sha256:x".into(),
            platform: "p".into(),
            cpus: 2,
            profile: "debug",
            stages: vec![stage("parse", 10, 2, &[1500, 2500])],
        };
        let t = table(&b);
        assert!(
            t.contains("| parse | 10 | 2 | 2 | 1.500 | 2.500 | 2.500 | 2.500 |"),
            "{t}"
        );
    }

    #[test]
    fn a_missing_run_says_how_to_make_one() {
        let err = read(Path::new("/nonexistent/junit.xml")).unwrap_err();
        assert!(err.contains("cargo xtask verify run"), "{err}");
    }
}
