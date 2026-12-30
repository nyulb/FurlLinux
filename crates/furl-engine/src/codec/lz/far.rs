//! Finds distant repeats: for places in a block, the latest earlier places with the same six and the same sixteen
//! bytes, in an earlier block or farther back in the same one than the block's own search remembers. Works on the whole
//! stream at once by sorting sampled hashes, so no block needs to index what came before it.
//!
//! Three passes over the whole stream, each of them parallel:
//!   sample   every chunk picks some of its positions by content, so that repeats are sampled alike wherever they are,
//!   hashes the bytes there and
//!            sorts the samples into partitions by hash
//!   match    every partition walks its samples in stream order with a small hash table
//!   order    what was found for every block is put in order, and what says nothing new is left out
//! Memory traffic is what limits this. Samples are few and small, and partitions are small enough for their tables to
//! stay in the L2 cache.
use crate::base::simd::*;
use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread::ThreadId;

use super::{Effort, FarMatch, HINT_REACH, MAX_DISTANCE};
use crate::base::heap::{self, Roomy};
use crate::base::memory;
use crate::base::pool::{Pool, Priority, lock};
use crate::base::trace::span;
use crate::base::{Buffer, Res, SLACK, Sent, load, log2_floor, store, unlikely};

// Closer repeats are for the block's own search, which knows the last places with the same six bytes. It does not see
// that well which of them go on for long.
const NEAR_SHORT: u32 = 1 << 14;
const NEAR_LONG: u32 = 1 << 11;
const CHUNK_BITS: u32 = 17; // chunks are small enough to spread evenly over the threads
const MIN_PARTITION_BITS: u32 = 6;
const MAX_PARTITION_BITS: u32 = 12;
const SMALL: usize = 64 << 20; // a stream that is searched more closely, if there is time for that

// ---- which positions are sampled
//
// Every position gets a hash of the first eight bytes there, or six; a sample is a position whose hash is the smallest
// of some neighbours in a row. That spreads the samples evenly, and repeats always share one if they are long enough:
// with rows of two, one byte more than what is hashed will do. The hash looks at the difference between four bytes and
// those that follow (or overlap them, if six bytes have to do), which leaves out runs and other patterns with a short
// period: they are full of repeats of themselves.

const TILE: usize = 1024; // positions handled at once, so that everything stays in the L1 cache
const MARGIN: usize = 16; // hashes needed on either side

type Numbers = [u16; MARGIN + TILE + 64];
#[repr(C, align(32))]
struct Row(Numbers);
struct Tile {
    hash: Row,
    least: Row,
    most: Row,
    aside: Row,
}

/// Hashes of the 32 positions from p on.
#[inline(always)]
unsafe fn hash_positions<const STEP: usize>(p: *const u8, to: *mut u16) {
    let at = |i: usize| load::<__m256i>(p.add(i));
    let factor = _mm256_set1_epi32(0x9E37_79B1u32 as i32);
    // lane k of mixed(j) belongs to position 4k + j; its upper half counts, minus one so that 0 becomes the largest
    let mixed = |j: usize| _mm256_mullo_epi32(_mm256_sub_epi32(at(j), at(j + STEP)), factor);
    let one = _mm256_set1_epi16(1);
    let pair =
        |j: usize| _mm256_sub_epi16(_mm256_blend_epi16::<0xAA>(_mm256_srli_epi32::<16>(mixed(j)), mixed(j + 2)), one);
    let (even, odd) = (pair(0), pair(1));
    let (low, high) = (_mm256_unpacklo_epi16(even, odd), _mm256_unpackhi_epi16(even, odd));
    store(to.cast(), _mm256_permute2x128_si256::<0x20>(low, high));
    store(to.add(16).cast(), _mm256_permute2x128_si256::<0x31>(low, high));
}

/// Which bits are set in a byte, as a list.
static BITS_OF: [[u8; 8]; 256] = {
    let mut t = [[0; 8]; 256];
    let mut b = 0;
    while b < 256 {
        let (mut i, mut n) = (0, 0);
        while i < 8 {
            if b >> i & 1 != 0 {
                t[b][n] = i as u8;
                n += 1;
            }
            i += 1;
        }
        b += 1;
    }
    t
};

