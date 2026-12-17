//! Grand Finale runtime: the deterministic evaluator, the Rhai policy host, the simulator that
//! plays the principal, friends and coordinators, and the adapter registry.

pub mod adapters;
pub mod eval;
pub mod policy;
pub mod sim;

pub use gf_model as model;
