//! Safety Sessions (ADR 0015): time-bounded monitoring whose geography is evidence, decided in
//! Rust only.
//!
//! A missed check-in, a lost fix or an unhealthy channel is `unknown`, never an incident. Every
//! number a signed contract carries is an integer (GF-CJ1 refuses fractions): positions are
//! degrees times 10^7, distances whole metres, times whole seconds.
//!
//! - [`trig`]: the engine's own trigonometry, so native code and WASM compute identical bits.
//! - [`point`]: integer positions and spherical distance.

pub mod point;
pub mod trig;
