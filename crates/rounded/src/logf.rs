//! Correctly rounded binary32 natural logarithm.
//!
//! Same design as [`crate::expf`]: a binary64 fast path with a proved
//! relative error bound, a rounding test with slack, and the
//! arbitrary-precision reference when the test cannot decide.
//!
//! # Error bound of [`log_split`]
//!
//! For a positive binary32 value x (subnormals included, all exact in
//! binary64):
//!
//! 1. Reduction. x = m * 2^e with m taken from the binary64 significand in
//!    [1, 2) and halved (e + 1) when m > sqrt 2, so m is in
//!    [0.7071, 1.4143] and has at most 24 significant bits. Then m - 1 is
//!    exact (Sterbenz) and m + 1 is exact (at most 25 bits).
//! 2. z = (m - 1) / (m + 1), |z| <= 0.1716, one rounding: relative error
//!    <= 2^-53. w = z * z, relative error <= 2^-52.
//! 3. log m = 2 z p(w), p(w) = sum_{k=0}^{10} w^k / (2k + 1). The omitted
//!    tail is below w^11 / 23 / (1 - w) < 2^-60 (w <= 0.0295), relative to
//!    p >= 1. Horner evaluation with the coefficients rounded to binary64
//!    has absolute error below 1.1 * 2^-53 (dominated by the last rounding,
//!    since p lies in [1, 1.0106) and the inner terms are scaled by w), and
//!    the rounding of w moves p by at most 2^-52 * w * 0.34 < 2^-57.
//!    So p has relative error <= 1.2 * 2^-53, and
//!    L = 2 z p has relative error <= 3.3 * 2^-53 < 2^-51.2
//!    (division, p, and the final product).
//! 4. Result e ln 2 + L. `LN2_HI` has 32 bits, so `e * LN2_HI` is exact for
//!    |e| <= 150. `e * LN2_LO` errs by at most 2^-78. The two additions
//!    round by at most 2^-53 of their results. When e != 0, |result| >=
//!    0.3465, so the relative error is below 2^-51.2 + 2 * 2^-52 + 2^-76
//!    < 2^-50.4; when e = 0 the result is L itself.
//!
//! Relative error of the result <= 2^-50. The rounding test uses 2^-48.

use crate::expf::{LN2_HI, LN2_LO};
use crate::round32::round_f64_to_f32;
use rounded_ref::{Format, Round};

const SQRT2: f64 = std::f64::consts::SQRT_2;

/// 1 / (2k + 1) for k = 0..=10, rounded to binary64.
const ATANH_COEFFS: [f64; 11] = [
    1.0,
    1.0 / 3.0,
    1.0 / 5.0,
    1.0 / 7.0,
    1.0 / 9.0,
    1.0 / 11.0,
    1.0 / 13.0,
    1.0 / 15.0,
    1.0 / 17.0,
    1.0 / 19.0,
    1.0 / 21.0,
];

/// Split a positive finite binary32 value (as binary64) into the exponent e
/// and L = ln(m), with x = m * 2^e and relative error of L below 2^-51.2.
/// L is 0 exactly when x is a power of two.
pub(crate) fn log_split(x: f64) -> (i32, f64) {
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mut m = f64::from_bits((1023u64 << 52) | (bits & ((1u64 << 52) - 1)));
    if m > SQRT2 {
        m *= 0.5;
        e += 1;
    }
    let z = (m - 1.0) / (m + 1.0);
    let w = z * z;
    let mut p = ATANH_COEFFS[10];
    for &c in ATANH_COEFFS[..10].iter().rev() {
        p = p * w + c;
    }
    (e, 2.0 * z * p)
}

/// ln(x) in binary64 with relative error below 2^-50, for positive finite
/// binary32 values other than 1.
pub fn log_core(x: f64) -> f64 {
    let (e, l) = log_split(x);
    if e == 0 {
        return l;
    }
    let ef = f64::from(e);
    ef * LN2_HI + (ef * LN2_LO + l)
}

const TEST_EPS: f64 = 1.0 / 281474976710656.0; // 2^-48

/// Correctly rounded natural logarithm of a binary32 value.
pub fn logf_mode(x: f32, mode: Round) -> f32 {
    if x.is_nan() || x < 0.0 {
        return f32::NAN;
    }
    if x == 0.0 {
        return f32::NEG_INFINITY;
    }
    if x == f32::INFINITY {
        return f32::INFINITY;
    }
    if x == 1.0 {
        return 0.0;
    }
    let y = log_core(f64::from(x));
    let d = y * TEST_EPS;
    let lo = round_f64_to_f32(y - d, mode);
    let hi = round_f64_to_f32(y + d, mode);
    if lo.to_bits() == hi.to_bits() {
        return lo;
    }
    slow_logf(x, mode)
}

/// The fallback, exposed so checkers can count how often it is taken.
pub fn slow_logf(x: f32, mode: Round) -> f32 {
    rounded_ref::log(f64::from(x), Format::F32, mode) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use rounded_ref::Float;

    #[test]
    fn core_error_is_below_the_proved_bound() {
        let mut s = 0x1357_9bdfu32;
        let mut worst = 0f64;
        for i in 0..3000 {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let mut b = s & 0x7fff_ffff;
            if i % 3 == 0 {
                // Close to 1, where the result is small.
                b = 0x3f80_0000 + (s % 0x20_0000) - 0x10_0000;
            }
            let x = f32::from_bits(b);
            if !x.is_finite() || x == 0.0 || x == 1.0 {
                continue;
            }
            let x = f64::from(x);
            let iv = rounded_ref::func::log_interval(&Float::from_f64(x), 120);
            let t = iv.lo.approx_f64();
            worst = worst.max(((log_core(x) - t) / t).abs());
        }
        assert!(worst < 2f64.powi(-50), "worst relative error {worst:e}");
    }
}
