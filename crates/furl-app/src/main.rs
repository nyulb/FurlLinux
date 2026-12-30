//! Entry point: the command line, and handing files to a window that is already collecting them.
// The tests are a console program: whatever they start uses their console. Without one Windows opens a window for each console program.
#![cfg_attr(not(test), windows_subsystem = "windows")]
// Some of it is only there for the tools in dev/; with them the compiler knows best what nobody needs.
#![cfg_attr(not(feature = "mock"), allow(dead_code))]
#[macro_use]
mod base;
mod core;
#[cfg(feature = "dev")]
mod dev;
mod engine;
#[cfg(windows)]
mod extractor;
mod gfx;
mod shell;
mod ui;
#[cfg_attr(feature = "mock", allow(dead_code))]
mod update;
mod views;

#[cfg(target_os = "linux")]
#[path = "shell/linux/start.rs"]
mod start;
#[cfg(windows)]
mod start;

furl_engine::checks_processor!();

/// This is built as the program in front of self-extracting archives. Whatever leads to the rest of the app is cut off where it says so,
/// and the compiler leaves out what nobody can reach.
pub const EXTRACTOR: bool = cfg!(feature = "extractor");

fn main() {
    std::process::exit(start::run());
}
