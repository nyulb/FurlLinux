//! Other programs, as far as the app has to know them.
use std::path::Path;

/// Whether both mean the same place, however they are written.
pub fn same_place(a: &Path, b: &Path) -> bool {
    a == b || a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
}
