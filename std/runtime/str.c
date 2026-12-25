/*
 * str.c — String conversion and manipulation helpers.
 */
#include "platform.h"
#include "str.h"
#include "gc.h"
#include "entry.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Allocate a GC-managed copy of `s`, so strings participate in the same
 * mark-sweep collection as structs and arrays. */
static char *gobol_str_dup(const char *s) {
    if (!s) return NULL;
    size_t n = strlen(s) + 1;
    char *d = (char *)gobol_gc_alloc((long long)n);
    if (d) memcpy(d, s, n);
    return d;
}

/* Decode one UTF-8 code point starting at `s`. Returns the number of bytes
 * consumed (always >= 1 and never past the terminating NUL); malformed
 * sequences decode as U+FFFD and consume the offending bytes. */
static int gobol_utf8_decode(const char *s, long long *cp) {
    const unsigned char *p = (const unsigned char *)s;
    unsigned char c = p[0];
    if (c < 0x80) {
        if (cp) *cp = c;
        return 1;
    }
    int extra;
    long long v;
    if ((c & 0xE0) == 0xC0) { extra = 1; v = c & 0x1F; }
    else if ((c & 0xF0) == 0xE0) { extra = 2; v = c & 0x0F; }
    else if ((c & 0xF8) == 0xF0) { extra = 3; v = c & 0x07; }
    else { if (cp) *cp = 0xFFFD; return 1; }
    int i;
    for (i = 1; i <= extra; i++) {
        unsigned char cc = p[i];
        if (cc == 0 || (cc & 0xC0) != 0x80) {
            if (cp) *cp = 0xFFFD;
            return i;
        }
        v = (v << 6) | (cc & 0x3F);
    }
    if (cp) *cp = v;
    return extra + 1;
}

char *gobol_str_int(long long n) {
    char buf[32];
    snprintf(buf, sizeof(buf), "%lld", n);
    return gobol_str_dup(buf);
}

char *gobol_str_float(double f) {
    char buf[64];
    snprintf(buf, sizeof(buf), "%g", f);
    return gobol_str_dup(buf);
}

char *gobol_str_bool(signed char b) {
    return gobol_str_dup(b ? "true" : "false");
}

char *gobol_str_cat(const char *a, const char *b) {
    if (!a) a = "";
    if (!b) b = "";
    size_t la = strlen(a), lb = strlen(b);
    char *r = (char *)gobol_gc_alloc((long long)(la + lb + 1));
    if (!r) return NULL;
    memcpy(r, a, la);
    memcpy(r + la, b, lb);
    r[la + lb] = '\0';
    return r;
}

long long gobol_str_eq(const char *a, const char *b) {
    if (!a) a = "";
    if (!b) b = "";
    return strcmp(a, b) == 0 ? 1 : 0;
}

/* Length in Unicode code points (UTF-8 aware). */
long long gobol_str_len(const char *s) {
    if (!s) return 0;
    long long n = 0;
    const char *p = s;
    while (*p) {
        long long cp;
        p += gobol_utf8_decode(p, &cp);
        n++;
    }
    return n;
}

/* Code point of the i-th character; out-of-range indices panic. */
long long gobol_str_get(const char *s, long long i) {
    if (!s) s = "";
    if (i < 0) gobol_panic("string index out of bounds");
    const char *p = s;
    long long idx = 0;
    while (*p && idx < i) {
        long long cp;
        p += gobol_utf8_decode(p, &cp);
        idx++;
    }
    if (!*p) gobol_panic("string index out of bounds");
    long long cp;
    gobol_utf8_decode(p, &cp);
    return cp;
}

/* Encode a Unicode code point as a UTF-8 string. */
char *gobol_str_char(long long code) {
    char buf[5];
    int n;
    unsigned long long c = (unsigned long long)code;
    if (c < 0x80) {
        buf[0] = (char)c;
        n = 1;
    } else if (c < 0x800) {
        buf[0] = (char)(0xC0 | (c >> 6));
        buf[1] = (char)(0x80 | (c & 0x3F));
        n = 2;
    } else if (c < 0x10000) {
        buf[0] = (char)(0xE0 | (c >> 12));
        buf[1] = (char)(0x80 | ((c >> 6) & 0x3F));
        buf[2] = (char)(0x80 | (c & 0x3F));
        n = 3;
    } else {
        buf[0] = (char)(0xF0 | (c >> 18));
        buf[1] = (char)(0x80 | ((c >> 12) & 0x3F));
        buf[2] = (char)(0x80 | ((c >> 6) & 0x3F));
        buf[3] = (char)(0x80 | (c & 0x3F));
        n = 4;
    }
    buf[n] = '\0';
    return gobol_str_dup(buf);
}

/* Parse decimal integer text (optional leading + or -).
 * A string that is exactly one non-digit character (e.g. "a", "中") yields
 * that character's Unicode code point, so `ch as int` on an indexed
 * character works. Invalid text or overflow panics with a clear message. */
