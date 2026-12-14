//! C interface. The matching declarations are in `include/rounded.h`.
//!
//! Rounding directions are passed as integers:
//! 0 = to nearest, 1 = downward, 2 = upward, 3 = toward zero.
//! Any other value is treated as to nearest.

use crate::Round;

fn mode_from_c(mode: i32) -> Round {
    match mode {
        1 => Round::Down,
        2 => Round::Up,
        3 => Round::Zero,
        _ => Round::Nearest,
    }
}

/// e^x, correctly rounded to nearest.
#[no_mangle]
pub extern "C" fn rounded_expf(x: f32) -> f32 {
    crate::expf(x)
}

/// e^x, correctly rounded in the given direction.
#[no_mangle]
pub extern "C" fn rounded_expf_mode(x: f32, mode: i32) -> f32 {
    crate::expf_mode(x, mode_from_c(mode))
}

/// 2^x, correctly rounded to nearest.
#[no_mangle]
pub extern "C" fn rounded_exp2f(x: f32) -> f32 {
    crate::exp2f(x)
}

/// 2^x, correctly rounded in the given direction.
#[no_mangle]
pub extern "C" fn rounded_exp2f_mode(x: f32, mode: i32) -> f32 {
    crate::exp2f_mode(x, mode_from_c(mode))
}

/// the natural logarithm, correctly rounded to nearest.
#[no_mangle]
pub extern "C" fn rounded_logf(x: f32) -> f32 {
    crate::logf(x)
}

/// the natural logarithm, correctly rounded in the given direction.
#[no_mangle]
pub extern "C" fn rounded_logf_mode(x: f32, mode: i32) -> f32 {
    crate::logf_mode(x, mode_from_c(mode))
}

/// the base-2 logarithm, correctly rounded to nearest.
#[no_mangle]
pub extern "C" fn rounded_log2f(x: f32) -> f32 {
    crate::log2f(x)
}

/// the base-2 logarithm, correctly rounded in the given direction.
#[no_mangle]
pub extern "C" fn rounded_log2f_mode(x: f32, mode: i32) -> f32 {
    crate::log2f_mode(x, mode_from_c(mode))
}
