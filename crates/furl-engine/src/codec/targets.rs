//! Programs for ARM64: calls say whom they call, and not how far away that is. Whoever calls the same function from a hundred places has written a hundred
//! different numbers otherwise, as every instruction counts from itself.
//!
//! Two instructions do so all the time: BL, a call, and ADRP, which finds the page of an address. The number of the instruction, or of its page, is added to what they
//! say, and is taken off again later. Whatever was there comes back that way, code or not. What is code stands in a list beside the piece, because
//! data gets no smaller by this. How it is found may change at any time; what `restore` makes of a list may not.
use crate::base::bytes::{ByteReader, ByteWriter};
use crate::base::heap::{self, Roomy};
use crate::base::{load, store};

/// Instructions one behind the other. Every one of them has four bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stretch {
    /// Of the first one in the piece, in bytes.
    pub at: u32,
    pub count: u32,
}

/// So many are judged together.
const WINDOW: usize = 256;
/// What stands in the uppermost byte of most instructions, and rarely of anything else.
static USUAL: [bool; 256] = {
    const OFTEN: [u8; 62] = [
        0x0B, 0x0E, 0x11, 0x12, 0x13, 0x14, 0x17, 0x1A, 0x1B, 0x1E, 0x2A, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3D,
        0x4B, 0x4E, 0x51, 0x52, 0x53, 0x54, 0x6B, 0x6D, 0x6E, 0x71, 0x72, 0x78, 0x79, 0x8B, 0x90, 0x91, 0x92, 0x93,
        0x94, 0x97, 0x9A, 0x9B, 0xA8, 0xA9, 0xAA, 0xAD, 0xB0, 0xB4, 0xB5, 0xB8, 0xB9, 0xCB, 0xD0, 0xD1, 0xD2, 0xD3,
        0xD5, 0xD6, 0xEB, 0xF0, 0xF1, 0xF2, 0xF8, 0xF9,
    ];
    let mut t = [false; 256];
    let mut i = 0;
    while i < OFTEN.len() {
        t[OFTEN[i] as usize] = true;
        i += 1;
    }
    t
};
const CALL: u32 = 0x25;

/// What a window looks like.
#[derive(Clone, Copy, Default)]
struct Seen {
    usual: u16,
    /// Calls over less than 8 MB, and all others.
    near: u16,
    far: u16,
    /// Calls that do not know yet where they lead to, in a program that has not been put together. They all look alike already.
    open: u16,
}
impl Seen {
    fn of(window: &[u8]) -> Self {
        let mut s = Self::default();
        for w in window.as_chunks::<4>().0 {
            let w = u32::from_le_bytes(*w);
            s.usual += u16::from(USUAL[(w >> 24) as usize]);
            if w == CALL << 26 {
                s.open += 1;
            } else if w >> 26 == CALL {
                // 26 bits with a sign
                let far = (((w << 6) as i32) >> 6).unsigned_abs() >= 1 << 21;
                (s.near, s.far) = (s.near + u16::from(!far), s.far + u16::from(far));
            }
        }
        s
    }
    const fn may_be_code(self) -> bool {
        self.usual as usize * 3 >= WINDOW * 2
    }
}

/// Finds code in a piece that begins at this place in its file.
pub fn find(bytes: &[u8], place: u32, to: &mut Vec<Stretch>) {
    to.clear();
    let first = place.wrapping_neg() as usize % 4;
    let Some(bytes) = bytes.get(first..) else { return };
    let windows = bytes.chunks_exact(4 * WINDOW);
    let count = windows.len();
    // most of what is no text is no code for ARM64 either, and a few looks tell
    let few = windows.clone().step_by(16).filter(|w| Seen::of(w).may_be_code()).count();
    if few == 0 && count > 64 {
        return;
    }
    let seen: Vec<Seen> = heap::gather(windows.map(Seen::of));
    // calls are rarer than windows, so the neighbours count as well; in a good deal of code one instruction in twenty is one
    const NEAR: usize = 4;
    const LEAST_CALLS: u32 = 16;
    let is_code = |i: usize| {
        let around = &seen[i.saturating_sub(NEAR)..count.min(i + NEAR + 1)];
        let sum = |f: fn(&Seen) -> u16| around.iter().map(|s| u32::from(f(s))).sum::<u32>();
        let near = sum(|s| s.near);
        seen[i].may_be_code() && near >= LEAST_CALLS && near >= 4 * sum(|s| s.far) && near >= 4 * sum(|s| s.open)
    };
    // a few windows of something else in between do not matter
    const HOLE: usize = 3;
    let mut open: Option<(usize, usize)> = None;
    for i in (0..count).filter(|i| is_code(*i)) {
        open = match open {
            Some((begin, end)) if i <= end + HOLE => Some((begin, i + 1)),
            other => {
                to.extend(other.map(|x| stretch(first, x)));
                Some((i, i + 1))
            }
        };
    }
    to.extend(open.map(|x| stretch(first, x)));
    // outlines of letters can look like code for 2 KB
    const LEAST: usize = 8;
    to.retain(|x| x.count as usize >= LEAST * WINDOW);
}
fn stretch(first: usize, (begin, end): (usize, usize)) -> Stretch {
    Stretch { at: (first + 4 * WINDOW * begin) as u32, count: ((end - begin) * WINDOW) as u32 }
}

