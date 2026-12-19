//! The report in words, for the places GitHub shows a run: the job summary (Markdown) and a
//! check run. Links to code are pinned to the tested commit.

use super::{blob, Outcome, PartState, Ratio, Report};
use serde_json::{json, Value};

/// The most tests one list names; the rest are counted.
const LIST_MAX: usize = 25;
/// GitHub's limit on a check run's summary, in bytes.
const CHECK_SUMMARY_MAX: usize = 65_535;

fn outcome_words(o: Outcome) -> &'static str {
    match o {
        Outcome::Passed => "passed",
        Outcome::Failed => "failed",
        Outcome::PassedAfterRetry => "passed after retry",
        Outcome::Skipped => "skipped",
        Outcome::NotRun => "not run",
        Outcome::Missing => "missing or incomplete",
    }
}

/// What a reason code of the report's completeness means.
pub fn reason_words(code: &str) -> &str {
    match code {
        "measured" => "measured",
        "file_missing" => "its report file is missing",
        "no_tests_in_report" => "the report holds no test",
        "step_not_run" => "the step did not run",
        "test_list_missing" => "the test list is missing, so skipped tests cannot be told apart",
        "step_outcome_missing" => "the step's outcome was not recorded",
        "not_in_report" => "the report does not measure it",
        "llvm_json_missing" => "the LLVM JSON export is missing",
        "not_instrumented_on_stable" => "stable Rust does not instrument branches",
        "native_is_not_browser" => "native Rust coverage does not prove browser behaviour",
        "proofs_are_their_own_workflow" => {
            "the Lean proofs run in lean.yml, and a proof never makes a capability operational"
        }
        "doctests_are_not_instrumented" => "doctests run outside the instrumented run",
        other => other,
    }
}

