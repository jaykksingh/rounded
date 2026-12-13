//! Arbitrary-precision binary floating point with directed rounding.
//!
//! A [`Float`] is `(-1)^neg * man * 2^exp` with an arbitrary-size natural
//! mantissa. Every operation takes a precision in bits and a rounding
//! direction, and returns the exact result rounded in that direction. That
//! is the property the interval arithmetic relies on: rounding a lower
//! bound down and an upper bound up keeps the true value inside.

use crate::nat::Nat;
use std::cmp::Ordering;

/// Rounding direction, as in IEEE 754.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Round {
    /// To nearest, ties to even.
    Nearest,
    /// Toward negative infinity.
    Down,
    /// Toward positive infinity.
    Up,
    /// Toward zero.
    Zero,
}

impl Round {
    pub const ALL: [Round; 4] = [Round::Nearest, Round::Down, Round::Up, Round::Zero];

    /// Short name used on the command line and in files: rn, rd, ru, rz.
    pub fn name(self) -> &'static str {
        match self {
            Round::Nearest => "rn",
            Round::Down => "rd",
            Round::Up => "ru",
            Round::Zero => "rz",
        }
    }

    pub fn parse(s: &str) -> Option<Round> {
        match s {
            "rn" | "nearest" => Some(Round::Nearest),
            "rd" | "down" => Some(Round::Down),
            "ru" | "up" => Some(Round::Up),
            "rz" | "zero" => Some(Round::Zero),
            _ => None,
        }
    }

    /// Whether a magnitude that is inexact must be rounded away from zero.
    /// `half` and `lower` describe the discarded bits: the top discarded bit,
    /// and whether anything below it is nonzero. `odd` is the kept lsb.
    pub(crate) fn round_away(self, neg: bool, half: bool, lower: bool, odd: bool) -> bool {
        let inexact = half || lower;
        match self {
            Round::Zero => false,
            Round::Nearest => half && (lower || odd),
            Round::Down => neg && inexact,
            Round::Up => !neg && inexact,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Float {
    pub neg: bool,
    pub man: Nat,
    pub exp: i64,
}

/// Largest exponent gap an exact addition will align. The values that occur
/// in the reference stay far below this; it guards against runaway memory.
const MAX_ALIGN: u64 = 1 << 22;

impl Float {
    pub fn zero() -> Float {
        Float {
            neg: false,
            man: Nat::zero(),
            exp: 0,
        }
    }

    pub fn one() -> Float {
        Float::from_i64(1)
    }

    pub fn from_i64(v: i64) -> Float {
        Float {
            neg: v < 0,
            man: Nat::from_u64(v.unsigned_abs()),
            exp: 0,
        }
        .trimmed()
    }

    /// The exact value of a finite double.
    pub fn from_f64(x: f64) -> Float {
        assert!(x.is_finite(), "Float::from_f64 needs a finite value");
        let bits = x.to_bits();
        let neg = bits >> 63 == 1;
        let biased = ((bits >> 52) & 0x7ff) as i64;
        let frac = bits & ((1u64 << 52) - 1);
        let (man, exp) = if biased == 0 {
            (frac, -1074)
        } else {
            (frac | (1u64 << 52), biased - 1075)
        };
        Float {
            neg,
            man: Nat::from_u64(man),
            exp,
        }
        .trimmed()
    }

    /// The exact value of a finite float.
    pub fn from_f32(x: f32) -> Float {
        Float::from_f64(f64::from(x))
    }

    pub fn is_zero(&self) -> bool {
        self.man.is_zero()
    }

    /// Exponent of the leading bit: the value lies in [2^e, 2^(e+1)).
    /// Meaningless for zero.
    pub fn msb_exp(&self) -> i64 {
        self.exp + self.man.bits() as i64 - 1
    }

    pub fn neg(&self) -> Float {
        let mut f = self.clone();
        if !f.is_zero() {
            f.neg = !f.neg;
        }
        f
    }

    pub fn abs(&self) -> Float {
        let mut f = self.clone();
        f.neg = false;
        f
    }

    /// Exact multiplication by 2^k.
    pub fn mul_pow2(&self, k: i64) -> Float {
        let mut f = self.clone();
        if !f.is_zero() {
            f.exp += k;
        }
        f
    }

    /// Remove trailing zero bits from the mantissa (value unchanged).
    fn trimmed(mut self) -> Float {
        if self.man.is_zero() {
            return Float::zero();
        }
        let tz = self.man.trailing_zeros();
        if tz > 0 {
            self.man = self.man.shr(tz);
            self.exp += tz as i64;
        }
        self
    }

    /// Round `(-1)^neg * (man + s) * 2^exp` to `prec` bits, where `s` is 0
    /// when `sticky` is false and lies strictly between 0 and 1 otherwise.
    /// When `sticky` is set, `man` must already carry at least `prec + 2`
    /// bits so that the discarded part includes the half-way bit.
    fn round_parts(neg: bool, man: Nat, exp: i64, sticky: bool, prec: u64, mode: Round) -> Float {
        assert!(prec >= 2, "precision must be at least 2 bits");
        if man.is_zero() {
            assert!(!sticky, "sticky bits below a zero mantissa");
            return Float::zero();
        }
        let bits = man.bits();
        if bits <= prec && !sticky {
            return Float { neg, man, exp }.trimmed();
        }
        assert!(
            !sticky || bits >= prec + 2,
            "sticky rounding needs guard bits"
        );
        let d = bits - prec;
        let mut q = man.shr(d);
        let half = man.bit(d - 1);
        let lower = sticky || man.low_bits_nonzero(d - 1);
        if mode.round_away(neg, half, lower, q.is_odd()) {
            q = q.add(&Nat::from_u64(1));
        }
        Float {
            neg,
            man: q,
            exp: exp + d as i64,
        }
        .trimmed()
    }

    /// Round this value to `prec` bits.
    pub fn round(&self, prec: u64, mode: Round) -> Float {
        Float::round_parts(self.neg, self.man.clone(), self.exp, false, prec, mode)
    }

    /// Compare magnitudes.
    pub fn cmp_abs(&self, o: &Float) -> Ordering {
        match (self.is_zero(), o.is_zero()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let (ea, eb) = (self.msb_exp(), o.msb_exp());
        if ea != eb {
            return ea.cmp(&eb);
        }
        let e = self.exp.min(o.exp);
        let a = self.man.shl((self.exp - e) as u64);
        let b = o.man.shl((o.exp - e) as u64);
        a.cmp(&b)
    }

    /// Compare signed values.
    pub fn cmp_value(&self, o: &Float) -> Ordering {
        let sa = if self.is_zero() {
            0
        } else if self.neg {
            -1
        } else {
            1
        };
        let sb = if o.is_zero() {
            0
        } else if o.neg {
            -1
        } else {
            1
        };
        if sa != sb {
            return sa.cmp(&sb);
        }
        match sa {
            0 => Ordering::Equal,
            1 => self.cmp_abs(o),
            _ => o.cmp_abs(self),
        }
    }

    pub fn add(&self, o: &Float, prec: u64, mode: Round) -> Float {
        if self.is_zero() {
            return o.round(prec, mode);
        }
        if o.is_zero() {
            return self.round(prec, mode);
        }
        let e = self.exp.min(o.exp);
        let sa = (self.exp - e) as u64;
        let sb = (o.exp - e) as u64;
        assert!(
            sa.max(sb) <= MAX_ALIGN,
            "exponent gap too large for exact alignment"
        );
        let a = self.man.shl(sa);
        let b = o.man.shl(sb);
        let (neg, man) = if self.neg == o.neg {
            (self.neg, a.add(&b))
        } else {
            match a.cmp(&b) {
                Ordering::Equal => return Float::zero(),
                Ordering::Greater => (self.neg, a.sub(&b)),
                Ordering::Less => (o.neg, b.sub(&a)),
            }
        };
        Float::round_parts(neg, man, e, false, prec, mode)
    }

    pub fn sub(&self, o: &Float, prec: u64, mode: Round) -> Float {
        self.add(&o.neg(), prec, mode)
    }

    pub fn mul(&self, o: &Float, prec: u64, mode: Round) -> Float {
        if self.is_zero() || o.is_zero() {
            return Float::zero();
        }
        Float::round_parts(
            self.neg != o.neg,
            self.man.mul(&o.man),
            self.exp + o.exp,
            false,
            prec,
            mode,
        )
    }

    pub fn div(&self, o: &Float, prec: u64, mode: Round) -> Float {
        assert!(!o.is_zero(), "division by zero");
        if self.is_zero() {
            return Float::zero();
        }
        // Shift the numerator so the quotient has at least prec + 3 bits.
        let want = (prec + 3 + o.man.bits()) as i64 - self.man.bits() as i64;
        let s = want.max(0) as u64;
        let (q, r) = self.man.shl(s).divrem(&o.man);
        Float::round_parts(
            self.neg != o.neg,
            q,
            self.exp - s as i64 - o.exp,
            !r.is_zero(),
            prec,
            mode,
        )
    }

    /// Division by a positive integer.
    pub fn div_u64(&self, d: u64, prec: u64, mode: Round) -> Float {
        assert!(d != 0, "division by zero");
        if self.is_zero() {
            return Float::zero();
        }
        let dbits = u64::from(64 - d.leading_zeros());
        let want = (prec + 3 + dbits) as i64 - self.man.bits() as i64;
        let s = want.max(0) as u64;
        let (q, r) = self.man.shl(s).divrem_u64(d);
        Float::round_parts(self.neg, q, self.exp - s as i64, r != 0, prec, mode)
    }

    /// Nearest double, ignoring overflow and underflow subtleties. Only used
    /// for heuristics such as choosing a reduction step, never for results.
    pub fn approx_f64(&self) -> f64 {
        if self.is_zero() {
            return 0.0;
        }
        let r = self.round(53, Round::Nearest);
        let m = r.man.to_u64().expect("53-bit mantissa") as f64;
        let v = crate::format::ldexp(m, r.exp.clamp(-2000, 2000));
        if r.neg {
            -v
        } else {
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_values_survive_round_trip() {
        for x in [1.0, -2.5, 0.1, 1e-300, 5e-324, 1.7976931348623157e308] {
            let f = Float::from_f64(x);
            assert_eq!(f.approx_f64(), x);
        }
    }

    #[test]
    fn division_rounds_in_each_direction() {
        let one = Float::one();
        let three = Float::from_i64(3);
        let lo = one.div(&three, 10, Round::Down);
        let hi = one.div(&three, 10, Round::Up);
        let rn = one.div(&three, 10, Round::Nearest);
        let rz = one.div(&three, 10, Round::Zero);
        // 1/3 = 0.0101010101..._2; with 10 bits: 0.01010101010|1...
        assert_eq!(lo.cmp_value(&hi), Ordering::Less);
        assert_eq!(rz, lo);
        assert!(rn == lo || rn == hi);
        // Both bounds within one unit of the 10-bit grid.
        let width = hi.sub(&lo, 200, Round::Nearest);
        assert_eq!(width.msb_exp(), lo.msb_exp() - 9);
        // Negative values: Down moves away from zero.
        let nlo = one.neg().div(&three, 10, Round::Down);
        assert_eq!(nlo, hi.neg());
    }

    #[test]
    fn ties_go_to_even() {
        // 0b1011 rounded to 3 bits is a tie between 0b101 and 0b110.
        let f = Float::from_i64(0b1011);
        assert_eq!(f.round(3, Round::Nearest), Float::from_i64(0b1100));
        let g = Float::from_i64(0b1001);
        assert_eq!(g.round(3, Round::Nearest), Float::from_i64(0b1000));
    }

    #[test]
    fn cancellation_is_exact() {
        let a = Float::from_f64(1.0 + 2f64.powi(-40));
        let b = Float::from_f64(1.0);
        let d = a.sub(&b, 64, Round::Nearest);
        assert_eq!(d, Float::from_f64(2f64.powi(-40)));
        assert!(a.sub(&a, 64, Round::Down).is_zero());
    }
}
