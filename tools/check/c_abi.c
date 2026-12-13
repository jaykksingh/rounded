/* Prints rounded_expf_mode results for a sweep of inputs, one line per
   input and direction: "<input bits> <mode> <result bits>". abi_check.py
   compares this with the Rust API and with Python ctypes.

   Build:  cc -O2 -I include tools/check/c_abi.c target/release/librounded.a -o c_abi */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "rounded.h"

static uint32_t bits_of(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }
static float float_of(uint32_t b) { float f; memcpy(&f, &b, 4); return f; }

int main(void) {
    const char *names[4] = {"rn", "rd", "ru", "rz"};
    /* Every 65521st bit pattern (a prime stride) covers all exponents. */
    for (uint64_t b = 0; b < 0x100000000ull; b += 65521) {
        for (int m = 0; m < 4; m++) {
            float y = rounded_expf_mode(float_of((uint32_t)b), m);
            printf("%#010x %s %#010x\n", (uint32_t)b, names[m], bits_of(y));
        }
    }
    return 0;
}
