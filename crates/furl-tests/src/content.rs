//! Made-up contents of all kinds.
use furl_engine::base::hash::hash_bytes;
use furl_engine::codec::columns::{self, Field, Layout, MOST_RECORD, Unit, Way};
use furl_engine::codec::samples::{self, Shape};

use crate::{Drawing, Packer, Rng, Wrap, any_gif, any_mail, photo};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Zeros,
    Random,
    Text,
    Code,
    Table,
    Program,
    Repeats,
    Sound,
    Picture,
    Dense,
    Wide,
    Foreign,
    Keys,
    Packed,
    Photos,
    Readings,
    Arm,
    Mixed,
}
impl Kind {
    pub const ALL: [Kind; 18] = {
        use Kind::*;
        [
            Zeros, Random, Text, Code, Table, Program, Repeats, Sound, Picture, Dense, Wide, Foreign, Keys, Packed,
            Photos, Readings, Arm, Mixed,
        ]
    };
}

pub struct Content {
    pub rng: Rng,
    words: Vec<String>,
    /// This one, and some of Windows if they are there: also for 32 bits.
    programs: Vec<Vec<u8>>,
}
/// The largest part of a program that is there to be run: of one for Windows, or for Linux with 64 bits. There it is a section, as some linkers put tables and constants into one segment with it.
fn code_in(program: &[u8]) -> &[u8] {
    let number = |at: usize, n: usize| program[at..at + n].iter().rev().fold(0, |x, b| x << 8 | *b as usize);
    let part = |head: usize, at: usize, size: usize, n: usize| (number(head + size, n), number(head + at, n));
    let (size, at) = if program.starts_with(b"\x7fELF") {
        let heads = (0..number(60, 2)).map(|i| number(40, 8) + i * number(58, 2));
        let runs = heads.filter(|h| number(h + 4, 4) == 1 && number(h + 8, 8) & 4 != 0);
        runs.map(|h| part(h, 24, 32, 8)).max()
    } else {
        let head = number(60, 4);
        let heads = (0..number(head + 6, 2)).map(|i| head + 24 + number(head + 20, 2) + 40 * i);
        heads.filter(|h| number(h + 36, 4) & 0x2000_0000 != 0).map(|h| part(h, 20, 16, 4)).max()
    }
    .unwrap();
    &program[at..at + size]
}
impl Content {
    /// Numbers of a neural network, four bytes each: in every layer they lie around zero, some closer and some further away.
    pub fn weights(&mut self, count: usize) -> Vec<u8> {
        let layer = count.div_ceil(4);
        let mut spread = 0.0;
        let one = |i: usize| {
            if i.is_multiple_of(layer) {
                spread = 0.001 * (1 + self.rng.below(60)) as f32;
            }
            // the sum of many is close to what is called normal
            let sum: usize = (0..6).map(|_| self.rng.below(1 << 20)).sum();
            (sum as f32 / (1 << 20) as f32 - 3.0) * spread
        };
        (0..count).map(one).flat_map(f32::to_le_bytes).collect()
    }
    pub fn new(name: &str) -> Self {
        let mut rng = Rng::new(name);
        let letter = |rng: &mut Rng| (b'a' + rng.below(26).min(rng.below(26)) as u8) as char;
        let words = (0..700).map(|_| (0..2 + rng.below(9)).map(|_| letter(&mut rng)).collect()).collect();
        let windows = std::env::var("SystemRoot").unwrap_or_default();
        let others = ["SysWOW64\\msvcrt.dll", "System32\\shlwapi.dll"].map(|s| format!("{windows}\\{s}").into());
        let programs = [std::env::current_exe().unwrap()].into_iter().chain(others);
        let programs = programs.filter_map(|p| std::fs::read(p).ok()).filter(|b| !b.is_empty()).collect();
        Self { rng, words, programs }
    }
    /// Some words come much more often than others.
    fn word(&mut self) -> &str {
        let most = 1 + self.rng.below(self.words.len());
        &self.words[self.rng.below(most)]
    }
    /// What the processor runs of this program, and nothing else. `Kind::Program` can be any part of a file, and in one for Linux two thirds are something else.
    pub fn code(&mut self, n: usize) -> Vec<u8> {
        let (code, mut b) = (code_in(&self.programs[0]), Vec::with_capacity(n));
        while b.len() < n {
            let left = n - b.len();
            let at = if code.len() > left { self.rng.below(code.len() - left) } else { 0 };
            b.extend_from_slice(&code[at..code.len().min(at + left)]);
        }
        b
    }
    pub fn any(&mut self, n: usize) -> Vec<u8> {
        let kind = *self.rng.pick(&Kind::ALL);
        self.make(kind, n)
    }
    pub fn make(&mut self, kind: Kind, n: usize) -> Vec<u8> {
        let mut b = Vec::with_capacity(n + 64);
        match kind {
            Kind::Zeros => b.resize(n, 0),
            Kind::Random => {
                while b.len() < n {
                    b.extend_from_slice(&self.rng.number().to_le_bytes());
                }
            }
            Kind::Text => {
                while b.len() < n {
                    let at = b.len();
                    b.extend_from_slice(self.word().as_bytes());
                    if self.rng.one_in(9) {
                        b[at].make_ascii_uppercase();
                    }
                    let end = if self.rng.one_in(11) {
                        ". "
                    } else if self.rng.one_in(14) {
                        "\r\n"
                    } else {
                        " "
                    };
                    b.extend_from_slice(end.as_bytes());
                }
            }
            Kind::Code => {
                while b.len() < n {
                    let (r, w) = (&mut self.rng, &self.words);
                    let (a, c, number, d) = (r.below(40), r.below(9), r.below(100), r.below(30));
                    let line = format!("    if ({}_{} == {number}) return {};\n", w[a], w[c], w[d]);
                    b.extend_from_slice(line.as_bytes());
                }
            }
            Kind::Table => {
                for i in 0.. {
                    if b.len() >= n {
                        break;
                    }
                    let row = [i, 1000 + i * 7 + self.rng.below(5) as u32, self.rng.below(300) as u32, 0x3f80_0000];
                    row.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
                }
            }
            Kind::Program => {
                while b.len() < n {
                    let program = self.rng.pick(&self.programs);
                    let (size, left) = (program.len(), n - b.len());
                    let at = if size > left { self.rng.below(size - left) } else { 0 };
                    b.extend_from_slice(&program[at..size.min(at + left)]);
                }
            }
            Kind::Repeats => {
                let size = 700 + self.rng.below(3000);
                let part = self.make(Kind::Random, size);
                while b.len() < n {
                    b.extend_from_slice(&part);
                    if self.rng.one_in(4) {
                        b.extend_from_slice(self.rng.pick(&self.words).as_bytes());
                    }
                }
            }
            // two channels, mostly of 16 bits; every other one has a head that says so
            Kind::Sound => {
                let of = self.rng.below(8);
                if self.rng.one_in(2) {
                    b = head_of_sound(of, n as u32);
                }
                for i in 0u32.. {
                    if b.len() >= n {
                        break;
                    }
                    for pitch in [97, 131] {
                        let at = i.wrapping_mul(pitch) % 32768;
                        let wave = if at < 16384 { at } else { 32768 - at };
                        let v = (wave / 2) as i32 - 4096 + self.rng.below(32) as i32;
                        let more = v << 8 | self.rng.below(256) as i32;
                        match of {
                            // 24 bits: all of them, or some that are always zero
                            0 => b.extend_from_slice(&more.to_le_bytes()[..3]),
                            1 => b.extend_from_slice(&(v << 6).to_be_bytes()[1..]),
                            2 => b.extend_from_slice(&(more << 8).to_le_bytes()),
                            // floats: as they come out of a file of 16 bits, and louder
                            3 => b.extend_from_slice(&(v as f32 / 32768.0).to_le_bytes()),
                            4 => b.extend_from_slice(&(v as f32 * 5.3e-5).to_le_bytes()),
                            _ => b.extend_from_slice(&(v as i16).to_le_bytes()),
                        }
                    }
                }
            }
            // three colours, 200 dots to a row
            Kind::Picture => {
                for dot in 0.. {
                    if b.len() >= n {
                        break;
                    }
                    let (x, y) = ((dot % 200) as f64, (dot / 200 % 90) as f64);
                    for colour in [0.0, 0.9, 1.8] {
                        let v = 100.0 + 50.0 * (x * 0.03 + colour).sin() + y + self.rng.below(4) as f64;
                        b.push(v as u8);
                    }
                }
            }
            // like the pictures of a camera: not random, but next to nothing can be saved
            Kind::Dense => {
                while b.len() < n {
                    let r = self.rng.number();
                    b.push(if r % 10 != 0 { (r >> 8) as u8 } else { (r >> 8) as u8 & 0xf0 });
                }
            }
            // UTF-16 with its mark, and now and then a letter of another kind
            Kind::Wide => {
                b.extend_from_slice(b"\xff\xfe");
                while b.len() < n {
                    let word = self.word().to_string() + " ";
                    for c in word.encode_utf16() {
                        let c = if self.rng.one_in(99) { self.rng.number() as u16 } else { c };
                        b.extend_from_slice(&c.to_le_bytes());
                    }
                    if self.rng.one_in(5000) {
                        b.push(7); // the rest lies one byte further on
                    }
                }
            }
            // UTF-8 with two bytes to a letter
            Kind::Foreign => {
                while b.len() < n {
                    let word: String =
                        self.word().bytes().map(|c| char::from_u32(0x430 + u32::from(c - b'a')).unwrap()).collect();
                    b.extend_from_slice(word.as_bytes());
                    b.extend_from_slice(if self.rng.one_in(11) { b".\n" } else { b" " });
                }
            }
            // values that look random and come again and again, sometimes with a number beside them
            Kind::Keys => {
                let (width, number) = (*self.rng.pick(&[8, 12, 16, 20, 32]), self.rng.one_in(3));
                let values = self.make(Kind::Random, width * (1 + n / width / 8));
                for i in 0u32.. {
                    if b.len() >= n {
                        break;
                    }
                    let at = self.rng.below(values.len() / width) * width;
                    b.extend_from_slice(&values[at..at + width]);
                    if number {
                        b.extend_from_slice(&i.to_le_bytes());
                    }
                }
            }
            // streams of DEFLATE as in ZIP files, pictures and the like, GIF files, and some bytes in between
            Kind::Packed => {
                while b.len() < n {
                    if self.rng.one_in(6) {
                        b.extend(any_gif(self, (3 * n).min(1 << 20)));
                        continue;
                    }
                    if self.rng.one_in(6) {
                        b.extend(any_mail(self, 1 + n.min(1 << 18)));
                        continue;
                    }
                    if self.rng.one_in(4) {
                        let size = 1 + self.rng.below((3 * n).min(1 << 20));
                        let mut drawing = Drawing::any(self, size);
                        if self.rng.one_in(8) {
                            // one that lies about itself, but all sizes fit
                            (drawing.depth, drawing.height) = (0, drawing.content.len() as u32);
                        }
                        let stream = Packer::any(&mut self.rng).pack(&drawing.content, &mut self.rng);
                        b.extend(drawing.file(&stream, &mut self.rng));
                        continue;
                    }
                    let kind = Kind::ALL[self.rng.below(Kind::ALL.len() - 1)];
                    let size = 1 + self.rng.below((3 * n).min(2 << 20));
                    let content = self.make(kind, size);
                    let stream = Packer::any(&mut self.rng).pack(&content, &mut self.rng);
                    let wrap = *self.rng.pick(&Wrap::ALL);
                    b.extend(wrap.around(&stream, &content, &mut self.rng));
                    for _ in 0..self.rng.below(12) {
                        b.push(self.rng.number() as u8);
                    }
                }
            }
            // JPEG files, one behind the other, with some bytes in between
            Kind::Photos => {
                while b.len() < n {
                    b.extend(photo(&mut self.rng));
                    for _ in 0..self.rng.below(5) {
                        b.push(self.rng.number() as u8);
                    }
                }
            }
            // records of numbers as instruments write them
            Kind::Readings => {
                let mut table = Readings::any(&mut self.rng);
                while b.len() < n {
                    table.add(&mut b, &mut self.rng);
                }
            }
            // programs for ARM64: functions that call each other, made of phrases that come again and again, as compilers do it, with data in between
            Kind::Arm => {
                let functions: Vec<usize> = (0..60).map(|_| self.rng.below(n / 4 + 1)).collect();
                let word = |rng: &mut Rng| {
                    let any = rng.number() as u32;
                    match rng.below(12) {
                        0..=3 => 0xF940_0000 | any & 0x000F_FFFF,  // LDR
                        4..=6 => 0xAA00_03E0 | any & 0x001F_001F,  // MOV
                        7 | 8 => 0x9100_0000 | any & 0x000F_FFFF,  // ADD
                        9 | 10 => 0xA900_0000 | any & 0x003F_FFFF, // STP
                        _ => 0xD65F_03C0,                          // RET
                    }
                };
                let phrases: Vec<Vec<u32>> =
                    (0..150).map(|_| (0..2 + self.rng.below(7)).map(|_| word(&mut self.rng)).collect()).collect();
                while b.len() < n {
                    if self.rng.one_in(1500) {
                        let size = 4 * self.rng.below(2000);
                        let kind = *self.rng.pick(&[Kind::Zeros, Kind::Random, Kind::Keys]);
                        b.extend_from_slice(&self.make(kind, size));
                    }
                    let phrase = &phrases[self.rng.below(150).min(self.rng.below(150))];
                    phrase.iter().for_each(|w| b.extend_from_slice(&w.to_le_bytes()));
                    let here = b.len() / 4;
                    let call = 0x9400_0000 | self.rng.pick(&functions).wrapping_sub(here) as u32 & 0x03FF_FFFF;
                    let page = 0x9000_0000 | (self.rng.below(200) as u32) << 5 | self.rng.below(4) as u32;
                    b.extend_from_slice(&if self.rng.one_in(6) { page } else { call }.to_le_bytes());
                }
            }
            Kind::Mixed => {
                while b.len() < n {
                    let kind = Kind::ALL[self.rng.below(Kind::ALL.len() - 1)];
                    let size = 1 + self.rng.below(n / 3 + 1);
                    b.extend_from_slice(&self.make(kind, size));
                }
            }
        }
        b.truncate(n);
        b
    }
}

