//! Numbers that the model looks up. All of them are made with integers, when the program is compiled: both directions have to agree to the
//! last bit on every machine, and exponentials of the usual kind do not.
use super::model::SET;

/// 2^64 times 2^(-1/32).
const HALF_STEP: u64 = 18_051_468_387_014_017_850;
const ONE: u128 = 1 << 64;
const fn times(a: u64, b: u64) -> u64 {
    ((a as u128 * b as u128) >> 64) as u64
}

/// Logarithms of probabilities are counted in sixteenths of a bit: this is certain, and 0 is a 1024th.
pub const CERTAIN: u8 = 160;
/// One of sixteen that are all alike.
pub const EVEN: u8 = CERTAIN - 64;
/// How often a slot has learned is only counted up to here. From then on it always learns equally much.
pub const STEADY: usize = 15;

#[repr(C, align(64))]
pub struct Tables {
    /// One of sixteen numbers; the last one is none of them.
    pub only: [[u16; 16]; 17],
    /// A slot that has seen this once, and one that has seen nothing.
    pub once: [[u8; 16]; 17],
    /// What all logarithms of a slot lose when it learns for the nth time.
    pub less: [[u8; 16]; STEADY + 1],
    /// What becomes of the one that has come.
    pub more: [[u8; 256]; STEADY + 1],
    /// How often in a row a byte has to have come before it is no longer counted, which depends on the position: half of the time 8, a quarter 9, ...
    pub limit: [u32; 256],
    /// Kinds of bytes for words and for the shape of a line.
    pub kind: [u8; 256],
    /// Kinds of bytes that choose the weights.
    pub class: [u8; 256],
    /// The same, as places of sets of weights: by the byte that chooses the row, and by the one within it.
    pub row: [u16; 256],
    pub place: [u16; 256],
    /// Classes of the length of a match, and their places in a row.
    pub length: [u8; 256],
    pub length_place: [u16; 256],
    pub flat: [u32; 2],
}
pub static TABLES: Tables = Tables::new();

/// The last of kinds that belong to words: letters and digits.
pub const WORDS: u8 = 2;

const fn less_for(n: usize) -> u8 {
    // -16 log2(1 - 1 / (n + 1.5)), rounded
    const LESS: [u8; STEADY + 1] = [25, 12, 8, 6, 5, 4, 3, 3, 3, 2, 2, 2, 2, 2, 2, 1];
    LESS[n]
}

impl Tables {
    const fn new() -> Self {
        let mut t = Self {
            only: [[0; 16]; 17],
            once: [[EVEN; 16]; 17],
            less: [[0; 16]; STEADY + 1],
            more: [[0; 256]; STEADY + 1],
            limit: [0; 256],
            kind: [0; 256],
            class: [0; 256],
            row: [0; 256],
            place: [0; 256],
            length: [0; 256],
            length_place: [0; 256],
            flat: [0, !0],
        };
        // 2^(-k / 32)
        let mut power = [u64::MAX; 2 * CERTAIN as usize + 2];
        let mut k = 1;
        while k < power.len() {
            power[k] = times(power[k - 1], HALF_STEP);
            k += 1;
        }
        let mut n = 0;
        while n <= STEADY {
            let less = less_for(n);
            t.less[n] = [less; 16];
            let mut v = 0;
            while v <= CERTAIN as usize {
                // Whoever has the probability p gets p + (1 - p) * rate, all others p * (1 - rate).
                let missing =
                    (ONE - power[2 * (CERTAIN as usize - v)] as u128) * power[2 * less as usize] as u128 >> 64;
                let now = ONE - missing;
                let mut to = CERTAIN;
                while to > 0 && power[2 * (CERTAIN - to) as usize + 1] as u128 > now {
                    to -= 1;
                }
                t.more[n][v] = to;
                v += 1;
            }
            n += 1;
        }
        let mut s = 0;
        while s < 16 {
            t.only[s][s] = 0xffff;
            t.once[s] = [EVEN - less_for(0); 16];
            t.once[s][s] = t.more[0][EVEN as usize];
            s += 1;
        }
        let mut c = 0;
        while c < 256 {
            let b = c as u8;
            t.limit[c] = (8 + (c as u32 | 128).trailing_zeros()) << 24;
            t.kind[c] = match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'_' | 128.. => 1,
                b'0'..=b'9' => 2,
                b' ' | b'\t' => 3,
                0..=3 => 4,
                _ => b,
            };
            t.class[c] = match b {
                b'a'..=b'z' => 1,
                b'A'..=b'Z' => 2,
                b'0'..=b'9' => 3,
                b' ' | b'\t' => 4,
                b'\n' => 5,
                b'_' | b'.' | b'(' => 6,
                b'!'..=127 => 7,
                128..192 => 8,
                192.. => 9,
                _ => 0,
            };
            t.place[c] = t.class[c] as u16 * SET as u16;
            t.row[c] = t.place[c] * 16;
            t.length[c] = match b {
                0 => 0,
                1..=6 => 1,
                7 => 2,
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
                255 => 15,
            };
            t.length_place[c] = t.length[c] as u16 * SET as u16;
            c += 1;
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_what_they_stand_for() {
        let t = &TABLES;
        for n in 0..=STEADY {
            let rate = 1.0 / (n as f64 + 1.5);
            let less = (-16.0 * (1.0 - rate).log2()).round().max(1.0);
            assert_eq!(f64::from(t.less[n][0]), less);
            // what is taken from all others, as it is rounded
            let rate = 1.0 - (-less / 16.0).exp2();
            for v in 0..=usize::from(CERTAIN) {
                let p = ((v as f64 - 160.0) / 16.0).exp2();
                let now = 160.0 + 16.0 * (p + (1.0 - p) * rate).log2();
                assert!((f64::from(t.more[n][v]) - now).abs() < 0.501, "{n} {v}");
            }
        }
    }
}
