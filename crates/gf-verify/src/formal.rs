//! The Lean proofs: `lake build` in formal/GrandFinale, then `cargo xtask formal --audit --json`
//! (`grand-finale.formal-check/v1`), read as data.
//!
//! - a failed `lake build` breaks the run: the kernel accepted nothing;
//! - a theorem the check finds declared, with no error against its row and no global error (a
//!   `sorry`, a forbidden axiom), is accepted; any other is refused;
//! - a skipped axiom audit leaves the run partial: the proofs compiled, their axioms were not read;
//! - an invariant's gap (what no Rust test or scenario exercises) is carried with its proof.
//!
//! A proof is about the formal model, never about the running product.

use serde::Deserialize;

use crate::limits;
use crate::model::{Proof, ProofState, RunState};

/// The adapter version.
pub const ADAPTER: &str = "formal-check/1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    schema: String,
    audit: String,
    ok: bool,
    errors: Vec<String>,
    invariants: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    theorem: String,
    declared: bool,
    #[allow(dead_code)]
    status: Option<String>,
    gap: Option<String>,
}

/// The run's state, its proofs and what did not add up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub state: RunState,
    pub proofs: Vec<Proof>,
    pub problems: Vec<String>,
}

/// Why a check result was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    TooLarge(usize),
    Json(String),
    Schema(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::TooLarge(n) => {
                write!(f, "{n} bytes, over the {} byte bound", limits::INPUT_BYTES)
            }
            Refusal::Json(e) => write!(f, "not a formal check result: {e}"),
            Refusal::Schema(s) => write!(f, "schema {s:?}, not grand-finale.formal-check/v1"),
        }
    }
}

/// Reads `cargo xtask formal --json` after a `lake build` that exited with `build_exit`.
pub fn read(json: &[u8], build_exit: i32) -> Result<Read, Refusal> {
    if json.len() > limits::INPUT_BYTES {
        return Err(Refusal::TooLarge(json.len()));
    }
    let check: Check = serde_json::from_slice(json).map_err(|e| Refusal::Json(e.to_string()))?;
    if check.schema != "grand-finale.formal-check/v1" {
        return Err(Refusal::Schema(check.schema));
    }
    let mut problems: Vec<String> = check
        .errors
        .iter()
        .map(|e| limits::bounded(e, limits::DIAGNOSTIC_BYTES))
        .collect();
    if build_exit != 0 {
        problems.push(format!(
            "lake build exited with {build_exit}: no theorem was checked"
        ));
        return Ok(Read {
            state: RunState::Broken,
            proofs: vec![],
            problems,
        });
    }
    let row_error = |id: &str| {
        check
            .errors
            .iter()
            .any(|e| e.starts_with(&format!("{id}:")))
    };
    // An error that names no row of this result speaks of all of them.
    let of_a_row = |e: &String| {
        let mut rows = check.invariants.iter();
        rows.any(|r| e.starts_with(&format!("{}:", r.id)))
    };
    let global_error = !check.errors.iter().all(of_a_row);
    let proofs = check
        .invariants
        .iter()
        .map(|r| Proof {
            invariant: r.id.clone(),
            theorem: r.theorem.clone(),
            state: if r.declared && !row_error(&r.id) && !global_error {
                ProofState::Accepted
            } else {
                ProofState::Refused
            },
            gaps: r
                .gap
                .iter()
                .map(|g| limits::bounded(g, limits::DIAGNOSTIC_BYTES))
                .collect(),
        })
        .collect();
    let silent = !check.ok && check.errors.is_empty();
    if silent {
        problems.push("the check failed without naming an error".into());
    }
    let state = if silent {
        RunState::Partial
    } else if check.audit == "ran" {
        RunState::Complete
    } else {
        problems.push(
            "the axiom audit did not run: the theorems compiled, their axioms were not read".into(),
        );
        RunState::Partial
    };
    Ok(Read {
        state,
        proofs,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(audit: &str, ok: bool, errors: &[&str], declared: bool) -> String {
        serde_json::json!({
            "schema": "grand-finale.formal-check/v1", "audit": audit, "ok": ok, "errors": errors,
            "invariants": [
                {"id": "INV-001", "theorem": "GrandFinale.a", "declared": declared, "status": "simulated", "gap": null},
                {"id": "INV-002", "theorem": "GrandFinale.b", "declared": true, "status": "documented", "gap": "no engine code"}
            ]
        })
        .to_string()
    }

    fn states(r: &Read) -> Vec<ProofState> {
        r.proofs.iter().map(|p| p.state).collect()
    }

    #[test]
    fn a_clean_audited_check_accepts_every_declared_theorem() {
        let r = read(json("ran", true, &[], true).as_bytes(), 0).unwrap();
        assert_eq!(
            (r.state, states(&r)),
            (RunState::Complete, vec![ProofState::Accepted; 2])
        );
        assert_eq!(r.proofs[1].gaps, ["no engine code"]);
        assert!(r.problems.is_empty());
    }

    #[test]
    fn the_repository_check_reads_as_xtask_wrote_it() {
        let r = read(include_bytes!("../fixtures/formal/check.json"), 0).unwrap();
        assert_eq!(r.proofs.len(), 19);
        assert_eq!(r.state, RunState::Partial);
        assert!(r.proofs.iter().all(|p| p.state == ProofState::Accepted));
    }

    #[test]
    fn errors_refuse_their_row_or_every_row() {
        let row = read(
            json("ran", false, &["INV-001: theorem x is not declared"], false).as_bytes(),
            0,
        )
        .unwrap();
        assert_eq!(states(&row), [ProofState::Refused, ProofState::Accepted]);
        let global = read(
            json(
                "ran",
                false,
                &["a.lean: forbidden `sorry` near line 3"],
                true,
            )
            .as_bytes(),
            0,
        )
        .unwrap();
        assert_eq!(states(&global), [ProofState::Refused, ProofState::Refused]);
        let stranger = read(
            json("ran", false, &["INV-009: no theorem"], true).as_bytes(),
            0,
        )
        .unwrap();
        assert_eq!(states(&stranger), [ProofState::Refused; 2]);
        let silent = read(json("ran", false, &[], true).as_bytes(), 0).unwrap();
        assert_eq!(
            silent.problems,
            ["the check failed without naming an error"]
        );
        assert_eq!(silent.state, RunState::Partial);
    }

    #[test]
    fn a_failed_build_breaks_and_a_skipped_audit_is_partial() {
        let broken = read(json("ran", true, &[], true).as_bytes(), 1).unwrap();
        assert_eq!((broken.state, broken.proofs.len()), (RunState::Broken, 0));
        let partial = read(json("skipped", true, &[], true).as_bytes(), 0).unwrap();
        assert_eq!(partial.state, RunState::Partial);
    }

    #[test]
    fn what_is_not_a_check_result_is_refused() {
        assert!(matches!(read(b"{}", 0), Err(Refusal::Json(_))));
        let other = json("ran", true, &[], true).replace("formal-check/v1", "x");
        assert_eq!(
            read(other.as_bytes(), 0),
            Err(Refusal::Schema("grand-finale.x".into()))
        );
        let big = vec![b' '; limits::INPUT_BYTES + 1];
        assert_eq!(
            read(&big, 0),
            Err(Refusal::TooLarge(limits::INPUT_BYTES + 1))
        );
        for r in [
            Refusal::TooLarge(1),
            Refusal::Json("j".into()),
            Refusal::Schema("s".into()),
        ] {
            assert!(!r.to_string().is_empty());
        }
    }
}