/// A table of numbers that change by a little from one record to the next, each kind in its own way.
pub struct Readings {
    /// Bytes in front of the first record.
    head: usize,
    columns: Vec<Column>,
}
struct Column {
    of: usize,
    /// Its number now, in units of this. Below zero: so many of them make one.
    now: i64,
    unit: f64,
    /// Whether some records have nothing there, or something that is no number.
    odd: bool,
}
impl Column {
    fn value(&self) -> f64 {
        if self.unit < 0.0 { self.now as f64 / -self.unit } else { self.now as f64 * self.unit }
    }
}
impl Readings {
    pub fn any(rng: &mut Rng) -> Self {
        let units = [-10.0, -100.0, -1000.0, -1e7, 0.01, 3.3 / 4095.0, 7.27e-8, 0.5, 25.0];
        let mut column = || Column {
            of: rng.below(10),
            now: rng.below(100_000) as i64 - 20_000,
            unit: *rng.pick(&units),
            odd: rng.one_in(6),
        };
        let columns = (0..7).map(|_| column()).collect::<Vec<_>>();
        let columns = columns.into_iter().take(1 + rng.below(7)).collect();
        Self { head: if rng.one_in(2) { 0 } else { rng.below(60) }, columns }
    }
    pub fn add(&mut self, to: &mut Vec<u8>, rng: &mut Rng) {
        for _ in 0..core::mem::take(&mut self.head) {
            to.push(rng.number() as u8);
        }
        for c in &mut self.columns {
            let step = rng.below(41) as i64 - 20;
            c.now += if c.of < 2 { 1000 + step } else { step };
            let odd = c.odd && rng.one_in(200);
            let (now, value) = (c.now, c.value());
            match c.of {
                // a clock
                0 => to.extend(now.to_le_bytes()),
                1 => to.extend((now as i32).to_be_bytes()),
                2 => to.extend((now as i16).to_be_bytes()),
                3 => to.extend((now as i32).to_le_bytes()),
                4 | 5 => {
                    let odd_ones = [f64::NAN, -0.0, f64::INFINITY, 5e-324, -9999.0, f64::from_bits(rng.number())];
                    to.extend(if odd { *rng.pick(&odd_ones) } else { value }.to_le_bytes());
                }
                6 | 7 => {
                    let odd_ones = [f32::NAN, -0.0, f32::NEG_INFINITY, 1e-45, f32::from_bits(rng.number() as u32)];
                    let x = if odd { *rng.pick(&odd_ones) } else { value as f32 };
                    to.extend(if c.of == 6 { x.to_le_bytes() } else { x.to_be_bytes() });
                }
                8 => to.push(rng.below(3) as u8),
                _ => to.extend([0x2a, 0]),
            }
        }
    }
}

