//! Rounding a binary64 value to binary32 in a chosen direction.
//!
//! Rust's `as f32` rounds to nearest. For the directed modes the nearest
//! result is compared with the exact input (the comparison is exact, since
//! every binary32 value is a binary64 value) and moved one step if it lies
//! on the wrong side.

use rounded_ref::Round;

/// Next binary32 value toward +infinity (for finite or -infinity input).
pub fn next_up(x: f32) -> f32 {
    if x.is_nan() || x == f32::INFINITY {
        return x;
    }
    if x == 0.0 {
        return f32::from_bits(1);
    }
    let b = x.to_bits();
    f32::from_bits(if x > 0.0 { b + 1 } else { b - 1 })
}

/// Next binary32 value toward -infinity.
pub fn next_down(x: f32) -> f32 {
    -next_up(-x)
}

/// Round a binary64 value to binary32 in the given direction. Handles
/// subnormal results and overflow the IEEE way.
pub fn round_f64_to_f32(v: f64, mode: Round) -> f32 {
    let r = v as f32;
    if v.is_nan() || f64::from(r) == v {
        return r;
    }
    let rv = f64::from(r);
    match mode {
        Round::Nearest => r,
        Round::Down => {
            if rv > v {
                next_down(r)
            } else {
                r
            }
        }
        Round::Up => {
            if rv < v {
                next_up(r)
            } else {
                r
            }
        }
        Round::Zero => {
            if rv.abs() > v.abs() {
                if v > 0.0 {
                    next_down(r)
                } else {
                    next_up(r)
                }
            } else {
                r
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rounded_ref::{round_to_format, Float, Format};

    #[test]
    fn agrees_with_the_reference_rounding() {
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let specials = [
            f64::from(f32::MAX) * 1.0000001,
            f64::from(f32::MAX) * 1.5,
            -f64::from(f32::MAX) * 1.5,
            2f64.powi(-150),
            2f64.powi(-151),
            -2f64.powi(-151),
            1e-50,
            1.0 + 2f64.powi(-24),
        ];
        let mut inputs: Vec<f64> = specials.to_vec();
        for _ in 0..20000 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            // Doubles with exponents around the binary32 range.
            let e = ((s >> 52) % 320) as i64 - 170;
            let m = 1.0 + (s & ((1 << 52) - 1)) as f64 / 2f64.powi(52);
            let v = m * 2f64.powi(e as i32);
            inputs.push(if s & 1 == 1 { -v } else { v });
        }
        for v in inputs {
            for mode in Round::ALL {
                let want = round_to_format(&Float::from_f64(v), Format::F32, mode) as f32;
                let got = round_f64_to_f32(v, mode);
                assert_eq!(got.to_bits(), want.to_bits(), "v = {v:e}, mode {mode:?}");
            }
        }
    }
}
