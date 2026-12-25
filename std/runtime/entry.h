/*
 * entry.h — Entry point (wraps gbl_main → main).
 */
#ifndef GOBOL_RT_ENTRY_H
#define GOBOL_RT_ENTRY_H

extern long long gbl_main(void);
void gobol_panic(const char *msg);
void gobol_panic_div_zero(void);
void gobol_panic_overflow(void);
long long gobol_iadd(long long a, long long b);
long long gobol_isub(long long a, long long b);
long long gobol_imul(long long a, long long b);
void gobol_exit(long long code);
long long gobol_args_count(void);
char *gobol_args_get(long long index);

#endif /* GOBOL_RT_ENTRY_H */