/// Content that makes sorting and the search for repeats work hard.
pub fn hard_content(n: usize, rng: &mut Rng) -> Vec<u8> {
    let first = if rng.one_in(2) { b'a' } else { rng.number() as u8 };
    let most = if rng.one_in(2) { 4 } else { 256 };
    let letters = 1 + rng.below(most);
    let letter = |rng: &mut Rng| first.wrapping_add(rng.below(letters) as u8);
    let mut b = Vec::new();
    match rng.below(8) {
        // a period
        0 => {
            let p = 1 + rng.size(n);
            while b.len() < n {
                b.push(if b.len() < p { letter(rng) } else { b[b.len() - p] });
            }
        }
        // the words of Fibonacci
        1 => {
            let mut before = vec![letter(rng)];
            b = vec![before[0], letter(rng)];
            while b.len() < n {
                let next = [&b[..], &before].concat();
                before = std::mem::replace(&mut b, next);
            }
        }
        // the sequence of Thue and Morse
        2 => {
            let two = [letter(rng), letter(rng)];
            b.extend((0..n).map(|i| two[i.count_ones() as usize & 1]));
        }
        // runs that get longer and longer
        3 => {
            let (step, mut k) = (rng.below(20), 1);
            while b.len() < n {
                b.resize(b.len() + k, letter(rng));
                b.push(letter(rng));
                k += step;
            }
        }
        // a few blocks in any order
        4 => {
            let size = 1 + rng.size(100_000);
            let count = 1 + rng.below(20);
            let blocks: Vec<Vec<u8>> = (0..count).map(|_| (0..size).map(|_| letter(rng)).collect()).collect();
            while b.len() < n {
                b.extend_from_slice(rng.pick(&blocks));
            }
        }
        // the same forwards and backwards
        5 => {
            while b.len() < n {
                b.push(if b.len() <= n / 2 { letter(rng) } else { b[n - b.len()] });
            }
        }
        // counting
        6 => {
            let first = rng.number() as u32;
            for i in 0..n.div_ceil(4) as u32 {
                let v = first.wrapping_add(i);
                b.extend(if letters & 1 != 0 { v.to_le_bytes() } else { v.to_be_bytes() });
            }
        }
        _ => b.extend((0..n).map(|_| letter(rng))),
    }
    b.resize(n, 0);
    if n != 0 && rng.one_in(2) {
        for _ in 0..rng.below(1000) {
            let at = rng.below(n);
            b[at] = letter(rng);
        }
    }
    b
}

