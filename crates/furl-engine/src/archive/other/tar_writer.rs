//! Writes TAR archives. What makes them smaller comes from `pack`.
//!
//! Every entry has a header of 512 bytes as POSIX has it since 1988 (ustar). What finds no room there, such as names that are longer or have
//! letters beyond ASCII, stands in another entry in front of it (pax, 2001), and the header has something like it for programs that do not
//! know that. The headers are the same, byte for byte, as those of libarchive from version 3.8 on, in the manner that it calls "restricted pax".
//! Only times before 1970 are written without their fractions, see `Entry::header`. It did this work before, but that of Windows 10 refuses names in letters that the old character set of the PC does not have.
use core::sync::atomic::Ordering;

use super::library::Library;
use super::pack::{Method, Out, ParallelPacker, Zstd};
use super::write::{New, Writer, mode_for, unix_time};
use super::zip::crc32;
use crate::archive::attributes::{HIDDEN, READ_ONLY, SYSTEM, is_link};
use crate::archive::io::{File, HAS_MODES};
use crate::archive::progress::Status;
use crate::base::Res;
use crate::base::heap::{self, Roomy};
use crate::base::pool::Pool;
use crate::{Errc, Error, Format, Level, StopToken};

const BLOCK: usize = 512;
/// The first size that does not fit into eleven digits to the base of eight. From there on sizes also stand in front of the header.
const LARGE: u64 = 1 << 33;
/// The same for times.
const LATE: i64 = LARGE as i64 - 1;

// ---- headers

struct Entry {
    /// With a slash at the end if it is a folder.
    name: Vec<u8>,
    folder: bool,
    /// Where it leads, if it is a link.
    link: Option<Vec<u8>>,
    mode: u32,
    size: u64,
    /// Since 1970, and billionths of one.
    seconds: i64,
    parts: u32,
    /// Those of Windows.
    attributes: u32,
}
impl Entry {
    fn header(&self) -> Vec<u8> {
        // What does not fit. The order is that of libarchive.
        let mut more: Vec<u8> = Vec::new();
        let mut name = heap::copy_of(&self.name);
        if !self.name.is_ascii() || !fits(&self.name) {
            record(&mut more, "path", &self.name);
            name = shortened(&self.name, "");
        }
        let mut link = self.link.as_deref().unwrap_or(b"");
        if !link.is_ascii() || link.len() > 100 {
            record(&mut more, "linkpath", link);
            if link.len() > 100 {
                link = b"././@LongSymLink";
            }
        }
        let known = [(HIDDEN, "hidden"), (READ_ONLY, "rdonly"), (SYSTEM, "system")];
        let marks: Vec<&str> = known.iter().filter(|x| self.attributes & x.0 != 0).map(|x| x.1).collect();
        let odd_time = !(0..LATE).contains(&self.seconds);
        // Fractions of a second alone are no reason to have such an entry. But if there is one they stand in there.
        if !more.is_empty() || self.size >= LARGE || odd_time || !marks.is_empty() {
            // Before 1970 there are only whole seconds, as in the header. libarchive and all that use it read "-1.5" as 1 second before and 0.5 after, and
            // others as they should: there is nothing with a fraction that both read right.
            let parts = if self.seconds < 0 { 0 } else { self.parts };
            if odd_time || parts != 0 {
                let parts = format!(".{parts:09}");
                let time = format!("{}{}", self.seconds, parts.trim_end_matches('0').trim_end_matches('.'));
                record(&mut more, "mtime", time.as_bytes());
            }
            if !marks.is_empty() {
                record(&mut more, "SCHILY.fflags", marks.join(",").as_bytes());
            }
            if self.size >= LARGE {
                record(&mut more, "size", self.size.to_string().as_bytes());
            }
        }
        let kind = match (&self.link, self.folder) {
            (Some(_), _) => b'2',
            (_, true) => b'5',
            _ => b'0',
        };
        let mut all = heap::list(more.len() + 3 * BLOCK);
        if !more.is_empty() {
            let mode = self.mode & 0o777;
            let time = self.seconds.clamp(0, LATE);
            all.add_all(&block(&name_in_front(&name), b"", b'x', mode, more.len() as u64, time));
            all.add_all(&more);
            all.resize(all.len().next_multiple_of(BLOCK), 0);
        }
        all.add_all(&block(&name, link, kind, self.mode, self.size, self.seconds));
        all
    }
}
/// How many bytes it is long, a space, what it is about, "=", the value, and the end of the line. The number counts itself.
fn record(to: &mut Vec<u8>, about: &str, value: &[u8]) {
    let rest = about.len() + value.len() + 3;
    let mut size = rest + 1;
    while rest + size.to_string().len() != size {
        size = rest + size.to_string().len();
    }
    to.add_all(format!("{size} {about}=").as_bytes());
    to.add_all(value);
    to.add(b'\n');
}