long long gobol_str_to_int(const char *s) {
    if (!s) s = "";
    unsigned char b0 = (unsigned char)s[0];
    if (b0 != 0 && b0 != '+' && b0 != '-' && !(b0 >= '0' && b0 <= '9')) {
        long long cp;
        int used = gobol_utf8_decode(s, &cp);
        if (used > 0 && s[used] == '\0') return cp;
    }
    const char *p = s;
    int neg = 0;
    if (*p == '+' || *p == '-') {
        neg = (*p == '-');
        p++;
    }
    if (!*p) gobol_panic("invalid integer text");
    unsigned long long mag = 0;
    unsigned long long limit = neg ? 9223372036854775808ULL : 9223372036854775807ULL;
    for (; *p; p++) {
        if (*p < '0' || *p > '9') gobol_panic("invalid integer text");
        unsigned long long d = (unsigned long long)(*p - '0');
        if (mag > (limit - d) / 10ULL) gobol_panic("integer out of range");
        mag = mag * 10ULL + d;
    }
    if (neg) return (long long)(0ULL - mag);
    return (long long)mag;
}

long long gobol_str_contains(const char *s, const char *sub) {
    if (!s) s = "";
    if (!sub) sub = "";
    return strstr(s, sub) != NULL ? 1 : 0;
}

char *gobol_str_trim(const char *s) {
    if (!s) return gobol_str_dup("");
    const char *start = s;
    while (*start == ' ' || *start == '\t' || *start == '\n' || *start == '\r')
        start++;
    const char *end = s + strlen(s);
    while (end > start && (end[-1] == ' ' || end[-1] == '\t' || end[-1] == '\n' || end[-1] == '\r'))
        end--;
    size_t len = (size_t)(end - start);
    char *r = (char *)gobol_gc_alloc((long long)(len + 1));
    if (!r) return NULL;
    memcpy(r, start, len);
    r[len] = '\0';
    return r;
}

char *gobol_str_replace(const char *s, const char *from, const char *to) {
    if (!s) s = "";
    if (!from || !*from) return gobol_str_dup(s);
    if (!to) to = "";
    size_t from_len = strlen(from);
    size_t to_len   = strlen(to);
    /* count occurrences */
    size_t count = 0;
    const char *p = s;
    while ((p = strstr(p, from)) != NULL) { count++; p += from_len; }
    size_t s_len = strlen(s);
    size_t result_len = s_len;
    if (to_len >= from_len) {
        result_len += count * (to_len - from_len);
    } else {
        result_len -= count * (from_len - to_len);
    }
    result_len += 1;
    char *r = (char *)gobol_gc_alloc((long long)result_len);
    if (!r) return NULL;
    char *out = r;
    p = s;
    const char *prev = s;
    while ((p = strstr(p, from)) != NULL) {
        size_t copy = (size_t)(p - prev);
        memcpy(out, prev, copy);
        out += copy;
        memcpy(out, to, to_len);
        out += to_len;
        p += from_len;
        prev = p;
    }
    strcpy(out, prev);
    return r;
}

long long gobol_str_starts_with(const char *s, const char *prefix) {
    if (!s) s = "";
    if (!prefix) prefix = "";
    size_t n = strlen(prefix);
    return strncmp(s, prefix, n) == 0 ? 1 : 0;
}

long long gobol_str_ends_with(const char *s, const char *suffix) {
    if (!s) s = "";
    if (!suffix) suffix = "";
    size_t n = strlen(s);
    size_t m = strlen(suffix);
    return m <= n && memcmp(s + n - m, suffix, m) == 0 ? 1 : 0;
}

long long gobol_str_index_of(const char *s, const char *sub) {
    if (!s) s = "";
    if (!sub) sub = "";
    const char *found = strstr(s, sub);
    return found ? (long long)(found - s) : -1;
}

long long gobol_str_count(const char *s, const char *sub) {
    if (!s) s = "";
    if (!sub || !*sub) return 0;
    size_t count = 0;
    size_t width = strlen(sub);
    const char *p = s;
    while ((p = strstr(p, sub)) != NULL) {
        count++;
        p += width;
    }
    return (long long)count;
}

static char *gobol_str_case_map(const char *s, int upper) {
    if (!s) s = "";
    size_t n = strlen(s);
    char *result = (char *)gobol_gc_alloc((long long)(n + 1));
    if (!result) return NULL;
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        result[i] = (char)(upper ? (c >= 'a' && c <= 'z' ? c - 'a' + 'A' : c)
                                 : (c >= 'A' && c <= 'Z' ? c - 'A' + 'a' : c));
    }
    result[n] = '\0';
    return result;
}

char *gobol_str_to_upper(const char *s) {
    return gobol_str_case_map(s, 1);
}

char *gobol_str_to_lower(const char *s) {
    return gobol_str_case_map(s, 0);
}