/// Some way to take data as samples: all of them have to work with whatever comes, but `settle()` may say no to floats.
pub fn any_shape(rng: &mut Rng) -> Shape {
    let (width, float) =
        *rng.pick(&[(1, false), (2, false), (1, false), (2, false), (3, false), (4, false), (4, true)]);
    let rows = if rng.one_in(8) { samples::MAX_ROW - samples::MIN_ROW } else { 700 } as usize;
    Shape {
        width,
        float,
        big: rng.one_in(2),
        negative: float || rng.one_in(2),
        channels: 1 + rng.below(samples::MAX_CHANNELS) as u8,
        row: if width > 2 || rng.one_in(2) { 0 } else { samples::MIN_ROW + rng.below(rows) as u32 },
        skip: rng.below(64) as u32,
        ..Default::default()
    }
}

/// Some way to take data as a table: all of them have to work with whatever comes.
pub fn any_layout(rng: &mut Rng) -> Layout {
    let ways = [Way::Itself, Way::Last, Way::Trend, Way::Mean];
    let units = [Unit::Over(100.0), Unit::Over(3.0), Unit::Times(0.5), Unit::Times(7.27e-8), Unit::Times(1e30)];
    let (mut fields, mut size) = (Vec::new(), 0);
    let most = 1 + rng.size(MOST_RECORD - 1);
    while size < most {
        let width = 1u8 << rng.below(4);
        let (way, unit) = (*rng.pick(&ways), *rng.pick(&units));
        let kind = match (rng.below(4), width) {
            (0, 1) => columns::Kind::Same(rng.number() as u8),
            (1 | 2, 2..) => columns::Kind::Whole(way),
            (3, 4..) => columns::Kind::Float(unit, way),
            _ => columns::Kind::Bytes { beside: rng.one_in(2) },
        };
        let is_number = matches!(kind, columns::Kind::Whole(_) | columns::Kind::Float(..));
        fields.push(Field { width, big: is_number && rng.one_in(2), kind });
        size += usize::from(width);
    }
    while size > MOST_RECORD {
        size -= usize::from(fields.pop().unwrap().width);
    }
    Layout { skip: if rng.one_in(3) { rng.below(300) } else { 0 }, fields }
}

