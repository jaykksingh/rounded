# Rounded

A math library, written from scratch in Rust, in which every function is
correctly rounded: for every input, the result is the floating-point number
closest to the true mathematical value (or the next one down, up or toward
zero, in the directed rounding modes).

Most math libraries do not promise this. Their `exp`, `log` or `sin` are
off by one unit in the last place for some inputs, and which inputs differ
between systems. The same program can then give different answers on
different machines.

Correct rounding is hard because of the *table maker's dilemma*: for some
inputs the true value lies so close to a rounding boundary that far more
than double precision is needed to know which way to round. Rounded uses a
fast path with a proved error bound, a test that says when that bound is not
enough, and an arbitrary-precision fallback for those rare inputs.

## Status

| Crate | What it does now |
| --- | --- |
| `rounded-ref` | Arbitrary-precision binary floating point with directed rounding, interval arithmetic, rigorous enclosures of ln 2, exp, exp2, log and log2, and a Ziv loop that rounds correctly to binary32 or binary64 in all four directions. |
| `rounded` | Correctly rounded binary32 `expf`, `exp2f`, `logf` and `log2f` in all four directions, each with a proved-bound fast path, a rounding test and the reference as fallback. C interface (`include/rounded.h`; static and shared libraries). |
| `rounded-check` | Multi-threaded exhaustive runner over all 2^32 binary32 inputs, in resumable chunks. |
| `rounded-cli` | The `rounded` command: `eval`, `compare`, `ref`, `ref-batch` and `check`. |
| `python/` | `rounded.py`: ctypes bindings to the shared library, with an example and tests. |

Measured results (Apple silicon, 18 threads; each exhaustive run is about
3 to 5 seconds per function and direction):

| Function | Exhaustive check, 2^32 inputs, `rn` `rd` `ru` `rz` | Inputs the fast path hands to the reference (rn / rd / ru / rz) | CORE-MATH |
| --- | --- | --- | --- |
| `expf` | 0 wrong in each direction | 91 / 125 / 141 / 125 | `cr_expf`: 0 differ, 4 x 2^32 |
| `exp2f` | 0 wrong in each direction | 136 / 341 / 341 / 341 | source not in `third_party/`; not compared |
| `logf` | 0 wrong in each direction | 350 / 394 / 390 / 390 | `cr_logf`: 0 differ, 4 x 2^32 |
| `log2f` | 0 wrong in each direction | 530 / 795 / 800 / 797 | source not in `third_party/`; not compared |

Other checks:

- The reference agrees with mpmath 1.4.1 on 480,000 random inputs (exp, exp2,
  log and log2; binary32 and binary64; all four directions; 10,000 per case),
  and so do the library's four functions (`lib-*`) on the binary32 cases.
- The C interface, Python `ctypes` and the Rust API give identical results:
  1,048,832 results (4 functions x 4 directions), 0 differ.
- 42 Rust tests and 4 Python tests, all fast; the exhaustive runs are
  separate commands.

What comes next is in [docs/ROADMAP.md](docs/ROADMAP.md).

## Try it in five minutes

```sh
cargo build --release          # about 10 s; no dependencies beyond Rust

# 1. One value, any direction (rn, rd, ru, rz)
./target/release/rounded eval logf 10 --mode ru
#   logf(1e1) = 2.3025851e0  [0x40135d8e, ru]

# 2. How often does the system libm differ from the correctly rounded result?
./target/release/rounded compare expf
#   expf: 1000000 inputs (values uniform in [-103, 88]), seed 1, 0.00 s
#     system libm differs from the correctly rounded result on 5758 inputs (0.5758%), largest difference 1 ulp
./target/release/rounded compare logf --samples 10000000
#     system libm differs from the correctly rounded result on 64 inputs (0.0006%), largest difference 1 ulp

# 3. The core claim: every one of the 2^32 inputs, all four directions
./target/release/rounded check logf --mode all
#   logf rn: 4294967296 inputs checked in 4.39 s on 18 threads, 0 wrong, 350 decided by the reference
#   ... (rd, ru, rz the same: 0 wrong)

# 4. From Python
python3 python/example.py
```

The `compare` numbers are for the C library of the machine it runs on (the
output above is from macOS on Apple silicon); on another system they differ.
`compare` draws inputs from a fixed seed, so a run can be repeated; use
`--samples N`, `--seed S` and `--threads N` to change it. For `expf` and
`exp2f` the inputs are uniform over the range where the result is neither
overflow nor underflow; for `logf` and `log2f`, uniform over all positive
finite bit patterns.

`check` saves progress under `out/`, so an interrupted run resumes where it
stopped. Part of the input space (bit patterns), for example [1, 2):

```sh
./target/release/rounded check expf --range 0x3f800000..0x40000000
./target/release/rounded ref log2 10 --format f32 --mode rd   # the reference
```

## Build and test

```sh
cargo build --release
cargo test --release --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
python3 -m unittest discover python      # after cargo build --release
```

## From C and Python

```c
#include "rounded.h"
float y = rounded_logf_mode(x, ROUNDED_UPWARD);
```

```sh
cc -O2 -I include prog.c target/release/librounded.a -o prog
```

The functions are `rounded_expf`, `rounded_exp2f`, `rounded_logf` and
`rounded_log2f`, each with a `_mode` variant taking the direction.

```python
import rounded                      # python/rounded.py; needs the shared library
rounded.logf(10.0, "ru")            # 2.3025851249694824
```

`python/rounded.py` finds `target/release/librounded.{so,dylib}`, or the path
in the `ROUNDED_LIB` environment variable.

## Checkers

`tools/check/` holds independent checks:

- `mpmath_reference.py` compares the reference and the library with mpmath
  (`pip install --no-index third_party/mpmath/mpmath-*.whl` first).
- `coremath_compare.c` compares `expf` or `logf` (`-DFN=...`) with CORE-MATH's
  `cr_expf` or `cr_logf` over any range of inputs, in all four directions.
- `c_abi.c` and `abi_check.py` compare the C interface, `ctypes` and the
  Rust API for all four functions.

The checkers use third-party code that is uploaded separately and never
copied into the library; see [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).

## Documents

- [docs/DESIGN.md](docs/DESIGN.md): how the library and the reference work, and
  the error bound of the fast path.
- [docs/ROADMAP.md](docs/ROADMAP.md): what exists now and the next phase.
- [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md): checkers, licences and the
  offline setup.

## Licence

MIT. See [LICENSE](LICENSE).
