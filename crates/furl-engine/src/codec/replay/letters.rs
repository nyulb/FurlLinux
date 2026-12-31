//! Bytes that a file has as letters: base64, as for what is attached to e-mails and for pictures within web pages, and hexadecimal numbers.
//!
//! Six or four bits of every letter say something, and what they say does not begin where letters do. So nobody finds anything in there but that. The bytes themselves show what they are, a program or a
//! table for example, and if something is packed in them it is opened as well (`Inner`). The content is all bytes but those of such streams, and behind these the contents of the streams. The notes:
//!
//! ```text
//!   LETTERS (1 byte), where streams of DEFLATE have the manner of their packer
//!   0 base64, 1 and 2 hexadecimal numbers with small and with capital letters; + 4 if `=` stand for the letters that the last four lack (1 byte)
//!   how many letters all lines have but the first one and the last one, 0 if there is just one line, and with several of them:
//!     how many the first one has, how many bytes stand between two lines, and these
//!   how many streams there are, or parts of them, and one after the other of these numbers for all of them:
//!     bytes between the end of the one before and this one, packed bytes, content, how much in front of its content is needed as well, size of its notes, in how many slices it is cut, minus 1
//!   the sizes of all slices but the last one of each, and then all notes
//! ```
use core::ops::Range;

use super::BETWEEN;
use crate::base::bytes::{ByteReader, ByteWriter};
use crate::base::heap::{self, Roomy};
use crate::base::load;
use crate::base::per_thread::PerThread;
use crate::base::pool::cancel_point;
use crate::base::simd::*;

/// What notes begin with.
pub const LETTERS: u8 = 254;
/// Fewer bytes are not worth their notes.
pub const LEAST: usize = 512;
/// More of them are cut into several runs.
pub const MOST: usize = 8 << 20;
/// Letters in a line, if there are several.
const LEAST_WIDTH: usize = 32;
/// Letters in the first line, if there is nothing that says that they belong to it.
const LEAST_FIRST: usize = 16;
/// Bytes between two lines.
const MOST_BETWEEN: usize = 64;
/// So many letters show what they are.
const ENOUGH: usize = 4096;
/// With `=`.
const FILLED: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Alphabet {
    Base64,
    Small,
    Capital,
}
/// No letter.
const NONE: u8 = 255;
const fn values(letters: &[u8]) -> [u8; 256] {
    let (mut all, mut i) = ([NONE; 256], 0);
    while i < letters.len() {
        all[letters[i] as usize] = i as u8;
        i += 1;
    }
    all
}
impl Alphabet {
    pub const ALL: [Alphabet; 3] = [Alphabet::Base64, Alphabet::Small, Alphabet::Capital];

    pub const fn letters(self) -> &'static [u8] {
        match self {
            Alphabet::Base64 => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
            Alphabet::Small => b"0123456789abcdef",
            Alphabet::Capital => b"0123456789ABCDEF",
        }
    }
    /// What each letter stands for.
    const fn values(self) -> &'static [u8; 256] {
        static ALL: [[u8; 256]; 3] = [
            values(Alphabet::Base64.letters()),
            values(Alphabet::Small.letters()),
            values(Alphabet::Capital.letters()),
        ];
        &ALL[self as usize]
    }
    /// So many letters stand for whole bytes.
    const fn group(self) -> usize {
        if matches!(self, Alphabet::Base64) { 4 } else { 2 }
    }
}

/// How bytes are set in letters.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Setting {
    pub alphabet: Alphabet,
    /// `=` stand for the letters that the last four lack.
    pub is_filled: bool,
    /// Letters in all lines but the first one and the last one, 0 if there is just one line. Then nothing is said about the others.
    pub width: usize,
    pub first: usize,
    pub between: Vec<u8>,
}
impl Setting {
    /// How many letters so many bytes take.
    fn letters(&self, bytes: usize) -> usize {
        match self.alphabet {
            Alphabet::Base64 => bytes / 3 * 4 + [0, 2, 3][bytes % 3],
            _ => bytes * 2,
        }
    }
    /// How large that makes the text.
    pub fn size(&self, bytes: usize) -> usize {
        let letters = self.letters(bytes);
        let lines = if self.width == 0 { 0 } else { letters.saturating_sub(self.first).div_ceil(self.width) };
        letters + lines * self.between.len() + if self.is_filled { letters.wrapping_neg() % 4 } else { 0 }
    }
    /// The first `count` letters of a text without what stands between its lines, if need be in `room`.
    fn letters_of<'a>(&self, mut text: &'a [u8], count: usize, room: &'a mut Vec<u8>) -> &'a [u8] {
        if self.width == 0 {
            return &text[..count];
        }
        room.clear();
        room.make_room(count);
        for n in self.lines(count) {
            room.add_all(&text[..n]);
            text = text.get(n + self.between.len()..).unwrap_or_default();
        }
        room
    }
    /// The lines of so many letters: how many each has.
    fn lines(&self, letters: usize) -> impl Iterator<Item = usize> + use<> {
        let (mut left, mut next, width) = (letters, self.first, self.width);
        if width == 0 {
            next = letters;
        }
        core::iter::from_fn(move || {
            let n = core::mem::replace(&mut next, width).min(left);
            left -= n;
            (n != 0).then_some(n)
        })
    }
}

