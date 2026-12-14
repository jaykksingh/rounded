#!/usr/bin/env python3
"""Compare the Rust reference (and the library's expf) with mpmath.

For each function, format and rounding direction, random inputs are sent to
`rounded ref-batch`. mpmath computes the same correctly rounded result
independently: it evaluates at a working precision, assumes an error below
2^-(prec-10) relative, rounds both ends of that interval to the target
format, and doubles the precision until the two agree (a Ziv loop, the same
idea as the reference but entirely separate code).

mpmath is used only as a checker. On the offline desktop it is installed
from the uploaded wheel:  pip install --no-index third_party/mpmath/mpmath-*.whl

Usage:
  python3 tools/check/mpmath_reference.py [--n 10000] [--seed 1]
      [--bin target/release/rounded]
      [--funcs exp,log,exp2,log2,lib-expf,lib-logf,lib-exp2f,lib-log2f]
Exit status 1 if any result differs.
"""

import argparse
import math
import random
import struct
import subprocess
import sys

import mpmath
from mpmath import mp

FORMATS = {
    # precision, emin, emax
    "f32": (24, -126, 127),
    "f64": (53, -1022, 1023),
}
MODES = ["rn", "rd", "ru", "rz"]


def bits_to_float(fmt, b):
    if fmt == "f32":
        return struct.unpack("<f", struct.pack("<I", b))[0]
    return struct.unpack("<d", struct.pack("<Q", b))[0]


def float_to_bits(fmt, v):
    if fmt == "f32":
        return struct.unpack("<I", struct.pack("<f", v))[0]
    return struct.unpack("<Q", struct.pack("<d", v))[0]


def overflow_value(fmt, neg, mode):
    p, _, emax = FORMATS[fmt]
    to_inf = {"rn": True, "rz": False, "rd": neg, "ru": not neg}[mode]
    mag = math.inf if to_inf else math.ldexp((1 << p) - 1, emax - p + 1)
    return -mag if neg else mag


def round_exact(neg, man, exp, fmt, mode):
    """Round (-1)^neg * man * 2^exp (man > 0, exact) to the format."""
    p, emin, emax = FORMATS[fmt]
    e = exp + man.bit_length() - 1
    lsb = max(e - p + 1, emin - p + 1)
    if exp >= lsb:
        q = man << (exp - lsb)
    else:
        d = lsb - exp
        q = man >> d
        half = (man >> (d - 1)) & 1
        lower = (man & ((1 << (d - 1)) - 1)) != 0
        inexact = half or lower
        if mode == "rn":
            away = half and (lower or (q & 1))
        elif mode == "rz":
            away = False
        elif mode == "rd":
            away = neg and inexact
        else:
            away = (not neg) and inexact
        if away:
            q += 1
    if q == 0:
        return -0.0 if neg else 0.0
    if lsb + q.bit_length() - 1 > emax:
        return overflow_value(fmt, neg, mode)
    v = math.ldexp(q, lsb)
    return -v if neg else v


def mpf_parts(v):
    """Exact (neg, man, exp) of a nonzero finite mpf."""
    sign, man, exp, _ = v._mpf_
    return bool(sign), int(man), int(exp)


def base_func(func):
    """exp, exp2, log or log2, for a reference or library function name."""
    if func.startswith("lib-"):
        return func[4:-1]
    return func


def correctly_rounded(func, x, fmt, mode):
    """Correctly rounded func(x) using mpmath with a Ziv loop."""
    prec = 128
    while True:
        mp.prec = prec
        xv = mpmath.mpf(x)
        v = {"exp": mpmath.exp, "exp2": lambda t: mpmath.power(2, t), "log": mpmath.log, "log2": lambda t: mpmath.log(t, 2)}[func](xv)
        neg, man, exp = mpf_parts(v)
        # Interval v * (1 +- 2^-(prec-10)), endpoints exact.
        slack_exp = exp + man.bit_length() - (prec - 10)
        if slack_exp < exp:
            man <<= exp - slack_exp
            exp = slack_exp
        slack = 1 << (slack_exp - exp)
        a = round_exact(neg, man - slack, exp, fmt, mode)
        b = round_exact(neg, man + slack, exp, fmt, mode)
        if float_to_bits(fmt, a) == float_to_bits(fmt, b):
            return a
        prec *= 2
        if prec > 1 << 16:
            raise RuntimeError(f"no convergence for {func}({x!r})")


