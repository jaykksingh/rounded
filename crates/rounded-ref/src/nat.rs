//! Arbitrary-size natural numbers stored as little-endian 64-bit limbs.
//!
//! Only what the reference arithmetic needs is here: shifts, addition,
//! subtraction, schoolbook multiplication and division. The representation
//! is kept normalized (no zero limb at the top), so equality of values is
//! equality of limb vectors.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Nat {
    limbs: Vec<u64>,
}

impl Nat {
    pub fn zero() -> Nat {
        Nat { limbs: Vec::new() }
    }

    pub fn from_u64(v: u64) -> Nat {
        let mut n = Nat { limbs: vec![v] };
        n.normalize();
        n
    }

    pub fn from_u128(v: u128) -> Nat {
        let mut n = Nat {
            limbs: vec![v as u64, (v >> 64) as u64],
        };
        n.normalize();
        n
    }

    /// 2^k.
    pub fn pow2(k: u64) -> Nat {
        Nat::from_u64(1).shl(k)
    }

    fn normalize(&mut self) {
        while let Some(&0) = self.limbs.last() {
            self.limbs.pop();
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn is_odd(&self) -> bool {
        self.limbs.first().is_some_and(|l| l & 1 == 1)
    }

    /// Number of significant bits; 0 for zero.
    pub fn bits(&self) -> u64 {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() as u64) * 64 - u64::from(top.leading_zeros()),
        }
    }

    /// Value of bit `i` (bit 0 is the least significant).
    pub fn bit(&self, i: u64) -> bool {
        let limb = (i / 64) as usize;
        limb < self.limbs.len() && (self.limbs[limb] >> (i % 64)) & 1 == 1
    }

    /// True if any of the bits `0..n` is set.
    pub fn low_bits_nonzero(&self, n: u64) -> bool {
        let full = (n / 64) as usize;
        for (i, &l) in self.limbs.iter().enumerate() {
            if i < full {
                if l != 0 {
                    return true;
                }
            } else {
                let rem = n % 64;
                return i == full && rem > 0 && l & ((1u64 << rem) - 1) != 0;
            }
        }
        false
    }

    /// Number of trailing zero bits; 0 for zero.
    pub fn trailing_zeros(&self) -> u64 {
        for (i, &l) in self.limbs.iter().enumerate() {
            if l != 0 {
                return (i as u64) * 64 + u64::from(l.trailing_zeros());
            }
        }
        0
    }

    /// The value if it fits in 64 bits.
    pub fn to_u64(&self) -> Option<u64> {
        match self.limbs.len() {
            0 => Some(0),
            1 => Some(self.limbs[0]),
            _ => None,
        }
    }

    pub fn shl(&self, k: u64) -> Nat {
        if self.is_zero() {
            return Nat::zero();
        }
        let limbs = (k / 64) as usize;
        let bits = (k % 64) as u32;
        let mut out = vec![0u64; limbs];
        out.reserve(self.limbs.len() + 1);
        if bits == 0 {
            out.extend_from_slice(&self.limbs);
        } else {
            let mut carry = 0u64;
            for &l in &self.limbs {
                out.push((l << bits) | carry);
                carry = l >> (64 - bits);
            }
            out.push(carry);
        }
        let mut n = Nat { limbs: out };
        n.normalize();
        n
    }

    pub fn shr(&self, k: u64) -> Nat {
        let limbs = (k / 64) as usize;
        if limbs >= self.limbs.len() {
            return Nat::zero();
        }
        let bits = (k % 64) as u32;
        let src = &self.limbs[limbs..];
        let mut out = Vec::with_capacity(src.len());
        if bits == 0 {
            out.extend_from_slice(src);
        } else {
            for i in 0..src.len() {
                let hi = if i + 1 < src.len() {
                    src[i + 1] << (64 - bits)
                } else {
                    0
                };
                out.push((src[i] >> bits) | hi);
            }
        }
        let mut n = Nat { limbs: out };
        n.normalize();
        n
    }

    pub fn add(&self, o: &Nat) -> Nat {
        let (a, b) = if self.limbs.len() >= o.limbs.len() {
            (self, o)
        } else {
            (o, self)
        };
        let mut out = Vec::with_capacity(a.limbs.len() + 1);
        let mut carry = 0u64;
        for i in 0..a.limbs.len() {
            let y = if i < b.limbs.len() { b.limbs[i] } else { 0 };
            let (s1, c1) = a.limbs[i].overflowing_add(y);
            let (s2, c2) = s1.overflowing_add(carry);
            out.push(s2);
            carry = u64::from(c1) + u64::from(c2);
        }
        if carry != 0 {
            out.push(carry);
        }
        Nat { limbs: out }
    }

    /// self - o; panics if o > self.
    pub fn sub(&self, o: &Nat) -> Nat {
        assert!(self.cmp(o) != Ordering::Less, "Nat::sub underflow");
        let mut out = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0u64;
        for i in 0..self.limbs.len() {
            let y = if i < o.limbs.len() { o.limbs[i] } else { 0 };
            let (d1, b1) = self.limbs[i].overflowing_sub(y);
            let (d2, b2) = d1.overflowing_sub(borrow);
            out.push(d2);
            borrow = u64::from(b1) + u64::from(b2);
        }
        let mut n = Nat { limbs: out };
        n.normalize();
        n
    }

