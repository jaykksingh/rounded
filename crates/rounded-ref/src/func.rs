//! Rigorous enclosures of ln 2, exp and log, and the Ziv loop that turns an
//! enclosure into a correctly rounded result.
//!
//! Every function here returns an interval that provably contains the true
//! value: series are summed in interval arithmetic and their tails are
//! bounded explicitly. The Ziv loop rounds both ends of the interval; when
//! they agree, monotonicity of rounding means the true value rounds the same
//! way. When they disagree, the precision is doubled. Because exp(x) for
//! rational x != 0 and log(x) for rational x != 1 are transcendental, the
//! true value is never exactly a rounding boundary and the loop terminates.

use crate::float::{Float, Round};
use crate::format::{overflow, round_to_format, Format};
use crate::interval::Interval;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static LN2_CACHE: RefCell<HashMap<u64, Interval>> = RefCell::new(HashMap::new());
}

/// Largest Ziv precision before giving up. No input of either format should
/// come near this; reaching it would mean a bug.
const MAX_PRECISION: u64 = 1 << 16;

/// An interval of width about 2^-prec containing ln 2.
///
/// ln 2 = 2 atanh(1/3) = 2 * sum_{n>=0} 1 / ((2n+1) * 3 * 9^n).
/// After the term for n, the remaining terms sum to at most term_n / 8.
pub fn ln2(prec: u64) -> Interval {
    if let Some(hit) = LN2_CACHE.with(|c| c.borrow().get(&prec).cloned()) {
        return hit;
    }
    let w = prec + 16;
    let mut pow = Interval::point(Float::one()).div_u64(3, w);
    let mut sum = Interval::point(Float::zero());
    let mut n = 0u64;
    let term = loop {
        let term = pow.div_u64(2 * n + 1, w);
        sum = sum.add(&term, w);
        if term.hi.msb_exp() < -(w as i64) - 4 {
            break term;
        }
        pow = pow.div_u64(9, w);
        n += 1;
    };
    // The tail is positive and below term_n, so only the upper end moves.
    let sum = Interval::new(sum.lo.clone(), sum.hi.add(&term.hi, w, Round::Up));
    let result = sum.mul_pow2(1);
    LN2_CACHE.with(|c| c.borrow_mut().insert(prec, result.clone()));
    result
}

/// An interval containing exp(x), with relative width about 2^-prec.
/// Needs |x| <= 1100 so the reduction multiple fits easily.
pub fn exp_interval(x: &Float, prec: u64) -> Interval {
    if x.is_zero() {
        return Interval::point(Float::one());
    }
    assert!(
        x.abs().cmp_abs(&Float::from_i64(1100)) != std::cmp::Ordering::Greater,
        "exp_interval needs |x| <= 1100"
    );
    let w = prec + 30;
    // x = k ln2 + r with |r| <= ln2/2 (approximately; any k is valid).
    let k = (x.approx_f64() / std::f64::consts::LN_2).round() as i64;
    let kln2 = ln2(w + 16).mul(&Interval::point(Float::from_i64(k)), w + 16);
    let r = Interval::point(x.clone()).sub(&kln2, w);
    exp_reduced(&r, w).mul_pow2(k)
}

/// exp(r) for an interval r of magnitude below about 1/2 (the argument of
/// [`exp_interval`] after reduction), summed with working precision `w`.
fn exp_reduced(r: &Interval, w: u64) -> Interval {
    // exp(r) = exp(r / 2^s)^(2^s); a small r / 2^s makes the series short.
    let s = 12;
    let rr = r.mul_pow2(-s);
    let mut sum = Interval::point(Float::one());
    let mut term = Interval::point(Float::one());
    let mut n = 1u64;
    loop {
        term = term.mul(&rr, w).div_u64(n, w);
        sum = sum.add(&term, w);
        if term.mag().is_zero() || term.mag().msb_exp() < -(w as i64) - 4 {
            break;
        }
        n += 1;
    }
    // Tail after term_n: |term_n| * sum_i (|rr| / (n+1))^i <= |term_n|,
    // because |rr| < 1/2.
    sum = sum.widen(&term.mag(), w);
    for _ in 0..s {
        sum = sum.square_nonzero(w);
    }
    sum
}

