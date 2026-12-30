//! Pictures as programs put them into GIF files. This packer has nothing in common with the one in the engine but the format.
use std::collections::HashMap;

use crate::{Content, Kind, Rng};

/// What programs do differently.
#[derive(Clone, Debug)]
pub struct GifPacker {
    /// Bits of a dot, 2 to 8.
    pub depth: u32,
    /// After how many codes each table ends, one after the other, and all that come after these. 0: never.
    pub tables: Vec<usize>,
    pub every: usize,
    /// Size of all blocks but the last one.
    pub block: usize,
    /// Whether there is a code for a new table at the beginning, and one for the end.
    pub begins: bool,
    pub ends: bool,
    /// What the last byte has in the bits that nobody needs, and bytes behind that.
    pub spare: u8,
    pub behind: Vec<u8>,
    /// One of so many strings is shorter than it could be, which hardly any program does.
    pub short: Option<usize>,
}
impl GifPacker {
    /// As nearly all of them do it: a new table as soon as the old one is full.
    pub fn usual(depth: u32) -> Self {
        let every = 4096 - (1 << depth) - 2;
        let (tables, behind) = (Vec::new(), Vec::new());
        Self { depth, tables, every, block: 255, begins: true, ends: true, spare: 0, behind, short: None }
    }
    pub fn any(rng: &mut Rng) -> Self {
        let mut p = Self::usual(2 + rng.below(7) as u32);
        p.every -= rng.below(4);
        if rng.one_in(2) {
            p.every = *rng.pick(&[0, 1, 2, 3, 100, 1000, p.every]);
            p.tables = (0..rng.below(5)).map(|_| 1 + rng.size(6000)).collect();
            p.block = 1 + rng.below(255);
            (p.begins, p.ends) = (!rng.one_in(4), !rng.one_in(4));
            // without a code for the end they would be more dots
            if p.ends && rng.one_in(3) {
                p.spare = rng.number() as u8;
                p.behind = (0..rng.below(4)).map(|_| rng.number() as u8).collect();
            }
        }
        p
    }
    /// The bits of a dot, the blocks with their sizes, and the empty one at the end.
    pub fn pack(&self, dots: &[u8], rng: &mut Rng) -> Vec<u8> {
        let (clear, mut bits) = (1u32 << self.depth, Vec::<bool>::new());
        let put = |bits: &mut Vec<bool>, code: u32, width: u32| bits.extend((0..width).map(|k| code >> k & 1 != 0));
        // Whoever unpacks knows a string only when the next one has come, and the codes get wider when it needs that.
        let width = |known: usize| (clear as usize + 2 + known.saturating_sub(1)).min(4095).ilog2() + 1;
        let mut tables = self.tables.iter().copied().chain(core::iter::repeat(self.every));
        let (mut left, mut codes) = (tables.next().unwrap(), 0usize);
        let mut known: HashMap<(u32, u8), u32> = HashMap::new();
        if self.begins {
            put(&mut bits, clear, self.depth + 1);
        }
        let mut string = u32::from(dots[0]);
        for &dot in &dots[1..] {
            let longer = known.get(&(string, dot)).filter(|_| !self.short.is_some_and(|n| rng.one_in(n)));
            if let Some(longer) = longer {
                string = *longer;
                continue;
            }
            put(&mut bits, string, width(codes));
            codes += 1;
            let next = clear as usize + 1 + codes;
            if next < 4096 {
                known.entry((string, dot)).or_insert(next as u32);
            }
            if codes == left {
                put(&mut bits, clear, width(codes));
                known.clear();
                (left, codes) = (tables.next().unwrap(), 0);
            }
            string = u32::from(dot);
        }
        put(&mut bits, string, width(codes));
        if self.ends {
            put(&mut bits, clear + 1, width(codes + 1));
        }
        let used = bits.len();
        bits.extend((used..used.next_multiple_of(8)).map(|i| self.spare >> (i % 8) & 1 != 0));
        let mut all: Vec<u8> = bits.chunks(8).map(|b| b.iter().rev().fold(0, |x, b| x << 1 | u8::from(*b))).collect();
        all.extend(&self.behind);
        let mut out = vec![self.depth as u8];
        for part in all.chunks(self.block) {
            out.push(part.len() as u8);
            out.extend(part);
        }
        out.push(0);
        out
    }
    /// A file with some pictures of that width, one after the other, as if they moved.
    pub fn file(&self, width: usize, pictures: &[Vec<u8>], rng: &mut Rng) -> Vec<u8> {
        let number = |n: usize| (n as u16).to_le_bytes();
        let height = pictures.iter().map(|p| p.len().div_ceil(width)).max().unwrap_or(1);
        let colours = 1usize << self.depth;
        let mut out = b"GIF89a".to_vec();
        out.extend([number(width), number(height)].concat());
        out.extend([0x80 | self.depth as u8 - 1, 0, 0]);
        out.extend((0..3 * colours).map(|i| (i * 37) as u8));
        out.extend(b"!\xff\x0bNETSCAPE2.0\x03\x01\0\0\0");
        for p in pictures {
            out.extend([0x21, 0xf9, 4, 0, 10, 0, 0, 0]);
            let own = rng.one_in(3);
            out.push(b',');
            out.extend([number(0), number(0), number(width), number(p.len().div_ceil(width))].concat());
            out.push(if own { 0x80 | self.depth as u8 - 1 } else { 0 });
            out.extend((0..if own { 3 * colours } else { 0 }).map(|i| (i * 11) as u8));
            out.extend(self.pack(p, rng));
        }
        out.push(b';');
        out
    }
}
/// Dots of so many bits, of any kind.
pub fn any_dots(content: &mut Content, size: usize, depth: u32) -> Vec<u8> {
    let kind = *content.rng.pick(&[Kind::Zeros, Kind::Random, Kind::Repeats, Kind::Picture, Kind::Text, Kind::Code]);
    let mut dots = content.make(kind, size.max(1));
    dots.truncate(size.max(1));
    let few = content.rng.one_in(2);
    dots.iter_mut()
        .for_each(|d| *d = if few { *d % 5 & 7 >> (3 - depth.min(3)) } else { *d & ((1u32 << depth) - 1) as u8 });
    dots
}
/// A file with pictures that differ a little from each other.
pub fn any_gif(content: &mut Content, most: usize) -> Vec<u8> {
    let packer = GifPacker::any(&mut content.rng);
    let width = 1 + content.rng.size(300);
    let size = width * (1 + content.rng.below(most / width + 1));
    let mut dots = any_dots(content, size, packer.depth);
    let mut pictures = vec![dots.clone()];
    for _ in 0..content.rng.below(4) {
        for _ in 0..content.rng.below(50) {
            let at = content.rng.below(dots.len());
            dots[at] = content.rng.below(1 << packer.depth) as u8;
        }
        pictures.push(dots.clone());
    }
    packer.file(width, &pictures, &mut content.rng)
}