/// The largest, or smallest, of 1, 2 or 4 numbers `step` apart, for the sixteen rows that begin at p, p + 1 and so on.
#[inline(always)]
unsafe fn best_of<const LARGEST: bool>(p: *const u16, row: usize, step: usize) -> __m256i {
    let at = |i: usize| load::<__m256i>(p.add(i * step).cast());
    let best = |a, b| if LARGEST { _mm256_max_epu16(a, b) } else { _mm256_min_epu16(a, b) };
    match row {
        1 => at(0),
        2 => best(at(0), at(1)),
        _ => best(best(at(0), at(1)), best(at(2), at(3))),
    }
}
/// The same for every row that begins in [begin, end). Long rows are put together from shorter ones.
#[inline(always)]
unsafe fn best_of_rows<const ROW: usize, const LARGEST: bool>(
    from: *const u16, to: *mut u16, aside: *mut u16, begin: isize, end: isize,
) {
    if ROW <= 4 {
        let mut i = begin;
        while i < end {
            store(to.offset(i).cast(), best_of::<LARGEST>(from.offset(i), ROW, 1));
            i += 16;
        }
    } else {
        let mut i = begin;
        while i < end + 16 {
            store(aside.offset(i).cast(), best_of::<LARGEST>(from.offset(i), 4, 1));
            i += 16;
        }
        let mut i = begin;
        while i < end {
            store(to.offset(i).cast(), best_of::<LARGEST>(aside.offset(i), ROW / 4, 4));
            i += 16;
        }
    }
}

/// Lists the samples among the positions [at, at + n) of the stream as numbers relative to `base`. May write 8 more.
#[inline(always)]
unsafe fn list_samples<const ROW: usize, const STEP: usize>(
    stream: *const u8, at: usize, n: usize, base: usize, t: &mut Tile, mut out: *mut u32,
) -> *mut u32 {
    let before = ROW as isize - 1;
    let hash = t.hash.0.as_mut_ptr().add(MARGIN);
    let least = t.least.0.as_mut_ptr().add(MARGIN);
    let most = t.most.0.as_mut_ptr().add(MARGIN);
    let aside = t.aside.0.as_mut_ptr().add(MARGIN);
    if at >= MARGIN {
        let mut i = 0;
        while i < MARGIN + n + 16 {
            hash_positions::<STEP>(stream.add(at - MARGIN + i), hash.sub(MARGIN).add(i));
            i += 32;
        }
    } else {
        core::ptr::write_bytes(hash.sub(MARGIN), 0xff, MARGIN);
        let mut i = 0;
        while i < n + 16 {
            hash_positions::<STEP>(stream.add(at + i), hash.add(i));
            i += 32;
        }
    }
    // a hash is the smallest of some row if it is as large as the largest minimum of the rows it belongs to
    best_of_rows::<ROW, false>(hash, least, aside, -before, n as isize);
    best_of_rows::<ROW, true>(least, most, aside, -before, n as isize - before);
    let limit = _mm256_set1_epi16(0xfffeu16 as i16);
    let mut i = 0;
    while i < n {
        let picked = |j: usize| {
            let highest: __m256i = load(most.offset(-before).add(i + j).cast());
            _mm256_cmpeq_epi16(_mm256_min_epu16(highest, limit), load(hash.add(i + j).cast()))
        };
        let both = _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi16(picked(0), picked(16)));
        let mut picks = _mm256_movemask_epi8(both) as u32;
        if unlikely(n - i < 32) {
            picks &= (1 << (n - i)) - 1;
        }
        let mut first = (at + i - base) as u32;
        for _ in 0..4 {
            let byte = (picks & 255) as usize;
            let places = _mm256_cvtepu8_epi32(_mm_loadl_epi64(BITS_OF.as_ptr().add(byte).cast()));
            store(out.cast(), _mm256_add_epi32(places, _mm256_set1_epi32(first as i32)));
            out = out.add(byte.count_ones() as usize);
            first += 8;
            picks >>= 8;
        }
        i += 32;
    }
    out
}

// ---- samples by partition

