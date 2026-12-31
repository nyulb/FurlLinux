//! Fast 64-bit content hash for finding damage, and what may be a duplicate (not a cryptographic hash, and see `hash_leaf()`).
//!
//! Content is hashed in leaves of 1 MB whose results are hashed again, so big files can be hashed by many
//! threads.
use crate::base::simd::*;

use super::load;

pub const HASH_LEAF: usize = 1 << 20;

const P1: u64 = 0x9E37_79B9_7F4A_7C15;
const P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const P3: u64 = 0x1656_67B1_9E37_79F9;

const KEY: [u64; 8] = [
    0xA076_1D64_78BD_642F,
    0xE703_7ED1_A0B4_28DB,
    0x8EBC_6AF0_9C88_C6E3,
    0x5899_65CC_7537_4CC3,
    0x1D8E_4E27_C47D_124F,
    0xEB44_ACCA_B455_D165,
    0x72B2_B0C0_E3A1_B6F7,
    0xD6E8_FEB8_6659_FD93,
];

#[inline(always)]
pub fn fold_multiply(a: u64, b: u64) -> u64 {
    let x = u128::from(a) * u128::from(b);
    x as u64 ^ (x >> 64) as u64
}
#[inline(always)]
fn finish(mut h: u64) -> u64 {
    h ^= h >> 32;
    h = h.wrapping_mul(P2);
    h ^= h >> 29;
    h = h.wrapping_mul(P3);
    h ^ h >> 32
}

/// Hash of one leaf (any size, though normally at most HASH_LEAF).
///
/// The same hash does not mean the same contents, even if nobody means any harm. Sixteen pieces of 128 bytes are added up before they are mixed, and a sum does not know their order: if some of them change places within
/// the same 2 KB, or numbers of 8 bytes that stand at the same place in them, nothing shows. A table with lines of that size does so when it is sorted anew. Damage always shows. So whoever wants to know if two
/// contents are the same has to compare them (`archive/same.rs`). It has to stay like this in the formats up to version 5.
pub fn hash_leaf(data: &[u8], seed: u64) -> u64 {
    let mut n = data.len();
    let mut p = data.as_ptr();
    let mut h = seed ^ (n as u64).wrapping_mul(P1);
    unsafe {
        if n >= 256 {
            // four accumulators of 4 x 64 bits: 32 x 32 bit products of keyed input plus the swapped input
            let mut acc: [__m256i; 4] =
                core::array::from_fn(|i| _mm256_set1_epi64x(h.wrapping_add((i as u64).wrapping_mul(P2)) as i64));
            let key: [__m256i; 2] = [load(KEY.as_ptr().cast()), load(KEY.as_ptr().add(4).cast())];
            let keys: [__m256i; 4] =
                core::array::from_fn(|i| _mm256_add_epi64(key[i & 1], _mm256_set1_epi64x(i as i64 * 0x5851_F42D)));
            let mult = _mm256_set1_epi64x((P1 | 1) as i64);
            let mut since = 0;
            while n >= 128 {
                for i in 0..4 {
                    let v: __m256i = load(p.add(32 * i));
                    let k = _mm256_xor_si256(v, keys[i]);
                    let product = _mm256_mul_epu32(k, _mm256_srli_epi64::<32>(k));
                    acc[i] = _mm256_add_epi64(acc[i], _mm256_add_epi64(product, _mm256_shuffle_epi32::<0x4E>(v)));
                }
                p = p.add(128);
                n -= 128;
                since += 1;
                if since == 16 {
                    // scramble regularly, so that it matters which 2 KB they were
                    since = 0;
                    for a in &mut acc {
                        let x = _mm256_xor_si256(*a, _mm256_srli_epi64::<47>(*a));
                        let lo = _mm256_mul_epu32(x, mult);
                        let hi = _mm256_mul_epu32(_mm256_srli_epi64::<32>(x), mult);
                        *a = _mm256_add_epi64(lo, _mm256_slli_epi64::<32>(hi));
                    }
                }
            }
            let x: [u64; 16] = core::mem::transmute(acc);
            for i in (0..16).step_by(2) {
                h = finish(h ^ fold_multiply(x[i] ^ KEY[i / 2], x[i + 1] ^ P3)).wrapping_add(P1);
            }
        }
        while n >= 16 {
            h = fold_multiply(load::<u64>(p) ^ KEY[0] ^ h, load::<u64>(p.add(8)) ^ KEY[1]).wrapping_add(P1);
            p = p.add(16);
            n -= 16;
        }
        let (mut a, mut b) = (0u64, 0u64);
        if n >= 8 {
            a = load(p);
            b = load(p.add(n - 8));
        } else {
            for i in 0..n {
                a = a << 8 | u64::from(*p.add(i));
            }
        }
        finish(fold_multiply(a ^ KEY[2] ^ h, b ^ KEY[3] ^ (n as u64).wrapping_add(P3)))
    }
}

/// Hash of a file from the hashes of its leaves.
pub fn hash_combine(leaves: &[u64], size: u64) -> u64 {
    if let [one] = leaves {
        return finish(one ^ size.wrapping_mul(P1));
    }
    let bytes = unsafe { core::slice::from_raw_parts(leaves.as_ptr().cast::<u8>(), size_of_val(leaves)) };
    hash_leaf(bytes, size.wrapping_mul(P1).wrapping_add(P2))
}

