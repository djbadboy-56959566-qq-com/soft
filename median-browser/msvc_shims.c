/* Shims for the few MSVC C++ runtime symbols that Microsoft's
 * WebView2LoaderStatic.lib references, so it can static-link into a
 * MinGW (zig cc) exe without a VC++ runtime dependency and without a
 * sidecar WebView2Loader.dll. Only these symbols were undefined:
 * _Init_thread_*, __security_cookie/check, operator new/delete, std::nothrow.
 */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <limits.h>
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

/* Thread-safe function-local statics, MSVC protocol: guard is 0 before,
 * -1 while one thread initialises it, then the epoch it was done in.
 * Compiled code compares its guard against _Init_thread_epoch (TLS). */
__thread int _Init_thread_epoch = INT_MIN;
static int init_global_epoch = INT_MIN;
static SRWLOCK init_lock = SRWLOCK_INIT;
static CONDITION_VARIABLE init_done = CONDITION_VARIABLE_INIT;

void _Init_thread_header(int *once) {
    AcquireSRWLockExclusive(&init_lock);
    if (*once == 0) {
        *once = -1; /* this thread initialises it */
    } else {
        while (*once == -1) {
            SleepConditionVariableSRW(&init_done, &init_lock, 100, 0);
            if (*once == 0) { /* initialiser aborted: this thread tries */
                *once = -1;
                ReleaseSRWLockExclusive(&init_lock);
                return;
            }
        }
        _Init_thread_epoch = init_global_epoch;
    }
    ReleaseSRWLockExclusive(&init_lock);
}

void _Init_thread_footer(int *once) {
    AcquireSRWLockExclusive(&init_lock);
    ++init_global_epoch;
    *once = init_global_epoch;
    _Init_thread_epoch = init_global_epoch;
    ReleaseSRWLockExclusive(&init_lock);
    WakeAllConditionVariable(&init_done);
}

void _Init_thread_abort(int *once) {
    AcquireSRWLockExclusive(&init_lock);
    *once = 0;
    ReleaseSRWLockExclusive(&init_lock);
    WakeAllConditionVariable(&init_done);
}

/* /GS stack cookie. Fixed default value; check must match. */
uintptr_t __security_cookie = (uintptr_t)0x2B992DDFA23249D6ULL;

void __security_check_cookie(uintptr_t cookie) {
    if (cookie != __security_cookie) {
        abort();
    }
}

/* MSVC-mangled C++ allocation operators used by the loader. */
const unsigned char dj_nothrow_obj
    __asm__("?nothrow@std@@3Unothrow_t@1@B") = 0;

void *dj_operator_new_nothrow(size_t size, const void *nothrow_tag)
    __asm__("??2@YAPEAX_KAEBUnothrow_t@std@@@Z");
void *dj_operator_new_nothrow(size_t size, const void *nothrow_tag) {
    (void)nothrow_tag;
    return malloc(size ? size : 1);
}

void *dj_operator_new_array(size_t size) __asm__("??_U@YAPEAX_K@Z");
void *dj_operator_new_array(size_t size) {
    void *p = malloc(size ? size : 1);
    if (!p) abort(); /* throwing new: no bad_alloc machinery here */
    return p;
}

void dj_operator_delete_sized(void *p, size_t size) __asm__("??3@YAXPEAX_K@Z");
void dj_operator_delete_sized(void *p, size_t size) {
    (void)size;
    free(p);
}

void dj_operator_delete_array(void *p) __asm__("??_V@YAXPEAX@Z");
void dj_operator_delete_array(void *p) {
    free(p);
}

/* --- Eliminate risky static imports on stripped Windows ---
 * WaitOnAddress/WakeByAddress* normally import from
 * api-ms-win-core-synch-l1-2-0.dll (synchronization.dll) and
 * RoOriginateErrorW from api-ms-win-core-winrt-error-l1-1-0.dll.
 * If a stripped system removed those, the process dies before main
 * with no window and no log. Linker --wrap (see zigcc-x64.sh) routes
 * references to these local implementations instead.
 *
 * WaitOnAddress: single global lock/condvar + generation counter.
 * Any WakeByAddress bumps the generation and wakes everyone;
 * spurious wakeups are allowed by the API and Rust's futex loops
 * re-check their atomic state. Timeout returns FALSE/ERROR_TIMEOUT. */
static SRWLOCK futex_lock = SRWLOCK_INIT;
static CONDITION_VARIABLE futex_cv = CONDITION_VARIABLE_INIT;
static unsigned long long futex_generation = 0;

static int futex_value_differs(const void *address, const void *compare,
                               size_t size) {
    switch (size) {
    case 1:
        return *(const volatile unsigned char *)address !=
               *(const unsigned char *)compare;
    case 2:
        return *(const volatile unsigned short *)address !=
               *(const unsigned short *)compare;
    case 4:
        return *(const volatile unsigned int *)address !=
               *(const unsigned int *)compare;
    case 8:
        return *(const volatile unsigned long long *)address !=
               *(const unsigned long long *)compare;
    default:
        return 1;
    }
}

int WaitOnAddress(volatile void *address, void *compare, size_t size,
                         unsigned long timeout_ms) {
    AcquireSRWLockExclusive(&futex_lock);
    if (futex_value_differs(address, compare, size)) {
        ReleaseSRWLockExclusive(&futex_lock);
        return 1;
    }
    unsigned long long gen = futex_generation;
    unsigned long long start = GetTickCount64();
    for (;;) {
        unsigned long slice = timeout_ms;
        if (timeout_ms != 0xFFFFFFFFUL) {
            unsigned long long elapsed = GetTickCount64() - start;
            if (elapsed >= timeout_ms) {
                ReleaseSRWLockExclusive(&futex_lock);
                SetLastError(1460); /* ERROR_TIMEOUT */
                return 0;
            }
            slice = (unsigned long)(timeout_ms - elapsed);
        }
        int ok = SleepConditionVariableSRW(&futex_cv, &futex_lock, slice, 0);
        if (futex_generation != gen ||
            futex_value_differs(address, compare, size)) {
            ReleaseSRWLockExclusive(&futex_lock);
            return 1;
        }
        if (!ok && GetLastError() == 1460 && timeout_ms != 0xFFFFFFFFUL) {
            ReleaseSRWLockExclusive(&futex_lock);
            SetLastError(1460);
            return 0;
        }
    }
}

static void futex_wake(void) {
    AcquireSRWLockExclusive(&futex_lock);
    ++futex_generation;
    ReleaseSRWLockExclusive(&futex_lock);
    WakeAllConditionVariable(&futex_cv);
}

void WakeByAddressSingle(void *address) {
    (void)address;
    futex_wake();
}

void WakeByAddressAll(void *address) {
    (void)address;
    futex_wake();
}

/* windows-core only uses this to originate error info; a no-op is fine. */
int RoOriginateErrorW(long hr, unsigned int cch,
                             const wchar_t *message) {
    (void)hr;
    (void)cch;
    (void)message;
    return 1;
}