/// An interval containing 2^x, with relative width about 2^-prec.
/// Needs |x| <= 1100.
pub fn exp2_interval(x: &Float, prec: u64) -> Interval {
    assert!(
        x.abs().cmp_abs(&Float::from_i64(1100)) != std::cmp::Ordering::Greater,
        "exp2_interval needs |x| <= 1100"
    );
    let w = prec + 30;
    // x = k + f with |f| <= 1/2; the subtraction is exact at this precision.
    let k = x.approx_f64().round() as i64;
    let exact = x.man.bits() + 2 * x.exp.unsigned_abs() + 64;
    let f = x.sub(&Float::from_i64(k), exact, Round::Nearest);
    let r = Interval::point(f).mul(&ln2(w + 16), w + 16);
    exp_reduced(&r, w).mul_pow2(k)
}

/// An interval containing log(x) for x > 0, with width about 2^-prec
/// relative to the result.
pub fn log_interval(x: &Float, prec: u64) -> Interval {
    assert!(!x.neg && !x.is_zero(), "log needs a positive argument");
    let w = prec + 30;
    // x = m * 2^e with m in [0.75, 1.5).
    let b = x.man.bits();
    let three_quarters = crate::nat::Nat::from_u64(3).shl(b.saturating_sub(2));
    let (m_exp, e) = if b >= 2 && x.man >= three_quarters {
        (-(b as i64), x.exp + b as i64)
    } else {
        (-(b as i64) + 1, x.exp + b as i64 - 1)
    };
    let m = Float {
        neg: false,
        man: x.man.clone(),
        exp: m_exp,
    };
    let exact = b + 8;
    let one = Float::one();
    let num = m.sub(&one, exact, Round::Nearest);
    let den = m.add(&one, exact, Round::Nearest);
    let log_m = if num.is_zero() {
        Interval::point(Float::zero())
    } else {
        // log m = 2 atanh(z), z = (m-1)/(m+1), |z| <= 1/5.
        let z = Interval::point(num).div_positive(&Interval::point(den), w);
        let z2 = z.mul(&z, w);
        let zmin = if z.lo.cmp_abs(&z.hi) == std::cmp::Ordering::Less {
            z.lo.abs()
        } else {
            z.hi.abs()
        };
        let stop = zmin.msb_exp() - w as i64 - 4;
        let mut sum = z.clone();
        let mut p = z.clone();
        let mut n = 0u64;
        loop {
            p = p.mul(&z2, w);
            n += 1;
            sum = sum.add(&p.div_u64(2 * n + 1, w), w);
            if p.mag().msb_exp() < stop {
                break;
            }
        }
        // Tail after the term with z^(2n+1): at most |p| z^2 / (1 - z^2),
        // which is below |p| since z^2 <= 1/25.
        sum.widen(&p.mag(), w).mul_pow2(1)
    };
    if e == 0 {
        return log_m;
    }
    let eln2 = ln2(w + 16).mul(&Interval::point(Float::from_i64(e)), w + 16);
    eln2.add(&log_m, w)
}

/// An interval containing log2(x) for x > 0 that is not a power of two
/// (for a power of two the enclosure would straddle the exact integer).
pub fn log2_interval(x: &Float, prec: u64) -> Interval {
    let w = prec + 30;
    log_interval(x, w).div_positive(&ln2(w), w)
}

