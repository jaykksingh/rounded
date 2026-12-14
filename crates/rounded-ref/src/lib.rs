//! Arbitrary-precision reference arithmetic for the Rounded library.
//!
//! This crate is the oracle the library is checked against, and the slow
//! path it falls back to for the rare inputs whose rounding the fast path
//! cannot decide. It is written for correctness first:
//!
//! - [`nat`]: natural numbers on 64-bit limbs.
//! - [`float`]: binary floating point with directed rounding.
//! - [`interval`]: interval arithmetic on top of directed rounding.
//! - [`func`]: rigorous enclosures of ln 2, exp, exp2, log and log2, and the Ziv loop.
//! - [`format`]: rounding to binary32 and binary64 in all four directions.

pub mod float;
pub mod format;
pub mod func;
pub mod interval;
pub mod nat;

pub use float::{Float, Round};
pub use format::{round_to_format, Format};
pub use func::{exp, exp2, log, log2};