/// What stands before so many bytes of `Kind::Sound`: as in a WAV file, or in AIFF if the high bytes come first.
fn head_of_sound(of: usize, size: u32) -> Vec<u8> {
    if of == 1 {
        let comm = [&[0, 0, 0, 18, 0, 2][..], &(size / 6).to_be_bytes(), &[0, 24], &[0; 10]].concat();
        let ssnd = [&(size + 8).to_be_bytes()[..], &[0; 8]].concat();
        return [b"FORM", &(size + 46).to_be_bytes()[..], b"AIFFCOMM", &comm, b"SSND", &ssnd].concat();
    }
    let (tag, bytes): (u16, u16) = [(1, 3), (0, 0), (1, 4), (3, 4), (3, 4)].get(of).copied().unwrap_or((1, 2));
    let format = [tag, 2, 0xac44, 0, 0, 0, 2 * bytes, 8 * bytes].map(u16::to_le_bytes).concat();
    let fmt = [&b"WAVEfmt "[..], &16u32.to_le_bytes(), &format].concat();
    [b"RIFF", &(size + 36).to_le_bytes()[..], &fmt, b"data", &size.to_le_bytes()].concat()
}

/// Two contents that differ although their sizes and checksums are the same: the checksum does not see the order of what lies within 2 KB, see `hash_leaf()`.
pub struct Lookalikes {
    pub name: &'static str,
    pub first: Vec<u8>,
    pub second: Vec<u8>,
}
/// Lets two numbers of 8 bytes change places so that the checksum does not show it. False if there are none that would do.
pub fn swap_unseen(data: &mut [u8], rng: &mut Rng) -> bool {
    let before = hash_bytes(data);
    for _ in 0..if data.len() < 256 { 0 } else { 20 } {
        let a = rng.below(data.len() / 8) * 8;
        let b = a / 2048 * 2048 + 128 * rng.below(16) + a % 128;
        // what lies behind the last 128 bytes of a megabyte is not added up
        let (leaf, size) = (a >> 20 << 20, data.len());
        let end = leaf + (size - leaf).min(1 << 20) / 128 * 128;
        if end - leaf >= 256 && a.max(b) + 8 <= end && data[a..a + 8] != data[b..b + 8] {
            (0..8).for_each(|i| data.swap(a + i, b + i));
            assert_eq!(hash_bytes(data), before, "{a} and {b} of {size}");
            return true;
        }
    }
    false
}
/// A checksum that sees all of this needs others here, and then whoever has relied on it can do so.
pub fn lookalikes(c: &mut Content) -> Vec<Lookalikes> {
    // lines of 128 bytes, as many programs write them
    let mut table = |lines: usize| -> Vec<Vec<u8>> {
        let line =
            |i: usize| format!("{i:08} {:<106} {:010}\r\n", format!("entry {}", c.rng.below(1 << 20)), i * i % 9973);
        (0..lines).map(line).map(String::into_bytes).collect()
    };
    let (large, small) = (table(24_000), table(4));
    let sorted_anew: Vec<Vec<u8>> = large.chunks(16).flat_map(|x| x.iter().rev().cloned()).collect();
    let (mut at_the_end, mut two) = (large.clone(), small.clone());
    at_the_end.swap(23_998, 23_999);
    two.swap(0, 1);
    let noise = c.make(Kind::Random, 300_000);
    let mut numbers = noise.clone();
    // two of them, of 8 bytes, that stand in the same column of 128
    (0..8).for_each(|i| numbers.swap(102_440 + i, 102_440 + 3 * 128 + i));
    // how many there are of 64 things: one of these becomes one of those
    let counts = |changed: [u64; 2]| -> Vec<u8> {
        let count = |i: u64| match i {
            5 => changed[0],
            21 => changed[1],
            _ => i * i % 90,
        };
        (0..64).flat_map(|i| count(i).to_le_bytes()).collect()
    };
    let all = [
        ("counts.sav", counts([3, 4]), counts([2, 5])),
        ("sorted anew.dat", large.concat(), sorted_anew.concat()),
        ("two lines at the end.dat", large.concat(), at_the_end.concat()),
        ("four lines.txt", small.concat(), two.concat()),
        ("numbers.bin", noise, numbers),
    ];
    let all = all.map(|(name, first, second)| Lookalikes { name, first, second });
    for x in &all {
        assert!(x.first != x.second && x.first.len() == x.second.len(), "{}", x.name);
        assert_eq!(hash_bytes(&x.first), hash_bytes(&x.second), "{}", x.name);
    }
    all.into()
}