/// Letters in a file that stand for bytes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Run {
    pub at: usize,
    /// Of the text.
    pub size: usize,
    pub bytes: usize,
    pub setting: Setting,
}

/// The unit of a search.
const BLOCK: usize = 32;
/// Letters in a block that belongs to a run. Lines have at least one such block, wherever they begin, if they are no shorter than 60 letters.
const DENSE: u32 = 29;
/// Finds stretches in a part of a file that are full of letters, from block to block. Every run has at least one, and hardly anything else does.
pub fn stretches(file: &[u8], part: Range<usize>, mut found: impl FnMut(Range<usize>)) {
    let mut begin = None;
    let mut at = part.start.next_multiple_of(BLOCK);
    while at + BLOCK <= part.end.min(file.len()) {
        let is_dense = letters_of(unsafe { load(file.as_ptr().add(at)) }).count_ones() >= DENSE;
        match begin {
            None if is_dense => begin = Some(at),
            Some(from) if !is_dense => {
                found(from..at);
                begin = None;
            }
            _ => {}
        }
        at += BLOCK;
    }
    if let Some(from) = begin {
        found(from..at);
    }
}
/// Which bytes of a block are letters of base64.
#[inline(always)]
fn letters_of(x: __m256i) -> u32 {
    unsafe {
        let of = |c: u8| _mm256_set1_epi8(c as i8);
        // whether each byte is one of so many from the first one on
        let among = |x: __m256i, first: u8, more: u8| {
            let x = _mm256_sub_epi8(x, of(first));
            _mm256_cmpeq_epi8(_mm256_min_epu8(x, of(more)), x)
        };
        let words = among(_mm256_or_si256(x, of(0x20)), b'a', 25);
        let numbers = _mm256_or_si256(among(x, b'/', 10), _mm256_cmpeq_epi8(x, of(b'+')));
        _mm256_movemask_epi8(_mm256_or_si256(words, numbers)) as u32
    }
}
/// All runs in these stretches of a file, which have to come in order, but nothing from before `from`. Those with more than `most` bytes are cut.
pub fn runs(
    file: &[u8], stretches: impl IntoIterator<Item = Range<usize>>, from: usize, most: usize,
    mut found: impl FnMut(Run),
) {
    let (mut seen, mut none_before) = (from, 0);
    for s in stretches {
        let mut at = s.start;
        while at < s.end {
            if seen <= at {
                // the longest line in there
                let letters = letters_of(unsafe { load(file[at..at + BLOCK].as_ptr()) });
                let ends = (0..32).filter(|k| letters >> k & 1 != 0 && (*k == 31 || letters >> (k + 1) & 1 == 0));
                let lines = ends.map(|k| ((letters << (31 - k)).leading_ones(), k));
                let (_, k) = lines.max().unwrap_or((1, 0));
                let (run, to) = run_at(file, seen, at + k as usize, most, &mut none_before);
                if let Some(run) = run {
                    found(run);
                }
                seen = to.max(at + 1);
            }
            at = seen.next_multiple_of(BLOCK).max(at + BLOCK);
        }
    }
}

