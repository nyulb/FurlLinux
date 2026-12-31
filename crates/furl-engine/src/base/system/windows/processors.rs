//! Processors as Windows sees them.
use core::arch::naked_asm;

use windows_sys::Win32::Storage::FileSystem::{GetFileType, WriteFile};
use windows_sys::Win32::System::Console::{GetConsoleWindow, GetStdHandle, STD_ERROR_HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::FatalAppExitW;
use windows_sys::Win32::System::Kernel::PROCESSOR_NUMBER;
use windows_sys::Win32::System::SystemInformation::{
    CacheInstruction, GROUP_AFFINITY, GetLogicalProcessorInformationEx, GetSystemInfo, RelationCache, SYSTEM_INFO,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows_sys::Win32::System::Threading::{
    ALL_PROCESSOR_GROUPS, ExitProcess, GetActiveProcessorCount, GetCurrentProcess, GetCurrentProcessorNumberEx,
    GetCurrentThread, GetProcessAffinityMask, GetProcessGroupAffinity, SetThreadGroupAffinity,
};

use crate::base::processor::{FACTS_1, FACTS_7, FACTS_8, SAVED, TOO_OLD};
use crate::base::topology::CacheGroup;

/// Some logical processors, all of them in the same group of Windows.
#[derive(Clone, Copy, Debug)]
pub struct Processors {
    group: u16,
    mask: u64,
}
impl Processors {
    /// The one that the calling thread is running on.
    pub fn this_one() -> Self {
        let mut here = PROCESSOR_NUMBER::default();
        unsafe { GetCurrentProcessorNumberEx(&mut here) };
        Self { group: here.Group, mask: 1 << here.Number }
    }
    pub fn has(&self, other: &Self) -> bool {
        self.group == other.group && self.mask & other.mask != 0
    }
}

/// The processors this program is limited to, all of them in the same group, or 0 if there is no limit.
fn limit() -> u64 {
    let (mut ours, mut all) = (0, 0);
    unsafe {
        if GetProcessAffinityMask(GetCurrentProcess(), &mut ours, &mut all) != 0 && ours != all {
            return ours as u64;
        }
    }
    0
}

/// How many logical processors this program may use. People, and programs that keep others in check, limit some to
/// a part of them.
pub fn processor_count() -> u32 {
    let limited = limit();
    if limited != 0 {
        return limited.count_ones();
    }
    unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1)
}

/// For `cache_groups()`.
pub fn find_caches() -> Vec<CacheGroup> {
    let mut out = Vec::new();
    let limited = limit();
    let (mut count, mut own) = (1u16, 0u16);
    unsafe {
        if limited != 0 {
            GetProcessGroupAffinity(GetCurrentProcess(), &mut count, &mut own);
        }
        let mut size = 0;
        GetLogicalProcessorInformationEx(RelationCache, core::ptr::null_mut(), &mut size);
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let base = buffer.as_mut_ptr().cast::<u8>();
        if size != 0 && GetLogicalProcessorInformationEx(RelationCache, base.cast(), &mut size) != 0 {
            let mut at = 0;
            while at < size {
                let i = &*base.add(at as usize).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
                at += i.Size;
                let c = &i.Anonymous.Cache;
                if c.Level != 3 || c.Type == CacheInstruction {
                    continue;
                }
                let g = c.Anonymous.GroupMask;
                let mask = match limited {
                    0 => g.Mask as u64,
                    _ if g.Group == own => g.Mask as u64 & limited,
                    _ => 0,
                };
                if mask != 0 {
                    let processors = Processors { group: g.Group, mask };
                    out.push(CacheGroup { processors, threads: mask.count_ones(), bytes: c.CacheSize as usize });
                }
            }
        }
        if out.is_empty() {
            let mut s: SYSTEM_INFO = core::mem::zeroed();
            GetSystemInfo(&mut s);
            let mask = if limited != 0 { limited } else { s.dwActiveProcessorMask as u64 };
            let processors = Processors { group: own, mask };
            out.push(CacheGroup { processors, threads: processor_count(), bytes: 8 << 20 });
        }
    }
    out
}

/// Keeps the calling thread on the processors of a group while it lives.
pub struct StayNear {
    old: Option<GROUP_AFFINITY>,
}
impl StayNear {
    pub fn to(g: &CacheGroup) -> Self {
        let Processors { group, mask } = g.processors;
        let want = GROUP_AFFINITY { Mask: mask as usize, Group: group, Reserved: [0; 3] };
        let mut old = GROUP_AFFINITY::default();
        let changed = unsafe { SetThreadGroupAffinity(GetCurrentThread(), &want, &mut old) } != 0;
        Self { old: changed.then_some(old) }
    }
}
impl Drop for StayNear {
    fn drop(&mut self) {
        if let Some(old) = &self.old {
            unsafe { SetThreadGroupAffinity(GetCurrentThread(), old, core::ptr::null_mut()) };
        }
    }
}

// ---- whether this one is new enough

const IN_WINDOW: &str = "Furl needs a processor with AVX2 and BMI2: Intel's since 2013, AMD's since 2015. This one does not \
                         have them.";
static CONSOLE_TEXT: [u8; TOO_OLD.len()] = *TOO_OLD.as_bytes().first_chunk().unwrap();
static WINDOW_TEXT: [u16; IN_WINDOW.len() + 1] = {
    let mut wide = [0; IN_WINDOW.len() + 1];
    let mut i = 0;
    while i < IN_WINDOW.len() {
        wide[i] = IN_WINDOW.as_bytes()[i] as u16;
        i += 1;
    }
    wide
};

/// For `checks_processor!`. Does not come back if the processor is too old.
#[unsafe(naked)]
pub unsafe extern "system" fn look_at_processor() -> i32 {
    naked_asm!(
        "push rbx",
        "sub rsp, 48", // room for the functions called, their fifth parameter and a number
        "xor eax, eax",
        "xor ecx, ecx",
        "cpuid",
        "cmp eax, 7",
        "jb 2f",
        "mov eax, 1",
        "xor ecx, ecx",
        "cpuid",
        "not ecx",
        "test ecx, {facts_1}",
        "jnz 2f",
        "mov eax, 7",
        "xor ecx, ecx",
        "cpuid",
        "not ebx",
        "test ebx, {facts_7}",
        "jnz 2f",
        "mov eax, 0x80000001",
        "xor ecx, ecx",
        "cpuid",
        "not ecx",
        "test ecx, {facts_8}",
        "jnz 2f",
        // and Windows saves the wide registers, too
        "xor ecx, ecx",
        "xgetbv",
        "not eax",
        "test eax, {saved}",
        "jnz 2f",
        "xor eax, eax",
        "add rsp, 48",
        "pop rbx",
        "ret",
        "2:",
        "mov ecx, {errors}",
        "call {std_handle}",
        "mov rbx, rax",
        "call {console}",
        "test rax, rax",
        "jnz 3f",
        "mov rcx, rbx",
        "call {file_type}",
        "test eax, eax",
        "jnz 3f",
        "xor ecx, ecx",
        "lea rdx, [rip + {window_text}]",
        "call {message}",
        "jmp 4f",
        "3:",
        "mov rcx, rbx",
        "lea rdx, [rip + {console_text}]",
        "mov r8d, {console_size}",
        "lea r9, [rsp + 40]",
        "mov qword ptr [rsp + 32], 0",
        "call {write}",
        "4:",
        "mov ecx, 2",
        "call {exit}",
        "int3",
        facts_1 = const FACTS_1,
        facts_7 = const FACTS_7,
        facts_8 = const FACTS_8,
        saved = const SAVED,
        errors = const STD_ERROR_HANDLE,
        console_size = const TOO_OLD.len(),
        std_handle = sym GetStdHandle,
        console = sym GetConsoleWindow,
        file_type = sym GetFileType,
        message = sym FatalAppExitW,
        write = sym WriteFile,
        exit = sym ExitProcess,
        window_text = sym WINDOW_TEXT,
        console_text = sym CONSOLE_TEXT,
    )
}

/// The C runtime calls what stands in this section before anything else.
#[macro_export]
macro_rules! before_everything {
    ($name:ident, $f:expr) => {
        #[used]
        #[unsafe(link_section = ".CRT$XIC")]
        static $name: unsafe extern "system" fn() -> i32 = $f;
    };
}

#[cfg(test)]
mod tests {
    use core::ffi::CStr;

    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::{IsProcessorFeaturePresent, PF_XMMI64_INSTRUCTIONS_AVAILABLE};

    use super::*;

    /// Where this program has the address of a function of Windows, once for every part of it that asks for one.
    fn places_of(function: &CStr) -> Vec<*mut usize> {
        let base = unsafe { GetModuleHandleW(core::ptr::null()) }.cast::<u8>();
        let number = |at: usize| unsafe { base.add(at).cast::<u32>().read_unaligned() } as usize;
        let mut found = Vec::new();
        // the second table behind the header has the libraries, 20 bytes each: the names of their functions, and where the addresses are
        let mut library = number(number(60) + 144);
        while number(library + 16) != 0 {
            let (names, addresses) = (number(library), number(library + 16));
            let name = |i: usize| unsafe { base.add(names + 8 * i).cast::<u64>().read() } as usize;
            for i in (0..).take_while(|&i| name(i) != 0) {
                // with the first bit it has a number and no name
                if name(i) >> 63 == 0 && unsafe { CStr::from_ptr(base.add(name(i) + 2).cast()) } == function {
                    found.push(unsafe { base.add(addresses + 8 * i) }.cast());
                }
            }
            library += 20;
        }
        found
    }

    /// Before version 2004 Windows 10 says of every processor that it has no AVX2 (`IsProcessorFeaturePresent`), and Furl did not start there. The Windows here says no to everything, and that must not
    /// matter: only what the processor says, and what the system saves of it.
    #[test]
    fn a_windows_that_does_not_know_avx2() {
        extern "system" fn no(_: u32) -> i32 {
            0
        }
        let put = |place: *mut usize, function: usize| unsafe {
            let mut rights = 0;
            assert!(VirtualProtect(place.cast(), 8, PAGE_READWRITE, &mut rights) != 0);
            let before = place.replace(function);
            VirtualProtect(place.cast(), 8, rights, &mut rights);
            before
        };
        let places = places_of(c"IsProcessorFeaturePresent");
        let before: Vec<usize> = places.iter().map(|&p| put(p, no as *const () as usize)).collect();
        let knows_sse2 = unsafe { IsProcessorFeaturePresent(PF_XMMI64_INSTRUCTIONS_AVAILABLE) };
        let good = unsafe { look_at_processor() }; // which ends the program if it is not
        places.iter().zip(before).for_each(|(&p, function)| _ = put(p, function));
        assert_eq!((knows_sse2, good), (0, 0));
    }
}
