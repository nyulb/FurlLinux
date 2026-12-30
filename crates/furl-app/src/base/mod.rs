//! What needs neither a window nor the engine.
#[macro_use]
pub mod words;
pub mod format;
pub mod geom;
#[cfg(windows)]
pub mod here;
pub mod kinds;
#[cfg(target_os = "linux")]
pub mod linux;

/// As it is called where the app speaks of it.
pub const SYSTEM: &str = if cfg!(windows) { "Windows" } else { "Linux" };

/// Tests and pictures write paths as Windows has them. On Linux `D:\a\b` is `/D/a/b` for them.
#[cfg(any(test, feature = "dev"))]
pub mod paths {
    /// For what is only put together when it runs.
    pub fn native(path: String) -> String {
        if cfg!(windows) { path } else { format!("/{}", path.replacen(':', "", 1).replace('\\', "/")) }
    }
    pub const fn turned<const N: usize>(path: &str) -> [u8; N] {
        let (from, mut out, mut i) = (path.as_bytes(), [0; N], 0);
        let drive = N > 1 && from[1] == b':';
        while i < N {
            out[i] = if from[i] == b'\\' { b'/' } else { from[i] };
            i += 1;
        }
        if drive {
            (out[0], out[1]) = (b'/', from[0]);
        }
        out
    }
    macro_rules! native_path {
        ($path:literal) => {
            const {
                if cfg!(windows) {
                    $path
                } else {
                    const TURNED: [u8; $path.len()] = $crate::base::paths::turned($path);
                    match std::str::from_utf8(&TURNED) {
                        Ok(path) => path,
                        Err(_) => panic!(),
                    }
                }
            }
        };
    }
    pub(crate) use native_path as native;
}
