//! exp2f, logf and log2f against the reference: special values, exact
//! cases, boundaries, hard cases found by the exhaustive runs (each
//! confirmed with mpmath) and a spread of inputs in every direction.

use rounded::{exp2f_mode, log2f_mode, logf_mode, Round};
use rounded_ref::Format;

type Lib = fn(f32, Round) -> f32;
type Reference = fn(f64, Format, Round) -> f64;

const FUNCS: [(&str, Lib, Reference); 3] = [
    ("exp2f", exp2f_mode, rounded_ref::exp2),
    ("logf", logf_mode, rounded_ref::log),
    ("log2f", log2f_mode, rounded_ref::log2),
];

fn same(a: f32, b: f32) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

fn check(name: &str, lib: Lib, reference: Reference, x: f32, mode: Round) {
    let want = reference(f64::from(x), Format::F32, mode) as f32;
    let got = lib(x, mode);
    assert!(
        same(got, want),
        "{name}({x:e}) [{:#010x}] in {mode:?}: got {:#010x}, want {:#010x}",
        x.to_bits(),
        got.to_bits(),
        want.to_bits()
    );
}

#[test]
fn special_values() {
    for mode in Round::ALL {
        assert!(logf_mode(f32::NAN, mode).is_nan());
        assert!(log2f_mode(-1.0, mode).is_nan());
        assert!(logf_mode(f32::NEG_INFINITY, mode).is_nan());
        assert_eq!(logf_mode(0.0, mode), f32::NEG_INFINITY);
        assert_eq!(log2f_mode(-0.0, mode), f32::NEG_INFINITY);
        assert_eq!(logf_mode(f32::INFINITY, mode), f32::INFINITY);
        assert_eq!(logf_mode(1.0, mode).to_bits(), 0);
        assert_eq!(log2f_mode(1.0, mode).to_bits(), 0);
        assert!(exp2f_mode(f32::NAN, mode).is_nan());
        assert_eq!(exp2f_mode(f32::INFINITY, mode), f32::INFINITY);
        assert_eq!(exp2f_mode(f32::NEG_INFINITY, mode).to_bits(), 0);
        assert_eq!(exp2f_mode(0.0, mode), 1.0);
        assert_eq!(exp2f_mode(-0.0, mode), 1.0);
    }
}

#[test]
fn exact_results() {
    for mode in Round::ALL {
        for e in -149..=127 {
            let p = 2f64.powi(e) as f32;
            assert_eq!(exp2f_mode(e as f32, mode), p, "2^{e}");
            assert_eq!(log2f_mode(p, mode), e as f32, "log2 of 2^{e}");
        }
    }
}

#[test]
fn overflow_and_underflow_boundaries() {
    let min = f32::from_bits(1);
    assert_eq!(exp2f_mode(128.0, Round::Nearest), f32::INFINITY);
    assert_eq!(exp2f_mode(128.0, Round::Down), f32::MAX);
    assert_eq!(exp2f_mode(-150.0, Round::Nearest), 0.0);
    assert_eq!(exp2f_mode(-150.0, Round::Up), min);
    assert_eq!(exp2f_mode(-149.5, Round::Nearest), min);
    assert_eq!(exp2f_mode(-1000.0, Round::Up), min);
    assert_eq!(exp2f_mode(-1000.0, Round::Down), 0.0);
    let (name, lib, reference) = FUNCS[0];
    for mode in Round::ALL {
        for centre in [128.0f32, -126.0, -149.0, -150.0] {
            let b = centre.to_bits();
            for bits in b - 40..b + 40 {
                check(name, lib, reference, f32::from_bits(bits), mode);
            }
        }
    }
}

