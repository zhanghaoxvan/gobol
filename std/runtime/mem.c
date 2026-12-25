/*
 * mem.c — Memory allocation and raw pointer access.
 */
#include "platform.h"
#include "types.h"
#include "mem.h"
#include "entry.h"
#include "gc.h"

void *gobol_alloc(long long size) {
    if (size < 0) size = 0;
    return calloc(1, (size_t)size);
}

void gobol_mem_store(long long addr, long long val) {
    if (!addr) return;
    *(long long *)addr = val;
}

long long gobol_mem_load(long long addr) {
    if (!addr) return 0;
    return *(long long *)addr;
}

long long gobol_array_elem_addr(void *arr, long long i) {
    GobolArray *a = (GobolArray *)arr;
    if (!a || i < 0 || i >= a->len) {
        gobol_panic("array index out of bounds");
    }
    return (long long)(a->data + i);
}

void *gobol_malloc(long long size) {
    if (size <= 0) return NULL;
    return malloc((size_t)size);
}

void gobol_free(void *ptr) {
    if (ptr) free(ptr);
}

void *gobol_struct_clone(void *ptr, long long size) {
    if (!ptr || size <= 0) return ptr;
    void *copy = gobol_gc_alloc((size_t)size);
    if (copy) memcpy(copy, ptr, (size_t)size);
    return copy;
}

void *gobol_closure_new(long long func_addr, long long capture_count) {
    if (capture_count < 0) capture_count = 0;
    size_t size = 16 + (size_t)capture_count * sizeof(long long);
    long long *closure = (long long *)gobol_gc_alloc(size);
    if (!closure) return NULL;
    closure[0] = func_addr;
    closure[1] = capture_count;
    return closure;
}

void gobol_closure_set_capture(void *closure, long long index, long long value) {
    long long *p = (long long *)closure;
    if (!p || index < 0 || index >= p[1]) return;
    p[index + 2] = value;
}

long long gobol_closure_get_func(void *closure) {
    long long *p = (long long *)closure;
    return p ? p[0] : 0;
}

long long gobol_closure_get_capture_count(void *closure) {
    long long *p = (long long *)closure;
    return p ? p[1] : 0;
}

long long gobol_closure_get_capture(void *closure, long long index) {
    long long *p = (long long *)closure;
    if (!p || index < 0 || index >= p[1]) return 0;
    long long v = p[index + 2];
    return v;
}
