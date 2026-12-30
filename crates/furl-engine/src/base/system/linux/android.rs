//! What the C library of Android has as well, from version 9 on, and the crate `libc` does not know of.
#![allow(non_camel_case_types)]
use core::ffi::{c_char, c_int, c_void};

pub type iconv_t = *mut c_void;
pub const CODESET: c_int = 1;

unsafe extern "C" {
    // It only knows Unicode and ASCII, and says so of everything else.
    pub fn iconv_open(to: *const c_char, from: *const c_char) -> iconv_t;
    pub fn iconv(
        with: iconv_t, from: *mut *mut c_char, left: *mut usize, to: *mut *mut c_char, room: *mut usize,
    ) -> usize;
    pub fn iconv_close(with: iconv_t) -> c_int;
    pub fn nl_langinfo(what: c_int) -> *mut c_char;
}