#[test]
fn tiny_arguments() {
    let one_up = f32::from_bits(0x3f80_0001);
    let one_down = f32::from_bits(0x3f7f_ffff);
    for x in [f32::from_bits(1), 1e-20, 9.3e-10] {
        assert_eq!(exp2f_mode(x, Round::Up), one_up);
        assert_eq!(exp2f_mode(x, Round::Nearest), 1.0);
        assert_eq!(exp2f_mode(-x, Round::Down), one_down);
        assert_eq!(exp2f_mode(-x, Round::Up), 1.0);
    }
    // Near 1: the logarithm is tiny and must keep full relative accuracy.
    let (name, lib, reference) = FUNCS[1];
    for mode in Round::ALL {
        for d in 1..40u32 {
            for b in [0x3f80_0000 + d, 0x3f80_0000 - d] {
                check(name, lib, reference, f32::from_bits(b), mode);
                check(
                    "log2f",
                    log2f_mode,
                    rounded_ref::log2,
                    f32::from_bits(b),
                    mode,
                );
            }
        }
        // Subnormal and largest inputs.
        for b in [1, 2, 3, 0x7f_ffff, 0x80_0000, 0x7f7f_ffff, 0x7f7f_fffe] {
            for (name, lib, reference) in FUNCS[1..].iter().copied() {
                check(name, lib, reference, f32::from_bits(b), mode);
            }
        }
    }
}

#[test]
fn hard_cases_from_the_exhaustive_runs() {
    // Inputs whose result lies so close to a rounding boundary that the
    // fast path's estimate cannot decide them. Found by `rounded check`;
    // each expected value was confirmed independently with mpmath.
    let cases: [(&str, &str, u32, u32); 24] = [
        ("logf", "rn", 0x715f457e, 0x428a5b19),
        ("logf", "rn", 0x2d6e1bda, 0xc1c834bb),
        ("logf", "rd", 0x7978204a, 0x42a0bf67),
        ("logf", "rd", 0x3cd8e10e, 0xc0686bb2),
        ("logf", "ru", 0x716b8801, 0x428a7678),
        ("logf", "ru", 0x7a95fbf7, 0x42a3e655),
        ("logf", "rz", 0x6c6207a1, 0x427908f2),
        ("logf", "rz", 0x5c0630d7, 0x421e39fa),
        ("log2f", "rn", 0x04974467, 0xc2eb84a1),
        ("log2f", "rn", 0x76914a90, 0x42dc5d98),
        ("log2f", "rd", 0x7f56e57b, 0x42ff7eb8),
        ("log2f", "rd", 0x29c31c85, 0xc22d9141),
        ("log2f", "ru", 0x5fc31c85, 0x42813760),
        ("log2f", "ru", 0x06431c85, 0xc2e4c8a0),
        ("log2f", "rz", 0x20114a90, 0xc27b44cf),
        ("log2f", "rz", 0x15c31c85, 0xc2a6c8a0),
        ("exp2f", "rn", 0xb466d4cb, 0x3f7ffffe),
        ("exp2f", "rn", 0xbcaf4d02, 0x3f7c3b19),
        ("exp2f", "rd", 0x35e6d4c1, 0x3f80000a),
        ("exp2f", "rd", 0xbd22d824, 0x3f790aa8),
        ("exp2f", "ru", 0xb5e6d4d3, 0x3f7fffec),
        ("exp2f", "ru", 0x37ccdc68, 0x3f80008f),
        ("exp2f", "rz", 0x3ea7097a, 0x3fa07ab9),
        ("exp2f", "rz", 0x3bd8ac63, 0x3f809688),
    ];
    for (name, mode, x, want) in cases {
        let mode = Round::parse(mode).unwrap();
        let lib = FUNCS.iter().find(|f| f.0 == name).unwrap().1;
        let got = lib(f32::from_bits(x), mode).to_bits();
        assert_eq!(got, want, "{name}({x:#010x}) in {mode:?}");
    }
}

#[test]
fn random_inputs_in_every_direction() {
    let mut s = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..1500 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let bits = (s >> 32) as u32;
        let x = f32::from_bits(bits);
        // exp2f inputs are also drawn uniformly over its non-trivial range.
        let u = -150.0 + 278.0 * ((s >> 8) & 0xff_ffff) as f32 / (1u32 << 24) as f32;
        for mode in Round::ALL {
            for (name, lib, reference) in FUNCS {
                check(name, lib, reference, x, mode);
            }
            check("exp2f", exp2f_mode, rounded_ref::exp2, u, mode);
        }
    }
}
