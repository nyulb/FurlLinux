//! What is peculiar about the files of a system, and what tests do with them.
#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use linux::*;
#[cfg(windows)]
pub use windows::*;

use std::ffi::{OsStr, OsString};
use std::sync::Mutex;

static BREAKS_OFF_AT: Mutex<Option<OsString>> = Mutex::new(None);
/// Called with every name that some listing has.
fn breaks_off_at(name: &OsStr) -> bool {
    let rings = BELL.lock().unwrap().take_if(|(bell, _)| bell == name);
    if let Some((_, what)) = rings {
        what();
    }
    BREAKS_OFF_AT.lock().unwrap().as_deref() == Some(name)
}
type Bell = (OsString, Box<dyn FnOnce() + Send>);
static BELL: Mutex<Option<Bell>> = Mutex::new(None);
/// Does something at the moment when something of this name comes in the listing of a folder, once. A file in the last of several inputs rings when all others have been listed and nothing has been read.
pub fn when_listed(name: &str, what: impl FnOnce() + Send + 'static) {
    watch_listings();
    *BELL.lock().unwrap() = Some((name.into(), Box::new(what)));
}
/// It does not have to happen any more.
pub fn never_mind() {
    *BELL.lock().unwrap() = None;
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