/// The run that the letter at `at` belongs to, but nothing from before `from`, and hardly more than `most` bytes. Also returns from where on to look for others. Before
/// `none_before` nothing is base64 that looks like a number at first.
fn run_at(file: &[u8], from: usize, at: usize, most: usize, none_before: &mut usize) -> (Option<Run>, usize) {
    let at = at + usize::from(is_written(file, from, at));
    let alphabet = match alphabet_at(file, from, at) {
        Ok(x) => x,
        Err(to) => return (None, to),
    };
    let first = run_in(file, from, at, most, alphabet);
    if alphabet == Alphabet::Base64 {
        return first;
    }
    // Bytes that are all alike can look like a hexadecimal number in base64, as zeros do: "AAAA". If other letters follow, right behind it or in the next line, it was none. Whoever went on from there could begin in the
    // middle of a group of four, and would get other bytes than those that somebody has written.
    let all = Alphabet::Base64.values();
    let end = first.1;
    let next = end
        + if file.get(end).is_some_and(|c| all[usize::from(*c)] != NONE) {
            0
        } else {
            between_lines(file, end, all).map_or(0, <[u8]>::len)
        };
    // There can be thousands of numbers in one line. Whoever looked through the rest of it behind each of them would never come to an end, so what is no base64 is looked at once.
    if at >= *none_before && file.get(next).is_some_and(|c| all[usize::from(*c)] != NONE) {
        let other = run_in(file, from, at, most, Alphabet::Base64);
        let size = |x: &(Option<Run>, usize)| x.0.as_ref().map_or(0, |run| run.size);
        // what stands behind a number by chance is short
        if size(&other) > 2 * size(&first) {
            return other;
        }
        if other.0.is_none() {
            *none_before = other.1;
        }
    }
    first
}
/// The end of a line can be written like that, and then its last letter is none of these.
fn is_written(file: &[u8], from: usize, i: usize) -> bool {
    i > from && file[i - 1] == b'\\' && file.get(i) == Some(&b'n')
}
/// The same if somebody knows whose letters they are.
fn run_in(file: &[u8], from: usize, at: usize, most: usize, alphabet: Alphabet) -> (Option<Run>, usize) {
    let (values, group) = (alphabet.values(), alphabet.group());
    let most = if alphabet == Alphabet::Base64 { most / 3 * 4 } else { most * 2 };
    let is_letter = |i: usize| file.get(i).is_some_and(|c| values[usize::from(*c)] != NONE);
    let end_of = |i: usize, most: usize| {
        let last = file.len().min(i.saturating_add(most));
        let mut i = i;
        // letters of base64 are the only ones that come in lines long enough to be in a hurry
        while alphabet == Alphabet::Base64 && i + BLOCK <= last {
            let n = letters_of(unsafe { load(file[i..i + BLOCK].as_ptr()) }).trailing_ones() as usize;
            i += n;
            if n < BLOCK {
                return i;
            }
        }
        file[i..last].iter().position(|c| values[usize::from(*c)] == NONE).map_or(last, |n| i + n)
    };
    // Where the letters begin that go on up to `i`.
    let start_of = |i: usize, most: usize| {
        let least = from.max(i.saturating_sub(most));
        let n = file[least..i].iter().rev().take_while(|c| values[usize::from(**c)] != NONE).count();
        i - n + usize::from(is_written(file, from, i - n))
    };
    let mut begin = start_of(at, usize::MAX);
    let mut end = end_of(begin, most);
    let first = end - begin;
    let mut setting = Setting { alphabet, is_filled: false, width: 0, first: 0, between: Vec::new() };
    let mut letters = first;
    if let Some(between) = between_lines(file, end, values) {
        let next = end + between.len();
        let second = end_of(next, most) - next;
        let width = second.max(first);
        // a word there is something else
        if second >= LEAST_WIDTH && width < most {
            setting = Setting { width, first, between: heap::copy_of(between), ..setting };
            // There may be lines before this one that were too short to be seen: the first one often has something else in front. But a single word there is no part of it.
            while setting.first == width && file[from..begin].ends_with(between) {
                let before = begin - between.len();
                let start = start_of(before, width + 2);
                // nothing if that is the end of a line as programs write it: no letter in there counts
                let line = before.saturating_sub(start);
                if line < LEAST_FIRST || line > width {
                    break;
                }
                (begin, setting.first, letters) = (start, line, letters + line);
            }
            let mut next = next;
            while letters < most && is_letter(next) {
                let line = end_of(next, width + 1) - next;
                if line > width {
                    break;
                }
                (letters, end) = (letters + line, next + line);
                if line < width || !file[end..].starts_with(between) {
                    break;
                }
                next = end + between.len();
            }
        }
    }
    // Whole bytes, and nothing in the last letter that they do not say.
    let last = values[usize::from(file[end - 1])];
    let mut rest = letters % group;
    if alphabet == Alphabet::Base64 && ((rest == 2 && last & 15 == 0) || (rest == 3 && last & 3 == 0)) {
        let missing = 4 - rest;
        setting.is_filled = file[end..].iter().take(missing).filter(|c| **c == b'=').count() == missing;
        rest = 0;
    }
    letters -= rest;
    let bytes = if alphabet == Alphabet::Base64 { letters * 3 / 4 } else { letters / 2 };
    let size = setting.size(bytes);
    let text = &file[begin..begin + size];
    if bytes < LEAST || !looks_like_bytes(text, alphabet) || {
        let mut some = heap::list(ENOUGH);
        !comes_again_in_groups(setting.letters_of(text, ENOUGH.min(letters), &mut some), group)
    } {
        return (None, end);
    }
    (Some(Run { at: begin, size, bytes, setting }), begin + size)
}
/// Whose letter the one at `at` is. If nobody knows: from where on to look for others.
fn alphabet_at(file: &[u8], from: usize, at: usize) -> Result<Alphabet, usize> {
    const AHEAD: usize = 4096;
    let all = Alphabet::Base64.values();
    let is_letter = |c: &&u8| all[usize::from(**c)] != NONE;
    let before = file[from.max(at.saturating_sub(BLOCK))..at].iter().rev().take_while(is_letter).count();
    let behind = file[at..].iter().take(BLOCK).take_while(is_letter).count();
    // something else can stand right in front of the first line
    let near = &file[at - before + before.min(2)..at + behind];
    if near.len() < 12 {
        return Err(at + behind.max(1));
    }
    let is_all = |a: Alphabet| near.iter().all(|c| a.values()[usize::from(*c)] != NONE);
    match (is_all(Alphabet::Small), is_all(Alphabet::Capital)) {
        (true, false) => return Ok(Alphabet::Small),
        (false, true) => return Ok(Alphabet::Capital),
        (false, false) => return Ok(Alphabet::Base64),
        _ => {}
    }
    // Digits alone may be numbers as people write them. The first other letter tells, but not one that belongs to the end of a line.
    let rest = &file[at..file.len().min(at + AHEAD)];
    let is_one = |i: &usize| rest[*i].is_ascii_alphabetic() && (*i == 0 || rest[i - 1] != b'\\');
    let i = (0..rest.len()).find(is_one).unwrap_or(rest.len());
    match rest.get(i) {
        Some(b'a'..=b'f') => return Ok(Alphabet::Small),
        Some(b'A'..=b'F') => return Ok(Alphabet::Capital),
        _ => {}
    }
    // Digits in one piece with other letters, or so many of them, are none that people write. Otherwise it goes on with the line that is not like that, from its beginning.
    match rest[..i].iter().rposition(|c| all[usize::from(*c)] == NONE) {
        None => Ok(Alphabet::Base64),
        Some(k) => Err(at + k + 1),
    }
}
/// What stands behind a line, if letters follow.
fn between_lines<'a>(file: &'a [u8], at: usize, values: &[u8; 256]) -> Option<&'a [u8]> {
    let rest = &file[at..];
    // as programs write the end of a line within a string
    let written = [&b"\\r\\n"[..], b"\\n"].into_iter().find(|x| rest.starts_with(x)).map_or(0, <[u8]>::len);
    let more = rest[written..].iter().take(MOST_BETWEEN + 1).position(|c| values[usize::from(*c)] != NONE)?;
    let between = &rest[..written + more];
    (!between.is_empty() && between.len() <= MOST_BETWEEN && between[0] != b'=').then_some(between)
}
/// Words, numbers and the letters for the parts of genes have fewer different ones, or only one kind of them.
fn looks_like_bytes(text: &[u8], alphabet: Alphabet) -> bool {
    let mut seen = [false; 256];
    // usually the first ones tell, but there can be zeros in front
    text.chunks(ENOUGH / 4).take(64).any(|part| {
        part.iter().for_each(|c| seen[usize::from(*c)] = true);
        let count = |range: core::ops::RangeInclusive<u8>| range.filter(|c| seen[usize::from(*c)]).count();
        let (small, capital, digits) = (count(b'a'..=b'z'), count(b'A'..=b'Z'), count(b'0'..=b'9'));
        match alphabet {
            Alphabet::Base64 => small >= 4 && capital >= 4 && digits >= 2 && small + capital + digits >= 20,
            Alphabet::Small => small >= 2 && small + digits >= 8,
            Alphabet::Capital => capital >= 2 && capital + digits >= 8,
        }
    })
}
/// Bytes that come again are only the same letters again if these begin at the same place in their group. Words that follow each other without anything in between, as the names
/// of all letters in a font do, come again anywhere: 24 to 80 % of their letters, and up to 3.5 % of those that stand for bytes.
fn comes_again_in_groups(letters: &[u8], group: usize) -> bool {
    const FOUR: usize = 4;
    let mut last = [0u16; 1 << 12];
    let mut elsewhere = 0;
    for (i, x) in letters.array_windows::<FOUR>().enumerate() {
        // zeros and the like come at any distance
        let kinds = (0..FOUR).filter(|&k| !x[..k].contains(&x[k])).count();
        if kinds < 3 {
            continue;
        }
        let slot = &mut last[(u32::from_le_bytes(*x).wrapping_mul(0x9E37_79B1) >> 20) as usize];
        let before = usize::from(core::mem::replace(slot, i as u16 + 1));
        if before != 0 && letters[before - 1..][..FOUR] == *x && !(i + 1 - before).is_multiple_of(group) {
            elsewhere += 1;
        }
    }
    elsewhere * 10 < letters.len()
}

