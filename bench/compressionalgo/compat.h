// The calls of Linux that CompressionAlgo uses and Windows does not have.
#include <errno.h>
#include <fcntl.h>
#include <io.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
// not windows.h, which takes too many names
typedef struct { uintptr_t a, b; uint32_t low, high; void *event; } CoPlace;
__declspec(dllimport) int __stdcall ReadFile(void *, void *, uint32_t, uint32_t *, CoPlace *);
__declspec(dllimport) int __stdcall WriteFile(void *, const void *, uint32_t, uint32_t *, CoPlace *);
__declspec(dllimport) uint32_t __stdcall GetLastError(void);
#ifndef SIGHUP
#define SIGHUP SIGTERM
#endif
#ifndef SIGPIPE
#define SIGPIPE SIGTERM
#endif
#define lstat stat
// files are no text
#define open(name, flags, ...) _open(name, (flags) | _O_BINARY, ##__VA_ARGS__)
static inline ssize_t pread(int fd, void *to, size_t n, long long at) {
    CoPlace o = {.low = (uint32_t)at, .high = (uint32_t)(at >> 32)};
    uint32_t got = 0;
    if (!ReadFile((void *)_get_osfhandle(fd), to, n > 1 << 30 ? 1 << 30 : (uint32_t)n, &got, &o) && GetLastError() != 38) { errno = EIO; return -1; }
    return got;
}
static inline ssize_t pwrite(int fd, const void *from, size_t n, long long at) {
    CoPlace o = {.low = (uint32_t)at, .high = (uint32_t)(at >> 32)};
    uint32_t done = 0;
    if (!WriteFile((void *)_get_osfhandle(fd), from, n > 1 << 30 ? 1 << 30 : (uint32_t)n, &done, &o)) { errno = EIO; return -1; }
    return done;
}
// free() has to take what aligned_alloc() gives. So every block says in front of itself where it begins and how large it is. Large ones with zeros come from the system, untouched.
static inline void *co_place(char *raw, size_t align, size_t n) {
    if (!raw) return NULL;
    char *p = (char *)(((uintptr_t)raw + 32 + align - 1) & ~(uintptr_t)(align - 1));
    ((void **)p)[-1] = raw; ((size_t *)p)[-2] = n;
    return p;
}
static inline void *co_aligned(size_t align, size_t n) { if (align < 32) align = 32; return co_place((malloc)(n + align + 32), align, n); }
static inline void *co_malloc(size_t n) { return co_aligned(32, n); }
static inline void *co_calloc(size_t a, size_t b) { return b && a > SIZE_MAX / b ? NULL : co_place((calloc)(1, a * b + 64), 32, a * b); }
static inline void co_free(void *p) { if (p) (free)(((void **)p)[-1]); }
static inline void *co_realloc(void *p, size_t n) {
    if (!p) return co_malloc(n);
    size_t before = ((size_t *)p)[-2];
    void *q = co_malloc(n);
    if (q) { memcpy(q, p, before < n ? before : n); co_free(p); }
    return q;
}
static inline char *co_strndup(const char *s, size_t n) { size_t k = strnlen(s, n); char *p = co_malloc(k + 1); if (p) { memcpy(p, s, k); p[k] = 0; } return p; }
static inline char *co_realpath(const char *name, char *to) { char all[4096]; (void)to; return _fullpath(all, name, sizeof all) ? co_strndup(all, sizeof all) : NULL; }
#define realpath(name, to) co_realpath(name, to)
// only asks for room in advance
#define fallocate(fd, how, from, n) (errno = EOPNOTSUPP, -1)
#define malloc(n) co_malloc(n)
#define calloc(a, b) co_calloc(a, b)
#define realloc(p, n) co_realloc(p, n)
#define free(p) co_free(p)
#define aligned_alloc(a, n) co_aligned(a, n)
#define strndup(s, n) co_strndup(s, n)
#define strdup(s) co_strndup(s, SIZE_MAX / 2)
