//! How Grand Finale measures its engine: the benchmarks, their budgets, the spread of a run and the
//! report a page may show.
//!
//! [`METHODS`] is the one place where a benchmark's sample count and budgets are written. The
//! benchmarks read it, and so does the page that explains them. A run writes its report only when
//! `GF_BENCH_REPORT` names a folder; the budget decides without it.

use serde::{Deserialize, Serialize};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SCHEMA: &str = "grand-finale.benchmark/v1";
/// Allows no time at all: with it every benchmark must fail (CI proves that the budget bites).
pub const NO_TIME: &str = "GF_BENCH_NO_TIME";
/// The folder a run writes its report into, from the root of the repository.
pub const REPORT: &str = "GF_BENCH_REPORT";

/// One benchmark: where it is, how often it repeats an input and how long the median may take.
#[derive(Debug, PartialEq, Eq)]
pub struct Method {
    pub id: &'static str,
    pub package: &'static str,
    /// How many times each input is measured.
    pub runs: usize,
    /// What each class of thing measured may take, in milliseconds.
    pub budgets: &'static [(&'static str, u64)],
}

/// The operations of `gf_wasm::OPERATIONS`. The editor asks for a verdict, a drawing and a
/// description on every edit, so an operation that reads or signs has to fit well inside a frame of
/// the screen (16 ms), WASM being a few times slower than this. A run of a scenario answers one
/// click and may take longer.
pub const OPERATIONS: Method = Method {
    id: "operations",
    package: "gf-wasm",
    runs: 31,
    budgets: &[("read", 4), ("test_sign", 4), ("simulate", 60)],
};

/// The rules of every built connector. The form judges on every keystroke, so one judgement has to
/// fit well inside a frame of the screen.
pub const RULES: Method = Method {
    id: "rules",
    package: "gf-connect",
    runs: 101,
    budgets: &[("rules", 2)],
};

pub const METHODS: [&Method; 2] = [&OPERATIONS, &RULES];

impl Method {
    /// The command that repeats the run.
    pub fn command(&self) -> String {
        format!("cargo bench -p {} --bench {}", self.package, self.id)
    }

    /// The budget of a class; `none` allows no time at all.
    pub fn budget(&self, class: &str, none: bool) -> Duration {
        let of = self.budgets.iter().find(|(c, _)| *c == class);
        let ms = of.expect("every class has a budget").1;
        Duration::from_millis(if none { 0 } else { ms })
    }

    /// Measures one input: once unmeasured, then `runs` times.
    pub fn measure<T>(&self, mut work: impl FnMut() -> T) -> Spread {
        black_box(work());
        let took = (0..self.runs).map(|_| {
            let start = Instant::now();
            black_box(work());
            start.elapsed()
        });
        Spread::of(took.collect())
    }
}

/// Whether this run is to prove that a budget can be broken.
pub fn no_time() -> bool {
    std::env::var_os(NO_TIME).is_some()
}

/// How the samples of one input lie: the fastest, the quartiles and the slowest, in nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spread {
    pub min_ns: u64,
    pub q1_ns: u64,
    pub median_ns: u64,
    pub q3_ns: u64,
    pub max_ns: u64,
}

impl Spread {
    pub fn of(mut took: Vec<Duration>) -> Self {
        took.sort();
        let at = |i: usize| took[i].as_nanos() as u64;
        let last = took.len() - 1;
        Spread {
            min_ns: at(0),
            q1_ns: at(last / 4),
            median_ns: at(took.len() / 2),
            q3_ns: at(last - last / 4),
            max_ns: at(last),
        }
    }

    /// The one with the slower median: a benchmark answers for its slowest input.
    pub fn slower(self, other: Self) -> Self {
        if other.median_ns > self.median_ns {
            other
        } else {
            self
        }
    }

    pub fn median(&self) -> Duration {
        Duration::from_nanos(self.median_ns)
    }

    /// Whether the five numbers can be the spread of one run.
    pub fn ordered(&self) -> bool {
        let all = [
            self.min_ns,
            self.q1_ns,
            self.median_ns,
            self.q3_ns,
            self.max_ns,
        ];
        all.is_sorted() && self.max_ns > 0
    }
}

/// One thing measured, by its slowest input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub name: String,
    pub class: String,
    pub inputs: usize,
    pub budget_ms: u64,
    pub spread: Spread,
}

/// The machine a run was made on. No host name: the report is published.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    pub os: String,
    pub arch: String,
    /// The processor as the system names it, empty when it does not.
    pub cpu: String,
    pub cores: usize,
    /// `github-hosted`, `self-hosted` or `local`.
    pub runner: String,
}

/// What a run writes for the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub schema: String,
    pub id: String,
    /// The commit that was checked out.
    pub commit: String,
    /// Whether the tracked files were those of the commit.
    pub clean: bool,
    pub measured_at: String,
    /// How the code measured was built. It is always `native`: nothing here measures a browser.
    pub target: String,
    pub runs: usize,
    pub machine: Machine,
    pub rows: Vec<Row>,
}

/// What a program answers, without its last line end; `None` when it cannot or fails.
fn said(program: &str, args: &[&str], dir: &Path) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim_end().to_string())
}

/// The processor's name in Linux's `/proc/cpuinfo`.
fn cpu_model(cpuinfo: &str) -> Option<String> {
    let line = cpuinfo.lines().find(|l| l.starts_with("model name"))?;
    Some(line.split_once(':')?.1.trim().to_string())
}