/// What a thread needs.
#[derive(Default)]
struct Workspace {
    letters: Vec<u8>,
    bytes: Vec<u8>,
}
thread_local!(static SPACE: PerThread<Workspace> = const { PerThread::new() });

/// Every so many letters or bytes somebody may want this to stop.
const STEP: usize = 3 << 18;

/// The bytes that a run stands for. `file`: that in which it lies.
pub fn read(file: &[u8], run: &Run) -> Vec<u8> {
    PerThread::with(&SPACE, |space| {
        let s = &run.setting;
        let text = &file[run.at..run.at + run.size];
        let letters = s.letters_of(text, s.letters(run.bytes), &mut space.letters);
        let values = s.alphabet.values();
        let value = |c: u8| u32::from(values[usize::from(c)]);
        let mut out = heap::list(run.bytes);
        if s.alphabet != Alphabet::Base64 {
            out.extend(letters.as_chunks::<2>().0.iter().map(|x| (value(x[0]) << 4 | value(x[1])) as u8));
            return out;
        }
        for part in letters.chunks(STEP / 3 * 4) {
            cancel_point();
            let (whole, rest) = part.as_chunks::<4>();
            for x in whole {
                let bits = value(x[0]) << 18 | value(x[1]) << 12 | value(x[2]) << 6 | value(x[3]);
                out.extend_from_slice(&bits.to_be_bytes()[1..]);
            }
            let bits = rest.iter().fold(0, |b, c| b << 6 | value(*c)) << (6 * (4 - rest.len()));
            out.extend_from_slice(&bits.to_be_bytes()[1..][..rest.len() * 3 / 4]);
        }
        out
    })
}
/// The other way around. `to` has exactly the right size.
fn write(bytes: &[u8], s: &Setting, letters: &mut Vec<u8>, to: &mut [u8]) {
    letters.clear();
    letters.make_room(s.letters(bytes.len()) + 4);
    let all = s.alphabet.letters();
    let letter = |v: u32| all[v as usize % all.len()];
    if s.alphabet == Alphabet::Base64 {
        for part in bytes.chunks(STEP) {
            cancel_point();
            let (whole, rest) = part.as_chunks::<3>();
            for x in whole {
                let bits = u32::from_be_bytes([0, x[0], x[1], x[2]]);
                letters.extend_from_slice(&[letter(bits >> 18), letter(bits >> 12), letter(bits >> 6), letter(bits)]);
            }
            if !rest.is_empty() {
                let bits = u32::from_be_bytes([0, rest[0], rest.get(1).copied().unwrap_or(0), 0]);
                let last = [letter(bits >> 18), letter(bits >> 12), letter(bits >> 6)];
                letters.extend_from_slice(&last[..rest.len() + 1]);
            }
        }
    } else {
        letters.extend(bytes.iter().flat_map(|b| [letter(u32::from(b >> 4)), letter(u32::from(b & 15))]));
    }
    let (mut at, mut from) = (0, 0);
    for n in s.lines(letters.len()) {
        if from != 0 {
            to[at..at + s.between.len()].copy_from_slice(&s.between);
            at += s.between.len();
        }
        to[at..at + n].copy_from_slice(&letters[from..from + n]);
        (at, from) = (at + n, from + n);
    }
    to[at..].fill(b'=');
}