/// Memory that is needed for longer comes in big pieces: getting and returning many small ones takes too long.
#[derive(Default)]
struct Pieces {
    all: Vec<Buffer<u8>>,
    /// Those before this one are full, and so much of it is in use.
    now: usize,
    used: usize,
}
impl Pieces {
    /// Aligned to 64 bytes, with room up to the next multiple of 64.
    fn take(&mut self, bytes: usize) -> *mut u8 {
        let bytes = bytes.next_multiple_of(64);
        while self.all.get(self.now).is_some_and(|x| self.used + bytes > x.len()) {
            (self.now, self.used) = (self.now + 1, 0);
        }
        if self.now == self.all.len() {
            self.all.push(Buffer::with_size(bytes.max(1 << 20)));
        }
        let at = self.used;
        self.used += bytes;
        unsafe { self.all[self.now].mut_ptr().add(at) }
    }
    /// What has been taken is of no use any more.
    fn begin_again(&mut self) {
        (self.now, self.used) = (0, 0);
    }
}

const RECENT: usize = 1 << 12;
/// What a thread that takes part in a search works with. It stays with its thread, and so in that core's cache.
struct Scratch {
    tile: Tile,
    places: [u32; TILE + 8],
    recent: [u32; RECENT],
    count: [u32; (1 << MAX_PARTITION_BITS) + 1],
    kept: Buffer<u64>,
    table: Buffer<u64>,
    sorted: Buffer<u8>,
    found: Buffer<u8>,
    by_chunk: Buffer<u8>,
    in_order: Buffer<FarMatch>,
    bounds: Buffer<u32>,
    samples: Pieces,
    finds: Pieces,
    lists: Pieces,
}
impl Scratch {
    fn new() -> Box<Self> {
        let row = || Row([0; MARGIN + TILE + 64]);
        Box::new(Self {
            tile: Tile { hash: row(), least: row(), most: row(), aside: row() },
            places: [0; TILE + 8],
            recent: [0; RECENT],
            count: [0; (1 << MAX_PARTITION_BITS) + 1],
            kept: Buffer::new(),
            table: Buffer::new(),
            sorted: Buffer::new(),
            found: Buffer::new(),
            by_chunk: Buffer::new(),
            in_order: Buffer::new(),
            bounds: Buffer::new(),
            samples: Pieces::default(),
            finds: Pieces::default(),
            lists: Pieces::default(),
        })
    }
}
#[derive(Default)]
struct Scratches(Mutex<Vec<(ThreadId, Option<Box<Scratch>>)>>);
impl Scratches {
    fn with(&self, f: impl FnOnce(&mut Scratch)) {
        let me = std::thread::current().id();
        let mine = lock(&self.0).iter_mut().find(|x| x.0 == me).and_then(|x| x.1.take());
        let mut mine = mine.unwrap_or_else(Scratch::new);
        // others look at what is in there, whatever becomes of this task
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut mine)));
        let mut all = lock(&self.0);
        match all.iter_mut().find(|x| x.0 == me) {
            Some(x) => x.1 = Some(mine),
            None => all.push((me, Some(mine))),
        }
        drop(all);
        if let Err(why) = r {
            std::panic::resume_unwind(why);
        }
    }
    /// Nobody is working with any of them.
    fn each(&mut self, f: impl FnMut(&mut Scratch)) {
        let all = self.0.get_mut().unwrap_or_else(|e| e.into_inner());
        all.iter_mut().filter_map(|x| x.1.as_deref_mut()).for_each(f);
    }
}

/// Copies to memory that is not in the cache, without reading it first. `to` must be aligned to 32 bytes; writes up to
/// the next multiple of 32.
unsafe fn stream_out(to: *mut u8, from: *const u8, bytes: usize) {
    let mut i = 0;
    while i < bytes {
        _mm256_stream_si256(to.add(i).cast(), load(from.add(i)));
        i += 32;
    }
    _mm_sfence();
}

/// A sample in five bytes: position in its chunk, then what the partition does not tell about the hash.
const SAMPLE_BYTES: usize = 5;
const KEY_MASK: u32 = (1 << (40 - CHUNK_BITS)) - 1;
/// So much all samples of a pass may take, up to twice, if the PC has that much to spare. Whatever it is, the same is found. But every pass goes through all of the stream: with 64 MB large folders took eight of them, and a third
/// longer at `-3`.
pub static MOST_SAMPLES: AtomicUsize = AtomicUsize::new(512 << 20);
/// A pass may take that much however little there is.
const LEAST_SAMPLES: u64 = 64 << 20;