/// Round an enclosure, raising precision until both ends agree.
fn ziv(fmt: Format, mode: Round, f: impl Fn(u64) -> Interval) -> f64 {
    let mut prec = fmt.precision() + 32;
    loop {
        let iv = f(prec);
        let a = round_to_format(&iv.lo, fmt, mode);
        let b = round_to_format(&iv.hi, fmt, mode);
        if a.to_bits() == b.to_bits() {
            return a;
        }
        prec *= 2;
        assert!(prec <= MAX_PRECISION, "Ziv loop did not converge");
    }
}

/// Correctly rounded exp(x) in the given format and direction. The input is
/// taken exactly; for binary32, pass the widened f32 and convert the result
/// back with `as f32` (it is exactly representable).
pub fn exp(x: f64, fmt: Format, mode: Round) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x == f64::NEG_INFINITY {
        return 0.0;
    }
    if x == 0.0 {
        return 1.0;
    }
    // exp(1100) > 2^1100 overflows both formats; exp(-1100) < 2^-1100 is
    // below half the smallest subnormal of both.
    if x > 1100.0 {
        return overflow(fmt, false, mode);
    }
    if x < -1100.0 {
        return if mode == Round::Up {
            fmt.min_subnormal()
        } else {
            0.0
        };
    }
    let xf = Float::from_f64(x);
    // For tiny |x|, 1 + x < exp(x) < 1 + x + x^2, both bounds exact.
    if xf.msb_exp() < -(fmt.precision() as i64) - 10 {
        let exact = (2 * (xf.man.bits() as i64 - xf.exp) + 8) as u64;
        let lo = Float::one().add(&xf, exact, Round::Nearest);
        let hi = lo.add(&xf.mul(&xf, exact, Round::Nearest), exact, Round::Nearest);
        let a = round_to_format(&lo, fmt, mode);
        let b = round_to_format(&hi, fmt, mode);
        if a.to_bits() == b.to_bits() {
            return a;
        }
    }
    ziv(fmt, mode, |p| exp_interval(&xf, p))
}

/// Correctly rounded natural logarithm, with the same conventions as [`exp`].
pub fn log(x: f64, fmt: Format, mode: Round) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x == 1.0 {
        return 0.0;
    }
    let xf = Float::from_f64(x);
    ziv(fmt, mode, |p| log_interval(&xf, p))
}

/// Correctly rounded 2^x, with the same conventions as [`exp`].
pub fn exp2(x: f64, fmt: Format, mode: Round) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x == f64::NEG_INFINITY {
        return 0.0;
    }
    // 2^1100 overflows both formats; 2^-1100 is below half the smallest
    // subnormal of both.
    if x > 1100.0 {
        return overflow(fmt, false, mode);
    }
    if x < -1100.0 {
        return if mode == Round::Up {
            fmt.min_subnormal()
        } else {
            0.0
        };
    }
    // Integer arguments give exact powers of two, which the Ziv loop could
    // never decide (the true value is itself a rounding boundary).
    if x == x.trunc() {
        return round_to_format(&Float::one().mul_pow2(x as i64), fmt, mode);
    }
    let xf = Float::from_f64(x);
    // For tiny |x|, 1 + x/2 and 1 + x enclose 2^x (ln 2 > 1/2), both exact.
    if xf.msb_exp() < -(fmt.precision() as i64) - 10 {
        let exact = (2 * (xf.man.bits() as i64 - xf.exp) + 8) as u64;
        let half = xf.mul_pow2(-1);
        let (a, b) = if x > 0.0 { (&half, &xf) } else { (&xf, &half) };
        let lo = Float::one().add(a, exact, Round::Nearest);
        let hi = Float::one().add(b, exact, Round::Nearest);
        let ra = round_to_format(&lo, fmt, mode);
        let rb = round_to_format(&hi, fmt, mode);
        if ra.to_bits() == rb.to_bits() {
            return ra;
        }
    }
    ziv(fmt, mode, |p| exp2_interval(&xf, p))
}

