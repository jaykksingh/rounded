# Third-party checkers

Rounded is written from scratch. Third-party code is used **only to check
it**. Nothing from these projects is copied into the library, the reference
or the tools. Both checkers are uploaded with the code in a `third_party/`
folder, which git ignores; `rounded-third-party.zip` holds exactly that
folder.

| Checker | Licence | Used for | Where |
| --- | --- | --- | --- |
| CORE-MATH | MIT (its `LICENSE` file is kept) | Correctly rounded reference implementations and hard-case files | `third_party/core-math/` |
| mpmath 1.4.1 | BSD-3-Clause (licence inside the wheel) | Independent arbitrary-precision results | `third_party/mpmath/mpmath-1.4.1-py3-none-any.whl` |
| glibc libm | already on the desktop | Speed and error-count comparisons only | system |

MPFR (LGPL) is deliberately not used. CORE-MATH's own test drivers
(`*_mpfr.c`) link MPFR; they are kept as part of the upload but are never
built here. Rounded's comparisons use only the CORE-MATH function sources.

## CORE-MATH

Source: <https://gitlab.inria.fr/core-math/core-math>, commit 6dbc24a4 (2026-12-11), recorded in
`third_party/core-math/COMMIT`.

The upload holds the repository's `LICENSE` and `README.md` and these
directories, complete:

| Directory | Function source | Hard-case file |
| --- | --- | --- |
| `src/binary32/exp` | `expf.c` | none |
| `src/binary32/log` | `logf.c` | none |
| `src/binary32/exp2` | `exp2f.c` | none |
| `src/binary32/log2` | `log2f.c` | none |
| `src/binary32/exp10` | `exp10f.c` | none |
| `src/binary32/log10` | `log10f.c` | none |
| `src/binary32/sin` | `sinf.c` | none |
| `src/binary32/cos` | `cosf.c` | none |
| `src/binary32/pow` | `powf.c` | `powf.wc` (460,544 inputs) |
| `src/binary32/atan2` | `atan2f.c` | `atan2f.wc` (4,781 inputs) |
| `src/binary32/hypot` | `hypotf.c` | `hypotf.wc` (7,244 inputs) |
| `src/binary64/exp` | `exp.c` | `exp.wc` (1,129,433 inputs) |
| `src/binary64/log` | `log.c` | `log.wc` (134,960 inputs) |
| `src/binary64/sin` | `sin.c` | `sin.wc` (1,975,927 inputs) |
| `src/binary64/cos` | `cos.c` | `cos.wc` (1,107,744 inputs) |

What this confirms, as the reviewers asked:

- **binary64**: CORE-MATH ships worst-case files (`*.wc`) for exp, log, sin
  and cos. Each line is one input as a C99 hexadecimal float (for example
  `0x1.62e42fefa39efp+9`); lines starting with `#` are comments. CORE-MATH's
  `check.sh --worst` runs them in each rounding mode.
- **binary32 one-argument functions**: there are no `.wc` files. CORE-MATH
  checks these exhaustively, as Rounded does, so the comparison is
  `tools/check/coremath_compare.c` over all 2^32 inputs.
- **binary32 two-argument functions** (pow, atan2, hypot): `.wc` files exist,
  one input pair per line. The files are uploaded; no
  binary32 two-argument function exists in Rounded yet.

Building the comparison (shown for binary32 exp and log, which are compared
so far; the `exp2f`, `log2f`, `exp10f` and `log10f` sources are now in the
upload, and their comparison is the next phase):

```sh
cargo build --release
cc -O2 -I include -DFN=expf tools/check/coremath_compare.c \
   third_party/core-math/src/binary32/exp/expf.c \
   target/release/librounded.a -lpthread -lm -o coremath_compare
cc -O2 -I include -DFN=logf tools/check/coremath_compare.c \
   third_party/core-math/src/binary32/log/logf.c \
   target/release/librounded.a -lpthread -lm -o coremath_compare_logf
./coremath_compare            # all 2^32 inputs, four directions
./coremath_compare 3f800000 40000000 4   # a range, 4 threads
```

CORE-MATH follows the current floating-point rounding mode, so the driver
sets each mode with `fesetround` around the CORE-MATH calls and resets to
nearest before calling Rounded.

## mpmath

Install offline on the desktop and confirm:

```sh
python3 -m pip install --no-index third_party/mpmath/mpmath-1.4.1-py3-none-any.whl
python3 -c "import mpmath; print(mpmath.__version__)"
python3 tools/check/mpmath_reference.py --n 10000
```

mpmath is pure Python with no required dependencies. If it cannot be
installed, the reference is the main oracle and CORE-MATH is the second,
independent check.
