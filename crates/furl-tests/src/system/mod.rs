//! What is peculiar about the files of a system, and what tests do with them.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(windows)]
pub use windows::*;

use std::ffi::{OsStr, OsString};
use std::sync::Mutex;

static BREAKS_OFF_AT: Mutex<Option<OsString>> = Mutex::new(None);
fn breaks_off_at(name: &OsStr) -> bool {
    BREAKS_OFF_AT.lock().unwrap().as_deref() == Some(name)
}
/// As long as this lives the listing of a folder ends with an error where something of this name would come, as when a connection is lost. What comes before that has been told by then.
pub struct BrokenListing;
impl BrokenListing {
    pub fn at(name: &str) -> Self {
        watch_listings();
        *BREAKS_OFF_AT.lock().unwrap() = Some(name.into());
        Self
    }
}
impl Drop for BrokenListing {
    fn drop(&mut self) {
        *BREAKS_OFF_AT.lock().unwrap() = None;
    }
}
