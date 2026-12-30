//! The adaptive models of the LZ lane and the arithmetic that encoder and decoder share.
//!
//! All contexts are small on purpose. A block leaves some hundred thousand literals and sequences that a match finder
//! could not deal with; large contexts would spend them on learning. Small ones also keep every model in the L1 or L2
//! cache, need no hashing, and make starting a block cheap.
use crate::base::simd::*;

use crate::base::{load, log2_floor, unlikely};
use crate::codec::cdf::{Cdf16, Models, PROB_ONE, WEIGHT_SUM, step};

// rANS states: one per kind of symbol, so that the symbols of a sequence overlap in the processor.
pub const HIGH: usize = 0;
pub const LOW: usize = 1;
pub const TOKEN_A: usize = 2;
pub const TOKEN_B: usize = 3;
pub const STATES: usize = 4;

/// A literal is coded as two nibbles, each predicted from three sides. "Expected" is the byte that the last match would
/// go on with, "above" the one a stride earlier; every segment names the stride that suits it.
#[repr(C)]
pub struct LiteralModels {
    pub expected_high: [Cdf16; 4 * 16], // place in the literal run (up to 3), expected high nibble
    pub expected_low: [Cdf16; 2 * 64],  // first of the run or not; expected low nibble, or the high one if that differs
    pub before_high: [Cdf16; 256],      // previous byte
    pub before_low: [Cdf16; 16 * 256],  // high nibble, previous byte
    pub above_high: [Cdf16; PLACES * 16], // place, high nibble above
    pub above_low: [Cdf16; PLACES * 32], // place; low nibble above, or the high one if that differs
}

/// What of the previous byte counts for a low nibble.
pub const BEFORE_LOW: u32 = 0xff;

/// Every symbol of a sequence has two models, whose average counts.
#[repr(C)]
pub struct TokenModels {
    pub head_length: [Cdf16; 16 * 8], // literals (up to 3) and kind of match: last length, last run
    pub head_kind: [Cdf16; PLACES * 8], //   place, last kind
    pub run_length: [Cdf16; 8 * 4],   // three literals and more: last length, kind
    pub run_run: [Cdf16; PLACES * 8], //   place, last run
    pub older: [Cdf16; 1],            // third or fourth last distance
    pub len_length: [Cdf16; PLACES * 32], // match length: place, kind, last length
    pub len_run: [Cdf16; PLACES * 32], //   place, kind, run
    pub slot_class: [Cdf16; 8],       // distance, coarse: length class
    pub slot_length: [Cdf16; 32],     //   length
    pub fine_slot: [Cdf16; 16],       // distance, finer: coarse part
    pub fine_class: [Cdf16; 16 * 8],  //   coarse part, length class
    pub align_class: [Cdf16; 8],      // lowest four bits of the distance: length class
    pub align_place: [Cdf16; 8],      //   position in the block, modulo eight
    pub rest: [Cdf16; 4 * 4],         // short remainders: how many bits, alignment
    pub more: [Cdf16; 3],             // logarithm of what exceeds a table: run, length of a new match, of a repeat
}