/// Where a name is cut in two for the header: up to 155 bytes in front of a slash, up to 100 behind it.
fn cut(name: &[u8]) -> Option<usize> {
    let from = name.len().checked_sub(101)?;
    let slash = |from: usize| name[from..].iter().position(|&c| c == b'/').map(|at| from + at);
    // nothing in front of it would not do
    let at = slash(from).and_then(|at| if at == 0 { slash(1) } else { Some(at) })?;
    (at + 1 < name.len() && at <= 155).then_some(at)
}
fn fits(name: &[u8]) -> bool {
    name.len() <= 100 || cut(name).is_some()
}
/// Something like the name that fits: folders from its beginning, then `inserted` as another one, then as much of the last part as there is room for.
/// It may end in the middle of a letter.
fn shortened(name: &[u8], inserted: &str) -> Vec<u8> {
    if name.len() < 100 && inserted.is_empty() {
        return heap::copy_of(name);
    }
    let mut end = name.len();
    while name[..end].ends_with(b"/") || (end > 1 && name[..end].ends_with(b"/.")) {
        end -= if name[end - 1] == b'/' { 1 } else { 2 };
    }
    let slash = end != name.len();
    let mut room = 98 - usize::from(slash) - if inserted.is_empty() { 0 } else { inserted.len() + 2 };
    let last = name[..end].iter().rposition(|&c| c == b'/').map_or(0, |at| at + 1);
    let end = end.min(last + room);
    room -= end - last;
    // up to there, in whole folders
    let folders = |from: usize, to: usize| {
        let to = to.min(last);
        if to == last { to } else { name[from..=to].iter().rposition(|&c| c == b'/').map_or(from, |at| from + at + 1) }
    };
    let front = folders(0, 154);
    let middle = folders(front, front + room);
    let mut short = heap::copy_of(&name[..middle]);
    if !inserted.is_empty() {
        short.add_all(inserted.as_bytes());
        short.add(b'/');
    }
    short.add_all(&name[last..end]);
    if slash {
        short.add(b'/');
    }
    short
}
/// Of the entry in front of the one that has this name in its header.
fn name_in_front(name: &[u8]) -> Vec<u8> {
    let mut end = name.len();
    while name[..end].ends_with(b"/") || (end > 1 && name[..end].ends_with(b"/.")) {
        end -= 1;
    }
    match &name[..end] {
        b"" => b"/PaxHeader/rootdir".to_vec(),
        b"." => b"PaxHeader/currentdir".to_vec(),
        name => shortened(name, "PaxHeader"),
    }
}

fn block(name: &[u8], link: &[u8], kind: u8, mode: u32, size: u64, seconds: i64) -> [u8; BLOCK] {
    let mut h = [0; BLOCK];
    let mut put = |at: usize, what: &[u8]| h[at..at + what.len()].copy_from_slice(what);
    match cut(name) {
        _ if name.len() <= 100 => put(0, name),
        Some(at) => {
            put(345, &name[..at]);
            put(0, &name[at + 1..]);
        }
        // the whole one stands in front
        None => {}
    }
    put(100, format!("{mode:06o} ").as_bytes());
    put(108, b"000000 "); // user
    put(116, b"000000 "); // group
    match size {
        0..LARGE => put(124, format!("{size:011o} ").as_bytes()),
        // Not everybody looks at what stands in front. Up to 64 GB another digit fits, and above that it is a binary number.
        LARGE..0x10_0000_0000 => put(124, format!("{size:012o}").as_bytes()),
        _ => {
            put(124, &[0x80, 0, 0, 0]);
            put(128, &size.to_be_bytes());
        }
    }
    if (0..LARGE as i64).contains(&seconds) {
        put(136, format!("{seconds:011o} ").as_bytes());
    } else {
        let fill = if seconds < 0 { 0xff } else { 0 };
        put(136, &[fill | 0x80, fill, fill]);
        put(139, &seconds.to_be_bytes());
        put(147, b" ");
    }
    put(148, b"        ");
    put(156, &[kind]);
    put(157, link);
    put(257, b"ustar\x0000");
    put(329, b"000000 "); // numbers of devices
    put(337, b"000000 ");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
    h
}

