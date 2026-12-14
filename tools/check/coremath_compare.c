/* Compare a Rounded binary32 function with CORE-MATH's correctly rounded
   one over a range of binary32 bit patterns, in all four rounding
   directions. The function is chosen at build time with -DFN=expf (the
   default) or -DFN=logf: CORE-MATH's cr_<FN> against rounded_<FN>_mode.

   CORE-MATH honours the current floating-point rounding mode, so each block
   of inputs is evaluated with fesetround(mode); the mode is set back to
   nearest before calling Rounded, whose binary64 error bounds assume
   round-to-nearest arithmetic and which takes the direction as an argument.

   Build (CORE-MATH source uploaded under third_party/, MIT):
     cc -O2 -I include -DFN=expf tools/check/coremath_compare.c \
        third_party/core-math/src/binary32/exp/expf.c \
        target/release/librounded.a -lpthread -lm -o coremath_compare
     cc -O2 -I include -DFN=logf tools/check/coremath_compare.c \
        third_party/core-math/src/binary32/log/logf.c \
        target/release/librounded.a -lpthread -lm -o coremath_compare_logf
   Run:  ./coremath_compare [start end] [threads]   (hex bit patterns)

   third_party/ has no exp2f or log2f source, so those two cannot be
   compared here. */
#include <fenv.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "rounded.h"

#ifndef FN
#define FN expf
#endif
#define CAT2(a, b) a##b
#define CAT(a, b) CAT2(a, b)
#define CR_FN CAT(cr_, FN)
#define ROUNDED_FN CAT(CAT(rounded_, FN), _mode)

float CR_FN(float);

#define BLOCK 4096
static const int fe_modes[4] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
static const char *names[4] = {"rn", "rd", "ru", "rz"};

static uint64_t g_start, g_end;
static int g_threads;
static uint64_t g_wrong[4];
static pthread_mutex_t g_lock = PTHREAD_MUTEX_INITIALIZER;

static uint32_t bits_of(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }
static float float_of(uint32_t b) { float f; memcpy(&f, &b, 4); return f; }
static int is_nan_bits(uint32_t b) { return (b & 0x7fffffff) > 0x7f800000; }

static void *worker(void *arg) {
    int id = (int)(intptr_t)arg;
    float x[BLOCK], want[BLOCK];
    uint64_t wrong[4] = {0, 0, 0, 0};
    uint64_t nblocks = (g_end - g_start + BLOCK - 1) / BLOCK;
    for (uint64_t blk = id; blk < nblocks; blk += g_threads) {
        uint64_t lo = g_start + blk * BLOCK;
        uint64_t hi = lo + BLOCK < g_end ? lo + BLOCK : g_end;
        int n = (int)(hi - lo);
        for (int i = 0; i < n; i++) x[i] = float_of((uint32_t)(lo + i));
        for (int m = 0; m < 4; m++) {
            fesetround(fe_modes[m]);
            for (int i = 0; i < n; i++) want[i] = CR_FN(x[i]);
            fesetround(FE_TONEAREST);
            for (int i = 0; i < n; i++) {
                uint32_t g = bits_of(ROUNDED_FN(x[i], m));
                uint32_t w = bits_of(want[i]);
                if (g != w && !(is_nan_bits(g) && is_nan_bits(w))) {
                    if (wrong[m]++ < 5) {
                        pthread_mutex_lock(&g_lock);
                        printf("differ %s x=%#010x rounded=%#010x core-math=%#010x\n",
                               names[m], bits_of(x[i]), g, w);
                        pthread_mutex_unlock(&g_lock);
                    }
                }
            }
        }
    }
    pthread_mutex_lock(&g_lock);
    for (int m = 0; m < 4; m++) g_wrong[m] += wrong[m];
    pthread_mutex_unlock(&g_lock);
    return NULL;
}

int main(int argc, char **argv) {
    g_start = argc > 2 ? strtoull(argv[1], NULL, 16) : 0;
    g_end = argc > 2 ? strtoull(argv[2], NULL, 16) : 0x100000000ull;
    g_threads = argc > 3 ? atoi(argv[3]) : 8;
    pthread_t t[256];
    if (g_threads < 1 || g_threads > 256) g_threads = 8;
    for (int i = 0; i < g_threads; i++) pthread_create(&t[i], NULL, worker, (void *)(intptr_t)i);
    for (int i = 0; i < g_threads; i++) pthread_join(t[i], NULL);
    uint64_t total = 0;
    for (int m = 0; m < 4; m++) {
        printf("%s: %" PRIu64 " inputs, %" PRIu64 " differ\n", names[m], g_end - g_start, g_wrong[m]);
        total += g_wrong[m];
    }
    return total ? 1 : 0;
}
