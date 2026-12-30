//! Libraries (DLLs) that are only loaded when somebody needs them.
use core::ffi::{CStr, c_void};
use core::ptr::null_mut;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW, SetDllDirectoryW,
};
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW};
use windows_sys::core::w;

/// A library that stays loaded.
#[derive(Clone, Copy)]
pub struct Library(*mut c_void);
unsafe impl Send for Library {}
unsafe impl Sync for Library {}
impl Library {
    /// One that is a part of the system, and only from its own folder.
    pub fn of_system(name: &str) -> Option<Self> {
        Self::load(Path::new(name), LOAD_LIBRARY_SEARCH_SYSTEM32)
    }
    /// One that lies somewhere, and may need others from beside it.
    pub fn at(path: &Path) -> Option<Self> {
        Self::load(path, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
    }
    fn load(path: &Path, flags: u32) -> Option<Self> {
        use std::os::windows::ffi::OsStrExt;
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let module = unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), flags) };
        (!module.is_null()).then_some(Self(module))
    }
    /// A function of it.
    ///
    /// # Safety
    /// F is a pointer to a function of that kind.
    pub unsafe fn find<F: Copy>(&self, name: &CStr) -> Option<F> {
        const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
        GetProcAddress(self.0, name.as_ptr().cast()).map(|f| core::mem::transmute_copy::<_, F>(&f))
    }
}

/// The first thing that a program does. Furl itself loads nothing by its bare name, but drivers of graphics cards and what other programs have added to Explorer do. If Windows does not have it, it would
/// also look in the current folder, and that is where the archive lies that somebody has got from anywhere.
pub fn load_nothing_from_current_folder() {
    unsafe { SetDllDirectoryW(w!("")) };
}

/// The library for archives of other kinds that Windows itself has had since 2018: libarchive. It also serves Explorer and tar.exe.
pub fn libarchive() -> Option<Library> {
    Library::of_system("archiveint.dll")
}
pub const NO_LIBARCHIVE: &str = "This version of Windows has no support for archives of this kind.";
// What to say about kinds that it can only open. That of Windows 10 packs with nothing but DEFLATE.
pub const NEEDS_7ZIP: &str = "This version of Windows cannot make archives of this kind by itself. Furl needs its own file 7z.dll for that, and it is missing.";
pub const NEEDS_ZSTD: &str = "This version of Windows cannot make TAR.ZST archives. That takes Windows 11.";
/// The library of 7-Zip: the one beside this program, or where 7-Zip is installed, according to the part of the registry that only
/// administrators can write to.
pub fn library_of_7zip() -> Option<Library> {
    let own = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()));
    let installed = [w!("Path64"), w!("Path")].into_iter().find_map(|name| {
        let mut path = [0u16; 260];
        let mut size = size_of_val(&path) as u32;
        let (key, flags) = (w!("SOFTWARE\\7-Zip"), RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY);
        let to = path.as_mut_ptr().cast();
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, name, flags, null_mut(), to, &mut size) };
        let end = path.iter().position(|&c| c == 0)?;
        (r == ERROR_SUCCESS && end != 0).then(|| PathBuf::from(String::from_utf16_lossy(&path[..end])))
    });
    own.into_iter().chain(installed).find_map(|folder| Library::at(&folder.join("7z.dll")))
}
/// How much a value of 7-Zip can hold (PROPVARIANT), in units of 8 bytes.
pub const WORDS_OF_VALUE: usize = 2;

/// How libarchive has the mode of a file.
pub type Mode = u16;
/// Letters as the libraries of this system write them.
pub type Wide = u16;
/// With a zero at the end.
pub fn to_wide(s: &str) -> Vec<Wide> {
    s.encode_utf16().chain([0]).collect()
}
pub fn from_wide(s: &[Wide]) -> String {
    String::from_utf16_lossy(s)
}

/// The functions for texts that own their memory, which 7-Zip hands around. They are in a library of Windows.
#[derive(Clone, Copy)]
pub struct OwnedTexts {
    make: unsafe extern "system" fn(*const Wide, u32) -> *const Wide,
    size: unsafe extern "system" fn(*const Wide) -> u32,
    free: unsafe extern "system" fn(*const Wide),
}
impl OwnedTexts {
    pub fn get() -> Option<Self> {
        let library = Library::of_system("oleaut32.dll")?;
        unsafe {
            Some(Self {
                make: library.find(c"SysAllocStringLen")?,
                size: library.find(c"SysStringLen")?,
                free: library.find(c"SysFreeString")?,
            })
        }
    }
    /// Null if there is no memory.
    pub fn make(&self, s: &str) -> *const Wide {
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe { (self.make)(wide.as_ptr(), wide.len() as u32) }
    }
    /// # Safety
    /// It is one of these texts.
    pub unsafe fn read(&self, text: *const Wide) -> String {
        from_wide(core::slice::from_raw_parts(text, (self.size)(text) as usize))
    }
    /// # Safety
    /// It is one of these texts, and nobody uses it any more. Null is fine.
    pub unsafe fn free(&self, text: *const Wide) {
        (self.free)(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

    /// In a process of its own, whose current folder has a library that nobody else has.
    #[test]
    fn a_library_in_the_current_folder() {
        const HERE: &str = "FURL_TEST_HERE";
        if std::env::var_os(HERE).is_some() {
            let load = || unsafe { LoadLibraryW(w!("furl-planted.dll")) };
            let found = load();
            assert!(!found.is_null(), "Windows looks there if nobody has forbidden it");
            unsafe { FreeLibrary(found) };
            load_nothing_from_current_folder();
            assert!(load().is_null(), "it is still loaded from there");
            return;
        }
        let folder = std::env::temp_dir().join(format!("furl-planted-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let some = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32\\version.dll");
        std::fs::copy(some, folder.join("furl-planted.dll")).unwrap();
        let test = concat!(module_path!(), "::a_library_in_the_current_folder").split_once("::").unwrap().1;
        let done = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test])
            .current_dir(&folder)
            .env(HERE, "1")
            .output()
            .unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(done.status.success() && said.contains("1 passed"), "{said}");
    }
}
