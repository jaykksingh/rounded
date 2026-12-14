# Roadmap

## What exists now

- `rounded-ref`: arbitrary-precision reference with enclosures of ln 2, exp,
  exp2, log and log2 and a Ziv loop, for binary32 and binary64, in all four
  directions.
- `rounded`: binary32 `expf`, `exp2f`, `logf` and `log2f`, correctly rounded
  in all four directions. Each was checked on all 2^32 inputs in each
  direction against an independent expected value (0 wrong), and `expf` and
  `logf` against CORE-MATH (0 differ). The error bound of each fast path is
  proved by hand in the source file and measured by a unit test.
- C interface and header for the four functions; Python `ctypes` bindings in
  `python/`.
- `rounded-check`: the resumable multi-threaded exhaustive runner.
- `rounded-cli`: `eval`, `compare` (system libm against the correctly rounded
  result), `ref`, `ref-batch` and `check`.
- Checkers in `tools/check/`: mpmath comparison (480,000 inputs so far),
  CORE-MATH comparison for `expf` and `logf`, and the C / ctypes / Rust
  agreement check.

Exact commands and results are in the [README](../README.md).

## Next phase

Finish the checking of what exists, at full scale.

Scope:

1. Repeat the mpmath comparison at 10 million random inputs per function
   (exp, exp2, log, log2; binary32 and binary64; all four directions).
2. Upload the CORE-MATH sources for `exp2f` and `log2f` (they are not in
   `third_party/` yet) and run `tools/check/coremath_compare.c` on them.
3. Re-run the checks on the Linux desktop (4 cores) and record the times.

Done when:

- The reference and the library agree with mpmath on 10 million inputs per
  function, with 0 differing.
- `exp2f` and `log2f` match CORE-MATH on all 2^32 inputs in all four
  directions, with 0 differing.
- The exhaustive runs of the four functions finish on the desktop with 0
  wrong results.

## Limits

- An exhaustive binary32 run takes seconds to hours per function and
  direction, depending on the machine and the function. Runs save progress
  per chunk, so an interrupted run resumes.
- binary64 cannot be checked exhaustively (2^64 inputs).
- Long double and quad precision are out of scope.
