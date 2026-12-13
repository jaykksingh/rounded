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
| `rounded-ref` | Arbitrary-precision binary floating point with directed rounding, interval arithmetic, rigorous enclosures of ln 2, exp and log, and a Ziv loop that rounds correctly to binary32 or binary64 in all four directions. |
| `rounded` | Correctly rounded binary32 `expf` in all four directions, with a C interface (`include/rounded.h`; static and shared libraries). |
| `rounded-check` | Multi-threaded exhaustive runner over all 2^32 binary32 inputs, in resumable chunks. |
| `rounded-cli` | The `rounded` command: `eval`, `ref`, `ref-batch` and `check`. |

Verified so far:

- `expf` gives the correctly rounded result for all 2^32 binary32 inputs in
  each of the four rounding directions (`rounded check expf --mode all`).
- `expf` matches CORE-MATH's `cr_expf` on all 2^32 inputs in all four
  directions (`tools/check/coremath_compare.c`).
- The reference agrees with mpmath on 200,000 random inputs (exp and log,
  binary32 and binary64, all four directions).
- The C interface, Python `ctypes` and the Rust API give identical results.

## Build and test

```sh
cargo build --release
cargo test --release --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Use

```sh
# One value, any direction (rn, rd, ru, rz)
./target/release/rounded eval expf 1.5 --mode ru

# The reference, for either format
./target/release/rounded ref log 10 --format f64 --mode rd

# Exhaustive check of all 2^32 inputs in all four directions. Progress is
# saved under out/, so an interrupted run resumes where it stopped.
./target/release/rounded check expf --mode all

# Part of the input space (bit patterns), e.g. [1, 2)
./target/release/rounded check expf --range 0x3f800000..0x40000000
```

From C:

```c
#include "rounded.h"
float y = rounded_expf_mode(x, ROUNDED_UPWARD);
```

```sh
cc -O2 -I include prog.c target/release/librounded.a -o prog
```

## Checkers

`tools/check/` holds independent checks:

- `mpmath_reference.py` compares the reference and the library with mpmath.
- `coremath_compare.c` compares `expf` with CORE-MATH's `cr_expf` over any
  range of inputs, in all four directions.
- `c_abi.c` and `abi_check.py` compare the C interface, `ctypes` and the
  Rust API.

The checkers use third-party code that is uploaded separately and never
copied into the library; see [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).

## Documents

- [docs/DESIGN.md](docs/DESIGN.md): how the library and the reference work, and
  the error bound of the fast path.
- [docs/ROADMAP.md](docs/ROADMAP.md): the planned sessions and targets.
- [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md): checkers, licences and the
  offline setup.

## Licence

MIT. See [LICENSE](LICENSE).