impl Machine {
    fn here(runner: Option<String>) -> Self {
        let brand = ["-n", "machdep.cpu.brand_string"];
        let linux = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let cpu = cpu_model(&linux).or_else(|| said("sysctl", &brand, Path::new("/")));
        Machine {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            cpu: cpu.unwrap_or_default(),
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
            runner: runner.unwrap_or_else(|| "local".into()),
        }
    }
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

impl Report {
    /// The report of a run made now on the checkout at `root`.
    pub fn new(method: &Method, rows: Vec<Row>, root: &Path) -> Result<Self, String> {
        let git = |args: &[&str]| said("git", args, root).ok_or("git does not know this checkout");
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.expect("a clock after 1970").as_secs() as i64;
        Ok(Report {
            schema: SCHEMA.into(),
            id: method.id.into(),
            commit: git(&["rev-parse", "HEAD"])?,
            clean: git(&["status", "--porcelain", "--untracked-files=no"])?.is_empty(),
            measured_at: gf_model::time::format_instant(now),
            target: "native".into(),
            runs: method.runs,
            machine: Machine::here(std::env::var("RUNNER_ENVIRONMENT").ok()),
            rows,
        })
    }

    /// Writes the report as `<dir>/<id>.json`.
    pub fn write(&self, dir: &Path) -> Result<PathBuf, String> {
        let file = dir.join(format!("{}.json", self.id));
        let text = serde_json::to_string_pretty(self).expect("a report is JSON");
        std::fs::create_dir_all(dir)
            .and_then(|_| std::fs::write(&file, text + "\n"))
            .map_err(|e| format!("{}: {e}", file.display()))?;
        Ok(file)
    }
}

/// Ends a run: writes its report into `dir`, when there is one and the run was allowed its time.
pub fn finish(method: &Method, rows: Vec<Row>, dir: Option<&Path>) -> Result<(), String> {
    if let Some(dir) = dir.filter(|_| !no_time()) {
        let file = Report::new(method, rows, &root())?.write(&root().join(dir))?;
        println!("report: {}", file.display());
    }
    Ok(())
}

/// The folder this run was asked to write its report into.
pub fn asked() -> Option<PathBuf> {
    std::env::var_os(REPORT).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ns(all: &[u64]) -> Vec<Duration> {
        all.iter().map(|n| Duration::from_nanos(*n)).collect()
    }

    #[test]
    fn a_spread_is_the_quartiles_of_its_samples_in_any_order() {
        let s = Spread::of(ns(&[9, 1, 8, 2, 7, 3, 6, 4, 5]));
        let five = [s.min_ns, s.q1_ns, s.median_ns, s.q3_ns, s.max_ns];
        assert_eq!(five, [1, 3, 5, 7, 9]);
        assert!(s.ordered());
        assert_eq!(s.median(), Duration::from_nanos(5));
        let one = Spread::of(ns(&[4]));
        assert_eq!((one.min_ns, one.max_ns), (4, 4));
        assert!(!Spread::default().ordered(), "a run that took no time");
        assert!(!Spread { q1_ns: 9, ..s }.ordered());
        assert_eq!(s.slower(one), s);
        assert_eq!(one.slower(s), s);
    }

    #[test]
    fn every_method_measures_each_input_as_often_as_it_says() {
        for m in METHODS {
            let mut calls = 0;
            let s = m.measure(|| calls += 1);
            assert_eq!(calls, m.runs + 1, "{}: one unmeasured call first", m.id);
            assert!(s.min_ns <= s.median_ns && s.median_ns <= s.max_ns);
            for (class, ms) in m.budgets {
                assert_eq!(m.budget(class, false), Duration::from_millis(*ms));
                assert_eq!(m.budget(class, true), Duration::ZERO);
            }
        }
        assert_eq!(RULES.command(), "cargo bench -p gf-connect --bench rules");
    }

    #[test]
    fn a_report_names_its_commit_its_time_and_a_machine_without_a_name() {
        let dir = std::env::temp_dir().join(format!("gf-bench-{}", std::process::id()));
        let row = Row {
            name: "validate".into(),
            class: "read".into(),
            inputs: 3,
            budget_ms: 4,
            spread: Spread::of(ns(&[1, 2, 3])),
        };
        finish(&OPERATIONS, vec![row.clone()], None).unwrap();
        assert!(!dir.exists(), "nobody asked for a report");
        finish(&OPERATIONS, vec![row.clone()], Some(&dir)).unwrap();
        let text = std::fs::read_to_string(dir.join("operations.json")).unwrap();
        let r: Report = serde_json::from_str(&text).unwrap();
        assert_eq!((r.schema.as_str(), r.id.as_str()), (SCHEMA, "operations"));
        assert_eq!((r.commit.len(), r.runs), (40, 31));
        assert_eq!((r.target.as_str(), &r.rows), ("native", &vec![row]));
        assert!(gf_model::time::parse_instant(&r.measured_at).is_ok());
        assert!(r.machine.cores > 0 && !r.machine.runner.is_empty());
        let nowhere = std::env::temp_dir();
        assert!(Report::new(&RULES, vec![], &nowhere.join("gone")).is_err());
        assert!(r.write(&dir.join("operations.json")).is_err(), "a file");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_machine_is_read_from_the_system() {
        let linux = "processor : 0\nmodel name\t: AMD EPYC 7763\n";
        assert_eq!(cpu_model(linux).as_deref(), Some("AMD EPYC 7763"));
        assert_eq!(cpu_model("processor : 0\n"), None);
        assert_eq!(cpu_model("model name"), None);
        assert_eq!(said("no-such-program", &[], Path::new("/")), None);
        assert_eq!(
            Machine::here(Some("github-hosted".into())).runner,
            "github-hosted"
        );
        assert_eq!(Machine::here(None).runner, "local");
        assert_eq!(asked(), None);
    }
}
