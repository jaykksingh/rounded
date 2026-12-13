//! expf against the reference: special values, boundaries and a spread of
//! inputs in every rounding direction.

use rounded::{expf, expf_mode, Round};
use rounded_ref::Format;

fn reference(x: f32, mode: Round) -> f32 {
    rounded_ref::exp(f64::from(x), Format::F32, mode) as f32
}

fn same(a: f32, b: f32) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

#[test]
fn special_values() {
    assert!(expf(f32::NAN).is_nan());
    assert_eq!(expf(f32::INFINITY), f32::INFINITY);
    assert_eq!(expf(f32::NEG_INFINITY).to_bits(), 0);
    for mode in Round::ALL {
        // Exact results do not depend on the direction.
        assert_eq!(expf_mode(f32::INFINITY, mode), f32::INFINITY);
        assert_eq!(expf_mode(0.0, mode), 1.0);
        assert_eq!(expf_mode(-0.0, mode), 1.0);
        assert_eq!(expf_mode(f32::NEG_INFINITY, mode).to_bits(), 0);
    }
    assert_eq!(expf(1.0), std::f32::consts::E);
}

#[test]
fn shortcut_thresholds_hold() {
    // The library returns overflow above 89 and underflow below -104
    // without computing; the reference confirms both thresholds.
    assert_eq!(reference(89.0, Round::Down), f32::MAX);
    assert_eq!(reference(89.0, Round::Up), f32::INFINITY);
    let min = f32::from_bits(1);
    assert_eq!(reference(-104.0, Round::Nearest), 0.0);
    assert_eq!(reference(-104.0, Round::Up), min);
    for mode in Round::ALL {
        for x in [89.0f32, 89.000_01, 100.0, 1e30, -104.0, -104.000_01, -1e30] {
            assert!(same(expf_mode(x, mode), reference(x, mode)), "x = {x}");
        }
    }
}

#[test]
fn overflow_and_subnormal_boundaries() {
    let around = |c: f32| {
        let b = c.to_bits();
        (b - 64..b + 64).map(f32::from_bits).collect::<Vec<_>>()
    };
    // ln(f32::MAX) = 88.7228..., ln(2^-126) = -87.336..., ln(2^-149) = -103.28...
    let mut xs = around(88.722_84);
    xs.extend(around(-87.336_55));
    xs.extend(around(-103.278_93));
    xs.extend(around(-103.972_08));
    for mode in Round::ALL {
        for &x in &xs {
            assert!(
                same(expf_mode(x, mode), reference(x, mode)),
                "x = {x:e} ({:#x}), mode {mode:?}",
                x.to_bits()
            );
        }
    }
}

#[test]
fn tiny_arguments() {
    let one_up = f32::from_bits(0x3f80_0001);
    let one_down = f32::from_bits(0x3f7f_ffff);
    for x in [f32::from_bits(1), 1e-20, 9.3e-10] {
        assert_eq!(expf_mode(x, Round::Up), one_up);
        assert_eq!(expf_mode(x, Round::Nearest), 1.0);
        assert_eq!(expf_mode(-x, Round::Down), one_down);
        assert_eq!(expf_mode(-x, Round::Zero), one_down);
        assert_eq!(expf_mode(-x, Round::Up), 1.0);
    }
    // Just above the tiny cut-off, and around the half-way points near 1.
    let around = |c: f32| {
        let b = c.to_bits();
        (b - 300..b + 300).map(f32::from_bits).collect::<Vec<_>>()
    };
    let mut xs = around(9.313_226e-10);
    xs.extend(around(5.960_464_5e-8)); // 2^-24
    xs.extend(around(-2.980_232_2e-8)); // -2^-25
    for mode in Round::ALL {
        for &x in &xs {
            assert!(same(expf_mode(x, mode), reference(x, mode)), "x = {x:e}");
        }
    }
}

#[test]
fn random_inputs_in_every_direction() {
    let mut s = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..3000 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let x = f32::from_bits((s >> 32) as u32);
        for mode in Round::ALL {
            assert!(
                same(expf_mode(x, mode), reference(x, mode)),
                "x = {x:e} ({:#x}), mode {mode:?}",
                x.to_bits()
            );
        }
    }
}

#[test]
fn hard_cases_from_the_exhaustive_run() {
    // Inputs whose exp lies so close to a rounding boundary that a 2^-47
    // estimate cannot decide them. Found by `rounded check expf`; each
    // expected value was confirmed independently with mpmath.
    let cases: [(Round, u32, u32); 9] = [
        (Round::Nearest, 0x3f5b_c24c, 0x4017_016b),
        (Round::Nearest, 0x3fa1_d683, 0x4062_9cd4),
        (Round::Nearest, 0x4031_5b33, 0x417f_a47d),
        (Round::Nearest, 0x40a4_70e2, 0x432a_81f0),
        (Round::Nearest, 0x343f_ffff, 0x3f80_0002),
        (Round::Up, 0x3ffe_02ee, 0x40e8_ce07),
        (Round::Up, 0x4071_a3d1, 0x422e_7fb2),
        (Round::Down, 0xbf46_77b7, 0x3eeb_d16a),
        (Round::Down, 0xbfbd_612e, 0x3e69_3604),
    ];
    for (mode, x, want) in cases {
        let got = expf_mode(f32::from_bits(x), mode).to_bits();
        assert_eq!(got, want, "x = {x:#010x}, mode {mode:?}");
    }
}

#[test]
fn uniform_inputs_in_range() {
    let mut s = 0x9e37_79b9u32;
    for _ in 0..4000 {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        let x = -104.0 + 193.0 * (s >> 8) as f32 / (1u32 << 24) as f32;
        for mode in Round::ALL {
            assert!(same(expf_mode(x, mode), reference(x, mode)), "x = {x:e}");
        }
    }
}
