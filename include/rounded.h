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

#ifdef __cplusplus
}
#endif

#endif /* ROUNDED_H */
