//! Numbers that the model looks up, made when the program is compiled.
use crate::codec::contexts::A;

#[repr(C, align(64))]
pub struct Tables {
    /// By how many bits of a half are known: what it says of the next one, 1 or -1, by how it differs from those bits. Nothing if it differs in one of them.
    pub signs: [[i8; 16]; 4],
    /// What the next bit changes in halves that are compared with the bits so far.
    pub gone: [[[i8; 16]; 2]; 4],
    /// The nodes on the way to a half, and where it went to a zero from there.
    pub path: [[i8; 16]; 16],
    pub way: [[i8; 16]; 16],
    /// What the first half changes in the hashes for the second one.
    pub salt: [i32; 16],
    /// Classes of the length of a match: for how often something came in a row, for the question, and for the weights of bits.
    pub length: [u8; 256],
    pub of_question: [u8; 256],
    pub of_bits: [u8; 256],
}
pub static TABLES: Tables = Tables::new();

impl Tables {
    const fn new() -> Self {
        let mut t = Self {
            signs: [[0; 16]; 4],
            gone: [[[0; 16]; 2]; 4],
            path: [[0; 16]; 16],
            way: [[0; 16]; 16],
            salt: [0; 16],
            length: [0; 256],
            of_question: [0; 256],
            of_bits: [0; 256],
        };
        let mut d = 0;
        while d < 4 {
            t.gone[d][1] = [1 << (3 - d); 16];
            let mut v = 0;
            while v < 16 {
                let (differs, bit) = (v >> (4 - d) != 0, v >> (3 - d) & 1 != 0);
                t.signs[d][v] = if differs { 0 } else { 2 * bit as i8 - 1 };
                v += 1;
            }
            d += 1;
        }
        let mut h = 0;
        while h < 16 {
            let (mut node, mut d) = (1, 0);
            while d < 4 {
                let bit = h >> (3 - d) & 1;
                t.path[h][node] = -1;
                t.way[h][node] = bit as i8 - 1;
                node = 2 * node + bit;
                d += 1;
            }
            t.salt[h] = (h as u32 + 1).wrapping_mul(A) as i32;
            h += 1;
        }
        let mut c = 0;
        while c < 256 {
            t.length[c] = match c {
                0 => 0,
                1..=5 => 1,
                6..=7 => 2,
                8 => 3,
                9..=10 => 4,
                11..=12 => 5,
                13..=15 => 6,
                16..=19 => 7,
                20..=23 => 8,
                24..=31 => 9,
                32..=47 => 10,
                48..=63 => 11,
                64..=95 => 12,
                96..=159 => 13,
                160..=254 => 14,
                _ => 15,
            };
            t.of_question[c] = match c {
                0 => 0,
                1..=7 => 1,
                8..=11 => 2,
                12..=15 => 3,
                16..=23 => 4,
                24..=31 => 5,
                32..=63 => 6,
                _ => 7,
            };
            t.of_bits[c] = t.of_question[c] / 3;
            c += 1;
        }
        t
    }
}