/// Whether the checksum of a file would show anything that is different in these stretches of it: where they begin, and how long they are, in order. It does if no two numbers that can be different stand in the same column of the same 2 KB, see `hash_leaf()`.
pub fn would_show(size: u64, stretches: impl IntoIterator<Item = (u64, u64)>) -> bool {
    /// For something that is hashed at once.
    #[derive(Default)]
    struct Seen {
        /// The 2 KB, and which of its columns have had one.
        last: Option<(u64, u32)>,
    }
    impl Seen {
        /// Whether that is the first one of its column. `size`: of all of it.
        fn is_first(&mut self, number: u64, size: u64) -> bool {
            // what is small is not added up, and neither is what follows the last 128 bytes
            if size < 256 || 8 * number >= size / 128 * 128 {
                return true;
            }
            let (block, column) = (number / 256, 1 << (number % 16));
            let before = self.last.filter(|x| x.0 == block).map_or(0, |x| x.1);
            self.last = Some((block, before | column));
            before & column == 0
        }
    }
    const LEAF: u64 = HASH_LEAF as u64;
    // the hashes of the leaves are hashed in the same way
    let (mut in_leaf, mut leaves, mut last) = (Seen::default(), Seen::default(), None);
    for (at, n) in stretches.into_iter().filter(|x| x.1 != 0) {
        for number in at / 8..(at + n).div_ceil(8) {
            let leaf = 8 * number / LEAF;
            let is_new = last.replace(leaf) != Some(leaf);
            if is_new && !leaves.is_first(leaf, 8 * size.div_ceil(LEAF)) {
                return false;
            }
            if is_new {
                in_leaf = Seen::default();
            }
            if !in_leaf.is_first(number % (LEAF / 8), LEAF.min(size - leaf * LEAF)) {
                return false;
            }
        }
    }
    true
}

/// Both steps at once.
pub fn hash_bytes(data: &[u8]) -> u64 {
    if data.len() <= HASH_LEAF {
        return hash_combine(&[hash_leaf(data, 0)], data.len() as u64);
    }
    let leaves: Vec<u64> = data.chunks(HASH_LEAF).map(|x| hash_leaf(x, 0)).collect();
    hash_combine(&leaves, data.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever is different in stretches of which `would_show()` says so gives another checksum, and two numbers that can change places are nowhere among them.
    #[test]
    fn what_shows() {
        let mut x = 7u64;
        let mut random = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 8) % n
        };
        let (mut shown, mut hidden) = (0, 0);
        for round in 0..30_000 {
            let size = if round % 100 == 0 { (1 << 20) + random(5000) } else { 1 + random(5000) };
            // few different numbers, so that much of it is alike
            let mut data: Vec<u8> = (0..size).map(|i| if i % 8 == 0 { random(4) as u8 } else { 0 }).collect();
            let before = hash_bytes(&data);
            let mut stretches = Vec::new();
            let mut at = random(size);
            for _ in 0..1 + random(3) {
                let most = [8, 130][random(2) as usize];
                let n = (1 + random(most)).min(size - at);
                stretches.push((at, n));
                at += n + random(3000);
                if at >= size {
                    break;
                }
            }
            let shows = would_show(size, stretches.iter().copied());
            // one unit from one number to another, or two numbers that change places, or anything else
            let numbers: Vec<usize> =
                stretches.iter().flat_map(|(at, n)| (at.div_ceil(8)..(at + n) / 8).map(|i| 8 * i as usize)).collect();
            let old = data.clone();
            if numbers.len() > 1 && random(4) != 0 {
                let mut pick = |all: &[usize]| all[random(all.len() as u64) as usize];
                let a = pick(&numbers);
                // mostly one of the same column, if there is any
                let is_beside = |b: &&usize| **b != a && **b / 2048 == a / 2048 && **b % 128 == a % 128;
                let beside: Vec<usize> = numbers.iter().filter(is_beside).copied().collect();
                let b = if beside.is_empty() { pick(&numbers) } else { pick(&beside) };
                if random(2) == 0 && data[a] != 0 && a != b {
                    (data[a], data[b]) = (data[a] - 1, data[b] + 1);
                } else {
                    (0..8).for_each(|i| data.swap(a + i, b + i));
                }
            } else {
                stretches.iter().for_each(|(at, n)| data[(at + random(*n)) as usize] ^= 1 << random(8));
            }
            if data == old {
                continue;
            }
            let is_seen = hash_bytes(&data) != before;
            assert!(is_seen || !shows, "{size} bytes, {stretches:?}");
            shown += u32::from(shows);
            hidden += u32::from(!is_seen);
        }
        assert!(shown > 5000 && hidden > 100, "{shown} shown, {hidden} hidden");

        assert!(would_show(100, [(0, 100)]) && would_show(5000, [(2000, 120)]) && would_show(5000, [(4992, 8)]));
        assert!(would_show(3000, [(0, 10), (2900, 100)]), "the beginning and the end");
        assert!(!would_show(5000, [(2048, 129)]) && !would_show(300, [(0, 8), (128, 8)]));
        assert!(would_show(5000, [(2040, 8), (2168, 8)]), "in others of these 2 KB");
        // the leaves of a large file are added up like numbers
        let leaf = |i: u64| (i << 20, 1);
        assert!(would_show(40 << 20, [leaf(1), leaf(2), leaf(16)]) && !would_show(40 << 20, [leaf(1), leaf(17)]));
        assert!(would_show(20 << 20, [leaf(1), leaf(17)]) && would_show(40 << 20, [leaf(1), leaf(33)]));
    }
}