/// A piece of a block. Samples are sorted by partition; within one they keep their order.
struct Chunk {
    begin: usize,
    end: usize,
    block: u32,
    memory: Sent<*const u8>, // number of the first sample of every partition, and the end; then the samples
}
impl Chunk {
    #[inline(always)]
    unsafe fn bound(&self, partition: usize) -> usize {
        *self.memory.0.cast::<u32>().add(partition) as usize
    }
    #[inline(always)]
    unsafe fn samples(&self, partition_bits: u32) -> *const u8 {
        self.memory.0.add(samples_at(partition_bits))
    }
}
const fn samples_at(partition_bits: u32) -> usize {
    ((1 << partition_bits) + 1) * size_of::<u32>()
}

/// Samples are several times as large as the stream. So a very long one, or one for which there is little memory, is gone through several times, each time for a part of all hashes: then the samples
/// of the next pass use the same memory. What is found stays the same.
#[derive(Clone, Copy)]
struct Pass {
    number: u32,
    /// Of the hash, those that tell the pass and those that tell the partition within it.
    bits: u32,
    partition_bits: u32,
}

/// `WINDOW` bytes have to agree. Positions so close to the end that the choice would depend on what lies behind it are
/// left out.
#[inline(never)]
unsafe fn sample<const ROW: usize, const WINDOW: usize>(
    stream: *const u8, size: usize, c: &mut Chunk, pass: Pass, s: &mut Scratch,
) {
    let partition_bits = pass.partition_bits;
    let tail = WINDOW.max(8) + ROW;
    let end = c.end.min(size.saturating_sub(tail));
    let n = end.saturating_sub(c.begin);
    let partitions = 1usize << partition_bits;
    // the bits of the pass come first
    let partition_of = |h: u32| (h << pass.bits >> (32 - partition_bits)) as usize;
    s.kept.resize(n + 1);
    s.recent.fill(0);
    s.count[..partitions].fill(0);
    let (seen, count) = (s.recent.as_mut_ptr(), s.count.as_mut_ptr());
    let base = stream.add(c.begin);
    let first = s.kept.mut_ptr();
    let mut out = first;
    let mut i = 0;
    while i < n {
        let places = s.places.as_mut_ptr();
        let here = TILE.min(n - i);
        let stop = if WINDOW < 8 {
            list_samples::<ROW, 2>(stream, c.begin + i, here, c.begin, &mut s.tile, places)
        } else {
            list_samples::<ROW, 4>(stream, c.begin + i, here, c.begin, &mut s.tile, places)
        };
        let mut p = places;
        while p != stop {
            let at = base.add(*p as usize);
            let head = load::<u64>(at) << if WINDOW < 8 { 64 - 8 * WINDOW } else { 0 };
            let mut h64 = _mm_crc32_u64(0x9E37_79B9, head);
            if WINDOW > 8 {
                h64 = _mm_crc32_u64(h64, load::<u64>(at.add(WINDOW - 8)));
            }
            let h = h64 as u32;
            // a repeat close by is for the block's own search; the first occurrence represents it here
            let last = seen.add(h as usize % RECENT);
            let is_ours = (u64::from(h) << pass.bits >> 32) as u32 == pass.number;
            let fresh = u32::from((*last != h) & is_ours);
            *last = h;
            *out = u64::from(h) << 32 | u64::from(*p);
            out = out.add(fresh as usize);
            *count.add(partition_of(h)) += fresh;
            p = p.add(1);
        }
        i += TILE;
    }
    let total = out.offset_from(first) as usize;
    let bytes = samples_at(partition_bits) + total * SAMPLE_BYTES + 8;
    s.sorted.resize(bytes);
    let bounds: *mut u32 = s.sorted.mut_ptr().cast();
    let mut sum = 0;
    for p in 0..partitions {
        *bounds.add(p) = sum;
        let here = *count.add(p);
        *count.add(p) = sum;
        sum += here;
    }
    *bounds.add(partitions) = sum;
    let to = s.sorted.mut_ptr().add(samples_at(partition_bits));
    for k in 0..total {
        let q = *first.add(k);
        let h = (q >> 32) as u32;
        let known = pass.bits + partition_bits;
        let v = u64::from(h << known >> known) << CHUNK_BITS | u64::from(q as u32);
        let place = count.add(partition_of(h));
        let p = to.add(SAMPLE_BYTES * *place as usize);
        *place += 1;
        store(p, v as u32);
        *p.add(4) = (v >> 32) as u8;
    }
    let memory = s.samples.take(bytes);
    stream_out(memory, s.sorted.ptr(), bytes);
    c.memory = Sent(memory);
}