    pub fn mul(&self, o: &Nat) -> Nat {
        if self.is_zero() || o.is_zero() {
            return Nat::zero();
        }
        let mut out = vec![0u64; self.limbs.len() + o.limbs.len()];
        for (i, &a) in self.limbs.iter().enumerate() {
            let mut carry = 0u128;
            for (j, &b) in o.limbs.iter().enumerate() {
                let t = u128::from(a) * u128::from(b) + u128::from(out[i + j]) + carry;
                out[i + j] = t as u64;
                carry = t >> 64;
            }
            out[i + o.limbs.len()] = carry as u64;
        }
        let mut n = Nat { limbs: out };
        n.normalize();
        n
    }

    /// Quotient and remainder by a nonzero 64-bit divisor.
    pub fn divrem_u64(&self, d: u64) -> (Nat, u64) {
        assert!(d != 0, "division by zero");
        let mut out = vec![0u64; self.limbs.len()];
        let mut rem = 0u128;
        for i in (0..self.limbs.len()).rev() {
            let cur = (rem << 64) | u128::from(self.limbs[i]);
            out[i] = (cur / u128::from(d)) as u64;
            rem = cur % u128::from(d);
        }
        let mut n = Nat { limbs: out };
        n.normalize();
        (n, rem as u64)
    }

    /// Quotient and remainder by a nonzero divisor (binary long division).
    pub fn divrem(&self, d: &Nat) -> (Nat, Nat) {
        assert!(!d.is_zero(), "division by zero");
        if let Some(small) = d.to_u64() {
            let (q, r) = self.divrem_u64(small);
            return (q, Nat::from_u64(r));
        }
        if self.cmp(d) == Ordering::Less {
            return (Nat::zero(), self.clone());
        }
        let n = self.bits();
        let mut q = vec![0u64; n.div_ceil(64) as usize];
        let mut r = Nat::zero();
        for i in (0..n).rev() {
            r = r.shl(1);
            if self.bit(i) {
                if r.limbs.is_empty() {
                    r.limbs.push(1);
                } else {
                    r.limbs[0] |= 1;
                }
            }
            if r.cmp(d) != Ordering::Less {
                r = r.sub(d);
                q[(i / 64) as usize] |= 1u64 << (i % 64);
            }
        }
        let mut qn = Nat { limbs: q };
        qn.normalize();
        (qn, r)
    }
}

impl PartialOrd for Nat {
    fn partial_cmp(&self, o: &Nat) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Nat {
    fn cmp(&self, o: &Nat) -> Ordering {
        if self.limbs.len() != o.limbs.len() {
            return self.limbs.len().cmp(&o.limbs.len());
        }
        for i in (0..self.limbs.len()).rev() {
            match self.limbs[i].cmp(&o.limbs[i]) {
                Ordering::Equal => continue,
                other => return other,
            }
        }
        Ordering::Equal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *state
    }

    fn random_nat(state: &mut u64, limbs: usize) -> Nat {
        let mut n = Nat {
            limbs: (0..limbs).map(|_| lcg(state)).collect(),
        };
        n.normalize();
        n
    }

    #[test]
    fn small_values_match_u128() {
        let a = Nat::from_u128(0xdead_beef_1234_5678_9abc_def0_1111_2222);
        let b = Nat::from_u64(0xffff_ffff_ffff_fff1);
        let (q, r) = a.divrem_u64(0xffff_ffff_ffff_fff1);
        let expected = 0xdead_beef_1234_5678_9abc_def0_1111_2222u128;
        let d = 0xffff_ffff_ffff_fff1u128;
        assert_eq!(q, Nat::from_u128(expected / d));
        assert_eq!(r as u128, expected % d);
        assert_eq!(a.add(&b), Nat::from_u128(expected + d));
        assert_eq!(a.sub(&b), Nat::from_u128(expected - d));
        assert_eq!(a.bits(), 128);
        assert_eq!(Nat::from_u64(8).trailing_zeros(), 3);
        assert_eq!(Nat::zero().bits(), 0);
    }

    #[test]
    fn division_identity_holds_on_random_values() {
        let mut s = 7u64;
        for _ in 0..200 {
            let la = 1 + (lcg(&mut s) % 6) as usize;
            let ld = 1 + (lcg(&mut s) % 4) as usize;
            let a = random_nat(&mut s, la);
            let d = random_nat(&mut s, ld);
            if d.is_zero() {
                continue;
            }
            let (q, r) = a.divrem(&d);
            assert!(r < d);
            assert_eq!(q.mul(&d).add(&r), a);
        }
    }

    #[test]
    fn shifts_round_trip_and_low_bits() {
        let mut s = 99u64;
        for k in [0u64, 1, 13, 63, 64, 65, 127, 200] {
            let a = random_nat(&mut s, 3);
            assert_eq!(a.shl(k).shr(k), a);
            let b = a.shl(k);
            assert!(!b.low_bits_nonzero(k));
            assert_eq!(b.low_bits_nonzero(k + 1), a.bit(0));
        }
    }
}
