//! A system that fails. The calls of this program into the system are led through functions that fail on demand (`system`), as with a bad disk, a
//! lost connection or too little memory, and single pages of mapped files cannot be read or written.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicUsize, Ordering::Relaxed};

use furl_engine::base::{heap, memory};

use crate::system;

/// Calls into the system since `begin()`, and the one that fails.
static COUNT: AtomicI64 = AtomicI64::new(0);
static FAILS_AT: AtomicI64 = AtomicI64::new(-1);
/// Whether the next one fails as well.
static TWICE: AtomicBool = AtomicBool::new(false);
static FAILED: Mutex<&str> = Mutex::new("");
/// Pages of the mappings since then, one behind the other, and the bad one.
static PAGES: AtomicI64 = AtomicI64::new(0);
static BAD_PAGE: AtomicI64 = AtomicI64::new(-1);
static PAGE_ERRORS: AtomicU32 = AtomicU32::new(0);
/// Which mappings: `system::READ` or `system::WRITE`.
static ACCESS: AtomicU32 = AtomicU32::new(system::READ);

pub enum Fault {
    None,
    Call(i64),
    /// This one and the next: what is tried again fails again.
    Twice(i64),
    Page(i64),
}
pub fn begin(access: u32, fault: Fault) {
    TWICE.store(matches!(fault, Fault::Twice(_)), Relaxed);
    let (call, page) = match fault {
        Fault::None => (-1, -1),
        Fault::Call(n) | Fault::Twice(n) => (n, -1),
        Fault::Page(n) => (-1, n),
    };
    *FAILED.lock().unwrap() = "";
    ACCESS.store(access, Relaxed);
    COUNT.store(0, Relaxed);
    PAGES.store(0, Relaxed);
    PAGE_ERRORS.store(0, Relaxed);
    FAILS_AT.store(call, Relaxed);
    BAD_PAGE.store(page, Relaxed);
}
pub struct Seen {
    pub calls: i64,
    pub pages: i64,
    pub page_errors: u32,
    pub failed: &'static str,
}
pub fn end() -> Seen {
    FAILS_AT.store(-1, Relaxed);
    BAD_PAGE.store(-1, Relaxed);
    Seen {
        calls: COUNT.load(Relaxed),
        pages: PAGES.load(Relaxed),
        page_errors: PAGE_ERRORS.load(Relaxed),
        failed: *FAILED.lock().unwrap(),
    }
}
/// Every call of this function fails, until somebody says "".
static NEVER_WORKS: Mutex<&str> = Mutex::new("");
pub fn never_works(name: &'static str) {
    *NEVER_WORKS.lock().unwrap() = name;
}
pub fn hit(name: &'static str) -> bool {
    let (n, at) = (COUNT.fetch_add(1, Relaxed), FAILS_AT.load(Relaxed));
    let fails = n == at || (at >= 0 && n == at + 1 && TWICE.load(Relaxed));
    if !fails && *NEVER_WORKS.lock().unwrap() != name {
        return false;
    }
    *FAILED.lock().unwrap() = name;
    true
}

/// Calls that need room on the disk since `fill()`, and the one from which on there is none.
static GROWN: AtomicI64 = AtomicI64::new(0);
static FULL_FROM: AtomicI64 = AtomicI64::new(i64::MAX);
pub fn fill(from: Option<i64>) {
    GROWN.store(0, Relaxed);
    FULL_FROM.store(from.unwrap_or(i64::MAX), Relaxed);
}
pub fn grown() -> i64 {
    GROWN.load(Relaxed)
}
/// For whoever needs room.
pub fn is_full() -> bool {
    GROWN.fetch_add(1, Relaxed) >= FULL_FROM.load(Relaxed)
}

/// Whether calls do only a part of what they are asked to, and the one that writes nothing at all.
static HALVES: AtomicBool = AtomicBool::new(false);
static NOTHING_AT: AtomicI64 = AtomicI64::new(-1);
static TURN: AtomicU32 = AtomicU32::new(0);
static SHORTER: AtomicI64 = AtomicI64::new(0);
static WRITTEN: AtomicI64 = AtomicI64::new(0);
pub struct Halves {
    pub shorter: i64,
    /// How many calls there were that write.
    pub written: i64,
}
/// Returns what has been since the last time.
pub fn by_halves(on: bool, nothing_at: Option<i64>) -> Halves {
    HALVES.store(on, Relaxed);
    NOTHING_AT.store(nothing_at.unwrap_or(-1), Relaxed);
    Halves { shorter: SHORTER.swap(0, Relaxed), written: WRITTEN.swap(0, Relaxed) }
}
/// Any number, another one each time.
fn turn() -> usize {
    (TURN.fetch_add(1, Relaxed).wrapping_mul(0x9e37_79b1) >> 16) as usize
}
/// How many of so many bytes a call is to read or write.
pub fn part_of(n: usize, writes: bool) -> usize {
    if writes && WRITTEN.fetch_add(1, Relaxed) == NOTHING_AT.load(Relaxed) {
        return 0;
    }
    if !HALVES.load(Relaxed) || n < 2 {
        return n;
    }
    let part = [n, 1, n / 2, n - 1, n.min(4097)][turn() % 5];
    SHORTER.fetch_add(i64::from(part != n), Relaxed);
    part
}
/// Whether a signal comes in between.
#[cfg_attr(windows, allow(dead_code))]
pub fn is_interrupted() -> bool {
    HALVES.load(Relaxed) && turn() % 4 == 0
}
/// The argument with number k, which says how many bytes, if that is another number now.
pub unsafe fn as_many<T: Copy>(k: usize, x: T, n: Option<usize>) -> T {
    match n {
        Some(n) if k == 2 && size_of::<T>() == 4 => std::mem::transmute_copy(&(n as u32)),
        Some(n) if k == 2 => {
            assert!(size_of::<T>() == 8);
            std::mem::transmute_copy(&(n as u64))
        }
        _ => x,
    }
}

