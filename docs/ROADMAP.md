# Roadmap

Six sessions on an offline Linux desktop with 4 cores. Each part is checked
before the next one is built.

## Targets

- The reference agrees with mpmath on the correctly rounded result for
  10 million random inputs per function.
- Every binary32 one-argument function (exp, exp2, exp10, expm1, log, log2,
  log10, log1p, sin, cos, tan, asin, acos, atan, sinh, cosh, tanh, cbrt) is
  correctly rounded for all 2^32 inputs in all four directions, checked
  exhaustively against the reference and against CORE-MATH.
- binary32 pow, atan2 and hypot: zero wrong results on 10 billion random
  inputs and on every hard case in CORE-MATH's test files.
- binary64 exp, log, sin, cos, tan, atan, pow and their variants: zero
  wrong results on 1 billion random inputs per function and on every
  published hard-to-round case in CORE-MATH's test files.
- Every fast path stays within an error bound proved by the
  interval-arithmetic tool; the report lists each bound next to the
  rounding test that relies on it.
- binary64 exp, log, sin and cos average within 1.5 times the speed of
  glibc's libm; the dashboard counts glibc's wrong results on the same
  inputs.
- C (through the C interface) and Python (through ctypes) give exactly the
  Rust API's results.

## Hour 0: check the desktop

Before any code:

1. Install mpmath offline from the uploaded wheel and confirm it imports:
   `pip install --no-index third_party/mpmath/mpmath-*.whl` then
   `python3 -c "import mpmath"`.
2. Build CORE-MATH's binary32 exp from the uploaded source with gcc and run
   `tools/check/coremath_compare.c` on a small range.
3. List the hard-case (worst-case) files CORE-MATH ships for the functions in
   scope (see [THIRD_PARTY.md](THIRD_PARTY.md)).

If mpmath cannot be installed, the reference becomes the main oracle and
CORE-MATH is the second, independent check.

## First ~8 hours

- Hours 0 to 3: reference for exp and log, checked against mpmath, and the
  exhaustive runner on all 4 cores. *(Done in the setup: see DESIGN.md.)*
- Hours 3 to 6: binary32 exp, correctly rounded, then the first exhaustive
  run over all 2^32 inputs. *(Done in the setup for all four directions.)*
- Hours 6 to 8: binary32 log, with both functions compared to CORE-MATH.
  *(The CORE-MATH comparison of exp is done: all 2^32 inputs, all four
  directions, 0 differ.)*

## Sessions

1. Reference arithmetic, exhaustive test runner, binary32 exp and log.
   Repeat the mpmath comparison at 10 million inputs per function on the
   desktop, and run the CORE-MATH comparison.
2. All binary32 functions, all four directions, exhaustive proofs. Each
   function gets its own reduction and fast path; the reference gains the
   enclosures it needs (sin and cos with a long-precision pi, atan, and so
   on).
3. Tools: double-double arithmetic, the minimax (Remez) fitting tool, and
   the interval-arithmetic error-bound prover. The hand-proved bound of
   `expf` is re-derived by the prover.
4. binary64: the exp and log families, with CORE-MATH hard-case tests.
5. binary64: trigonometric functions with Payne-Hanek reduction for huge
   arguments, the inverse functions, pow.
6. C interface and Python bindings for everything, speed work against glibc,
   and the dashboard (error counts against glibc, speed charts, a hard-case
   explorer).

## Limits

- An exhaustive binary32 run takes minutes to hours per function and
  direction on 4 cores, depending on the function. Runs go in the background
  and save progress per chunk, so an interrupted run resumes.
- binary64 cannot be checked exhaustively (2^64 inputs). It relies on random
  inputs, published hard cases and the proved error bounds.
- Long double and quad precision are out of scope.
- If time gets tight: all four directions for exp and log, and
  round-to-nearest for the remaining binary32 functions.
