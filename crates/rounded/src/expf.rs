//! Correctly rounded binary32 exp.
//!
//! Fast path: evaluate exp in binary64 with a proved relative error below
//! 2^-47, then check whether every value within that error rounds to the
//! same binary32 number. If it does, that number is the correctly rounded
//! result. If not (about one input in 2^23), fall back to the
//! arbitrary-precision reference.
//!
//! # Error bound of [`exp_core`]
//!
//! Inputs reach `exp_core` only for -104 <= x <= 89, so |k| <= 151.
//!
//! 1. Reduction. `k = round(x / ln2)`, so |x - k ln2| <= 0.3466 + 2^-40.
//!    `LN2_HI` has 32 significant bits (lsb 2^-32), so `k * LN2_HI` has at
//!    most 40 bits and is exact. When k != 0, |x| >= 0.34, so x is a
//!    multiple of 2^-25; the difference `x - k * LN2_HI` is a multiple of
//!    2^-32 below 1 in magnitude, so it is exact too.
//!    `r = r1 - k * LN2_LO` then has three errors: `LN2_LO` represents
//!    ln2 - LN2_HI to within 2^-86, the product rounds by at most 2^-78,
//!    and the subtraction, with |r| < 0.5, rounds by at most 2^-55.
//!    So |r - (x - k ln2)| <= 2^-55 + 2^-78 + 151 * 2^-86 < 2^-54.9, and
//!    |r| <= 0.347.
//! 2. Polynomial. Degree-13 Taylor polynomial of exp, coefficients rounded
//!    to binary64, evaluated by Horner's rule.
//!    - Truncation: |r|^14 / 14! * e^|r| <= 2^-57.2.
//!    - Coefficients: each 1/i! is within 2^-53 relative, adding at most
//!      2^-53 * e^0.347 <= 2^-52.5.
//!    - Horner rounding: at most gamma_26 * sum |c_i| |r|^i with
//!      gamma_26 = 26u / (1 - 26u), u = 2^-53, which is <= 2^-47.8.
//!
//!    Total absolute error <= 2^-47.7 on a value >= e^-0.347 = 0.7068, so
//!    relative error <= 2^-47.2.
//! 3. Scaling by 2^k is exact: the result is a normal binary64 for every
//!    k in range.
//!
//! Combined: relative error <= 2^-47.2 + 2^-54.9 < 2^-47. The rounding test
//! uses 2^-45, which also absorbs the rounding of the two bound
//! computations (see [`expf_mode`]).

use crate::round32::round_f64_to_f32;
use rounded_ref::{Format, Round};

/// ln 2 truncated to 32 significant bits: 0xB17217F7 / 2^32.
pub(crate) const LN2_HI: f64 = 2977044471.0 / 4294967296.0;
/// ln 2 - LN2_HI, rounded to binary64.
pub(crate) const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76); // 1.9082149292705877e-10
const INV_LN2: f64 = std::f64::consts::LOG2_E;

/// 1 / i! for i = 0..=13, rounded to binary64.
const COEFFS: [f64; 14] = [
    1.0,
    1.0,
    0.5,
    1.0 / 6.0,
    1.0 / 24.0,
    1.0 / 120.0,
    1.0 / 720.0,
    1.0 / 5040.0,
    1.0 / 40320.0,
    1.0 / 362880.0,
    1.0 / 3628800.0,
    1.0 / 39916800.0,
    1.0 / 479001600.0,
    1.0 / 6227020800.0,
];

/// exp(x) in binary64 with relative error below 2^-47, for -104 <= x <= 89.
pub fn exp_core(x: f64) -> f64 {
    let k = (x * INV_LN2).round();
    let r1 = x - k * LN2_HI;
    let r = r1 - k * LN2_LO;
    // 2^k with |k| <= 151 is a normal double.
    exp_poly(r) * f64::from_bits(((1023 + k as i64) as u64) << 52)
}

/// Degree-13 Taylor polynomial of exp at `r`, Horner's rule. Its error
/// bound is step 2 of the bound above; it is shared with `exp2f`.
pub(crate) fn exp_poly(r: f64) -> f64 {
    let mut p = COEFFS[13];
    for &c in COEFFS[..13].iter().rev() {
        p = p * r + c;
    }
    p
}

/// 2^-30.
pub(crate) const TINY: f32 = f32::from_bits(0x3080_0000);

