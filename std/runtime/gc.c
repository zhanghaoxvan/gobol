/*
 * gc.c — Conservative mark-sweep garbage collector.
 *
 * The collector runs automatically:
 *
 *   1. Allocation: every gobol_gc_alloc() links a [GcHeader][payload] block
 *      into a global list and bumps an allocation counter.  Once the counter
 *      crosses GOBOL_GC_THRESHOLD the next allocation triggers a collection.
 *   2. Mark phase (conservative): the collector scans
 *        - the callee-saved registers (captured with setjmp),
 *        - the C stack, from the collector's own frame up to the base
 *          recorded by gobol_gc_set_stack_base() in the C entry point,
 *        - every root slot registered via gobol_gc_register_root()
 *          (module-level mutable globals),
 *      treating every aligned machine word as a potential pointer, then
 *      traces the GC heap itself to a fixpoint.  Anything reachable from
 *      the stack, a registered root, or another live block survives.
 *   3. Sweep: unmarked blocks are freed; survivors start the next cycle
 *      with a clear mark bit.
 *
 * Safety notes:
 *   - Conservative scanning means integers can accidentally look like
 *     pointers (false retention) but never the reverse, so memory is never
 *     freed while still reachable.
 *   - Only the main thread's stack is scanned.  gobol_thread_spawn() calls
 *     gobol_gc_disable_auto(), which turns automatic collection off for the
 *     rest of the process — threaded programs keep the pre-GC behaviour
 *     (memory reclaimed at exit) instead of risking a false free.
 *   - Blocks referenced only from memory the collector cannot scan (e.g.
 *     structs allocated under #![no_gc]) must also be reachable from the
 *     stack, another GC block, or a registered root.
 */
#include "gc.h"
#include "platform.h"
#include <setjmp.h>
#include <stdint.h>

typedef struct GcHeader {
    long long  size;     /* size of the user payload in bytes */
    unsigned char mark;  /* 1 = reachable, 0 = garbage */
    struct GcHeader *next;
} GcHeader;

/* Head of the allocation list — every live GcHeader is linked here. */
static GcHeader *gc_head = NULL;

/* Total number of allocations since the last collection. */
static long long gc_alloc_counter = 0;

/* Total number of collections that have occurred. */
static long long gc_collections = 0;

/* Total number of payload bytes reclaimed over the process lifetime. */
static long long gc_bytes_freed = 0;

/* Highest stack address to scan, recorded by the C entry point. */
static uintptr_t gc_stack_base = 0;

/* Set once a second thread is spawned: automatic collection then stays
 * off (the collector only scans the main thread's stack). */
static int gc_multithreaded = 0;

/* Permanently registered root slots (module-level globals): the word stored
 * at each registered address is treated as a root pointer. */
static void **gc_roots = NULL;
static long long gc_root_count = 0;
static long long gc_root_cap = 0;

/* Sorted snapshot of the allocation list, rebuilt for each collection, so
 * a candidate pointer can be mapped back to its block via binary search
 * (every block is its own malloc chunk, so block ranges are disjoint). */
static GcHeader **gc_index = NULL;
static long long gc_index_len = 0;
static long long gc_index_cap = 0;

/* Mark worklist for the heap-tracing fixpoint. */
static GcHeader **gc_work = NULL;
static long long gc_work_len = 0;
static long long gc_work_cap = 0;

/* Ensure `buf` has room for one more element. Returns 0 on OOM. */
static int gc_ptrbuf_reserve(GcHeader ***buf, long long *len, long long *cap) {
    if (*len < *cap) return 1;
    long long next = *cap ? *cap * 2 : 64;
    GcHeader **grown =
        (GcHeader **)realloc(*buf, (size_t)next * sizeof(GcHeader *));
    if (!grown) return 0;
    *buf = grown;
    *cap = next;
    return 1;
}

/* Reset the collector state (called at program start / reset). */
void gobol_gc_reset(void) {
    GcHeader *h = gc_head;
    while (h) {
        GcHeader *next = h->next;
        free(h);
        h = next;
    }
    gc_head = NULL;
    gc_alloc_counter = 0;
    gc_collections = 0;
    gc_bytes_freed = 0;
    gc_stack_base = 0;
    gc_multithreaded = 0;
    free(gc_index);
    gc_index = NULL;
    gc_index_len = 0;
    gc_index_cap = 0;
    free(gc_work);
    gc_work = NULL;
    gc_work_len = 0;
    gc_work_cap = 0;
}

/* Allocate a block of `size` bytes on the GC heap.
 * Returns NULL if size <= 0 or if malloc fails. */
void *gobol_gc_alloc(long long size) {
    if (size <= 0) return NULL;
    /* Threshold check runs BEFORE the allocation so a collection can help
     * satisfy the upcoming malloc. */
    if (gc_stack_base && !gc_multithreaded
        && gc_alloc_counter >= GOBOL_GC_THRESHOLD) {
        gobol_gc_collect();
    }
    GcHeader *h = (GcHeader *)malloc(sizeof(GcHeader) + (size_t)size);
    if (!h) return NULL;
    memset((char *)h + sizeof(GcHeader), 0, (size_t)size);
    h->size  = size;
    h->mark  = 0;
    h->next  = gc_head;
    gc_head  = h;
    gc_alloc_counter++;
    return (void *)(h + 1);
}

/* Mark a root pointer as live during the mark phase. */
void gobol_gc_mark(void *ptr) {
    if (!ptr) return;
    GcHeader *h = (GcHeader *)ptr - 1;
    if (h->mark) return;
    h->mark = 1;
}

/* Record the highest stack address to scan. Called once by the C entry
 * point (entry.c) before any Gobol code runs. */