/// Numbers of four bytes, records of up to `MAX_STRIDE` bytes: the place in them tells a lot about what comes. In text it means nothing, and would
/// only spread what is learned over more models.
#[derive(Clone, Copy)]
pub struct Period {
    from: u32, // where its places begin among all of them
    size: u32,
    mask: u32,    // for positions, if the size is a power of two ...
    inverse: u32, // ... and else 2^32 / size, rounded up
    /// Of the bits of a position that the lowest ones of a distance depend on.
    pub low: u32,
}
/// All that there are: those in four bytes come first, then those in records.
pub const PLACES: usize = 4 + MAX_STRIDE as usize;
impl Period {
    pub const NONE: Self = Self { from: 0, size: 1, mask: 0, inverse: 0, low: 0 };
    pub const FOUR: Self = Self { from: 0, size: 4, mask: 3, inverse: 0, low: 7 };
    pub fn record(size: u32) -> Self {
        let inverse = if size == 1 { 0 } else { u32::MAX / size + 1 };
        Self { from: 4, size, mask: 0, inverse, low: 7 }
    }
    /// Right for all positions in a block.
    #[inline(always)]
    pub fn place(&self, at: u32) -> u32 {
        const { assert!(super::MAX_BLOCK * MAX_STRIDE as usize <= 1 << 32) };
        if !unlikely(self.is_record()) {
            return at & self.mask;
        }
        let whole = if self.inverse == 0 { at } else { (u64::from(at) * u64::from(self.inverse) >> 32) as u32 };
        self.from + at - whole * self.size
    }
    #[inline(always)]
    pub fn is_record(&self) -> bool {
        self.from != 0
    }
    /// The one after a place. `RECORD`: what `is_record()` says, for those who have many in a row.
    #[inline(always)]
    pub fn next<const RECORD: bool>(&self, place: u32) -> u32 {
        if !RECORD {
            (place + 1) & self.mask
        } else if place + 1 == self.from + self.size {
            self.from
        } else {
            place + 1
        }
    }
}
#[test]
fn places() {
    for period in (1..=MAX_STRIDE).map(Period::record).chain([Period::NONE, Period::FOUR]) {
        for begin in [0, super::MAX_BLOCK as u32 - 9999] {
            let mut place = period.from + begin % period.size;
            for at in begin..begin + 9999 {
                assert!(period.place(at) == place && (place as usize) < PLACES, "{at}, {} bytes", period.size);
                place = if period.is_record() { period.next::<true>(place) } else { period.next::<false>(place) };
            }
        }
        assert_eq!(period.place(period.size * 1000 + 3 % period.size), period.from + 3 % period.size);
    }
}

/// Lane 0 of a model tells how much it has seen (`Rates`), and the lane behind the last one belongs to the next model; `guard` stands behind the very
/// last one. So whoever takes two neighbouring lanes for the borders of a symbol leaves these out (`keep`).
#[repr(C)]
pub struct LzModels {
    pub lit: LiteralModels,
    pub tok: TokenModels,
    guard: Cdf16,
}
unsafe impl Models for LzModels {}

/// Small numbers get a class of their own, large ones share: 0, 1, 2, 3-4, 5-8, 9-16, 17-32, more.
#[inline(always)]
pub fn size_class(v: u32) -> u32 {
    if v < 3 {
        v
    } else if v > 32 {
        7
    } else {
        2 + log2_floor(v - 1)
    }
}
/// The same with single steps up to 8: 9-16, 17-32, more.
#[inline(always)]
pub fn length_step(v: u32) -> u32 {
    if v < 9 {
        v
    } else if v > 32 {
        11
    } else {
        6 + log2_floor(v - 1)
    }
}
#[inline(always)]
pub fn length_class(len: u32) -> u32 {
    len.min(6) - 2
}

/// Distances are coded as a slot (logarithm and one more bit), its next two bits, raw bits and four low bits. Takes the
/// distance minus one, returns the slot and how many bits follow.
#[inline(always)]
pub fn slot_of(d: u32) -> (u32, u32) {
    if d < 4 {
        return (d, 0);
    }
    let g = log2_floor(d);
    (2 * g + (d >> (g - 1) & 1), g - 1)
}

// ---- learning

