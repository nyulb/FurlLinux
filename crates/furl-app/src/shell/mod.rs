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
#[cfg(windows)]
pub mod package;
#[cfg_attr(target_os = "linux", path = "linux/platform.rs")]
pub mod platform;
#[cfg_attr(target_os = "linux", path = "linux/processes.rs")]
pub mod processes;
pub mod selection;
#[cfg(target_os = "linux")]
#[path = "linux/wayland.rs"]
pub mod wayland;
#[cfg_attr(target_os = "linux", path = "linux/window.rs")]
pub mod window;

/// Without a console of its own the test program would have Windows open a window for every console program that a test starts, see `main.rs`.
#[cfg(windows)]
#[test]
fn tests_have_a_console() {
    assert_ne!(unsafe { windows::Win32::System::Console::GetConsoleCP() }, 0);
}

/// For tests that ask Windows for something by way of COM, each in a thread of its own. When the last of them comes to its end, Windows shuts COM down. Whoever asks for something at that
/// moment is refused, and the shell ends the whole program then. So the first one keeps it until the end. The app itself has it for as long as it runs.
#[cfg(all(test, windows))]
fn keep_com() {
    static KEPT: std::sync::Once = std::sync::Once::new();
    KEPT.call_once(|| _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() }.unwrap());
}