/// Correctly rounded base-2 logarithm, with the same conventions as [`exp`].
pub fn log2(x: f64, fmt: Format, mode: Round) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    // Powers of two have an exact integer logarithm; the Ziv loop could
    // never decide them.
    let bits = x.to_bits();
    let field = (bits >> 52) as i64;
    let frac = bits & ((1u64 << 52) - 1);
    if field != 0 && frac == 0 {
        return (field - 1023) as f64;
    }
    if field == 0 && frac.is_power_of_two() {
        return (63 - i64::from(frac.leading_zeros()) - 1074) as f64;
    }
    let xf = Float::from_f64(x);
    ziv(fmt, mode, |p| log2_interval(&xf, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ln2_encloses_the_double_constant() {
        let iv = ln2(200);
        let c = Float::from_f64(std::f64::consts::LN_2);
        // The double is within half an ulp (2^-54) of ln 2.
        let near = iv.widen(&Float::from_f64(2f64.powi(-54)), 400);
        assert!(near.contains(&c));
        let width = iv.hi.sub(&iv.lo, 400, Round::Up);
        assert!(width.msb_exp() < -200);
    }

    #[test]
    fn known_constants_are_correctly_rounded() {
        use std::f64::consts::{E, LN_10, LN_2};
        assert_eq!(exp(1.0, Format::F64, Round::Nearest), E);
        assert_eq!(log(2.0, Format::F64, Round::Nearest), LN_2);
        assert_eq!(log(10.0, Format::F64, Round::Nearest), LN_10);
        assert_eq!(
            exp(1.0, Format::F32, Round::Nearest) as f32,
            std::f32::consts::E
        );
        assert_eq!(
            log(2.0, Format::F32, Round::Nearest) as f32,
            std::f32::consts::LN_2
        );
    }

    #[test]
    fn directed_results_bracket_the_value() {
        for x in [0.5, -3.25, 17.0, 1e-5, 700.0] {
            let d = exp(x, Format::F64, Round::Down);
            let u = exp(x, Format::F64, Round::Up);
            let z = exp(x, Format::F64, Round::Zero);
            let n = exp(x, Format::F64, Round::Nearest);
            assert_eq!(u.to_bits(), d.to_bits() + 1, "x = {x}");
            assert_eq!(z, d);
            assert!(n == d || n == u);
        }
        for x in [0.3, 3.0, 1e-300, 1e300, 0.999] {
            let d = log(x, Format::F64, Round::Down);
            let u = log(x, Format::F64, Round::Up);
            let z = log(x, Format::F64, Round::Zero);
            assert!(d < u, "x = {x}");
            assert_eq!(u, d.next_up_compat());
            assert_eq!(z, if d < 0.0 { u } else { d });
        }
    }

    trait NextUp {
        fn next_up_compat(self) -> f64;
    }
    impl NextUp for f64 {
        fn next_up_compat(self) -> f64 {
            if self >= 0.0 {
                f64::from_bits(self.to_bits() + 1)
            } else {
                f64::from_bits(self.to_bits() - 1)
            }
        }
    }

    #[test]
    fn subnormal_and_overflow_results() {
        let min = f64::from_bits(1);
        assert_eq!(exp(-745.0, Format::F64, Round::Nearest), min);
        assert_eq!(exp(-746.0, Format::F64, Round::Nearest), 0.0);
        assert_eq!(exp(-746.0, Format::F64, Round::Up), min);
        assert_eq!(exp(710.0, Format::F64, Round::Nearest), f64::INFINITY);
        assert_eq!(exp(710.0, Format::F64, Round::Down), f64::MAX);
        assert!(exp(709.78, Format::F64, Round::Nearest).is_finite());
        // binary32: exp(-103) is about 1.32 * 2^-149, exp(-104) < 2^-150.
        let min32 = f64::from(f32::from_bits(1));
        assert_eq!(exp(-103.0, Format::F32, Round::Nearest), min32);
        assert_eq!(exp(-104.0, Format::F32, Round::Nearest), 0.0);
        assert_eq!(exp(-104.0, Format::F32, Round::Up), min32);
        assert_eq!(exp(89.0, Format::F32, Round::Nearest), f64::INFINITY);
        assert_eq!(exp(89.0, Format::F32, Round::Zero), f64::from(f32::MAX));
    }

    #[test]
    fn tiny_arguments_round_correctly() {
        let x = f64::from_bits(1);
        assert_eq!(exp(x, Format::F64, Round::Nearest), 1.0);
        assert_eq!(exp(x, Format::F64, Round::Up), 1.0 + f64::EPSILON);
        assert_eq!(exp(-x, Format::F64, Round::Down), 1.0 - f64::EPSILON / 2.0);
        assert_eq!(exp(-x, Format::F64, Round::Up), 1.0);
    }

    #[test]
    fn log_special_values() {
        assert!(log(-1.0, Format::F64, Round::Nearest).is_nan());
        assert_eq!(log(0.0, Format::F64, Round::Nearest), f64::NEG_INFINITY);
        assert_eq!(log(1.0, Format::F64, Round::Down), 0.0);
        let min = f64::from_bits(1);
        // log(2^-1074) = -1074 ln 2 = -744.44007192138126...
        let v = log(min, Format::F64, Round::Nearest);
        assert!((v + 744.440_071_921_381_2).abs() < 1e-12);
    }

    #[test]
    fn exp2_and_log2_known_values() {
        use std::f64::consts::SQRT_2;
        assert_eq!(exp2(0.5, Format::F64, Round::Nearest), SQRT_2);
        assert_eq!(exp2(10.0, Format::F64, Round::Down), 1024.0);
        assert_eq!(exp2(-1074.0, Format::F64, Round::Down), f64::from_bits(1));
        assert_eq!(exp2(-1075.0, Format::F64, Round::Nearest), 0.0);
        assert_eq!(exp2(-1075.0, Format::F64, Round::Up), f64::from_bits(1));
        assert_eq!(exp2(1024.0, Format::F64, Round::Zero), f64::MAX);
        assert_eq!(exp2(128.0, Format::F32, Round::Nearest), f64::INFINITY);
        assert_eq!(log2(8.0, Format::F64, Round::Up), 3.0);
        assert_eq!(log2(0.25, Format::F32, Round::Down), -2.0);
        assert_eq!(log2(f64::from_bits(1), Format::F64, Round::Down), -1074.0);
        assert_eq!(
            log2(f64::MAX, Format::F64, Round::Down),
            1_023.999_999_999_999_9
        );
        assert_eq!(
            log2(10.0, Format::F64, Round::Nearest),
            std::f64::consts::LOG2_10
        );
        assert_eq!(
            exp2(1.0 / 3.0, Format::F64, Round::Nearest),
            1.259_921_049_894_873_2
        );
        assert!(log2(-2.0, Format::F64, Round::Nearest).is_nan());
        assert_eq!(log2(0.0, Format::F64, Round::Nearest), f64::NEG_INFINITY);
    }

    #[test]
    fn exp2_tiny_and_directed() {
        let x = 2f64.powi(-100);
        assert_eq!(exp2(x, Format::F64, Round::Nearest), 1.0);
        assert_eq!(exp2(x, Format::F64, Round::Up), 1.0 + f64::EPSILON);
        assert_eq!(exp2(-x, Format::F64, Round::Down), 1.0 - f64::EPSILON / 2.0);
        for v in [0.3, -7.77, 50.5, 1e-5] {
            let d = exp2(v, Format::F64, Round::Down);
            let u = exp2(v, Format::F64, Round::Up);
            assert_eq!(u.to_bits(), d.to_bits() + 1, "x = {v}");
        }
        for v in [0.3, 3.0, 1e-300, 1e300, 0.999] {
            let d = log2(v, Format::F64, Round::Down);
            let u = log2(v, Format::F64, Round::Up);
            assert!(d < u, "x = {v}");
        }
    }
}
