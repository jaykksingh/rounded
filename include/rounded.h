/* Rounded: correctly rounded math functions. MIT License. */
#ifndef ROUNDED_H
#define ROUNDED_H

#ifdef __cplusplus
extern "C" {
#endif

/* Rounding directions for the *_mode functions. The functions never read or
   change the floating-point environment; the direction is an argument. */
enum {
    ROUNDED_TONEAREST = 0,
    ROUNDED_DOWNWARD = 1,
    ROUNDED_UPWARD = 2,
    ROUNDED_TOWARDZERO = 3
};

/* e^x, correctly rounded to nearest (ties to even). */
float rounded_expf(float x);

/* e^x, correctly rounded in the given direction. An unknown direction is
   treated as ROUNDED_TONEAREST. */
float rounded_expf_mode(float x, int mode);

/* 2^x, correctly rounded to nearest (ties to even). */
float rounded_exp2f(float x);

/* The same, correctly rounded in the given direction. */
float rounded_exp2f_mode(float x, int mode);

/* natural logarithm of x (NaN for x < 0, -inf for x = 0), correctly rounded to nearest (ties to even). */
float rounded_logf(float x);

/* The same, correctly rounded in the given direction. */
float rounded_logf_mode(float x, int mode);

/* base-2 logarithm of x (NaN for x < 0, -inf for x = 0), correctly rounded to nearest (ties to even). */
float rounded_log2f(float x);

/* The same, correctly rounded in the given direction. */
float rounded_log2f_mode(float x, int mode);

#ifdef __cplusplus
}
#endif

#endif /* ROUNDED_H */