/// Adds the number of each instruction, or takes it off.
#[inline(always)]
unsafe fn turn<const BACK: bool>(at: *mut u8, count: usize, first: u32) {
    let change = |x: u32, by: u32| if BACK { x.wrapping_sub(by) } else { x.wrapping_add(by) };
    for i in 0..count {
        let (p, number) = (at.add(4 * i), first.wrapping_add(i as u32));
        let w: u32 = load(p);
        // BL: 26 bits, in instructions
        let call = w & 0xFC00_0000 | change(w, number) & 0x03FF_FFFF;
        // ADRP: 21 bits, in pages of 4 KB; the lowest two of them stand apart
        let page = change(w >> 29 & 3 | w >> 3 & 0x1F_FFFC, number >> 10);
        let page = w & 0x9000_001F | (page & 3) << 29 | (page >> 2 & 0x7_FFFF) << 5;
        let is_page = w & 0x9F00_0000 == 0x9000_0000;
        store(
            p,
            if w >> 26 == CALL {
                call
            } else if is_page {
                page
            } else {
                w
            },
        );
    }
}

/// Changes a piece that begins at this place in its file, and writes down where. The list is that of `find()`.
pub fn apply(bytes: &mut [u8], place: u32, list: &[Stretch], side: &mut Vec<u8>) {
    let mut out = ByteWriter::new();
    let begin = list.first().map_or(0, |x| x.at);
    let first = place.wrapping_add(begin) / 4;
    out.number(first.into());
    let mut end = 0;
    for x in list {
        out.number((x.at - end).into());
        out.number(x.count.into());
        end = x.at + 4 * x.count;
        let part = &mut bytes[x.at as usize..end as usize];
        unsafe { turn::<false>(part.as_mut_ptr(), x.count as usize, first.wrapping_add((x.at - begin) / 4)) };
    }
    side.clear();
    side.add_all(out.data());
}
/// False if the list does not fit the piece.
pub fn restore(bytes: &mut [u8], side: &[u8]) -> bool {
    let mut r = ByteReader::new(side);
    let first = r.number_up_to(u32::MAX.into()) as u32;
    let (mut at, mut begin) = (0, None);
    while r.ok() && !r.at_end() {
        let (gap, count) =
            (r.number_up_to(bytes.len() as u64) as usize, r.number_up_to(bytes.len() as u64 / 4) as usize);
        let from = at + gap;
        let Some(part) = bytes.get_mut(from..from + 4 * count).filter(|_| r.ok()) else { return false };
        let before = (from - *begin.get_or_insert(from)) / 4;
        unsafe { turn::<true>(part.as_mut_ptr(), count, first.wrapping_add(before as u32)) };
        at = from + 4 * count;
    }
    r.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Numbers(u64);
    impl Numbers {
        fn below(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }
    }
    /// Functions that call each other, with what usually stands in them, from this instruction of a file on.
    fn code(count: usize, first: i64, some: &mut Numbers) -> Vec<u8> {
        let functions: Vec<i64> = (0..40).map(|_| some.below(count as u64 + 1) as i64 + first).collect();
        (0..count as i64)
            .flat_map(|i| {
                let any = some.below(1 << 24) as u32;
                let word = match some.below(16) {
                    0 | 1 => 0x9400_0000 | ((functions[some.below(40) as usize] - first - i) & 0x3FF_FFFF) as u32,
                    2 => 0x9000_0000 | any & 0x60FF_FFFF,
                    3 => 0xD65F_03C0,
                    4..=7 => 0xF940_0000 | any & 0x3F_FFFF,
                    8..=10 => 0xAA00_03E0 | any & 0x1F_001F,
                    11..=13 => 0x9100_0000 | any & 0x3F_FFFF,
                    _ => 0xA900_0000 | any & 0x7F_FFFF,
                };
                word.to_le_bytes()
            })
            .collect()
    }

    #[test]
    fn code_is_found_and_nothing_else() {
        let mut some = Numbers(1);
        for place in [0, 1, 2, 3, 4096, 77_777] {
            // noise, code, noise, more code, all of it where instructions can stand
            let mut data: Vec<u8> = (0..(4 - place as usize % 4) % 4 + 30_720).map(|_| some.below(256) as u8).collect();
            let begin = data.len();
            data.extend(code(20_000, 0, &mut some));
            let end = data.len();
            data.extend((0..50_000u64).map(|i| (i * i / 77) as u8));
            let mut list = Vec::new();
            find(&data, place, &mut list);
            let (first, last) = (list[0], list[list.len() - 1]);
            assert!(first.at as usize + 2048 >= begin && first.at as usize <= begin + 6000, "{place}: {list:?}");
            assert!((last.at + 4 * last.count) as usize <= end + 2048 && list.len() < 4, "{place}: {list:?}");
            assert!((place as usize + first.at as usize) % 4 == 0);
            // one byte to the side there is none
            find(&data[1..], place, &mut list);
            assert!(list.is_empty(), "{list:?}");
        }
        for data in [
            (0..500_000u64).map(|_| some.below(256) as u8).collect::<Vec<u8>>(),
            (0..125_000u32).flat_map(|i| (i / 3).to_le_bytes()).collect(),
            (0..125_000u32).flat_map(|i| (i as f32 * 0.37).to_le_bytes()).collect(),
            b"mov x0, x19; bl 94000123 9000ffff ".repeat(20_000),
            vec![0x94; 100_000],
            // a program that has not been put together: nobody knows yet where the calls lead to
            code(50_000, 0, &mut some)
                .chunks(4)
                .flat_map(|w| if w[3] >> 2 == 0x25 { [0, 0, 0, 0x94] } else { w.try_into().unwrap() })
                .collect(),
            Vec::new(),
            vec![0; 5],
        ] {
            let mut list = Vec::new();
            find(&data, 0, &mut list);
            assert!(list.is_empty(), "{} bytes: {list:?}", data.len());
        }
    }
    /// Those who call the same function say the same then, wherever they stand, also in another piece of the file.
    #[test]
    fn calls_become_alike() {
        let call = |from: i64, to: i64| 0x9400_0000 | ((to - from) & 0x3FF_FFFF) as u32;
        let mut words = [call(100, 5), call(101, 5), call(102, 900_000), 0x9000_0003, 0x1234_5678];
        let bytes = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let mut data = bytes(&words);
        let (list, mut side) = ([Stretch { at: 0, count: 5 }], Vec::new());
        apply(&mut data, 400, &list, &mut side);
        words[..3].copy_from_slice(&[0x9400_0005, 0x9400_0005, 0x9400_0000 | 900_000]);
        assert_eq!(data, bytes(&words));
        let mut other = bytes(&[call(5000, 5)]);
        apply(&mut other, 20_000, &[Stretch { at: 0, count: 1 }], &mut Vec::new());
        assert_eq!(other, bytes(&words[..1]));
        // the page of an address, seen from two places that are three pages apart
        let page = |back: u32| 0x9000_0000 | (back & 3) << 29 | (back >> 2 & 0x7_FFFF) << 5 | 7;
        let mut a = [bytes(&[page(9)]), vec![0; 3 * 4096 - 4], bytes(&[page(6)])].concat();
        let n = a.len() as u32 / 4;
        apply(&mut a, 8192, &[Stretch { at: 0, count: n }], &mut side);
        assert!(a[..4] == a[3 * 4096..][..4] && a[..4] == bytes(&[page(11)]));
    }
    #[test]
    fn anything_comes_back() {
        let mut some = Numbers(3);
        for round in 0..2000 {
            let n = some.below(3000) as usize;
            let old: Vec<u8> = if round % 2 == 0 {
                (0..n).map(|_| some.below(256) as u8).collect()
            } else {
                code(n / 4, 1 << 20, &mut some)
            };
            let (mut list, mut at) = (Vec::new(), 0);
            loop {
                let gap = some.below(200) as u32;
                let count = some.below(200) as u32;
                if (at + gap + 4 * count) as usize > old.len() {
                    break;
                }
                list.push(Stretch { at: at + gap, count });
                at += gap + 4 * count;
            }
            let (mut data, mut side) = (old.clone(), vec![9; 5]);
            apply(&mut data, some.below(1 << 32) as u32, &list, &mut side);
            let new = data.clone();
            assert!(restore(&mut data, &side) && data == old, "round {round}");
            // a damaged list says so, or changes something, but never anything outside
            if !side.is_empty() {
                let (mut bad, mut data) = (side.clone(), new);
                let i = some.below(bad.len() as u64) as usize;
                match some.below(3) {
                    0 => bad[i] ^= 1 << some.below(8),
                    1 => bad.truncate(i),
                    _ => bad.push(some.below(256) as u8),
                }
                let _ = restore(&mut data, &bad);
            }
        }
        for bad in [&b""[..], b"\x80", b"\x01\x00", b"\x01\x09\x00", b"\x01\x00\x03", b"\xff\xff\xff\xff\xff\xff\x01"] {
            assert!(!restore(&mut [0; 8], bad), "{bad:?}");
        }
        assert!(restore(&mut [0; 8], b"\x01\x00\x02") && restore(&mut [0; 8], b"\x07"));
    }
}