/// How quickly a model learns, by how much it has seen: a third of the way for its first symbol, then always less, until it is one part in `steady`. What it has seen
/// stands in lane 0, which goes from 0 towards 32767 with every symbol like all others.
#[repr(C, align(64))]
pub struct Rates([u16; 256]);
impl Rates {
    const fn new(steady: u32) -> Self {
        let mut r = [0; 256];
        let mut i = 0;
        while i < 256 {
            // After n symbols that are learned at 1 / 3, 1 / 4, ... the part of the way that is left is 2 / (n + 2), here in 512ths.
            let left = 2 * (256 - i as u32) - 1;
            let rate = PROB_ONE * left / (1024 + left);
            let least = PROB_ONE / steady;
            r[i] = if rate > least { rate } else { least } as u16;
            i += 1;
        }
        Self(r)
    }
    #[inline(always)]
    pub unsafe fn learn(&self, m: *mut Cdf16, s: u32) {
        let seen = (*m).c[0] >> 7;
        let rate = _mm256_set1_epi16(*self.0.as_ptr().add(usize::from(seen & 255)) as i16);
        let v = (*m).vec();
        (*m).set(_mm256_add_epi16(v, _mm256_mulhrs_epi16(_mm256_sub_epi16(step(s), v), rate)));
    }
}
pub static EXPECTED: Rates = Rates::new(32);
pub static LITERALS: Rates = Rates::new(128);
pub static TOKENS: Rates = Rates::new(64);

/// Of two neighbouring lanes of a model what counts as the borders of a symbol: the lower one of the first and the upper one of the last symbol are not in there.
#[inline(always)]
pub unsafe fn keep(s: u32) -> i32 {
    static KEEP: [u32; 16] = {
        let mut t = [!0; 16];
        t[0] = 0xffff_0000;
        t[15] = 0x0000_ffff;
        t
    };
    *KEEP.get_unchecked(s as usize) as i32
}

/// Up to version 1.5 of Furl all models of a block learned equally fast: quickly at its beginning, and slower in steps. For reading only.
pub mod before {
    use super::*;

    /// Only half of the previous byte counted for a low nibble.
    pub const BEFORE_LOW: u32 = 0xf0;

    const RATES: usize = 4; // 1/16, 1/32, 1/64, 1/128
    #[repr(C, align(64))]
    struct MoveTable([[[u16; 16]; 16]; RATES]);
    /// A model moves a part of the way to the symbol that came: v = v * (1 - rate) + target * rate. The second product
    /// comes from this table.
    static MOVE: MoveTable = {
        let mut step = [[[0; 16]; 16]; RATES];
        let mut r = 0;
        while r < RATES {
            let mut s = 0;
            while s < 16 {
                let mut i = 0;
                while i < 16 {
                    step[r][s][i] = if i > s { 32767 >> (4 + r) } else { 0 };
                    i += 1;
                }
                s += 1;
            }
            r += 1;
        }
        MoveTable(step)
    };

    #[derive(Clone, Copy)]
    pub struct Mover {
        keep: __m256i,
        step: *const [u16; 16],
    }
    impl Mover {
        #[inline(always)]
        pub fn new(rate: u32) -> Self {
            let keep = unsafe { _mm256_set1_epi16((65536 - (4096 >> rate)) as u16 as i16) };
            Self { keep, step: MOVE.0[rate as usize].as_ptr() }
        }
        #[inline(always)]
        pub unsafe fn learn(&self, m: *mut Cdf16, s: u32) {
            let target = _mm256_load_si256(self.step.add(s as usize).cast());
            (*m).set(_mm256_add_epi16(_mm256_mulhi_epu16((*m).vec(), self.keep), target));
        }
    }

    /// The number of literals or sequences from which on a step applies.
    pub const SCHEDULE: [u32; 5] = [0, 2048, 6144, 14336, u32::MAX];
    #[inline(always)]
    pub fn expected_rate(step: u32) -> u32 {
        step.min(1)
    }
    #[inline(always)]
    pub fn literal_rate(step: u32) -> u32 {
        step
    }
    #[inline(always)]
    pub fn token_rate(step: u32) -> u32 {
        step.min(2)
    }
}

