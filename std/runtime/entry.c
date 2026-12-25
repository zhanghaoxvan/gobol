/*
 * entry.c — Standard main() wrapping the Gobol gbl_main() entry point.
 */
#include "entry.h"
#include "gc.h"
#include <limits.h>

static int gobol_argc;
static char **gobol_argv;

/* Runtime failure path for panic(msg): flush stdout so prior program output
 * is not lost, report on stderr, and terminate with a non-zero status. */
void gobol_panic(const char *msg) {
    fflush(stdout);
    fprintf(stderr, "panic: %s\n", msg ? msg : "");
    fflush(stderr);
    exit(1);
}

/* Runtime failure path for integer division by zero. */
void gobol_panic_div_zero(void) {
    fflush(stdout);
    fprintf(stderr, "panic: division by zero\n");
    fflush(stderr);
    exit(1);
}

/* Runtime failure path for signed 64-bit integer overflow. */
void gobol_panic_overflow(void) {
    fflush(stdout);
    fprintf(stderr, "panic: integer overflow\n");
    fflush(stderr);
    exit(1);
}

long long gobol_iadd(long long a, long long b) {
    if ((b > 0 && a > LLONG_MAX - b) || (b < 0 && a < LLONG_MIN - b)) {
        gobol_panic_overflow();
    }
    long long result = a + b;
    return result;
}

long long gobol_isub(long long a, long long b) {
    if ((b > 0 && a < LLONG_MIN + b) || (b < 0 && a > LLONG_MAX + b)) {
        gobol_panic_overflow();
    }
    long long result = a - b;
    return result;
}

long long gobol_imul(long long a, long long b) {
    if (a == 0 || b == 0) return 0;
    if (a == -1 && b == LLONG_MIN) gobol_panic_overflow();
    if (b == -1 && a == LLONG_MIN) gobol_panic_overflow();
    if (a > 0 && b > 0 && a > LLONG_MAX / b) gobol_panic_overflow();
    if (a > 0 && b < 0 && b < LLONG_MIN / a) gobol_panic_overflow();
    if (a < 0 && b > 0 && a < LLONG_MIN / b) gobol_panic_overflow();
    if (a < 0 && b < 0 && a < LLONG_MAX / b) gobol_panic_overflow();
    long long result = a * b;
    return result;
}

/* Runtime implementation of exit(code). */
void gobol_exit(long long code) {
    fflush(stdout);
    fflush(stderr);
    exit((int)code);
}

long long gobol_args_count(void) {
    return gobol_argc;
}

char *gobol_args_get(long long index) {
    if (index < 0 || index >= gobol_argc) {
        return "";
    }
    return gobol_argv[index];
}

int main(int argc, char **argv) {
    /* Record the stack top so the conservative GC knows how far up the
     * stack to scan for live pointers. */
    gobol_gc_set_stack_base(&argc);
    gobol_argc = argc;
    gobol_argv = argv;
    return (int)gbl_main();
}

