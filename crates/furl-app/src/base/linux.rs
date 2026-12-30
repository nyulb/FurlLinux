//! What the parts of the app that show nothing ask the system for, on Linux.
use std::ffi::{CStr, CString};
use std::fs::{File, Metadata};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use unicode_normalization::char::decompose_canonical;

/// Files know their times in steps of 100 ns since 1601 in all that is shared with Windows.
const SECOND: i64 = 10_000_000;
const TO_1970: i64 = 11_644_473_600;

// ---- times

/// How the user wants to have numbers and dates.
struct Locale(libc::locale_t);
unsafe impl Send for Locale {}
unsafe impl Sync for Locale {}
fn locale() -> libc::locale_t {
    static LOCALE: OnceLock<Locale> = OnceLock::new();
    let of = |name: &CStr| unsafe { libc::newlocale(libc::LC_ALL_MASK, name.as_ptr(), std::ptr::null_mut()) };
    LOCALE.get_or_init(|| Locale(Some(of(c"")).filter(|l| !l.is_null()).unwrap_or_else(|| of(c"C")))).0
}
fn asked(what: libc::nl_item) -> String {
    unsafe { CStr::from_ptr(libc::nl_langinfo_l(what, locale())) }.to_string_lossy().into_owned()
}
/// Between thousands, and before decimals.
pub fn separators() -> (String, String) {
    let or = |text: String, otherwise: &str| if text.is_empty() { otherwise.into() } else { text };
    // some have a blank there that is hardly to be seen; it must not break a line in any case
    (or(asked(libc::THOUSEP), ","), or(asked(libc::RADIXCHAR), "."))
}
fn local_time(filetime: u64) -> libc::tm {
    let seconds = (filetime as i64).div_euclid(SECOND) - TO_1970;
    let mut local = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&seconds, &mut local) };
    local
}
fn written_as(filetime: u64, pattern: &CStr) -> String {
    let (time, mut buffer) = (local_time(filetime), [0u8; 200]);
    let n = unsafe { libc::strftime_l(buffer.as_mut_ptr().cast(), buffer.len(), pattern.as_ptr(), &time, locale()) };
    String::from_utf8_lossy(&buffer[..n]).trim().into()
}
pub fn short_date(filetime: u64) -> String {
    written_as(filetime, c"%x")
}
/// Without seconds.
pub fn short_time(filetime: u64) -> String {
    let usual = asked(libc::T_FMT);
    let halves = ["%r", "%p", "%P", "%I", "%l"].iter().any(|half| usual.contains(half));
    let time = written_as(filetime, if halves { c"%I:%M %p" } else { c"%H:%M" });
    time.strip_prefix('0').unwrap_or(&time).into()
}
pub fn weekday(filetime: u64) -> String {
    written_as(filetime, c"%A")
}
/// The same all day long, and one more for the next.
pub fn day_number(filetime: u64) -> i64 {
    let mut local = local_time(filetime);
    // as if that were the time everywhere
    unsafe { libc::timegm(&mut local) }.div_euclid(86400)
}
fn filetime(seconds: i64, nanoseconds: i64) -> u64 {
    ((seconds + TO_1970) * SECOND + nanoseconds / 100).max(0) as u64
}
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    filetime(since.as_secs() as i64, since.subsec_nanos().into())
}
pub fn last_written(m: &Metadata) -> u64 {
    filetime(m.mtime(), m.mtime_nsec())
}

// ---- letters

/// For every UTF-16 unit the same letter in lower case, without accents.
pub fn plain_letters() -> Vec<u16> {
    let plain = |unit: u32| {
        let Some(c) = char::from_u32(unit) else { return unit as u16 };
        let mut lower = c.to_lowercase();
        let lower = lower.next().filter(|_| lower.next().is_none()).unwrap_or(c);
        let (mut first, mut second) = (None, None);
        // Letters with accents in the Latin, Greek and Cyrillic blocks lose them.
        if matches!(unit, 0xC0..0x530 | 0x1E00..0x2000) {
            decompose_canonical(lower, |part| {
                if first.is_none() {
                    first = Some(part);
                } else {
                    second = second.or(Some(part));
                }
            });
        }
        let accent = second.is_some_and(|c| ('\u{300}'..'\u{370}').contains(&c));
        let plain = first.filter(|_| accent).unwrap_or(lower);
        u16::try_from(u32::from(plain)).unwrap_or(unit as u16)
    };
    (0..=0xffff).map(plain).collect()
}

// ---- places

fn home() -> Option<PathBuf> {
    std::env::home_dir().filter(|home| home.is_absolute())
}
/// ~/.local/share/furl
pub fn local_folder() -> Option<PathBuf> {
    let named = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    Some(named.or_else(|| Some(home()?.join(".local/share")))?.join("furl"))
}
/// ~/.config, where the names of the user's folders are written down as well.
pub fn config_folder() -> Option<PathBuf> {
    let named = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    named.or_else(|| Some(home()?.join(".config")))
}
pub fn documents() -> PathBuf {
    let home = home().unwrap_or_default();
    let list = config_folder().and_then(|folder| std::fs::read_to_string(folder.join("user-dirs.dirs")).ok());
    let named = list.unwrap_or_default().lines().find_map(|line| {
        let value = line.trim().strip_prefix("XDG_DOCUMENTS_DIR=")?.trim_matches('"').to_string();
        Some(value.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(&value), |rest| home.join(rest)))
    });
    named.filter(|folder| folder.is_dir()).unwrap_or(home)
}
pub fn can_write(folder: &Path) -> bool {
    let Ok(name) = CString::new(folder.as_os_str().as_bytes()) else { return false };
    folder.is_dir() && unsafe { libc::access(name.as_ptr(), libc::W_OK | libc::X_OK) } == 0
}

/// Several windows save one after the other: each has to see what the one before has written. It is over when this is dropped, or when the program is gone.
pub struct Turn {
    _held: Option<File>,
}
impl Turn {
    pub fn take() -> Self {
        let folder = crate::start::runtime_folder().filter(|folder| std::fs::create_dir_all(folder).is_ok());
        let file = folder.and_then(|folder| File::create(folder.join("settings.lock")).ok());
        let start = Instant::now();
        // nobody needs that long, and to save without a turn is better than not at all
        while file.as_ref().is_some_and(|file| file.try_lock().is_err()) && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Self { _held: file }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        // 2026-01-31, noon in London, is the same day in most of the world
        let noon = filetime(1_769_860_800, 500);
        assert_eq!(noon, 134_143_344_000_000_005);
        assert_eq!(day_number(noon + 86400 * SECOND as u64) - day_number(noon), 1);
        assert!(!weekday(noon).is_empty() && !short_date(noon).is_empty() && !short_time(noon).is_empty());
    }

    #[test]
    fn letters() {
        let table = plain_letters();
        let plain = |c: char| char::from_u32(table[c as usize].into()).unwrap();
        assert_eq!(['A', 'É', 'ő', 'Ж', 'Ά', 'ß', '1', 'Ø'].map(plain), ['a', 'e', 'o', 'ж', 'α', 'ß', '1', 'ø']);
        assert_eq!(table[0xD800], 0xD800);
    }
}