void gobol_gc_set_stack_base(void *approx_top) {
    uintptr_t top = (uintptr_t)approx_top + 256; /* margin for the entry frame */
    if (top > gc_stack_base) gc_stack_base = top;
}

/* Register a permanent root slot (e.g. a module-level global). The word
 * stored at `slot` is examined at every collection. */
void gobol_gc_register_root(void *slot) {
    if (!slot) return;
    if (gc_root_count == gc_root_cap) {
        long long cap = gc_root_cap ? gc_root_cap * 2 : 16;
        void **grown = (void **)realloc(gc_roots, (size_t)cap * sizeof(void *));
        if (!grown) return;
        gc_roots = grown;
        gc_root_cap = cap;
    }
    gc_roots[gc_root_count++] = slot;
}

/* Turn automatic collection off (used once a second thread exists). */
void gobol_gc_disable_auto(void) {
    gc_multithreaded = 1;
}

static int gc_header_addr_cmp(const void *a, const void *b) {
    uintptr_t x = (uintptr_t)*(GcHeader * const *)a;
    uintptr_t y = (uintptr_t)*(GcHeader * const *)b;
    return (x < y) ? -1 : ((x > y) ? 1 : 0);
}

/* Snapshot the allocation list sorted by address. */
static void gc_build_index(void) {
    gc_index_len = 0;
    for (GcHeader *h = gc_head; h; h = h->next) {
        if (!gc_ptrbuf_reserve(&gc_index, &gc_index_len, &gc_index_cap)) return;
        gc_index[gc_index_len++] = h;
    }
    qsort(gc_index, (size_t)gc_index_len, sizeof(GcHeader *), gc_header_addr_cmp);
}

/* Map a candidate pointer to the block whose [header, header+total) range
 * contains it, or NULL. */
static GcHeader *gc_find_block(uintptr_t p) {
    long long lo = 0, hi = gc_index_len - 1, best = -1;
    while (lo <= hi) {
        long long mid = lo + (hi - lo) / 2;
        if ((uintptr_t)gc_index[mid] <= p) {
            best = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    if (best < 0) return NULL;
    GcHeader *h = gc_index[best];
    uintptr_t start = (uintptr_t)h;
    uintptr_t end = start + sizeof(GcHeader) + (size_t)h->size;
    return (p >= start && p < end) ? h : NULL;
}

static void gc_push_work(GcHeader *h) {
    if (!gc_ptrbuf_reserve(&gc_work, &gc_work_len, &gc_work_cap)) return;
    gc_work[gc_work_len++] = h;
}

/* Treat one machine word as a potential pointer and mark its block. */
static void gc_mark_candidate(uintptr_t word) {
    if (!word) return;
    GcHeader *h = gc_find_block(word);
    if (h && !h->mark) {
        h->mark = 1;
        gc_push_work(h);
    }
}

/* Scan [lo, hi) as machine-word-sized aligned slots. */
static void gc_scan_range(const void *lo, const void *hi) {
    uintptr_t w = ((uintptr_t)lo + sizeof(uintptr_t) - 1)
                  & ~((uintptr_t)sizeof(uintptr_t) - 1);
    uintptr_t end = (uintptr_t)hi;
    for (; w + sizeof(uintptr_t) <= end; w += sizeof(uintptr_t)) {
        gc_mark_candidate(*(uintptr_t *)w);
    }
}

/* Drain the mark worklist, scanning each marked block's payload for more
 * pointers until the reachable set is closed. */
static void gc_trace_worklist(void) {
    while (gc_work_len > 0) {
        GcHeader *h = gc_work[--gc_work_len];
        const unsigned char *payload = (const unsigned char *)(h + 1);
        gc_scan_range(payload, payload + h->size);
    }
}

/* Sweep phase — walk the allocation list and free every unmarked block. */
void gobol_gc_sweep(void) {
    GcHeader **link = &gc_head;
    while (*link) {
        GcHeader *h = *link;
        if (!h->mark) {
            *link = h->next;
            gc_bytes_freed += h->size;
            free(h);
        } else {
            h->mark = 0;
            link = &h->next;
        }
    }
}

/* Full collection: conservative mark (registers + stack + registered
 * roots), heap-graph trace to a fixpoint, then sweep. */
void gobol_gc_collect(void) {
    if (!gc_stack_base || gc_multithreaded) return;
    gc_build_index();
    /* Callee-saved registers (values live across this call). */
    jmp_buf regs;
    memset(&regs, 0, sizeof(regs));
    setjmp(regs);
    gc_scan_range(&regs, (unsigned char *)&regs + sizeof(regs));
    /* The whole C stack between this frame and the recorded base. */
    uintptr_t anchor = (uintptr_t)&regs;
    if (anchor < gc_stack_base) {
        gc_scan_range((const void *)anchor, (const void *)gc_stack_base);
    }
    /* Registered root slots (module-level globals). */
    for (long long i = 0; i < gc_root_count; i++) {
        gc_mark_candidate(*(uintptr_t *)gc_roots[i]);
    }
    gc_trace_worklist();
    gobol_gc_sweep();
    gc_alloc_counter = 0;
    gc_collections++;
}

/* Force an immediate collection regardless of the allocation count. */
void gobol_gc_collect_now(void) {
    gobol_gc_collect();
}

/* Return how many allocations have happened since the last collection. */
long long gobol_gc_alloc_count(void) {
    return gc_alloc_counter;
}

/* Return the number of collections performed so far (statistics). */
long long gobol_gc_collections(void) {
    return gc_collections;
}

/* Return the total number of payload bytes reclaimed so far (statistics). */
long long gobol_gc_bytes_freed(void) {
    return gc_bytes_freed;
}