// ---- repeats

const GROUP: usize = 8; // partitions that share a task: their bounds share a cache line

/// A match in six bytes: position in its chunk, then the distance.
const FIND_BYTES: usize = 6;
const PLACE: u32 = (1 << CHUNK_BITS) - 1;
const _: () = assert!(CHUNK_BITS + MAX_DISTANCE.count_ones() <= 8 * FIND_BYTES as u32);

/// What one part of the search found, chunk after chunk.
#[derive(Clone, Copy)]
struct Finds {
    matches: *const u8,
    first: *const u32, // number of the first match of every chunk, and the end
}
unsafe impl Send for Finds {}
unsafe impl Sync for Finds {}
impl Finds {
    /// Calls f(place in the chunk, distance) for all in a chunk.
    #[inline(always)]
    unsafe fn each(&self, chunk: usize, mut f: impl FnMut(usize, u32)) {
        let (a, b) = (*self.first.add(chunk) as usize, *self.first.add(chunk + 1) as usize);
        for i in a..b {
            let v: u64 = load(self.matches.add(i * FIND_BYTES));
            f((v as u32 & PLACE) as usize, (v >> CHUNK_BITS) as u32 & MAX_DISTANCE);
        }
    }
}

unsafe fn find_repeats(
    chunks: &[Chunk], borders: &[usize], partition_bits: u32, group: usize, near: u32, s: &mut Scratch,
) -> Finds {
    let first = group * GROUP;
    let mut totals = [0usize; GROUP];
    for c in chunks {
        for (k, t) in totals.iter_mut().enumerate() {
            *t += c.bound(first + k + 1) - c.bound(first + k);
        }
    }
    let most = totals.iter().copied().max().unwrap_or(0);
    let all: usize = totals.iter().sum();
    // Two entries for every hash, the newer one first: key in the upper half, position in the lower one.
    let bits_for = |samples: usize| usize::BITS - (samples / 2 + 4).leading_zeros();
    let bounds_of_one = chunks.len() + 1;
    s.table.resize(2 << bits_for(most));
    s.found.resize(all * FIND_BYTES);
    s.bounds.resize(GROUP * bounds_of_one);
    let t = s.table.mut_ptr();
    let found = s.found.mut_ptr();
    let mut n = 0;
    for k in 0..GROUP {
        let p = first + k;
        let bits = bits_for(totals[k]);
        let bounds = s.bounds.mut_ptr().add(k * bounds_of_one);
        core::ptr::write_bytes(t, 0xff, 2 << bits);
        const AHEAD: usize = 8;
        for (i, c) in chunks.iter().enumerate() {
            // the samples of a partition are spread over all of memory
            if let Some(soon) = chunks.get(i + AHEAD) {
                let samples = soon.samples(partition_bits);
                let mut q = samples.add(SAMPLE_BYTES * soon.bound(p));
                let stop = samples.add(SAMPLE_BYTES * soon.bound(p + 1));
                while q < stop {
                    _mm_prefetch::<_MM_HINT_T0>(q.cast());
                    q = q.wrapping_add(64);
                }
            }
            *bounds.add(i) = n as u32;
            let (begin, base) = (borders[c.block as usize] as u32, c.begin as u32);
            let samples = c.samples(partition_bits);
            let mut q = samples.add(SAMPLE_BYTES * c.bound(p));
            let stop = samples.add(SAMPLE_BYTES * c.bound(p + 1));
            while q != stop {
                let v = load::<u64>(q);
                q = q.add(SAMPLE_BYTES);
                let key = (v >> CHUNK_BITS) as u32 & KEY_MASK;
                let place = v as u32 & PLACE;
                let here = base + place;
                let e = t.add(2 * (key.wrapping_mul(0x9E37_79B1) >> (32 - bits)) as usize);
                let (newer, older) = (*e, *e.add(1));
                let in_newer = (newer >> 32) as u32 == key;
                let last = (if in_newer { newer } else { older }) as u32;
                let known = in_newer | ((older >> 32) as u32 == key);
                *e = u64::from(key) << 32 | u64::from(here);
                *e.add(1) = if in_newer { older } else { newer };
                // The parser looks at the bytes themselves, so an unlucky hash does no harm. It also follows the match
                // backwards, which must not lead out of the stream.
                let distance = here.wrapping_sub(last);
                store(found.add(n * FIND_BYTES), u64::from(distance) << CHUNK_BITS | u64::from(place));
                let good =
                    known & ((last < begin) | (distance > near)) & (distance <= MAX_DISTANCE) & (last >= HINT_REACH);
                n += usize::from(good);
            }
        }
        *bounds.add(chunks.len()) = n as u32;
    }
    // now chunk after chunk, so that a chunk finds all of its own in one place
    s.by_chunk.resize(n * FIND_BYTES + 32);
    let first_of: *mut u32 = s.finds.take(bounds_of_one * size_of::<u32>()).cast();
    let by_chunk = s.by_chunk.mut_ptr();
    let mut to = 0;
    for b in 0..chunks.len() {
        *first_of.add(b) = to as u32;
        for k in 0..GROUP {
            let at = k * bounds_of_one + b;
            let (from, stop) = (s.bounds[at] as usize, s.bounds[at + 1] as usize);
            let (source, bytes) = (found.add(from * FIND_BYTES), (stop - from) * FIND_BYTES);
            core::ptr::copy_nonoverlapping(source, by_chunk.add(to * FIND_BYTES), bytes);
            to += stop - from;
        }
    }
    *first_of.add(chunks.len()) = n as u32;
    let matches = s.finds.take(n * FIND_BYTES + 32);
    stream_out(matches, by_chunk, n * FIND_BYTES);
    Finds { matches, first: first_of }
}

