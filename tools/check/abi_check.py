#!/usr/bin/env python3
"""Check that the C interface and Python ctypes give exactly the Rust API's
results for expf, exp2f, logf and log2f in every rounding direction.

Runs the compiled c_abi program, loads the shared library with ctypes, and
asks `rounded ref-batch lib-<fn>` (the Rust API) for the same inputs.

Usage: python3 tools/check/abi_check.py --c-abi ./c_abi \
           --lib target/release/librounded.dylib --bin target/release/rounded
"""

import argparse
import ctypes
import struct
import subprocess
import sys

FUNCS = ["expf", "exp2f", "logf", "log2f"]
MODES = {"rn": 0, "rd": 1, "ru": 2, "rz": 3}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--c-abi", required=True)
    ap.add_argument("--lib", required=True)
    ap.add_argument("--bin", required=True)
    a = ap.parse_args()
    c_lines = subprocess.run([a.c_abi], capture_output=True, text=True, check=True).stdout.split("\n")
    rows = [l.split() for l in c_lines if l.strip()]
    lib = ctypes.CDLL(a.lib)
    for name in FUNCS:
        fn = getattr(lib, f"rounded_{name}_mode")
        fn.argtypes = [ctypes.c_float, ctypes.c_int]
        fn.restype = ctypes.c_float
    batch = "".join(f"lib-{f} f32 {m} {x}\n" for f, x, m, _ in rows)
    rust = subprocess.run([a.bin, "ref-batch"], input=batch, capture_output=True, text=True, check=True).stdout.split()
    bad = 0
    for (f, x, m, c_res), r_res in zip(rows, rust):
        xf = struct.unpack("<f", struct.pack("<I", int(x, 16)))[0]
        py = struct.unpack("<I", struct.pack("<f", getattr(lib, f"rounded_{f}_mode")(xf, MODES[m])))[0]
        nan = lambda b: (b & 0x7FFFFFFF) > 0x7F800000
        c, r = int(c_res, 16), int(r_res, 16)
        if not (c == r == py or (nan(c) and nan(r) and nan(py))):
            bad += 1
            if bad <= 10:
                print(f"differ {f} x={x} {m}: C {c:#010x} Rust {r:#010x} ctypes {py:#010x}")
    print(f"{len(rows)} results compared across C, Rust and ctypes: {bad} differ")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
