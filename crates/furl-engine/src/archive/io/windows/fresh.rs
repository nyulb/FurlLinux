//! What files say about themselves, for many of them.
//!
//! Folders have sizes and dates of their own for the files in them. They only follow when a file is closed, and only under the name by which it was open: what was written through another name (a hard
//! link), or what somebody still has open to write, looks there as it was before.
use core::ffi::c_void;
use core::mem::transmute;
use core::ptr::null;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_TRAVERSE, OPEN_EXISTING,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::core::{s, w};

use super::mapping::run_by;
use super::{File, facts_of, name_for};
use crate::Result;
use crate::base::heap;

/// UNICODE_STRING; the sizes are bytes
#[repr(C)]
struct Text {
    size: u16,
    room: u16,
    text: *const u16,
}
/// OBJECT_ATTRIBUTES
#[repr(C)]
struct Which {
    size: u32,
    folder: HANDLE,
    name: *const Text,
    attributes: u32,
    security: *const c_void,
    quality: *const c_void,
}
/// FILE_STAT_INFORMATION
#[repr(C)]
#[derive(Default)]
struct Stat {
    id: i64,
    /// Created, last read, last written, last changed.
    times: [i64; 4],
    allocated: i64,
    size: i64,
    attributes: u32,
    tag: u32,
    names: u32,
    access: u32,
}
/// There since Windows 10 1709. It takes a quarter of the time of GetFileAttributesExW, as it opens nothing.
type Query = unsafe extern "system" fn(*const Which, *mut c_void, *mut c_void, u32, u32) -> i32;
fn query() -> Option<Query> {
    static QUERY: OnceLock<Option<Query>> = OnceLock::new();
    *QUERY.get_or_init(|| unsafe {
        transmute(GetProcAddress(GetModuleHandleW(w!("ntdll.dll")), s!("NtQueryInformationByName")))
    })
}

/// Asks files that lie in the same folder.
pub struct Fresh {
    /// None: they are asked one by one in the usual way. Only the drivers of Windows itself are asked in the other one: those of others get rarer ways wrong.
    folder: Option<(OwnedHandle, Query)>,
}
impl Fresh {
    pub fn new(folder: &Path) -> Self {
        let open = || {
            let query = query()?;
            let flags = FILE_FLAG_BACKUP_SEMANTICS;
            let folder = File::open_handle(&name_for(folder), FILE_TRAVERSE, File::ALL, OPEN_EXISTING, flags)?;
            let is_known = |driver| run_by(folder.as_raw_handle(), driver);
            (is_known(r"\FileSystem\Ntfs") || is_known(r"\FileSystem\ReFS")).then_some((folder, query))
        };
        Self { folder: open() }
    }
    /// Size and date of a file in there, or of what a link leads to.
    pub fn ask(&self, path: &Path) -> Result<(u64, u64)> {
        match self.ask_quickly(path) {
            Some(x) => Ok(x),
            None => facts_of(path).map(|facts| (facts.size, facts.modified)),
        }
    }
    fn ask_quickly(&self, path: &Path) -> Option<(u64, u64)> {
        const WHAT: u32 = 68; // FileStatInformation
        const ANY_CASE: u32 = 0x40; // OBJ_CASE_INSENSITIVE
        const NONE: u32 = FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT;
        let (folder, query) = self.folder.as_ref()?;
        let name: Vec<u16> = heap::gather(path.file_name()?.encode_wide());
        let size = u16::try_from(2 * name.len()).ok()?;
        let name = Text { size, room: size, text: name.as_ptr() };
        let which = Which {
            size: size_of::<Which>() as u32,
            folder: folder.as_raw_handle(),
            name: &name,
            attributes: ANY_CASE,
            security: null(),
            quality: null(),
        };
        let (mut status, mut stat) = ([0usize; 2], Stat::default());
        let size = size_of::<Stat>() as u32;
        let done = unsafe { query(&which, status.as_mut_ptr().cast(), (&raw mut stat).cast(), size, WHAT) };
        (done == 0 && stat.attributes & NONE == 0).then_some((stat.size as u64, stat.times[2] as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_folders_do_not_know() {
        let folder = std::env::temp_dir().join(format!("furl-fresh-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("in")).unwrap();
        let (one, other) = (folder.join("in/one \u{e4}"), folder.join("other"));
        std::fs::write(&one, "old").unwrap();
        std::fs::hard_link(&one, &other).unwrap();
        std::fs::write(&other, "written through its other name").unwrap();
        let fresh = Fresh::new(&folder.join("in"));
        assert_eq!(fresh.folder.is_some(), query().is_some(), "this is no ordinary disk");
        let want = facts_of(&other).unwrap();
        assert_eq!(want.size, 30);
        for fresh in [fresh, Fresh { folder: None }] {
            assert_eq!(fresh.ask(&one).unwrap(), (want.size, want.modified));
            assert!(fresh.ask(&folder.join("in/none")).is_err());
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