fn ratio(r: Option<Ratio>) -> String {
    match r {
        Some(r) => format!("{:.1} % ({} of {})", r.percent(), r.covered, r.measured),
        None => "not measured".into(),
    }
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

/// One line per test of `outcome`, linked to its source at the tested commit.
fn listed(report: &Report, repo: &str, outcome: Outcome) -> Vec<String> {
    let all: Vec<_> = report
        .tests
        .iter()
        .filter(|t| t.outcome == outcome)
        .collect();
    let mut lines: Vec<String> = all
        .iter()
        .take(LIST_MAX)
        .map(|t| {
            let name = match &t.file {
                Some(f) => format!(
                    "[`{}`]({})",
                    t.id,
                    blob(repo, &report.revision.tested_sha, f, t.line)
                ),
                None => format!("`{}`", t.id),
            };
            let message = t.message.as_deref().unwrap_or("").replace('|', "\\|");
            format!("| {name} | {message} |")
        })
        .collect();
    if all.len() > LIST_MAX {
        lines.push(format!("| and {} more | |", all.len() - LIST_MAX));
    }
    lines
}

/// The report as the Markdown of a job summary.
pub fn markdown(r: &Report, repo: &str) -> String {
    let s = &r.summary;
    let c = &s.counts;
    let mut out = vec![
        format!("## Verification: {}", outcome_words(s.outcome)),
        String::new(),
    ];
    let mut said = format!("Tested commit `{}`", short(&r.revision.tested_sha));
    if let (Some(head), Some(pr)) = (&r.revision.head_sha, r.revision.pull_request) {
        said.push_str(&format!(", head `{}` of pull request #{pr}", short(head)));
    }
    if let Some(url) = &r.run.url {
        let attempt = r
            .run
            .attempt
            .map(|a| format!(", attempt {a}"))
            .unwrap_or_default();
        said.push_str(&format!(" · [run{attempt}]({url})"));
    }
    out.push(said);
    out.push(String::new());
    let tests = if c.total == 0 {
        outcome_words(Outcome::Missing).to_string()
    } else {
        format!(
            "{} of {} passed · {} failed · {} passed after retry · {} skipped · {} not run",
            c.passed, c.total, c.failed, c.passed_after_retry, c.skipped, c.not_run
        )
    };
    out.extend([
        "| | Result |".to_string(),
        "|---|---|".to_string(),
        format!("| Tests | {tests} |"),
        format!("| Doctests | {} |", outcome_words(s.doctests)),
        format!("| Lines | {} |", ratio(s.lines)),
        format!("| Regions | {} |", ratio(s.regions)),
        format!("| Functions | {} |", ratio(s.functions)),
        format!("| Branches | {} |", ratio(s.branches)),
    ]);
    for (outcome, title) in [
        (Outcome::Failed, "Failed"),
        (Outcome::PassedAfterRetry, "Passed after retry"),
        (Outcome::NotRun, "Not run"),
    ] {
        let lines = listed(r, repo, outcome);
        if !lines.is_empty() {
            out.extend([
                String::new(),
                format!("### {title}"),
                String::new(),
                "| Test | Message |".into(),
                "|---|---|".into(),
            ]);
            out.extend(lines);
        }
    }
    let gaps: Vec<String> = r
        .completeness
        .parts
        .iter()
        .filter(|p| p.state != PartState::Measured)
        .map(|p| format!("- **{}**: {}", p.id, reason_words(&p.reason)))
        .collect();
    if !gaps.is_empty() {
        out.extend([
            String::new(),
            "### Not measured by this run".into(),
            String::new(),
        ]);
        out.extend(gaps);
    }
    let unmatched = &r.completeness.unmatched_declared;
    if !unmatched.is_empty() {
        out.extend([
            String::new(),
            format!(
                "### Declared in the registries, not run ({})",
                unmatched.len()
            ),
            String::new(),
        ]);
        out.extend(unmatched.iter().take(LIST_MAX).map(|u| format!("- `{u}`")));
        if unmatched.len() > LIST_MAX {
            out.push(format!("- and {} more", unmatched.len() - LIST_MAX));
        }
    }
    out.push(String::new());
    out.join("\n")
}

/// The check run that publishes the report on `head`, refused unless the report is of run
/// `run_id` and of that commit: an artifact is data, and data of another run is not this one's.
pub fn check_run(r: &Report, run_id: &str, head: &str, repo: &str) -> Result<Value, String> {
    if r.run.id.as_deref() != Some(run_id) {
        return Err(format!(
            "the report is of run {}, not of run {run_id}",
            r.run.id.as_deref().unwrap_or("(none)")
        ));
    }
    if r.revision.head_sha.as_deref() != Some(head) {
        return Err(format!(
            "revision mismatch: the report's head is {}, the run's is {head}",
            r.revision.head_sha.as_deref().unwrap_or("(none)")
        ));
    }
    let conclusion = match r.summary.outcome {
        Outcome::Passed | Outcome::Skipped => "success",
        Outcome::Failed => "failure",
        Outcome::PassedAfterRetry | Outcome::NotRun | Outcome::Missing => "neutral",
    };
    let c = &r.summary.counts;
    let title = format!(
        "{}: {} of {} tests passed, {} failed · lines {}",
        outcome_words(r.summary.outcome),
        c.passed,
        c.total,
        c.failed,
        r.summary
            .lines
            .map(|l| format!("{:.1} %", l.percent()))
            .unwrap_or_else(|| "not measured".into())
    );
    let mut summary = markdown(r, repo);
    if summary.len() > CHECK_SUMMARY_MAX {
        let cut = (0..=CHECK_SUMMARY_MAX - 3)
            .rev()
            .find(|&i| summary.is_char_boundary(i))
            .expect("0 is a boundary");
        summary.truncate(cut);
        summary.push('…');
    }
    Ok(json!({
        "name": "verification",
        "head_sha": head,
        "status": "completed",
        "conclusion": conclusion,
        "external_id": run_id,
        "details_url": r.run.url,
        "output": {"title": title, "summary": summary},
    }))
}
