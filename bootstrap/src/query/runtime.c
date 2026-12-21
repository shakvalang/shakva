#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    const char *data;
    int64_t len;
} shk_str;

static int64_t checked_add(int64_t a, int64_t b) {
    if ((b > 0 && a > INT64_MAX - b) || (b < 0 && a < INT64_MIN - b)) {
        fputs("error: addition exceeds the stage0 signed 64-bit limit\n", stderr);
        exit(EXIT_FAILURE);
    }
    return a + b;
}

static int is_ascii_digit(shk_str text) {
    return text.len == 1 && text.data[0] >= 0x30 && text.data[0] <= 0x39;
}

static int is_continuation(unsigned char byte) {
    return (byte & 0xc0) == 0x80;
}

static shk_str scalar_at(shk_str text, int64_t pos) {
    // All strings are valid UTF-8. Only unit has a null data pointer.
    if (pos == text.len) {
        return (shk_str){NULL, 0};
    }
    if (pos < 0 || pos > text.len || is_continuation(text.data[pos])) {
        fputs("error: scalarAt requires a byte offset on a UTF-8 boundary within the string\n", stderr);
        exit(EXIT_FAILURE);
    }
    int64_t end = pos + 1;
    while (end < text.len && is_continuation(text.data[end])) {
        ++end;
    }
    return (shk_str){text.data + pos, end - pos};
}
