#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

static int64_t checked_add(int64_t a, int64_t b) {
    if ((b > 0 && a > INT64_MAX - b) || (b < 0 && a < INT64_MIN - b)) {
        fputs("error: addition exceeds the stage0 signed 64-bit limit\n", stderr);
        exit(EXIT_FAILURE);
    }
    return a + b;
}