/// Something packed in what letters stand for: a stream or a part of it.
#[derive(Clone, Default, Debug)]
pub struct Inner {
    /// Where its packed bytes begin, how many there are, and in which slices, but for the last one: see `BETWEEN`.
    pub at: usize,
    pub size: usize,
    pub slices: Vec<u32>,
    pub content: usize,
    /// How much of what comes before its content is needed as well.
    pub window: usize,
    pub notes: Vec<u8>,
}
/// Where packed bytes lie that begin at `at`.
fn places(at: usize, size: usize, slices: &[u32]) -> impl Iterator<Item = Range<usize>> {
    let (mut at, mut left, mut slices) = (at, size, slices.iter());
    core::iter::from_fn(move || {
        let n = if left == 0 { return None } else { slices.next().map_or(left, |s| left.min(*s as usize)) };
        let begin = at;
        (at, left) = (at + n + BETWEEN as usize, left - n);
        Some(begin..begin + n)
    })
}
/// Takes the packed bytes of all of these out.
pub fn take_out(bytes: &[u8], inner: &[Inner]) -> Vec<u8> {
    let (mut out, mut at) = (heap::list(bytes.len()), 0);
    for x in inner.iter().flat_map(|x| places(x.at, x.size, &x.slices)) {
        out.extend_from_slice(&bytes[at..x.start]);
        at = x.end;
    }
    out.extend_from_slice(&bytes[at..]);
    out
}
/// Notes for a run, with what has been opened in it. These have to come in order and may not overlap.
pub fn note(s: &Setting, inner: &[Inner]) -> Vec<u8> {
    let mut out = ByteWriter::new();
    out.byte(LETTERS.into());
    out.byte((s.alphabet as u8 | if s.is_filled { FILLED } else { 0 }).into());
    out.number(s.width as u64);
    if s.width != 0 {
        out.number(s.first as u64);
        out.sized(&s.between);
    }
    out.number(inner.len() as u64);
    let mut done = 0;
    for x in inner {
        out.number((x.at - done) as u64);
        done = places(x.at, x.size, &x.slices).last().map_or(x.at, |p| p.end);
    }
    let fields: [fn(&Inner) -> usize; 5] =
        [|x| x.size, |x| x.content, |x| x.window, |x| x.notes.len(), |x| x.slices.len()];
    for field in fields {
        inner.iter().for_each(|x| out.number(field(x) as u64));
    }
    inner.iter().flat_map(|x| &x.slices).for_each(|s| out.number((*s).into()));
    inner.iter().for_each(|x| out.bytes(&x.notes));
    out.into_data()
}