/// What one kind of search has found in a chunk and is worth telling, sorted by position: for each match how far it is from the one before, in steps of
/// seven bits from the lowest on, and its distance.
#[derive(Clone, Copy)]
struct List {
    bytes: *const u8,
    count: usize,
}
unsafe impl Send for List {}
unsafe impl Sync for List {}
impl List {
    const NOTHING: Self = Self { bytes: core::ptr::null(), count: 0 };
    /// What a match takes at most.
    const MOST: usize = CHUNK_BITS.div_ceil(7) as usize + size_of::<u32>();

    unsafe fn new(finds: &[Finds], chunk: usize, s: &mut Scratch) -> Self {
        // First by stretches. One of them fits into the L1 cache, where every match goes straight to its place: there is at
        // most one for a position.
        const STRETCH: usize = 2048;
        const STRETCHES: usize = (1 << CHUNK_BITS) / STRETCH;
        let mut first = [0u32; STRETCHES];
        finds.iter().for_each(|x| x.each(chunk, |place, _| first[place / STRETCH] += 1));
        let mut n = 0;
        for x in &mut first {
            let count = *x;
            *x = n;
            n += count;
        }
        if n == 0 {
            return Self::NOTHING;
        }
        s.in_order.resize(n as usize);
        let list = s.in_order.mut_ptr();
        finds.iter().for_each(|x| {
            x.each(chunk, |place, distance| {
                let to = &mut first[place / STRETCH];
                *list.add(*to as usize) = FarMatch { at: place as u32, distance };
                *to += 1;
            });
        });
        s.sorted.resize(n as usize * Self::MOST + 32);
        let begin = s.sorted.mut_ptr();
        let (mut out, mut count) = (begin, 0);
        let mut last = FarMatch { at: 0, distance: 0 };
        let mut distance = [0u32; STRETCH];
        let mut done = 0;
        for (k, &end) in first.iter().enumerate() {
            // `end` is where the stretch ends now
            let mut present = [0u64; STRETCH / 64];
            for i in done..end as usize {
                let m = *list.add(i);
                let place = m.at as usize % STRETCH;
                distance[place] = m.distance;
                present[place / 64] |= 1 << (place % 64);
            }
            done = end as usize;
            for (w, mut bits) in present.into_iter().enumerate() {
                while bits != 0 {
                    let place = w * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let m = FarMatch { at: (k * STRETCH + place) as u32, distance: distance[place] };
                    // A long repeat is found at most of its positions. The parser follows it on its own, so to tell it now
                    // and then is enough: half of the matches can go.
                    const AGAIN: u32 = 32;
                    if m.distance == last.distance && m.at - last.at < AGAIN {
                        continue;
                    }
                    let mut step = m.at - last.at;
                    while step >= 128 {
                        *out = step as u8 | 128;
                        out = out.add(1);
                        step >>= 7;
                    }
                    *out = step as u8;
                    store(out.add(1), m.distance);
                    out = out.add(1 + size_of::<u32>());
                    last = m;
                    count += 1;
                }
            }
        }
        let size = out.offset_from(begin) as usize;
        let bytes = s.lists.take(size + SLACK);
        stream_out(bytes, begin, size);
        Self { bytes, count }
    }
}
/// Goes through what one kind of search has found in a block, chunk after chunk.
struct Matches<'a> {
    lists: &'a [[List; 2]],
    kind: usize,
    /// In the block, where each of these chunks begins.
    begins: &'a [Chunk],
    begin: usize,
    next: *const u8,
    left: usize,
    now: FarMatch,
}
impl<'a> Matches<'a> {
    /// Where there is no match any more.
    const END: u32 = u32::MAX;
    unsafe fn new(lists: &'a [[List; 2]], kind: usize, begins: &'a [Chunk], begin: usize) -> Self {
        let now = FarMatch { at: 0, distance: 0 };
        let mut m = Self { lists, kind, begins, begin, next: core::ptr::null(), left: 0, now };
        m.step();
        m
    }
    #[inline(always)]
    unsafe fn step(&mut self) {
        while unlikely(self.left == 0) {
            let (Some((list, lists)), Some((chunk, begins))) = (self.lists.split_first(), self.begins.split_first())
            else {
                self.now.at = Self::END;
                return;
            };
            (self.lists, self.begins) = (lists, begins);
            (self.next, self.left) = (list[self.kind].bytes, list[self.kind].count);
            self.now.at = (chunk.begin - self.begin) as u32;
        }
        self.left -= 1;
        let mut byte = u32::from(*self.next);
        let (mut step, mut shift) = (byte & 127, 7);
        self.next = self.next.add(1);
        while unlikely(byte >= 128) {
            byte = u32::from(*self.next);
            step |= (byte & 127) << shift;
            shift += 7;
            self.next = self.next.add(1);
        }
        self.now = FarMatch { at: self.now.at + step, distance: load(self.next) };
        self.next = self.next.add(size_of::<u32>());
    }
}