def special(func, x, fmt, mode):
    """Results the Ziv loop cannot or need not compute; None otherwise."""
    if math.isnan(x):
        return math.nan
    base = base_func(func)
    if base in ("exp", "exp2"):
        if x == math.inf:
            return math.inf
        if x == -math.inf:
            return 0.0
        if x == 0:
            return 1.0
        if base == "exp2" and x == int(x):
            return round_exact(False, 1, int(x), fmt, mode)
        return None
    if x < 0:
        return math.nan
    if x == 0:
        return -math.inf
    if x == math.inf:
        return math.inf
    if x == 1:
        return 0.0
    if base == "log2":
        m, e = math.frexp(x)
        if m == 0.5:
            return float(e - 1)
    return None


def random_input(rng, func, fmt):
    p, emin, emax = FORMATS[fmt]
    base = base_func(func)
    if base in ("exp", "exp2"):
        if base == "exp":
            lo, hi = (-104.0, 89.0) if fmt == "f32" else (-746.0, 710.0)
        else:
            lo, hi = (-150.0, 128.0) if fmt == "f32" else (-1075.0, 1024.0)
        r = rng.random()
        if r < 0.7:
            x = rng.uniform(lo, hi)
        elif r < 0.9:
            x = rng.uniform(-1, 1) * 2.0 ** rng.randint(-40, 0)
        else:
            x = rng.uniform(-1, 1) * 2.0 ** rng.randint(-150, -40)
        return bits_to_float(fmt, float_to_bits(fmt, x))
    # log: positive values spread over all exponents, plus values near 1.
    if rng.random() < 0.8:
        top = 0x7F7FFFFF if fmt == "f32" else 0x7FEFFFFFFFFFFFFF
        return bits_to_float(fmt, rng.randint(1, top))
    return bits_to_float(fmt, float_to_bits(fmt, 1.0 + rng.uniform(-0.01, 0.01)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=10000, help="inputs per function, format and mode")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--bin", default="target/release/rounded")
    ap.add_argument("--funcs", default="exp,log,exp2,log2,lib-expf,lib-logf,lib-exp2f,lib-log2f")
    args = ap.parse_args()
    rng = random.Random(args.seed)
    jobs = []
    for func in args.funcs.split(","):
        fmts = ["f32"] if func.startswith("lib-") else ["f32", "f64"]
        for fmt in fmts:
            for mode in MODES:
                for _ in range(args.n):
                    jobs.append((func, fmt, mode, random_input(rng, func, fmt)))
    lines = []
    for func, fmt, mode, x in jobs:
        width = 10 if fmt == "f32" else 18
        lines.append(f"{func} {fmt} {mode} {float_to_bits(fmt, x):#0{width}x}")
    out = subprocess.run(
        [args.bin, "ref-batch"], input="\n".join(lines) + "\n", capture_output=True, text=True, check=True
    ).stdout.split()
    if len(out) != len(jobs):
        sys.exit(f"expected {len(jobs)} results, got {len(out)}")
    stats = {}
    bad = 0
    for (func, fmt, mode, x), got_hex in zip(jobs, out):
        want = special(func, x, fmt, mode)
        if want is None:
            want = correctly_rounded(base_func(func), x, fmt, mode)
        got = int(got_hex, 16)
        key = (func, fmt, mode)
        total, wrong = stats.get(key, (0, 0))
        ok = (math.isnan(want) and math.isnan(bits_to_float(fmt, got))) or got == float_to_bits(fmt, want)
        if not ok:
            wrong += 1
            bad += 1
            if bad <= 20:
                print(f"MISMATCH {func} {fmt} {mode} x={x!r}: rust {got_hex}, mpmath {float_to_bits(fmt, want):#x}")
        stats[key] = (total + 1, wrong)
    print(f"mpmath {mpmath.__version__}")
    for (func, fmt, mode), (total, wrong) in sorted(stats.items()):
        print(f"{func:9} {fmt} {mode}: {total} inputs, {wrong} differ")
    print(f"total: {len(jobs)} inputs, {bad} differ")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
