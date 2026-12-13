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