pub struct FarIndex {
    chunks: Vec<Chunk>,
    /// Of every chunk, by the kinds of search.
    lists: Vec<[List; 2]>,
    _memory: Vec<Buffer<u8>>,
}
impl FarIndex {
    /// `borders` holds the start of every block and the end of the last one. More effort means more samples: shorter
    /// repeats are found, at the price of memory traffic.
    ///
    /// # Safety
    /// The stream can be read SLACK bytes past its end.
    pub unsafe fn new(stream: &[u8], borders: &[usize], effort: Effort, pool: &Pool, priority: Priority) -> Res<Self> {
        let mut index = Self { chunks: Vec::new(), lists: Vec::new(), _memory: Vec::new() };
        if stream.len() < 2 * NEAR_LONG as usize {
            return Ok(index);
        }
        let chunks = &mut index.chunks;
        for (b, w) in borders.windows(2).enumerate() {
            let size = w[1] - w[0];
            let parts = size.div_ceil(1 << CHUNK_BITS);
            for i in 0..parts {
                let (begin, end) = (w[0] + size * i / parts, w[0] + size * (i + 1) / parts);
                chunks.add(Chunk { begin, end, block: b as u32, memory: Sent(core::ptr::null()) });
            }
        }
        index.lists = heap::filled([List::NOTHING; 2], chunks.len());
        // the smaller the rows, the more samples; some four thousand of them are a good number for a partition
        let row = match effort {
            Effort::Quick => 8,
            Effort::Fast => 4,
            _ => 2,
        };
        let all_bits = log2_floor(((stream.len() >> 13) / row) as u32).clamp(MIN_PARTITION_BITS, MAX_PARTITION_BITS);
        type Sampler = unsafe fn(*const u8, usize, &mut Chunk, Pass, &mut Scratch);
        let mut scratch = Scratches::default();
        // that is a lot for a small PC, and for one that has other things to do as well
        let there = (memory::available() / 8).min(memory::installed() / 32).max(LEAST_SAMPLES);
        let most = MOST_SAMPLES.load(Ordering::Relaxed).min(there as usize);
        let mut look = |kind: usize, sample: Sampler, near: u32, every: usize| -> Res {
            // how much the samples take together
            let size = stream.len() / every * SAMPLE_BYTES;
            let bits = log2_floor((size / most) as u32).min(all_bits - GROUP.ilog2());
            let partition_bits = all_bits - bits;
            let nothing = Finds { matches: core::ptr::null(), first: core::ptr::null() };
            let mut finds = heap::filled(nothing, (1 << all_bits) / GROUP);
            scratch.each(|s| s.finds.begin_again());
            for (number, finds) in finds.chunks_exact_mut((1 << partition_bits) / GROUP).enumerate() {
                let pass = Pass { number: number as u32, bits, partition_bits };
                scratch.each(|s| s.samples.begin_again());
                pool.each_of(chunks, priority, |_, c| {
                    let _span = span("far sample");
                    scratch.with(|s| sample(stream.as_ptr(), stream.len(), c, pass, s));
                    Ok(())
                })?;
                pool.each_of(finds, priority, |g, out| {
                    let _span = span("far match");
                    scratch.with(|s| *out = find_repeats(chunks, borders, partition_bits, g, near, s));
                    Ok(())
                })?;
            }
            pool.each_of(&mut index.lists, priority, |i, lists| {
                let _span = span("far order");
                scratch.with(|s| lists[kind] = List::new(&finds, i, s));
                Ok(())
            })
        };
        if row > 2 {
            look(0, if row == 8 { sample::<8, 8> } else { sample::<4, 8> }, NEAR_LONG, row / 2)?;
        } else {
            // The latest place with the same six bytes is the nearest one, that with the same sixteen often better. To look at every
            // position is worth 0.1 to 0.25 % more, but takes five bytes of memory for each of them, and time.
            let closely = effort == Effort::Thorough && stream.len() <= SMALL;
            look(0, if closely { sample::<1, 6> } else { sample::<2, 6> }, NEAR_SHORT, 1)?;
            look(1, sample::<2, 16>, NEAR_LONG, 1)?;
        }
        for (_, s) in scratch.0.into_inner().unwrap_or_else(|e| e.into_inner()) {
            index._memory.add_each(s.into_iter().flat_map(|s| s.lists.all));
        }
        Ok(index)
    }

    /// What was found for a block, sorted by position. The result lives in `room` (Workspace has one for it). May be
    /// called from any thread.
    pub fn matches<'a>(&self, block: usize, room: &'a mut Buffer<FarMatch>) -> &'a [FarMatch] {
        let _span = span("far merge");
        let first = self.chunks.partition_point(|c| (c.block as usize) < block);
        let last = self.chunks.partition_point(|c| c.block as usize <= block);
        let (chunks, lists) = (&self.chunks[first..last], &self.lists[first..last]);
        let total: usize = lists.iter().flatten().map(|x| x.count).sum();
        room.resize(total + 1);
        if total != 0 {
            unsafe {
                let begin = chunks[0].begin;
                let mut a = Matches::new(lists, 0, chunks, begin);
                let mut b = Matches::new(lists, 1, chunks, begin);
                for to in &mut room[..total] {
                    // among equals the first list comes first
                    let from = if b.now.at < a.now.at { &mut b } else { &mut a };
                    *to = from.now;
                    from.step();
                }
            }
        }
        &room[..total]
    }
}
