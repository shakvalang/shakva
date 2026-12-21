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

#include <string.h>

static void fail(const char *message) {
    fprintf(stderr, "error: %s\n", message);
    exit(EXIT_FAILURE);
}

static int64_t checked_sub(int64_t a, int64_t b) {
    if ((b > 0 && a < INT64_MIN + b) || (b < 0 && a > INT64_MAX + b))
        fail("subtraction exceeds the stage0 signed 64-bit limit");
    return a - b;
}

static int equal(shk_str a, shk_str b) {
    return a.len == b.len && !memcmp(a.data, b.data, a.len);
}

static void boundary(shk_str s, int64_t i) {
    if (i < 0 || i > s.len || (i < s.len && is_continuation(s.data[i])))
        fail("expected a UTF-8 byte boundary");
}

static shk_str slice(shk_str s, int64_t start, int64_t end) {
    boundary(s, start);
    boundary(s, end);
    if (end < start) fail("reversed byte range");
    return (shk_str){s.data + start, end - start};
}

static int starts_with(shk_str s, shk_str prefix, int64_t pos) {
    boundary(s, pos);
    return prefix.len <= s.len - pos && !memcmp(s.data + pos, prefix.data, prefix.len);
}

// Return -1 for a partial, overlong, surrogate or out-of-range encoding.
static int scalar(shk_str s) {
    if (s.len < 1 || s.len > 4) return -1;
    unsigned char first = s.data[0];
    if (first < 128) return s.len == 1 ? first : -1;
    if (first < 0xc2 || first > 0xf4) return -1;
    int width = first < 0xe0 ? 2 : first < 0xf0 ? 3 : 4;
    if (s.len != width) return -1;
    int n = first & (127 >> width);
    for (int i = 1; i < width; ++i) {
        if (!is_continuation(s.data[i])) return -1;
        n = n * 64 + (s.data[i] & 63);
    }
    if ((width == 3 && n < 0x800) || (width == 4 && n < 0x10000) ||
        (n >= 0xd800 && n <= 0xdfff) || n > 0x10ffff) return -1;
    return n;
}

static int contains_scalar(shk_str s, const int ranges[][2], int count) {
    int n = scalar(s);
    int lo = 0;
    while (lo < count) {
        int mid = lo + (count - lo) / 2;
        if (n < ranges[mid][0]) count = mid;
        else if (n > ranges[mid][1]) lo = mid + 1;
        else return 1;
    }
    return 0;
}

static void *allocate(size_t count, size_t width) {
    void *p = calloc(count, width);
    if (!p) fail("out of memory");
    return p;
}

static shk_str read_stdin(void) {
    size_t cap = 4096;
    char *data = allocate(cap, 1);
    size_t len = 0;
    int byte;
    while ((byte = getchar()) != EOF) {
        if (len == cap) {
            if (cap > SIZE_MAX / 2 || cap > INT64_MAX / 2) fail("input too large");
            cap *= 2;
            data = realloc(data, cap);
            if (!data) fail("out of memory");
        }
        data[len++] = byte;
    }
    if (ferror(stdin)) fail("could not read stdin");
    shk_str text = {data, len};
    for (int64_t i = 0; i < text.len;) {
        shk_str c = scalar_at(text, i);
        if (scalar(c) < 0) fail("invalid UTF-8 input");
        i += c.len;
    }
    return text;
}

// A list value owns a prefix. Appending to a shorter snapshot forks the
// buffer, so sharing never exposes writes through another binding.
typedef struct {
    void *data;
    size_t used, capacity;
} buffer;
typedef struct {
    buffer *storage;
    int64_t len;
} list;

static void push(list *xs, const void *value, size_t width) {
    size_t n = xs->len;
    buffer *b = xs->storage;
    if (n >= INT64_MAX || n >= SIZE_MAX / 2) fail("list too large");
    if (!b || n != b->used || n == b->capacity) {
        b = allocate(1, sizeof(buffer));
        b->capacity = n ? n * 2 : 4;
        b->data = allocate(b->capacity, width);
        if (n) memcpy(b->data, xs->storage->data, n * width);
        xs->storage = b;
    }
    memcpy((char *)b->data + n * width, value, width);
    b->used = ++xs->len;
}

static void *element(list xs, int64_t index, size_t width) {
    if (index < 0 || index >= xs.len) fail("list index out of bounds");
    return (char *)xs.storage->data + index * width;
}

// Captured values have the same process lifetime as stage0 lists.
static void *snapshot(const void *src, size_t size) {
    void *result = malloc(size);
    if (!result) fail("out of memory");
    return memcpy(result, src, size);
}

static int64_t checked_mul(int64_t a, int64_t b) {
    if ((a > 0 && (b > INT64_MAX / a || b < INT64_MIN / a)) ||
        (a < 0 && ((b > 0 && a < INT64_MIN / b) ||
                   (b < 0 && a < INT64_MAX / b))))
        fail("multiplication exceeds the stage0 signed 64-bit limit");
    return a * b;
}
