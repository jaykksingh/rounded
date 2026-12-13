//! Closed intervals with arbitrary-precision endpoints. Lower bounds are
//! always rounded down and upper bounds up, so an interval computed from
//! intervals that contain the true inputs contains the true result.

use crate::float::{Float, Round};
use std::cmp::Ordering;

#[derive(Clone, Debug)]
pub struct Interval {
    pub lo: Float,
    pub hi: Float,
}

fn min(a: Float, b: Float) -> Float {
    if a.cmp_value(&b) == Ordering::Greater {
        b
    } else {
        a
    }
}

fn max(a: Float, b: Float) -> Float {
    if a.cmp_value(&b) == Ordering::Less {
        b
    } else {
        a
    }
}

impl Interval {
    pub fn point(x: Float) -> Interval {
        Interval {
            lo: x.clone(),
            hi: x,
        }
    }

    /// Lower and upper bounds of a value given by two directed roundings.
    pub fn new(lo: Float, hi: Float) -> Interval {
        debug_assert!(lo.cmp_value(&hi) != Ordering::Greater);
        Interval { lo, hi }
    }

    pub fn add(&self, o: &Interval, prec: u64) -> Interval {
        Interval {
            lo: self.lo.add(&o.lo, prec, Round::Down),
            hi: self.hi.add(&o.hi, prec, Round::Up),
        }
    }

    pub fn sub(&self, o: &Interval, prec: u64) -> Interval {
        Interval {
            lo: self.lo.sub(&o.hi, prec, Round::Down),
            hi: self.hi.sub(&o.lo, prec, Round::Up),
        }
    }

    pub fn mul(&self, o: &Interval, prec: u64) -> Interval {
        let pairs = [
            (&self.lo, &o.lo),
            (&self.lo, &o.hi),
            (&self.hi, &o.lo),
            (&self.hi, &o.hi),
        ];
        let mut lo: Option<Float> = None;
        let mut hi: Option<Float> = None;
        for (a, b) in pairs {
            let d = a.mul(b, prec, Round::Down);
            let u = a.mul(b, prec, Round::Up);
            lo = Some(match lo {
                None => d,
                Some(l) => min(l, d),
            });
            hi = Some(match hi {
                None => u,
                Some(h) => max(h, u),
            });
        }
        Interval {
            lo: lo.expect("four products"),
            hi: hi.expect("four products"),
        }
    }

    /// Square of an interval that does not contain zero.
    pub fn square_nonzero(&self, prec: u64) -> Interval {
        let a = self.lo.abs();
        let b = self.hi.abs();
        let (small, big) = if a.cmp_abs(&b) == Ordering::Greater {
            (b, a)
        } else {
            (a, b)
        };
        debug_assert!(!self.contains_zero());
        Interval {
            lo: small.mul(&small, prec, Round::Down),
            hi: big.mul(&big, prec, Round::Up),
        }
    }

    /// Division by an interval of strictly positive numbers.
    pub fn div_positive(&self, o: &Interval, prec: u64) -> Interval {
        assert!(!o.lo.neg && !o.lo.is_zero(), "divisor must be positive");
        let pairs = [
            (&self.lo, &o.lo),
            (&self.lo, &o.hi),
            (&self.hi, &o.lo),
            (&self.hi, &o.hi),
        ];
        let mut lo: Option<Float> = None;
        let mut hi: Option<Float> = None;
        for (a, b) in pairs {
            let d = a.div(b, prec, Round::Down);
            let u = a.div(b, prec, Round::Up);
            lo = Some(match lo {
                None => d,
                Some(l) => min(l, d),
            });
            hi = Some(match hi {
                None => u,
                Some(h) => max(h, u),
            });
        }
        Interval {
            lo: lo.expect("four quotients"),
            hi: hi.expect("four quotients"),
        }
    }

    /// Division by a positive integer.
    pub fn div_u64(&self, d: u64, prec: u64) -> Interval {
        Interval {
            lo: self.lo.div_u64(d, prec, Round::Down),
            hi: self.hi.div_u64(d, prec, Round::Up),
        }
    }

    /// Exact multiplication by 2^k.
    pub fn mul_pow2(&self, k: i64) -> Interval {
        Interval {
            lo: self.lo.mul_pow2(k),
            hi: self.hi.mul_pow2(k),
        }
    }

    /// Widen by `e >= 0` on both sides.
    pub fn widen(&self, e: &Float, prec: u64) -> Interval {
        Interval {
            lo: self.lo.sub(e, prec, Round::Down),
            hi: self.hi.add(e, prec, Round::Up),
        }
    }

    /// Largest magnitude of any point in the interval.
    pub fn mag(&self) -> Float {
        max(self.lo.abs(), self.hi.abs())
    }

    pub fn contains_zero(&self) -> bool {
        // Zero is never stored with the sign bit set.
        (self.lo.neg || self.lo.is_zero()) && !self.hi.neg
    }

    pub fn contains(&self, x: &Float) -> bool {
        self.lo.cmp_value(x) != Ordering::Greater && x.cmp_value(&self.hi) != Ordering::Greater
    }
}
