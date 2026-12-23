//! Grand Finale contracts.
//!
//! - [`plan`]: the declared plan document `grand-finale.plan/v1`.
//! - [`evidence`]: the evidence log `grand-finale.evidence/v1` and signed statements.
//! - [`canonical`]: GF-CJ1 canonical JSON and digests.
//! - [`crypto`]: Ed25519 statement signatures and the published test keys.
//! - [`graph`]: the graph projection `grand-finale.graph/v1` the site draws.
//! - [`describe`]: the plan in plain sentences, `grand-finale.plan-in-words/v1`.
//! - [`validate`]: the validator, the static safety invariant S1 and the inferred report.
//! - [`routes`]: whether one step of a plan leads to another, by AlgoGlyph's kernel.
//! - [`time`]: virtual instants and spans.
//! - [`safety`]: Safety Sessions (ADR 0015): integer positions, distance and geofences.

pub mod canonical;
pub mod crypto;
pub mod describe;
pub mod evidence;
pub mod graph;
pub mod passes;
pub mod plan;
pub mod proofs;
pub mod routes;
pub mod safety;
pub mod soonest;
pub mod time;
pub mod validate;

pub use evidence::*;
pub use plan::*;
