//! Threads of Windows.
use core::arch::x86_64::_rdtsc;
use core::sync::atomic::AtomicU32;
use std::time::Instant;

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, INFINITE, SetThreadPriority, THREAD_PRIORITY_HIGHEST, WaitOnAddress, WakeByAddressAll,
};
use windows_sys::Win32::System::WindowsProgramming::QueryThreadCycleTime;

/// Sleeps until somebody calls `wake_all()` for this place, unless something else than `value` stands there by now. It may wake up for no
/// reason.
pub fn sleep_on(place: &AtomicU32, value: u32) {
    unsafe { WaitOnAddress(place.as_ptr().cast(), (&raw const value).cast(), 4, INFINITE) };
}
/// Nobody looks at what stands there: it may be gone already.
pub fn wake_all(place: *const AtomicU32) {
    unsafe { WakeByAddressAll(place.cast()) };
}

/// For a thread that has hardly anything to do itself, but others wait for it: all processors are busy, and without this it might only get
/// its turn when somebody else's is over.
pub fn raise_priority() {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

/// How long the calling thread has been running, in units of its own ...
pub fn thread_time() -> u64 {
    let mut n = 0;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut n) };
    n
}
/// ... and how many of these are a millisecond. This has to exist for some time before anybody asks.
pub struct ThreadClock {
    zero: Instant,
    cycles: u64,
}
impl ThreadClock {
    pub fn new() -> Self {
        Self { zero: Instant::now(), cycles: unsafe { _rdtsc() } }
    }
    pub fn per_millisecond(&self) -> f64 {
        (unsafe { _rdtsc() } - self.cycles) as f64 / (self.zero.elapsed().as_secs_f64() * 1e3)
    }
}

#[cfg(not(furl_sanitized))]
unsafe extern "C" {
    /// Of the C runtime, which is part of every program that Rust makes for Windows. Null if there is no memory.
    fn __vcrt_getptd_noexit() -> *mut core::ffi::c_void;
}
/// AddressSanitizer brings another C runtime along (`tools/sanitize.py`), which does not have it.
#[cfg(furl_sanitized)]
unsafe fn __vcrt_getptd_noexit() -> *mut core::ffi::c_void {
    core::ptr::dangling_mut()
}
/// Whether this thread can unwind, however little memory there is later. The C runtime keeps a record for each thread that ever does. It makes that when the thread unwinds for the first time, and ends
/// the whole program if there is no memory for it: just when a thread unwinds because it has got none.
pub fn can_unwind() -> bool {
    thread_local!(static READY: core::cell::Cell<bool> = const { core::cell::Cell::new(false) });
    READY.get() || {
        let ready = !unsafe { __vcrt_getptd_noexit() }.is_null();
        READY.set(ready);
        ready
    }
}
