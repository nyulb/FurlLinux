// Nothing of this exists here, and it is only a hint there.
#define MADV_HUGEPAGE 14
#define madvise(p, n, how) ((void)(p), 0)