/// What has been done to a file, in this order. Before a flush the system does it in any order, or not at all if the power fails.
#[derive(Clone)]
pub enum Op {
    Write(u64, Vec<u8>),
    Size(u64),
    Flush,
}
/// Writes since `lie()`, and the one that puts something else on the disk, which nobody is told.
static WRITES: AtomicI64 = AtomicI64::new(0);
static LIES_AT: AtomicI64 = AtomicI64::new(-1);
pub fn lie(which: Option<i64>) {
    WRITES.store(0, Relaxed);
    LIES_AT.store(which.unwrap_or(-1), Relaxed);
}
pub fn writes() -> i64 {
    LIES_AT.store(-1, Relaxed);
    WRITES.load(Relaxed)
}
/// What somebody who wants to write these bytes is to write instead, if it is their turn.
pub fn lied(bytes: &[u8]) -> Option<Vec<u8>> {
    if WRITES.fetch_add(1, Relaxed) != LIES_AT.load(Relaxed) || bytes.is_empty() {
        return None;
    }
    // it is not the engine that asks for this memory
    let mut other = heap::prepared(|| bytes.to_vec());
    let at = bytes.len() * 5 / 7; // anywhere is as good as anywhere else
    other[at] ^= 1 << (at % 8);
    Some(other)
}
/// The argument with number k of a function that writes, unless it is where the bytes lie and there are others.
pub unsafe fn instead<T: Copy>(k: usize, x: T, other: &Option<Vec<u8>>) -> T {
    match other {
        Some(bytes) if k == 1 => {
            assert!(size_of::<T>() == size_of::<*const u8>());
            std::mem::transmute_copy(&bytes.as_ptr())
        }
        _ => x,
    }
}

static RECORDS: AtomicBool = AtomicBool::new(false);
static JOURNAL: Mutex<Vec<Op>> = Mutex::new(Vec::new());
/// From here on everything is written down that is written to files, whichever these are.
pub fn record() {
    JOURNAL.lock().unwrap().clear();
    RECORDS.store(true, Relaxed);
}
pub fn recorded() -> Vec<Op> {
    RECORDS.store(false, Relaxed);
    std::mem::take(&mut JOURNAL.lock().unwrap())
}
pub fn is_recording() -> bool {
    RECORDS.load(Relaxed)
}
pub fn note_op(op: Op) {
    JOURNAL.lock().unwrap().push(op);
}

/// Whether the page that is to be bad is one of so many new ones, and which.
pub fn bad_page_in(pages: usize, access: u32) -> Option<usize> {
    if access != ACCESS.load(Relaxed) {
        return None;
    }
    let (bad, before) = (BAD_PAGE.load(Relaxed), PAGES.fetch_add(pages as i64, Relaxed));
    (before..before + pages as i64).contains(&bad).then(|| (bad - before) as usize)
}
pub fn note_page_error() {
    PAGE_ERRORS.fetch_add(1, Relaxed);
}

// ---- memory

/// Requests for memory since the count began, and the one that is refused, perhaps with all that follow.
pub struct Requests {
    count: AtomicI64,
    refused: AtomicI64,
    forever: AtomicBool,
    /// In bytes. Larger ones are refused as well.
    most: AtomicUsize,
}
impl Requests {
    const fn new() -> Self {
        let (count, refused) = (AtomicI64::new(0), AtomicI64::new(-1));
        Self { count, refused, forever: AtomicBool::new(false), most: AtomicUsize::new(usize::MAX) }
    }
    pub fn allow(&self, most: usize) {
        self.most.store(most, Relaxed);
    }
    pub fn begin(&self, refused: Option<i64>, forever: bool) {
        self.refused.store(-1, Relaxed);
        self.count.store(0, Relaxed);
        self.forever.store(forever, Relaxed);
        self.refused.store(refused.unwrap_or(-1), Relaxed);
    }
    pub fn count(&self) -> i64 {
        self.count.load(Relaxed)
    }
    fn next(&self, bytes: usize) -> bool {
        let (n, at) = (self.count.fetch_add(1, Relaxed), self.refused.load(Relaxed));
        bytes > self.most.load(Relaxed) || n == at || (at >= 0 && n > at && self.forever.load(Relaxed))
    }
}
/// For blocks, and lists that can become large: whoever asks has to deal with a refusal.
pub static LARGE: Requests = Requests::new();
/// For all the little things.
pub static LITTLE: Requests = Requests::new();
fn refuse(bytes: usize) -> bool {
    LARGE.next(bytes)
}
fn refuse_in_heap(bytes: usize, prepared: bool) -> bool {
    if prepared { LARGE.next(bytes) } else { LITTLE.next(bytes) }
}

/// Before the engine asks for functions by name.
pub fn install() {
    _ = memory::REFUSE.set(refuse);
    _ = heap::testing::REFUSE.set(refuse_in_heap);
    system::install();
}