// ---- the archive

pub struct TarWriter<'a> {
    rest: Rest<'a>,
    /// On its way there: that goes in pieces of `PIECE`, wherever files end.
    held: Vec<u8>,
    /// A link whose header waits for where it leads.
    link: Option<Entry>,
    /// Of the content of the current entry: bytes still to come, and what fills up its last block.
    to_come: u64,
    padding: usize,
}
const PIECE: usize = 1 << 20;
impl<'a> TarWriter<'a> {
    pub fn new(
        file: &'a File, format: Format, level: Level, pool: &'a Pool, status: &'a Status, stop: &'a StopToken,
    ) -> Res<Self> {
        // Nobody could open here what comes of it.
        Library::get()?;
        let method = match format {
            Format::TarGz => Some(Method::Deflate),
            Format::TarBz2 => Some(Method::Bzip2),
            Format::TarXz => Some(Method::Xz),
            _ => None,
        };
        let zstd = if format == Format::TarZst {
            let strength = match level {
                Level::Balanced => 9,
                Level::Maximum | Level::Ultra => 17,
                _ => 3,
            };
            Some(Zstd::new(&format!("zstd:compression-level={strength},zstd:threads={}", pool.size()))?)
        } else {
            None
        };
        let packer = method.map(|method| ParallelPacker::new(method, level, pool, status, stop));
        let gzip = format == Format::TarGz;
        let mut rest = Rest { file, status, stop, at: 0, zstd, packer, content: 0, gzip, crc: 0, size: 0 };
        if gzip {
            // no time in it: the same files give the same archive
            rest.store(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 11])?;
        }
        Ok(Self { rest, held: Vec::new(), link: None, to_come: 0, padding: 0 })
    }
    /// A piece of a TAR archive as it is, before anything else.
    pub fn copy(&mut self, data: &[u8]) -> Res {
        self.rest.came(data.len());
        self.rest.arrived(data)
    }
    fn send(&mut self, mut data: &[u8]) -> Res {
        while !data.is_empty() {
            if self.held.is_empty() && data.len() >= PIECE {
                self.rest.arrived(data.split_off(..PIECE).unwrap())?;
                continue;
            }
            let n = data.len().min(PIECE - self.held.len());
            self.held.make_room_exactly(if self.held.is_empty() { PIECE } else { 0 });
            self.held.add_all(data.split_off(..n).unwrap());
            if self.held.len() == PIECE {
                self.rest.arrived(&self.held)?;
                self.held.clear();
            }
        }
        Ok(())
    }
}
impl Writer for TarWriter<'_> {
    fn begin(&mut self, new: &New) -> Res {
        let (seconds, parts) = unix_time(new.modified).unwrap_or_default();
        let entry = Entry {
            name: if new.folder { format!("{}/", new.name) } else { new.name.into() }.into_bytes(),
            folder: new.folder,
            link: is_link(new.attributes).then(Vec::new),
            mode: mode_for(new),
            size: if new.folder { 0 } else { new.size },
            seconds,
            parts,
            attributes: if HAS_MODES { 0 } else { new.attributes },
        };
        self.to_come = entry.size;
        if entry.link.is_some() {
            self.link = Some(Entry { size: 0, ..entry });
            return Ok(());
        }
        self.padding = (entry.size.wrapping_neg() % BLOCK as u64) as usize;
        self.send(&entry.header())
    }
    fn put(&mut self, data: &[u8]) -> Res {
        self.rest.came(data.len());
        let wrong = || Error::new(Errc::Io, "", self.rest.file.path());
        self.to_come = self.to_come.checked_sub(data.len() as u64).ok_or_else(wrong)?;
        match self.link.as_mut().and_then(|entry| entry.link.as_mut()) {
            Some(to) => {
                to.add_all(data);
                Ok(())
            }
            None => self.send(data),
        }
    }
    fn end(&mut self) -> Res {
        // or all that follows would be in the wrong place
        if self.to_come != 0 {
            return Err(Error::new(Errc::Io, "", self.rest.file.path()).into());
        }
        if let Some(mut entry) = self.link.take() {
            entry.link = entry.link.map(|to| String::from_utf8_lossy(&to).into_owned().into_bytes());
            return self.send(&entry.header());
        }
        let padding = core::mem::take(&mut self.padding);
        self.send(&[0; BLOCK][..padding])
    }
    fn finish(&mut self) -> Res<u64> {
        self.send(&[0; 2 * BLOCK])?;
        self.rest.arrived(&self.held)?;
        self.rest.finish()
    }
}