/// Makes the letters again.
pub fn play(notes: &[u8], content: &[u8], to: &mut [u8]) -> bool {
    let again =
        |x: &Inner, _: usize, notes: &[u8], content: &[u8], to: &mut [u8]| super::play(notes, content, x.window, to);
    PerThread::with(&SPACE, |space| play_with(notes, content, to, space, again).is_some())
}
/// Whether this text comes of the notes and the content. `bytes`: what the letters stand for, from which the packed streams in there are taken as they are: whoever has made their
/// notes has tried them.
pub fn is_right(notes: &[u8], content: &[u8], bytes: &[u8], text: &[u8]) -> bool {
    let as_they_are = |x: &Inner, at: usize, _: &[u8], _: &[u8], to: &mut [u8]| {
        let mut rest = to;
        places(at, x.size, &x.slices).all(|p| {
            let there = rest.split_off_mut(..p.len()).zip(bytes.get(p));
            there.map(|(to, from)| to.copy_from_slice(from)).is_some()
        })
    };
    let mut again = heap::zeros(text.len());
    let made = PerThread::with(&SPACE, |space| play_with(notes, content, &mut again, space, as_they_are));
    made.is_some() && again == text
}
/// `again`: makes the packed bytes of a stream, which begin at a certain place, of its notes and its content with what it needs before that.
fn play_with(
    notes: &[u8], content: &[u8], to: &mut [u8], space: &mut Workspace,
    mut again: impl FnMut(&Inner, usize, &[u8], &[u8], &mut [u8]) -> bool,
) -> Option<()> {
    let check = |b: bool| b.then_some(());
    let mut r = ByteReader::new(notes);
    check(r.byte() == LETTERS)?;
    let how = r.byte();
    let alphabet = *Alphabet::ALL.get(usize::from(how & (FILLED - 1)))?;
    let is_filled = how & FILLED != 0;
    check(how < 2 * FILLED && (alphabet == Alphabet::Base64 || !is_filled))?;
    let width = r.number_up_to(to.len() as u64) as usize;
    let (mut first, mut between) = (0, Vec::new());
    if width != 0 {
        first = r.number_up_to(width as u64) as usize;
        between = heap::copy_of(r.sized());
        check(first != 0 && (1..=MOST_BETWEEN).contains(&between.len()))?;
    }
    let setting = Setting { alphabet, is_filled, width, first, between };

    // Each of them takes 80 bytes of memory. Nobody opens a stream of less than 96 packed bytes, and long ones are cut into parts of about a megabyte of content, so four times as many as there can be are enough.
    let most_streams = 64 + to.len() as u64 / 32;
    let mut inner = heap::filled(Inner::default(), r.number_up_to(most_streams.min(r.left() as u64 / 6)) as usize);
    let most = to.len() as u64;
    inner.iter_mut().for_each(|x| x.at = r.number_up_to(most) as usize);
    inner.iter_mut().for_each(|x| x.size = r.number_up_to(most) as usize);
    inner.iter_mut().for_each(|x| x.content = r.number_up_to(content.len() as u64) as usize);
    inner.iter_mut().for_each(|x| x.window = r.number_up_to(super::MOST_WINDOW) as usize);
    let sizes: Vec<u64> = heap::gather(inner.iter().map(|_| r.number_up_to(notes.len() as u64)));
    let counts: Vec<u64> = heap::gather(inner.iter().map(|_| r.number_up_to(notes.len() as u64)));
    for (x, n) in inner.iter_mut().zip(counts) {
        // none of them is empty, nor is the last one, which is not listed
        check(n <= r.left() as u64 && n < x.size.max(1) as u64)?;
        x.slices = heap::gather((0..n).map(|_| r.number_up_to(most) as u32));
        check(x.slices.iter().all(|s| *s != 0))?;
        check(x.slices.iter().map(|s| u64::from(*s)).sum::<u64>() < x.size.max(1) as u64)?;
    }
    check(r.ok())?;
    let packed: usize = inner.iter().map(|x| x.size).sum();
    let plain = content.len().checked_sub(inner.iter().map(|x| x.content).sum())?;
    let count = plain.checked_add(packed)?;
    check(count <= to.len() && setting.size(count) == to.len())?;
    let Workspace { letters, bytes } = space;
    if inner.is_empty() {
        check(r.left() == 0)?;
        write(content, &setting, letters, to);
        return Some(());
    }

    // first what is packed in there, then all that lies in between
    bytes.clear();
    bytes.stretch(count, 0);
    let (mut done, mut from, mut own) = (0, 0, plain);
    let mut whole: Vec<u8> = Vec::new();
    for (x, size) in inner.iter().zip(sizes) {
        cancel_point();
        let notes = r.bytes(size);
        // one within the other would be too much of a good thing
        check(notes.first().is_some_and(|b| *b != LETTERS) && x.size != 0 && x.window <= own - plain)?;
        let at = done + x.at;
        let end = at + x.size + x.slices.len() * BETWEEN as usize;
        check(end <= count)?;
        let content_of = &content[own - x.window..own + x.content];
        if x.slices.is_empty() {
            check(again(x, at, notes, content_of, &mut bytes[at..end]))?;
        } else {
            whole.clear();
            whole.stretch(x.size, 0);
            check(again(x, at, notes, content_of, &mut whole))?;
        }
        let (mut packed, mut last) = (&whole[..], done);
        for p in places(at, x.size, &x.slices) {
            let gap = p.start - last;
            bytes[last..p.start].copy_from_slice(content.get(from..from + gap).filter(|_| from + gap <= plain)?);
            if !x.slices.is_empty() {
                let n = p.len();
                bytes[p.clone()].copy_from_slice(&packed[..n]);
                packed = &packed[n..];
            }
            (from, last) = (from + gap, p.end);
        }
        (done, own) = (end, own + x.content);
    }
    check(r.ok() && r.left() == 0 && plain - from == count - done)?;
    bytes[done..].copy_from_slice(&content[from..plain]);
    write(bytes, &setting, letters, to);
    Some(())
}
