# Design

## Goal

Every function returns the correctly rounded result for every input, in
each of the four IEEE 754 rounding directions:

| Name | Direction |
| --- | --- |
| `rn` | to nearest, ties to even |
| `rd` | toward negative infinity |
| `ru` | toward positive infinity |
| `rz` | toward zero |

The direction is an argument (`expf_mode(x, Round::Up)`), never the
floating-point environment's current mode, so results do not depend on
global state. The library's own binary64 arithmetic always runs in
round-to-nearest, which its error bounds assume.

## Shape of a function

Each function has three parts:

1. **Fast path.** Evaluate in binary64 (or double-double later) with a
   *proved* relative error bound `eps`.
2. **Rounding test.** Round both `y (1 - eps)` and `y (1 + eps)` to the
   target format in the requested direction. Rounding is monotone, so if
   both ends give the same number, the true value rounds to it too.
3. **Fallback.** Otherwise, ask the reference, which never fails.

The fast path decides almost every input. For `expf`, the exhaustive run
found that a 2^-47 estimate is undecided for 91 to 141 of the 2^32 inputs,
depending on the direction.

## The reference (`rounded-ref`)

- `nat`: natural numbers on 64-bit limbs (shifts, add, sub, schoolbook
  multiply, division).
- `float`: `(-1)^neg * man * 2^exp` with an arbitrary-size mantissa. Every
  operation is exact and then rounded once, to a given precision, in a given
  direction. Division keeps enough quotient bits plus a sticky remainder bit
  so that rounding is exact.
- `interval`: intervals whose lower ends are always rounded down and upper
  ends up. An interval computed from enclosing intervals encloses the true
  result.
- `func`: enclosures of
  - ln 2 = 2 atanh(1/3), with the series tail bounded by the last term;
  - exp(x): x = k ln 2 + r, then exp(r / 2^12) by Taylor series with a
    bounded tail, squared 12 times, then scaled by 2^k;
  - log(x): x = m 2^e with m in [0.75, 1.5), log m = 2 atanh((m-1)/(m+1)),
    then e ln 2 + log m.
- The Ziv loop rounds both ends of an enclosure and doubles the precision
  until they agree. exp(x) for rational x != 0 and log(x) for rational
  x != 1 are transcendental, so the true value is never exactly a rounding
  boundary and the loop always ends. Exact cases (exp 0, log 1) and the
  regions with closed-form answers are handled before the loop:
  - |x| > 1100 for exp: overflow or underflow in both formats;
  - tiny |x| for exp: 1 + x < exp(x) < 1 + x + x^2, with both bounds exact.
- `format`: rounding an exact value to binary32 or binary64, including
  subnormals and overflow after rounding.

## `expf` and its error bound

Inputs outside [-104, 89] and tiny inputs have closed-form results:

- x > 89: exp(x) > exp(89) > `f32::MAX`, so the result is overflow
  (infinity in `rn` and `ru`, `f32::MAX` in `rd` and `rz`).
- x < -104: 0 < exp(x) < exp(-104) < 2^-150, half the smallest subnormal
  (so the result is 0, or the smallest subnormal in `ru`).
- |x| < 2^-30: exp(x) is strictly between 1 and 1 + 2^-29 (x > 0) or between
  1 - 2^-30 and 1 (x < 0).

These thresholds are confirmed against the reference by the tests and at
the start of every exhaustive run.

The fast path computes exp in binary64:

```text
k  = round(x / ln2)
r1 = x - k * LN2_HI        (exact)
r  = r1 - k * LN2_LO
p  = Taylor polynomial of degree 13 at r, by Horner's rule
y  = p * 2^k               (exact)
```

Error bound (details in `crates/rounded/src/expf.rs`):

| Source | Bound |
| --- | --- |
| Reduction: `LN2_LO` representation, product and subtraction rounding | \|r - (x - k ln2)\| < 2^-54.9 |
| Truncation of the Taylor series at degree 13, \|r\| <= 0.347 | 2^-57.2 |
| Coefficients 1/i! rounded to binary64 | 2^-52.5 |
| Horner rounding, gamma_26 bound | 2^-47.8 |
| **Relative error of y** | **< 2^-47** |

`r1` is exact because `LN2_HI` has 32 significant bits, so `k * LN2_HI` is
exact for |k| <= 151, and x (a multiple of 2^-25 when k != 0) minus it is a
multiple of 2^-32 below 1 in magnitude. The rounding test uses 2^-45, which
also covers the rounding of computing the two ends.

A unit test measures the actual error on 4,000 inputs against a 120-bit
enclosure and asserts it stays below 2^-47. Later sessions replace this
hand proof with the interval-arithmetic bound prover (see the roadmap).

## The exhaustive checker (`rounded-check`)

- The 2^32 bit patterns are split into 65,536 chunks of 65,536 inputs.
  Worker threads take chunks from a shared counter.
- Each finished chunk is appended to `out/check-<fn>-<mode>.progress`. A
  rerun reads the file and skips finished chunks, so a long run can be
  stopped and resumed.
- Inputs decided by the reference, and any wrong results, are written to
  `out/check-<fn>-<mode>.cases`.
- The expected value is computed without the library's code: the platform's
  binary64 `exp`, allowed a 2^-47 error (far more than the under-one-ulp
  accuracy such libraries document), rounded by the checker's own bit-level
  rounding routine. When that cannot decide, the reference decides. The
  closed-form regions are validated against the reference before each run.

Independence: inputs that both the library's fast path and the checker's
filter leave undecided are settled by the same reference code. mpmath and
CORE-MATH supply the independent check for those (see
`tools/check/`).

## Results so far

Measured on the development machine (18 threads):

| Check | Result |
| --- | --- |
| `rounded check expf --mode all` | 4 x 2^32 inputs, 0 wrong; about 3 s and 21 CPU-seconds per direction |
| Inputs decided by the reference | rn 91, rd 125, ru 141, rz 125 |
| `coremath_compare` vs CORE-MATH `cr_expf`, all 2^32 inputs | 4 x 2^32 inputs, 0 differ; about 6 s |
| mpmath vs reference and `expf`, 10,000 inputs per case | 200,000 inputs, 0 differ |
| C interface vs ctypes vs Rust API | 262,208 results, 0 differ |

The first exhaustive run found one real bug: `expf(+inf)` returned
`f32::MAX` in `rd` and `rz` because the overflow shortcut caught infinity
first. It now returns infinity (an exact result) in every direction, and a
test covers it.