/// Relative error bound of the rounding test, including slack for computing
/// the two ends of the interval in binary64.
const TEST_EPS: f64 = 1.0 / 35184372088832.0; // 2^-45

/// Correctly rounded exp of a binary32 value in the given direction.
pub fn expf_mode(x: f32, mode: Round) -> f32 {
    if x.is_nan() {
        return f32::NAN;
    }
    if x == 0.0 {
        return 1.0;
    }
    // exp(+inf) = +inf exactly, in every direction.
    if x == f32::INFINITY {
        return f32::INFINITY;
    }
    // exp(89) > 4.4e38 > f32::MAX: overflow in every direction.
    if x > 89.0 {
        return match mode {
            Round::Nearest | Round::Up => f32::INFINITY,
            Round::Down | Round::Zero => f32::MAX,
        };
    }
    // exp(-104) < 6.9e-46 < 2^-150: positive but below half the smallest
    // subnormal (this also covers -infinity, whose result is exactly 0).
    if x < -104.0 {
        return if mode == Round::Up && x != f32::NEG_INFINITY {
            f32::from_bits(1)
        } else {
            0.0
        };
    }
    // |x| < 2^-30: exp(x) lies strictly between 1 and 1 + 2^-29 (x > 0) or
    // between 1 - 2^-30 and 1 (x < 0), so the result is known.
    if x.abs() < TINY {
        let below_one = f32::from_bits(0x3f7f_ffff); // 1 - 2^-24
        let above_one = f32::from_bits(0x3f80_0001); // 1 + 2^-23
        return match (x > 0.0, mode) {
            (_, Round::Nearest) => 1.0,
            (true, Round::Up) => above_one,
            (true, _) => 1.0,
            (false, Round::Up) => 1.0,
            (false, _) => below_one,
        };
    }
    let y = exp_core(f64::from(x));
    // y * 2^-45 is exact; each subtraction or addition rounds by at most
    // 2^-53 relative, so lo <= y (1 - 2^-46) and hi >= y (1 + 2^-46),
    // which encloses the true value given the 2^-47 bound.
    let d = y * TEST_EPS;
    let lo = round_f64_to_f32(y - d, mode);
    let hi = round_f64_to_f32(y + d, mode);
    if lo.to_bits() == hi.to_bits() {
        return lo;
    }
    slow_expf(x, mode)
}

/// The fallback, exposed so checkers can count how often it is taken.
pub fn slow_expf(x: f32, mode: Round) -> f32 {
    rounded_ref::exp(f64::from(x), Format::F32, mode) as f32
}

/// Whether the fast path decides this input, for statistics.
pub fn expf_fast_path_decides(x: f32, mode: Round) -> bool {
    if !(-104.0..=89.0).contains(&x) || x.abs() < TINY {
        return true;
    }
    let y = exp_core(f64::from(x));
    let d = y * TEST_EPS;
    round_f64_to_f32(y - d, mode).to_bits() == round_f64_to_f32(y + d, mode).to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rounded_ref::{interval::Interval, Float};

    #[test]
    fn split_constant_is_ln2() {
        // LN2_HI is exactly representable with 32 bits.
        let hi = Float::from_f64(LN2_HI);
        assert!(hi.man.bits() <= 32);
        let sum = Float::from_f64(LN2_HI).add(&Float::from_f64(LN2_LO), 200, Round::Nearest);
        let ln2 = rounded_ref::func::ln2(200);
        let err = Interval::point(sum).sub(&ln2, 300).mag();
        assert!(err.msb_exp() < -85, "LN2_HI + LN2_LO is not ln 2");
    }

    #[test]
    fn core_error_is_below_the_proved_bound() {
        // Compare with a 120-bit enclosure on a spread of inputs.
        let mut s = 0x1234_5678u32;
        let mut worst = 0f64;
        for i in 0..4000 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let x = -104.0 + 193.0 * (f64::from(s >> 8) / f64::from(1u32 << 24));
            let x = if i % 7 == 0 { x / 4096.0 } else { x };
            let x = f64::from(x as f32);
            let y = exp_core(x);
            let iv = rounded_ref::func::exp_interval(&Float::from_f64(x), 120);
            let t = iv.lo.approx_f64();
            let rel = ((y - t) / t).abs();
            worst = worst.max(rel);
        }
        assert!(worst < 2f64.powi(-47), "worst relative error {worst:e}");
    }
}
