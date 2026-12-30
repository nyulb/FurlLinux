//! What the fuzzer needs of the system, and how it gets between that and the engine.
#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use linux::*;
#[cfg(windows)]
pub use windows::*;
