//! Rounded: math functions that return the correctly rounded result for
//! every input, in every IEEE rounding direction.
//!
//! The rounding direction is an argument rather than the floating-point
//! environment's current mode, so results do not depend on global state.
//! The plain functions round to nearest.
//!
//! So far: [`expf`]. See `docs/ROADMAP.md` for the rest.

pub mod capi;
pub mod expf;
pub mod round32;

pub use rounded_ref::Round;

/// Correctly rounded e^x for binary32, rounding to nearest.
pub fn expf(x: f32) -> f32 {
    expf::expf_mode(x, Round::Nearest)
}

pub use expf::expf_mode;
