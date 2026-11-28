/*
 * gc.h — Conservative mark-sweep garbage collector.
 *
 * The collector runs automatically: every gobol_gc_alloc() bumps an
 * allocation counter, and once it crosses GOBOL_GC_THRESHOLD the next
 * allocation triggers a collection.  Reachability is computed by
 * conservatively scanning the callee-saved registers, the C stack up to
 * the base recorded via gobol_gc_set_stack_base() (called by entry.c), the
 * root slots registered via gobol_gc_register_root() (module-level
 * globals), and the GC heap itself, then sweeping unmarked blocks.
 *
 * Limitations:
 *   - Only the main thread's stack is scanned; gobol_thread_spawn()
 *     disables automatic collection for the rest of the process.
 *   - Blocks referenced only from memory the collector cannot scan
 *     (e.g. structs allocated under #![no_gc]) must additionally be
 *     reachable from the stack, another GC block, or a registered root.
 */
#ifndef GOBOL_RT_GC_H
#define GOBOL_RT_GC_H

/* Allocation — returns a pointer to the usable payload. Automatically
 * triggers a collection once GOBOL_GC_THRESHOLD allocations have built up. */
void *gobol_gc_alloc(long long size);

/* Manual root marking (in addition to the automatic conservative scan). */
void  gobol_gc_mark(void *ptr);

/* Register a permanent root slot whose *content* is scanned each cycle
 * (used for module-level mutable globals). */
void  gobol_gc_register_root(void *slot);

/* Record the highest stack address to scan. Called once by the C entry
 * point before any Gobol code runs. */
void  gobol_gc_set_stack_base(void *approx_top);

/* Disable automatic collection (called once a second thread is spawned). */
void  gobol_gc_disable_auto(void);

/* Sweep phase — free all unmarked blocks and reset marks. */
void  gobol_gc_sweep(void);

/* Full collection (conservative mark + trace + sweep). */
void  gobol_gc_collect(void);

/* Force an immediate collection regardless of the threshold. */
void  gobol_gc_collect_now(void);

/* Reset the collector state (called at program start). */
void  gobol_gc_reset(void);

/* Return current allocation count (for debugging / statistics). */
long long gobol_gc_alloc_count(void);

/* Statistics: number of collections performed so far. */
long long gobol_gc_collections(void);

/* Statistics: total payload bytes reclaimed so far. */
long long gobol_gc_bytes_freed(void);

/* GC trigger threshold — collection runs after this many allocations
 * unless explicitly triggered sooner. */
#ifndef GOBOL_GC_THRESHOLD
#define GOBOL_GC_THRESHOLD 1024
#endif

#endif /* GOBOL_RT_GC_H */
