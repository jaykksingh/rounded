"""A tiny example: the four rounding directions of logf, log2f, expf and exp2f.

Run after `cargo build --release`:  python3 python/example.py
"""

import rounded

for name, x in [("logf", 10.0), ("log2f", 10.0), ("expf", 1.5), ("exp2f", 0.1)]:
    fn = getattr(rounded, name)
    print(f"{name}({x}):")
    for mode in ("rn", "rd", "ru", "rz"):
        y = fn(x, mode)
        print(f"  {mode}: {y!r:<22} bits {rounded.bits(y):#010x}")
