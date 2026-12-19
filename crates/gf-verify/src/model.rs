//! The `grand-finale.verification/v1` contract: what was tested, where, by which producer, with
//! which result, and how complete that evidence is.
//!
//! Four identities stay apart (ADR 0023): the **source** (repository and full commit), the
//! **execution** (local or a CI run attempt), the **report** (the digest of this document) and the
//! **deployment** (an artifact a later attestation names). Every count is an integer; no field holds
//! a percentage, so a gate is decided on exact counts and display rounding cannot change it.
//!
//! Five states stay apart as well: a test's [`Outcome`], a producer run's [`RunState`], the
//! report's [`Completeness`], a coverage [`Measurement`] and a theorem's [`ProofState`]. A failed
//! test can be completely reported; a missing report is incomplete evidence, never a pass.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The contract identifier written in [`Report::schema`].
pub const SCHEMA: &str = "grand-finale.verification/v1";

/// One verification report: a source, one execution, the expected matrix and what each producer
/// returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// Always [`SCHEMA`]; any other value is refused when read.
    pub schema: String,
    pub source: Source,
    pub execution: Execution,
    /// The producers this report was expected to hold, declared before any result arrived.
    pub expected: Vec<Expectation>,
    /// What each producer returned, keyed by [`Expectation::id`] (a producer nobody expected is
    /// refused when the report is validated).
    pub runs: Vec<ProducerRun>,
}

/// What was tested: one repository at one full commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// `owner/name` on GitHub.
    pub repository: String,
    /// The full 40-hex commit the producers ran on (for a pull request, the merge commit).
    pub sha: String,
    /// The branch or tag reference, when one is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The pull request the commit was built for, when it was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<PullRequest>,
    /// True when the working tree differed from [`Source::sha`]: the report then says so and a
    /// public page never presents it as that commit.
    pub dirty: bool,
    /// `sha256:` of the changed files when [`Source::dirty`]; absent on a clean tree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_digest: Option<String>,
}

/// The pull request a merge commit was built for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PullRequest {
    pub number: u64,
    /// The author's head commit; it differs from [`Source::sha`] when GitHub tested a merge.
    pub head_sha: String,
    /// The base branch commit the merge was made with.
    pub base_sha: String,
}

/// Where and when the producers ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Execution {
    pub origin: Origin,
    /// The CI run, attempt and job; absent for a local run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci: Option<CiRun>,
    /// `os-arch`, e.g. `linux-x86_64`.
    pub platform: String,
    /// Tool name to the version it reported (rustc, cargo-nextest, cargo-llvm-cov, node, lean ...).
    pub tools: BTreeMap<String, String>,
    /// Unix milliseconds the first producer started and the last one ended, as recorded.
    pub started_ms: i64,
    pub ended_ms: i64,
}

/// A local run or a CI run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Local,
    Ci,
}

/// The GitHub Actions run a CI report came from, as the trusted publisher read it from GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CiRun {
    pub run_id: u64,
    pub attempt: u32,
    pub workflow: String,
    pub job: String,
    pub event: String,
    /// `https://github.com/<repository>/actions/runs/<run_id>/attempts/<attempt>`.
    pub url: String,
}

/// One producer the report is expected to hold, declared in `registry/verification.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Expectation {
    /// A stable id, e.g. `rust-tests`, `rust-coverage`, `browser`, `lean`.
    pub id: String,
    pub kind: EvidenceKind,
    /// The producer, e.g. `nextest`, `llvm-cov`, `playwright`, `lean`.
    pub producer: String,
    /// A mandatory producer that did not complete makes the whole report incomplete.
    pub mandatory: bool,
}

/// What a producer's evidence is about. Each kind proves something different (the user guide says
/// what) and they are never added together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    /// Test cases that ran and passed or failed.
    Test,
    /// Which source lines an instrumented run executed.
    Coverage,
    /// Theorems a proof checker accepted, with their assumptions.
    Proof,
    /// The code compiled under a toolchain (MSRV); no test ran.
    Compile,
    /// Declared scenarios replayed against their expectation.
    Scenario,
    /// Measured timings; never a test result.
    Benchmark,
}

/// What one producer returned in this execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProducerRun {
    /// The [`Expectation::id`] this run answers.
    pub id: String,
    pub kind: EvidenceKind,
    pub producer: String,
    /// The producer's own version, as it reported it.
    pub producer_version: String,
    /// The version of the adapter that read its output; an output format the adapter does not
    /// know is refused, never guessed.
    pub adapter: String,
    pub state: RunState,
    /// The producer's exit status, when it ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// The raw files read, with their digests.
    pub artifacts: Vec<Artifact>,
    /// What the adapter could not read or did not believe, in words.
    pub problems: Vec<String>,
    /// Test cases, for [`EvidenceKind::Test`] and [`EvidenceKind::Scenario`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<TestCase>,
    /// Coverage, for [`EvidenceKind::Coverage`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Coverage>,
    /// Theorems, for [`EvidenceKind::Proof`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proofs: Vec<Proof>,
}

