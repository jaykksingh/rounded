//! Correctly rounded binary32 exp2 (2^x).
//!
//! Same design as [`crate::expf`]: a binary64 fast path with a proved
//! relative error below 2^-47, a rounding test with slack, and the
//! arbitrary-precision reference when the test cannot decide.
//!
//! # Error bound of [`exp2_core`]
//!
//! Inputs reach `exp2_core` only for -150 < x < 128 and non-integer x.
//!
//! 1. Reduction. `k = round(x)` and `r = x - k`. Since x is a binary32
//!    value, r is exact in binary64 (it has at most 24 significant bits)
//!    and |r| <= 1/2.
//! 2. `t = r * ln2`, computed as `r * LN2_HI + r * LN2_LO`. `LN2_HI` has 28
//!    significant bits, so `r * LN2_HI` has at most 52 and is exact.
//!    `LN2_LO` represents ln2 - LN2_HI to within 2^-83 (relative 2^-53 of a
//!    value below 2^-29), so the second product errs by at most 2^-83 * 1/2
//!    plus its own rounding below 2^-83, and the final sum rounds by at most
//!    2^-55 (|t| <= 0.3466 < 1/2, so the ulp is at most 2^-54). Therefore
//!    |t - r ln2| < 2^-54.9, and |t| <= 0.3466 + 2^-54.9.
//! 3. exp(t) uses the same degree-13 Taylor polynomial as `expf`, with the
//!    same bound: relative error <= 2^-47.2 for |t| <= 0.347 (step 2 of the
//!    `expf` bound).
//! 4. Scaling by 2^k is exact: for -150 <= k <= 128 the result is a normal
//!    binary64.
//!
//! The error of t turns into a relative error of the result of at most
//! 2^-54.9 * e^0.347, so the total is below 2^-47. The rounding test uses
//! 2^-45.

use crate::expf::{exp_poly, TINY};
use crate::round32::round_f64_to_f32;
use rounded_ref::{Format, Round};

/// ln 2 truncated to 28 significant bits: 186065279 / 2^28.
const LN2_HI28: f64 = 186065279.0 / 268435456.0;
/// ln 2 - LN2_HI28, rounded to binary64 (1.8206359985041462e-09).
const LN2_LO28: f64 = f64::from_bits(0x3e1f_473d_e6af_278f);

/// 2^x in binary64 with relative error below 2^-47, for non-integer binary32
/// values with -150 < x < 128.
pub fn exp2_core(x: f64) -> f64 {
    let k = x.round();
    let r = x - k;
    let t = r * LN2_HI28 + r * LN2_LO28;
    exp_poly(t) * f64::from_bits(((1023 + k as i64) as u64) << 52)
}

const TEST_EPS: f64 = 1.0 / 35184372088832.0; // 2^-45

/// Correctly rounded 2^x of a binary32 value in the given direction.
pub fn exp2f_mode(x: f32, mode: Round) -> f32 {
    if x.is_nan() {
        return f32::NAN;
    }
    if x == f32::INFINITY {
        return f32::INFINITY;
    }
    // 2^128 is the overflow threshold in every direction.
    if x >= 128.0 {
        return match mode {
            Round::Nearest | Round::Up => f32::INFINITY,
            Round::Down | Round::Zero => f32::MAX,
        };
    }
    // 2^-150 is half the smallest subnormal: ties to even gives 0, and the
    // value is positive, so upward gives the smallest subnormal. -infinity
    // gives exactly 0.
    if x <= -150.0 {
        return if mode == Round::Up && x != f32::NEG_INFINITY {
            f32::from_bits(1)
        } else {
            0.0
        };
    }
    // Integers give exact powers of two (down to the smallest subnormal).
    if x == x.trunc() {
        let e = x as i32;
        return if e >= -126 {
            f32::from_bits(((e + 127) as u32) << 23)
        } else {
            f32::from_bits(1 << (e + 149))
        };
    }
    // |x| < 2^-30: 2^x is strictly between 1 - 2^-30 and 1 + 2^-30.
    if x.abs() < TINY {
        let below_one = f32::from_bits(0x3f7f_ffff);
        let above_one = f32::from_bits(0x3f80_0001);
        return match (x > 0.0, mode) {
            (_, Round::Nearest) => 1.0,
            (true, Round::Up) => above_one,
            (true, _) => 1.0,
            (false, Round::Up) => 1.0,
            (false, _) => below_one,
        };
    }
    let y = exp2_core(f64::from(x));
    let d = y * TEST_EPS;
    let lo = round_f64_to_f32(y - d, mode);
    let hi = round_f64_to_f32(y + d, mode);
    if lo.to_bits() == hi.to_bits() {
        return lo;
    }
    slow_exp2f(x, mode)
}

/// The fallback, exposed so checkers can count how often it is taken.
pub fn slow_exp2f(x: f32, mode: Round) -> f32 {
    rounded_ref::exp2(f64::from(x), Format::F32, mode) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use rounded_ref::{interval::Interval, Float};

    #[test]
    fn split_constant_is_ln2() {
        let hi = Float::from_f64(LN2_HI28);
        assert!(hi.man.bits() <= 28);
        let sum = Float::from_f64(LN2_HI28).add(&Float::from_f64(LN2_LO28), 200, Round::Nearest);
        let ln2 = rounded_ref::func::ln2(200);
        let err = Interval::point(sum).sub(&ln2, 300).mag();
        assert!(err.msb_exp() < -83, "LN2_HI28 + LN2_LO28 is not ln 2");
    }

    #[test]
    fn core_error_is_below_the_proved_bound() {
        let mut s = 0x2468_ace1u32;
        let mut worst = 0f64;
        for i in 0..3000 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let x = -149.9 + 277.8 * (f64::from(s >> 8) / f64::from(1u32 << 24));
            let x = if i % 7 == 0 { x / 4096.0 } else { x };
            let x = f64::from(x as f32);
            if x == x.trunc() {
                continue;
            }
            let iv = rounded_ref::func::exp2_interval(&Float::from_f64(x), 120);
            let t = iv.lo.approx_f64();
            worst = worst.max(((exp2_core(x) - t) / t).abs());
        }
        assert!(worst < 2f64.powi(-47), "worst relative error {worst:e}");
    }
}
