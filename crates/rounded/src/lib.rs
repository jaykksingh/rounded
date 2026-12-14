//! Rounded: math functions that return the correctly rounded result for
//! every input, in every IEEE rounding direction.
//!
//! The rounding direction is an argument rather than the floating-point
//! environment's current mode, so results do not depend on global state.
//! The plain functions round to nearest.
//!
//! So far, for binary32: [`expf`], [`exp2f`], [`logf`] and [`log2f`].
//! See `docs/ROADMAP.md` for what comes next.

pub mod capi;
pub mod exp2f;
pub mod expf;
pub mod log2f;
pub mod logf;
pub mod round32;

pub use rounded_ref::Round;

/// Correctly rounded e^x for binary32, rounding to nearest.
pub fn expf(x: f32) -> f32 {
    expf::expf_mode(x, Round::Nearest)
}

/// Correctly rounded 2^x for binary32, rounding to nearest.
pub fn exp2f(x: f32) -> f32 {
    exp2f::exp2f_mode(x, Round::Nearest)
}

/// Correctly rounded natural logarithm for binary32, rounding to nearest.
pub fn logf(x: f32) -> f32 {
    logf::logf_mode(x, Round::Nearest)
}

/// Correctly rounded base-2 logarithm for binary32, rounding to nearest.
pub fn log2f(x: f32) -> f32 {
    log2f::log2f_mode(x, Round::Nearest)
}

pub use exp2f::exp2f_mode;
pub use expf::expf_mode;
pub use log2f::log2f_mode;
pub use logf::logf_mode;