/// Whether a producer's evidence is all there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    /// The producer ran to its end and its output was read whole.
    Complete,
    /// Some output was read, but not all the producer was expected to give.
    Partial,
    /// The producer stopped before any test ran (a compile error, a crash).
    Broken,
    /// The run was cancelled.
    Cancelled,
    /// The run hit its time limit.
    TimedOut,
    /// No output reached the collector.
    Missing,
}

/// A raw file a producer wrote, as the collector found it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    /// The file name inside the run's output directory.
    pub name: String,
    pub bytes: u64,
    /// `sha256:` of the bytes.
    pub digest: String,
}

/// One test case: one logical test in one execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    /// Stable across runs: `<producer>:<suite>::<name>` (the binary or spec file is the suite, so
    /// one name in two binaries is two tests).
    pub id: String,
    /// The suite: a Rust test binary (`gf-engine::engine`), a spec file, a scenario folder.
    pub suite: String,
    pub name: String,
    pub outcome: Outcome,
    /// Every attempt in order; a retried test has more than one.
    pub attempts: Vec<Attempt>,
    /// Why it was skipped or not run, when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The failure message, bounded to [`crate::limits::DIAGNOSTIC_BYTES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
    /// Where the test is defined, when resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defined_at: Option<Location>,
    /// Where it failed, when the producer said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_at: Option<Location>,
}

/// A test's final result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    /// Failed at first and passed on a retry: reported, never counted as a plain pass.
    Flaky,
    Failed,
    /// The test could not run to an assertion (a panic outside it, a timeout, a crash).
    Errored,
    Skipped,
    /// Expected by the producer's inventory and absent from its results: the run stopped first.
    NotRun,
}

/// One attempt of a test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    pub outcome: Outcome,
    /// Milliseconds, rounded down.
    pub duration_ms: u64,
}

/// A place in the source at [`Source::sha`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Location {
    /// Repository-relative, `/`-separated, never absolute, never with `..`.
    pub path: String,
    pub line: u32,
}

/// Coverage measured by one instrumented execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    /// What was instrumented: the target, profile and features, in words.
    pub scope: String,
    /// Path prefixes the report keeps (repository-relative), and why each excluded one is out.
    pub included: Vec<String>,
    pub excluded: Vec<Exclusion>,
    pub lines: Measurement,
    pub functions: Measurement,
    pub regions: Measurement,
    pub branches: Measurement,
    /// Per file, sorted by path.
    pub files: Vec<FileCoverage>,
}

/// A path left out of a coverage scope, with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Exclusion {
    pub prefix: String,
    pub because: String,
}

/// One metric: measured with integer counts, or not measured, with the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Measurement {
    Measured { covered: u64, total: u64 },
    NotMeasured { because: String },
}

/// Coverage of one source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FileCoverage {
    pub path: String,
    pub lines: Measurement,
    pub functions: Measurement,
    pub regions: Measurement,
    /// Executable lines the run never reached, as ranges `[first, last]`, sorted.
    pub missed: Vec<[u32; 2]>,
    /// Executable lines it reached, as ranges, sorted. A line in neither list is not executable.
    pub hit: Vec<[u32; 2]>,
}

/// One theorem a proof checker was asked to accept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Proof {
    /// The invariant id, e.g. `INV-001`.
    pub invariant: String,
    /// The Lean theorem name.
    pub theorem: String,
    pub state: ProofState,
    /// What the model assumes and the implementation must still match, in words.
    pub gaps: Vec<String>,
}

/// Whether the checker accepted a theorem. Acceptance is about the model, not the running product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ProofState {
    Accepted,
    Refused,
    /// Declared in the invariant table and not proved.
    Open,
}

/// How complete a report's evidence is: decided from the expected matrix, never from what arrived.
/// A known failure outranks missing evidence (`Failed`); the missing producers are still listed
/// by [`crate::judge::Judgement::missing`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Completeness {
    /// Every mandatory producer completed and nothing failed.
    Passed,
    /// At least one test, scenario or proof failed, or a producer broke before testing.
    Failed,
    /// Nothing failed, and a mandatory producer is missing, partial, cancelled or timed out, a
    /// listed test never ran, or nothing was expected at all. Never green.
    Incomplete,
}
