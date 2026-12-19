//! Grand Finale verification reports (ADR 0023): the `grand-finale.verification/v1` contract,
//! adapters that read each producer's own output as untrusted data, and the decisions made from
//! them: completeness, exact coverage, comparison, snapshots and selectors.
//!
//! - [`model`]: the contract types.
//! - [`algoglyph`]: AlgoGlyph conformance, one test per fixture and architecture node.
//! - [`junit`]: cargo-nextest JUnit.
//! - [`coverage`]: cargo-llvm-cov JSON and LCOV exports of one instrumented run.
//! - [`formal`]: `lake build` and `formal/check.py --json`, as proofs.
//! - [`inventory`]: the nextest list, so a test that never ran is `not_run`.
//! - [`collect`]: a report's runs from what each step left behind.
//! - [`compare`]: patch coverage, the coverage change and test changes against an exact base.
//! - [`judge`]: the verdict from the expected matrix.
//! - [`playwright`]: the Playwright JSON reporter.
//! - [`scenarios`]: replayed scenario and safety cases.
//! - [`paths`]: repository-relative paths, or refusal.
//! - [`validate`]: whole-report checks and the canonical digest.
//! - [`markdown`]: the job summary and pull request comment, every producer text escaped.
//! - [`limits`]: bounds on every input.

pub mod algoglyph;
pub mod collect;
pub mod compare;
pub mod coverage;
pub mod formal;
pub mod inventory;
pub mod judge;
pub mod junit;
pub mod limits;
pub mod markdown;
pub mod model;
pub mod paths;
pub mod playwright;
pub mod scenarios;
pub mod validate;
