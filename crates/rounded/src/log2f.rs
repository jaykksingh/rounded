//! Correctly rounded binary32 base-2 logarithm.
//!
//! Same design as [`crate::logf`], which this file reuses for the
//! reduction x = m * 2^e and L = ln m.
//!
//! # Error bound of [`log2_core`]
//!
//! Powers of two return their integer exponent directly (L = 0 exactly).
//! Otherwise the result is e + L * (1 / ln 2). The constant `INV_LN2` has
//! relative error <= 2^-53, the product L * INV_LN2 adds one rounding of
//! 2^-53 to the 3.3 * 2^-53 of L (see `logf`), and the final addition
//! rounds by 2^-53 of the result. For e = 0 the result is L * INV_LN2
//! with relative error <= 5.3 * 2^-53. For e != 0, |log2 m| <= 0.5 and
//! |result| >= 0.5, so the absolute error is below 0.5 * 5.3 * 2^-53 +
//! 2^-53 |result|, a relative error of at most 6.3 * 2^-53 < 2^-50.3.
//! The rounding test uses 2^-48.

use crate::logf::log_split;
use crate::round32::round_f64_to_f32;
use rounded_ref::{Format, Round};

const INV_LN2: f64 = std::f64::consts::LOG2_E;

/// log2(x) in binary64 with relative error below 2^-50, for positive finite
/// binary32 values.
pub fn log2_core(x: f64) -> f64 {
    let (e, l) = log_split(x);
    f64::from(e) + l * INV_LN2
}

const TEST_EPS: f64 = 1.0 / 281474976710656.0; // 2^-48

/// Correctly rounded base-2 logarithm of a binary32 value.
pub fn log2f_mode(x: f32, mode: Round) -> f32 {
    if x.is_nan() || x < 0.0 {
        return f32::NAN;
    }
    if x == 0.0 {
        return f32::NEG_INFINITY;
    }
    if x == f32::INFINITY {
        return f32::INFINITY;
    }
    // Powers of two: log2 is the exact integer exponent (includes x = 1).
    let bits = x.to_bits();
    let (field, frac) = (bits >> 23, bits & 0x7f_ffff);
    if field != 0 && frac == 0 {
        return (field as i32 - 127) as f32;
    }
    if field == 0 && frac.is_power_of_two() {
        return (31 - frac.leading_zeros() as i32 - 149) as f32;
    }
    let y = log2_core(f64::from(x));
    let d = y * TEST_EPS;
    let lo = round_f64_to_f32(y - d, mode);
    let hi = round_f64_to_f32(y + d, mode);
    if lo.to_bits() == hi.to_bits() {
        return lo;
    }
    slow_log2f(x, mode)
}

/// The fallback, exposed so checkers can count how often it is taken.
pub fn slow_log2f(x: f32, mode: Round) -> f32 {
    rounded_ref::log2(f64::from(x), Format::F32, mode) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use rounded_ref::Float;

    #[test]
    fn core_error_is_below_the_proved_bound() {
        let mut s = 0x0246_8acfu32;
        let mut worst = 0f64;
        for i in 0..3000 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let mut b = s & 0x7fff_ffff;
            if i % 3 == 0 {
                b = 0x3f80_0000 + (s % 0x20_0000) - 0x10_0000;
            }
            let x = f32::from_bits(b);
            if !x.is_finite() || x == 0.0 || x.to_bits() & 0x7f_ffff == 0 {
                continue;
            }
            let x = f64::from(x);
            let iv = rounded_ref::func::log2_interval(&Float::from_f64(x), 120);
            let t = iv.lo.approx_f64();
            worst = worst.max(((log2_core(x) - t) / t).abs());
        }
        assert!(worst < 2f64.powi(-50), "worst relative error {worst:e}");
    }
}