/// What becomes of it.
struct Rest<'a> {
    file: &'a File,
    status: &'a Status,
    stop: &'a StopToken,
    at: u64,
    zstd: Option<Zstd>,
    packer: Option<ParallelPacker<'a>>,
    /// Bytes of files so far.
    content: u64,
    gzip: bool,
    crc: u32,
    size: u32,
}
impl Rest<'_> {
    fn store(&mut self, data: &[u8]) -> Res {
        store(self.file, self.status, &mut self.at)(data)
    }
    fn arrived(&mut self, data: &[u8]) -> Res {
        if self.gzip {
            self.crc = crc32(self.crc, data);
            self.size = self.size.wrapping_add(data.len() as u32);
        }
        let to: Out = &mut store(self.file, self.status, &mut self.at);
        match (&mut self.zstd, &mut self.packer) {
            (Some(zstd), _) => zstd.put(data, self.stop, to),
            (_, Some(packer)) => packer.put(data, self.content, to),
            _ => to(data),
        }
    }
    fn came(&mut self, bytes: usize) {
        self.content += bytes as u64;
        if self.packer.is_none() {
            self.status.bytes_done.fetch_add(bytes as u64, Ordering::Relaxed);
        }
    }
    fn finish(&mut self) -> Res<u64> {
        let mut to = store(self.file, self.status, &mut self.at);
        if let Some(zstd) = &mut self.zstd {
            zstd.finish(&mut to)?;
        }
        if let Some(packer) = &mut self.packer {
            packer.finish(&mut to)?;
        }
        if self.gzip {
            to(&self.crc.to_le_bytes())?;
            to(&self.size.to_le_bytes())?;
        }
        drop(to);
        Ok(self.at)
    }
}
fn store<'a>(file: &'a File, status: &'a Status, at: &'a mut u64) -> impl FnMut(&[u8]) -> Res + 'a {
    move |data| {
        file.write_at(*at, data)?;
        *at += data.len() as u64;
        status.bytes_packed.fetch_add(data.len() as u64, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::library::{FILE, FOLDER, LINK};
    use super::super::pack::Written;
    use super::*;
    use crate::base::system::{Mode, to_wide};

    /// What the library of this system writes for the same entry.
    fn by_library(entry: &Entry) -> Vec<u8> {
        let mut w = Written::new().unwrap();
        let text = |b: &[u8]| to_wide(core::str::from_utf8(b).unwrap());
        unsafe {
            (w.lib.write_set_format_pax_restricted)(w.a);
            w.set("hdrcharset=UTF-8");
            w.open(0).unwrap();
            let e = w.entry;
            (w.lib.entry_copy_pathname_w)(e, text(&entry.name).as_ptr());
            let kind = if entry.folder { FOLDER } else { FILE };
            (w.lib.entry_set_filetype)(e, if entry.link.is_some() { LINK } else { kind });
            (w.lib.entry_set_perm)(e, entry.mode as Mode);
            (w.lib.entry_set_size)(e, entry.size as i64);
            (w.lib.entry_set_mtime)(e, entry.seconds, entry.parts as _);
            (w.lib.entry_set_fflags)(e, entry.attributes as _, 0);
            if let Some(to) = &entry.link {
                (w.lib.entry_copy_symlink_w)(e, text(to).as_ptr());
            }
        }
        let mut all = Vec::new();
        w.begin(&mut |x| {
            all.extend_from_slice(x);
            Ok(())
        })
        .unwrap();
        all
    }

    /// Names of all lengths, with borders at all places, and sizes and times on both sides of every limit.
    fn entries() -> Vec<Entry> {
        let mut state = 1u64;
        let mut below = |n: usize| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize % n
        };
        let letters = ["a", "b", ".", " ", "ä", "ї", "本", "🐞", "=", "\n", "e\u{301}"];
        let mut path = |most: usize| {
            let (known, folders) = ([4, 4, letters.len()][below(3)], [15, 60, 400][below(3)]);
            let mut name = String::from("x");
            for _ in 0..below(most) {
                let border = below(folders) == 0 && !name.ends_with('/');
                name.push_str(if border { "/" } else { letters[below(known)] });
            }
            name + "x"
        };
        let mut all: Vec<Entry> = Vec::new();
        for i in 0..6000 {
            let (name, to) = (path([20, 130, 300, 700][i % 4]), path([20, 110, 300][i % 3]));
            all.push(Entry { name: name.into_bytes(), link: (i % 5 == 0).then(|| to.into_bytes()), ..plain() });
        }
        // every length around the limits, with a border everywhere
        for size in (95..105).chain(250..262) {
            for border in 1..size - 1 {
                let name = |c: &str| c.repeat(border) + "/" + &c.repeat(size - border - 1);
                all.push(Entry { name: name("a").into(), ..plain() });
                all.push(Entry { name: (name("ab") + "/").into(), folder: true, ..plain() });
            }
        }
        let sizes = [0, 1, 511, 512, LARGE - 1, LARGE, (1 << 36) - 1, 1 << 36, 1 << 50];
        let times = [(0, 0), (0, 100), (-1, 0), (-11_644_473_600, 0), (LATE - 1, 0), (LATE, 0), (LATE + 1, 7_000_000)];
        for (i, e) in all.iter_mut().enumerate() {
            e.folder |= i % 7 == 0 && e.link.is_none();
            if e.folder && !e.name.ends_with(b"/") {
                e.name.push(b'/');
            }
            e.size = if e.folder || e.link.is_some() { 0 } else { sizes[i % sizes.len()] };
            (e.seconds, e.parts) =
                if i % 2 == 0 { times[i / 2 % times.len()] } else { (1_700_000_000, (i % 10) as u32 * 12_345_600) };
            e.mode = [0o644, 0o755, 0o444, 0][i % 4];
            if !HAS_MODES && i % 3 == 0 {
                e.attributes = (i / 3) as u32 % 8;
            }
        }
        all
    }
    /// Half a second before 1970 is in the second that begins one before it, for everybody.
    #[test]
    fn times_before_1970() {
        for (seconds, parts, written) in [
            (-1, 500_000_000, &b" mtime=-1\n"[..]),
            (-2, 999_999_900, b" mtime=-2\n"),
            (0, 500_000_000, b" mtime=0.5\n"),
        ] {
            let e = Entry { name: "ж".into(), seconds, parts, ..plain() };
            assert!(e.header().windows(written.len()).any(|w| w == written), "{seconds} {parts}");
        }
    }
    fn plain() -> Entry {
        let (size, seconds, parts, attributes) = (0, 0, 0, 0);
        Entry { name: Vec::new(), folder: false, link: None, mode: 0, size, seconds, parts, attributes }
    }

    #[test]
    fn the_headers_of_libarchive() {
        let Ok(lib) = Library::get() else { return println!("there is no libarchive here") };
        // before that it shortened names by a letter less
        if unsafe { (lib.version_number)() } < 3_008_000 {
            return println!("the libarchive of this system is too old for that");
        }
        for e in entries() {
            let (ours, theirs) = (e.header(), by_library(&e));
            let shown = |x: &[u8]| String::from_utf8_lossy(x).replace('\0', " ");
            assert!(ours == theirs, "{}\n{}\n{}", shown(&e.name), shown(&ours), shown(&theirs));
        }
    }
}
