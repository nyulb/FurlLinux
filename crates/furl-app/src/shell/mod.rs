//! The system around the app: its window, Explorer or the desktop, drag and drop, screen readers.
#[cfg(windows)]
pub mod accessibility;
#[cfg(target_os = "linux")]
#[path = "linux/desktop.rs"]
pub mod desktop;
#[cfg(windows)]
pub mod drag_drop;
#[cfg_attr(not(windows), allow(dead_code))] // tests know the registry on every system
pub mod explorer;
#[cfg(windows)]
pub mod old_copy;
#[cfg_attr(target_os = "linux", path = "linux/platform.rs")]
pub mod platform;
#[cfg_attr(target_os = "linux", path = "linux/processes.rs")]
pub mod processes;
#[cfg(target_os = "linux")]
#[path = "linux/wayland.rs"]
pub mod wayland;
#[cfg_attr(target_os = "linux", path = "linux/window.rs")]
pub mod window;