// ---- mixing weights of the literal models
//
// One step of expectation maximisation, as in Weights in cdf.rs: every weight moves towards the share its model had in
// the probability of the symbol that came. The two sides keep the result in different shapes: the decoder multiplies
// whole models, the encoder only the two numbers around a symbol it knows.
pub const WEIGHT_EVERY: u32 = 8; // literals between two such steps

/// The borders of a symbol in the models, one 32-bit lane each.
#[inline(always)]
pub unsafe fn borders(a: *const Cdf16, b: *const Cdf16, c: *const Cdf16, s: u32) -> __m128i {
    let at = |m: *const Cdf16| load::<i32>(m.cast::<u8>().add(2 * s as usize));
    let x = _mm_unpacklo_epi64(_mm_insert_epi32::<1>(_mm_cvtsi32_si128(at(a)), at(b)), _mm_cvtsi32_si128(at(c)));
    _mm_and_si128(x, _mm_set1_epi32(keep(s)))
}
#[inline(always)]
pub unsafe fn equal_weights() -> __m128 {
    _mm_setr_ps(1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0, 0.0)
}

/// w' = (1 - 1/16) w + 1/16 posterior, with a small uniform share that keeps every model alive.
#[inline(always)]
pub unsafe fn learned(w: __m128, x: __m128i, s: u32) -> __m128 {
    const RATE: f32 = 1.0 / 16.0;
    const SHARE: f32 = 0.02;
    let mut high = _mm_srli_epi32::<16>(x);
    if s == 15 {
        high = _mm_setr_epi32(PROB_ONE as i32, PROB_ONE as i32, PROB_ONE as i32, 0);
    }
    let p = _mm_cvtepi32_ps(_mm_sub_epi32(high, _mm_and_si128(x, _mm_set1_epi32(0xffff))));
    let share = _mm_mul_ps(w, p);
    let mut sum = _mm_add_ps(share, _mm_movehl_ps(share, share));
    sum = _mm_add_ss(_mm_add_ss(sum, _mm_shuffle_ps::<1>(sum, sum)), _mm_set_ss(0.01));
    let gain = _mm_div_ss(_mm_set_ss(RATE * (1.0 - SHARE)), sum);
    _mm_add_ps(
        _mm_add_ps(_mm_mul_ps(w, _mm_set1_ps(1.0 - RATE)), _mm_mul_ps(share, _mm_shuffle_ps::<0>(gain, gain))),
        _mm_mul_ps(equal_weights(), _mm_set1_ps(RATE * SHARE)),
    )
}
/// As 16-bit factors, truncated so that their sum stays at or below WEIGHT_SUM.
#[inline(always)]
pub unsafe fn factors(w: __m128) -> __m128i {
    let q = _mm_cvttps_epi32(_mm_mul_ps(w, _mm_set1_ps((WEIGHT_SUM - 8) as f32)));
    _mm_packus_epi32(q, q)
}

// ---- a block is a series of segments
//
// Every segment has a rANS stream of its own:
//   size of the stream (3 bytes), number of sequences (2), literals that follow them (2), stride and mode (1), stream
// A sequence is a literal run, the literals and a match. Runs that do not fit are continued in the next segment.
pub const SEGMENT_HEAD: usize = 8;
pub const SEGMENT_EVENTS: usize = 48 * 1024; // symbols in a segment, at most
pub const SEQUENCE_EVENTS: usize = 24; // symbols a sequence takes at most, apart from its literals
pub const MAX_STRIDE: u32 = 32;
/// Which period literals and sequences have: the upper two bits of the byte with the stride. Up to version 1.5 of Furl everything was `BY_FOUR`.
pub const BY_FOUR: u32 = 0;
pub const BY_NOTHING: u32 = 1;
/// Literals: the stride is that of records.
pub const BY_RECORD: u32 = 2;
/// Sequences as well, but by the stride of the segment before, because that of their own is only known when all of them have been coded.
pub const ALL_BY_RECORD: u32 = 3;

pub const MIN_MATCH: u32 = 2;
