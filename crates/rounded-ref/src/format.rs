//! Rounding exact values to IEEE binary32 and binary64, in any of the four
//! rounding directions, including subnormal results and overflow.

use crate::float::{Float, Round};

/// A binary IEEE 754 format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    F32,
    F64,
}

impl Format {
    /// Precision in bits, counting the implicit bit.
    pub fn precision(self) -> u64 {
        match self {
            Format::F32 => 24,
            Format::F64 => 53,
        }
    }

    /// Exponent of the smallest normal number.
    pub fn emin(self) -> i64 {
        match self {
            Format::F32 => -126,
            Format::F64 => -1022,
        }
    }

    /// Exponent of the largest finite number.
    pub fn emax(self) -> i64 {
        match self {
            Format::F32 => 127,
            Format::F64 => 1023,
        }
    }

    pub fn max_finite(self) -> f64 {
        match self {
            Format::F32 => f64::from(f32::MAX),
            Format::F64 => f64::MAX,
        }
    }

    /// Smallest positive subnormal.
    pub fn min_subnormal(self) -> f64 {
        match self {
            Format::F32 => f64::from(f32::from_bits(1)),
            Format::F64 => f64::from_bits(1),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Format::F32 => "f32",
            Format::F64 => "f64",
        }
    }

    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "f32" | "binary32" => Some(Format::F32),
            "f64" | "binary64" => Some(Format::F64),
            _ => None,
        }
    }
}

/// `m * 2^e`, exact whenever the result is representable. The scaling is
/// split into steps that are each exact (no intermediate underflow), so only
/// the final step can round, and it does not when the result fits.
pub fn ldexp(mut m: f64, mut e: i64) -> f64 {
    let p1000 = f64::from_bits(((1023 + 1000) as u64) << 52);
    let m1000 = f64::from_bits(((1023 - 1000) as u64) << 52);
    while e > 1000 {
        m *= p1000;
        e -= 1000;
    }
    while e < -1000 {
        m *= m1000;
        e += 1000;
    }
    // Now -1000 <= e <= 1000, so 2^e is a normal double.
    m * f64::from_bits(((1023 + e) as u64) << 52)
}

/// Value returned when the rounded magnitude does not fit the format.
pub(crate) fn overflow(fmt: Format, neg: bool, mode: Round) -> f64 {
    let to_inf = match mode {
        Round::Nearest => true,
        Round::Zero => false,
        Round::Down => neg,
        Round::Up => !neg,
    };
    let mag = if to_inf {
        f64::INFINITY
    } else {
        fmt.max_finite()
    };
    if neg {
        -mag
    } else {
        mag
    }
}

/// Round an exact value to the format, returned as an `f64` holding the
/// exactly representable result (convert with `as f32` for binary32).
pub fn round_to_format(v: &Float, fmt: Format, mode: Round) -> f64 {
    if v.is_zero() {
        return 0.0;
    }
    let p = fmt.precision() as i64;
    let e = v.msb_exp();
    // Exponent of the last kept bit: normal or fixed subnormal spacing.
    let lsb = (e - p + 1).max(fmt.emin() - p + 1);
    let q = if v.exp >= lsb {
        // Exact: at most p bits above lsb.
        v.man.shl((v.exp - lsb) as u64)
    } else {
        let d = (lsb - v.exp) as u64;
        let q = v.man.shr(d);
        let half = v.man.bit(d - 1);
        let lower = v.man.low_bits_nonzero(d - 1);
        if mode.round_away(v.neg, half, lower, q.is_odd()) {
            q.add(&crate::nat::Nat::from_u64(1))
        } else {
            q
        }
    };
    if q.is_zero() {
        return if v.neg { -0.0 } else { 0.0 };
    }
    // q * 2^lsb >= 2^(emax+1) means overflow after rounding.
    if lsb + q.bits() as i64 - 1 > fmt.emax() {
        return overflow(fmt, v.neg, mode);
    }
    let m = q.to_u64().expect("rounded mantissa fits in 64 bits") as f64;
    let mag = ldexp(m, lsb);
    if v.neg {
        -mag
    } else {
        mag
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ldexp_reaches_subnormals_exactly() {
        assert_eq!(ldexp(1.0, -1074), f64::from_bits(1));
        assert_eq!(ldexp(3.0, -1074), f64::from_bits(3));
        assert_eq!(ldexp(1.0, 1023), 2f64.powi(1023));
        assert_eq!(ldexp((1u64 << 53) as f64 - 1.0, 971), f64::MAX);
    }

    #[test]
    fn rounding_to_binary32_in_all_modes() {
        // 1 + 2^-24 is exactly half-way between 1 and 1 + 2^-23.
        let mid = Float::from_f64(1.0 + 2f64.powi(-24));
        let up = 1.0 + 2f64.powi(-23);
        assert_eq!(round_to_format(&mid, Format::F32, Round::Nearest), 1.0);
        assert_eq!(round_to_format(&mid, Format::F32, Round::Up), up);
        assert_eq!(round_to_format(&mid, Format::F32, Round::Down), 1.0);
        assert_eq!(round_to_format(&mid, Format::F32, Round::Zero), 1.0);
        let nmid = mid.neg();
        assert_eq!(round_to_format(&nmid, Format::F32, Round::Down), -up);
        assert_eq!(round_to_format(&nmid, Format::F32, Round::Zero), -1.0);
    }

    #[test]
    fn subnormal_and_overflow_boundaries() {
        let tiny = Float::from_f64(2f64.powi(-151));
        let min = f64::from(f32::from_bits(1));
        assert_eq!(round_to_format(&tiny, Format::F32, Round::Nearest), 0.0);
        assert_eq!(round_to_format(&tiny, Format::F32, Round::Up), min);
        // Exactly half of the smallest subnormal ties to even (zero).
        let half = Float::from_f64(2f64.powi(-150));
        assert_eq!(round_to_format(&half, Format::F32, Round::Nearest), 0.0);
        let big = Float::from_f64(f64::from(f32::MAX) * 1.5);
        assert_eq!(
            round_to_format(&big, Format::F32, Round::Nearest),
            f64::INFINITY
        );
        assert_eq!(
            round_to_format(&big, Format::F32, Round::Zero),
            f64::from(f32::MAX)
        );
        assert_eq!(
            round_to_format(&big.neg(), Format::F32, Round::Up),
            -f64::from(f32::MAX)
        );
        // Just above the largest double, but below the overflow threshold.
        let near = Float::from_f64(f64::MAX).add(&Float::one(), 2000, Round::Nearest);
        assert_eq!(
            round_to_format(&near, Format::F64, Round::Nearest),
            f64::MAX
        );
        assert_eq!(
            round_to_format(&near, Format::F64, Round::Up),
            f64::INFINITY
        );
    }
}
