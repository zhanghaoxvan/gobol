/*
 * array.c — Growable array type.
 *
 * Both the wrapper struct and the element buffer live on the GC heap so
 * the conservative collector can trace through array elements that hold
 * pointers to other GC objects (e.g. a Vec<T> of structs). Growth abandons
 * the old buffer instead of freeing it — the collector reclaims it once it
 * is no longer referenced. Hosted #![no_gc] programs share this path: the
 * collector only ever frees unreachable blocks.
 */
#include "types.h"
#include "array.h"
#include "gc.h"
#include "entry.h"

void *gobol_array_new(void) {
    return gobol_gc_alloc(sizeof(GobolArray));
}

void *gobol_array_new_with_size(long long size) {
    if (size <= 0) size = 0;
    GobolArray *a = (GobolArray *)gobol_gc_alloc(sizeof(GobolArray));
    if (!a) return NULL;
    if (size > 0) {
        a->data = (long long *)gobol_gc_alloc(size * (long long)sizeof(long long));
        if (!a->data) return NULL;
    }
    a->len = size;
    a->cap = size;
    return a;
}

void gobol_array_add(GobolArray *arr, long long val) {
    if (!arr) return;
    if (arr->len >= arr->cap) {
        long long new_cap = arr->cap == 0 ? 8 : arr->cap * 2;
        long long *new_data =
            (long long *)gobol_gc_alloc(new_cap * (long long)sizeof(long long));
        if (!new_data) return;
        if (arr->data && arr->len > 0)
            memcpy(new_data, arr->data, (size_t)arr->len * sizeof(long long));
        arr->data = new_data;
        arr->cap = new_cap;
    }
    arr->data[arr->len++] = val;
}

long long gobol_array_len(const GobolArray *arr) {
    return arr ? arr->len : 0;
}

long long gobol_array_get(const GobolArray *arr, long long i) {
    if (i < 0 || !arr || i >= arr->len) {
        gobol_panic("array index out of bounds");
    }
    return arr->data[i];
}

void gobol_array_set(GobolArray *arr, long long i, long long val) {
    if (i < 0 || !arr || i >= arr->len) {
        gobol_panic("array index out of bounds");
    }
    arr->data[i] = val;
}

void *gobol_array_new_2d(long long rows, long long cols) {
    if (rows <= 0) rows = 0;
    if (cols <= 0) cols = 0;
    GobolArray *outer = (GobolArray *)gobol_gc_alloc(sizeof(GobolArray));
    if (!outer) return NULL;
    if (rows > 0) {
        outer->data = (long long *)gobol_gc_alloc(rows * (long long)sizeof(long long));
        if (!outer->data) return NULL;
        for (long long i = 0; i < rows; i++) {
            GobolArray *inner = gobol_array_new_with_size(cols);
            outer->data[i] = (long long)(intptr_t)inner;
        }
    }
    outer->len = rows;
    outer->cap = rows;
    return outer;
}
