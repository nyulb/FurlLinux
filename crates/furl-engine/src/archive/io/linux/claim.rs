//! What copies of Furl on the same PC agree on, whoever runs them.
//!
//! Each of these is a socket with a name that begins with a zero byte. Such a name is no file: it takes no rights, no folder has to be writable for it, and it is free again as soon as the program that has it
//! ends, however that happens. Only one can have it at a time. Nobody ever connects to it. Containers with a network of their own have names of their own.
use core::mem::{offset_of, zeroed};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::Arc;
use std::time::{Duration, Instant};

use libc::*;

use super::last_code;

/// An error if somebody else has it, or nobody can have one here.
fn take(name: &str) -> core::result::Result<OwnedFd, u32> {
    let socket = unsafe { socket(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC, 0) };
    if socket < 0 {
        return Err(last_code());
    }
    let socket = unsafe { OwnedFd::from_raw_fd(socket) };
    let mut place: sockaddr_un = unsafe { zeroed() };
    place.sun_family = AF_UNIX as _;
    for (to, &from) in place.sun_path[1..].iter_mut().zip(name.as_bytes()) {
        *to = from as _;
    }
    let size = offset_of!(sockaddr_un, sun_path) + 1 + name.len();
    match unsafe { bind(socket.as_raw_fd(), (&raw const place).cast(), size as _) } {
        0 => Ok(socket),
        _ => Err(last_code()),
    }
}

/// Whoever has this is the only one who changes or replaces a file. It says so for as long as anybody has a copy of it, also while the file itself is closed.
#[derive(Clone)]
pub struct Claim {
    /// None: there are no such names here, and only locks keep others away.
    _name: Option<Arc<OwnedFd>>,
}
impl Claim {
    /// None if somebody else has it.
    pub fn to(disk: u64, file: u64) -> Option<Self> {
        match take(&format!("furl changes {disk:x}-{file:x}")) {
            Ok(name) => Some(Self { _name: Some(Arc::new(name)) }),
            Err(e) if e == EADDRINUSE as u32 => None,
            Err(_) => Some(Self { _name: None }),
        }
    }
}

/// Of all copies of Furl on this PC only one at a time looks whether a place is free, or still has the same file, and then takes it.
pub struct Turn {
    _name: Option<OwnedFd>,
}
impl Turn {
    /// Goes on without it if somebody else keeps it for too long: that takes a moment, so whoever does has stopped, or is no Furl.
    pub fn take() -> Self {
        Self::called("furl replaces an archive")
    }
    fn called(name: &str) -> Self {
        let begin = Instant::now();
        loop {
            match take(name) {
                Err(e) if e == EADDRINUSE as u32 && begin.elapsed() < Duration::from_secs(5) => {
                    std::thread::sleep(Duration::from_millis(1));
                }
                got => return Self { _name: got.ok() },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let of = |file| Claim::to(u64::MAX, u64::from(std::process::id()) << 32 | file);
        let first = of(1).unwrap();
        assert!(first._name.is_some(), "there are no such names here");
        assert!(of(1).is_none() && of(2).is_some());
        let copy = first.clone();
        drop(first);
        assert!(of(1).is_none(), "somebody still has it");
        drop(copy);
        assert!(of(1).is_some());
        // whoever keeps the turn for himself does not keep others away for ever
        let turn = || Turn::called(&format!("furl tests {}", std::process::id()));
        let kept = turn();
        let begin = Instant::now();
        drop(turn());
        assert!((5..20).contains(&begin.elapsed().as_secs()), "{:?}", begin.elapsed());
        drop(kept);
        let begin = Instant::now();
        drop(turn());
        assert!(begin.elapsed().as_secs() < 5);
    }
}
