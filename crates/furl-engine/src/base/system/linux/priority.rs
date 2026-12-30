//! How much this process stands in the way of others.
use libc::{PRIO_PROCESS, SYS_ioprio_set, setpriority, syscall};

/// This process takes the processor and the disk only while nobody else wants them. Here it only counts for the calling thread and those that it starts later on, and nobody but an administrator
/// can take it back: so it is something to begin with.
pub fn run_in_background(on: bool) {
    const OF_PROCESS: i32 = 1;
    const ONLY_WHEN_IDLE: i32 = 3 << 13;
    if on {
        unsafe {
            setpriority(PRIO_PROCESS, 0, 19);
            syscall(SYS_ioprio_set, OF_PROCESS, 0, ONLY_WHEN_IDLE);
        }
    }
}

/// Every desktop has its own way to say that here, and servers do not sleep.
pub fn stay_awake(_: bool) {}
