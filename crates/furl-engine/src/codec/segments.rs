//! Streams of predictors that are one kernel for both directions: answers and halves of bytes, in segments that can be coded one by one.
use crate::base::simd::*;

use super::cdf::{Coded, Collector, RansReader};
use crate::base::pool::cancel_point;
use crate::base::{Buffer, SLACK};

// rANS states: one per kind of symbol, so that those of a byte overlap in the processor.
const ANSWER: usize = 0;
pub const HIGH: usize = 1;
pub const LOW: usize = 2;
const STATES: usize = 3;
/// So many symbols are coded before the coder starts anew.
pub const SEGMENT: usize = 1 << 17;
/// What a byte takes at most, on average over what is coded at once: a run of n bytes may have 4 n symbols.
const MOST_SYMBOLS: usize = 4;
/// So many more there may be once a segment is full.
pub const MARGIN: usize = 64;

/// The two directions. The kernel is written once; an `Io` either codes what is known or decodes and returns it.
pub trait Io {
    const DECODES: bool;
    /// The answer to a question. `p`: how probable yes is, in 1/32768.
    unsafe fn is_so(&mut self, p: u32, known: bool) -> bool;
    unsafe fn half<const STATE: usize>(&mut self, sums: __m256i, known: usize) -> usize;
    /// For those that decide on a half bit by bit: a number below 32768 that says which part of it is meant. Nobody needs it who knows.
    unsafe fn point(&mut self, state: usize) -> u32;
    /// The part of 32768 that it was, for the same state.
    unsafe fn part(&mut self, state: usize, begin: u32, size: u32);
    /// Whether more input was used than there is.
    fn exhausted(&self) -> bool;
    /// The coder starts anew. `done`: how many bytes are complete.
    unsafe fn next_segment(&mut self, done: usize) -> bool;
}

/// Scratch memory, reusable between calls.
#[derive(Default)]
pub struct Space {
    coded: Buffer<Coded>,
    stream: Buffer<u8>,
}

pub struct Encoder {
    sink: Collector<STATES>,
    coded: *mut Coded,
    stream_end: *mut u8,
    out: *mut u8,
    out_end: *mut u8,
}
impl Encoder {
    /// Each part of the stream is preceded by its size.
    unsafe fn end_segment(&mut self) -> bool {
        let first = self.sink.flush(self.stream_end);
        let size = self.stream_end.offset_from(first) as usize;
        if (self.out_end.offset_from(self.out) as usize) < size + 3 {
            return false;
        }
        core::ptr::copy_nonoverlapping((size as u32).to_le_bytes().as_ptr(), self.out, 3);
        core::ptr::copy_nonoverlapping(first, self.out.add(3), size);
        self.out = self.out.add(size + 3);
        true
    }
}
impl Io for Encoder {
    const DECODES: bool = false;
    #[inline(always)]
    unsafe fn is_so(&mut self, p: u32, known: bool) -> bool {
        self.sink.flag_in(ANSWER, p, u32::from(!known));
        known
    }
    #[inline(always)]
    unsafe fn half<const STATE: usize>(&mut self, sums: __m256i, known: usize) -> usize {
        self.sink.put::<STATE>(sums, known as u32);
        known
    }
    #[inline(always)]
    unsafe fn point(&mut self, _: usize) -> u32 {
        0
    }
    #[inline(always)]
    unsafe fn part(&mut self, state: usize, begin: u32, size: u32) {
        self.sink.part_in(state, begin, size);
    }
    #[inline(always)]
    fn exhausted(&self) -> bool {
        false
    }
    unsafe fn next_segment(&mut self, _: usize) -> bool {
        cancel_point();
        let good = self.end_segment();
        self.sink.start(self.coded);
        good
    }
}

pub struct Decoder<'a> {
    source: RansReader<STATES>,
    input: *const u8,
    input_end: *const u8,
    /// Told how much is complete now and then.
    ready: &'a mut dyn FnMut(usize),
}
impl Decoder<'_> {
    unsafe fn begin_segment(&mut self) -> bool {
        let left = self.input_end.offset_from(self.input) as usize;
        if left < 3 {
            return false;
        }
        let p = self.input;
        let size = usize::from(*p) | usize::from(*p.add(1)) << 8 | usize::from(*p.add(2)) << 16;
        let p = p.add(3);
        if left - 3 < size || !self.source.init(p, p.add(size)) {
            return false;
        }
        self.input = p.add(size);
        true
    }
}
impl Io for Decoder<'_> {
    const DECODES: bool = true;
    #[inline(always)]
    unsafe fn is_so(&mut self, p: u32, _: bool) -> bool {
        self.source.flag_in(ANSWER, p) == 0
    }
    #[inline(always)]
    unsafe fn half<const STATE: usize>(&mut self, sums: __m256i, _: usize) -> usize {
        self.source.decode::<STATE>(sums) as usize
    }
    #[inline(always)]
    unsafe fn point(&mut self, state: usize) -> u32 {
        self.source.point_in(state)
    }
    #[inline(always)]
    unsafe fn part(&mut self, state: usize, begin: u32, size: u32) {
        self.source.part_in(state, begin, size);
    }
    #[inline(always)]
    fn exhausted(&self) -> bool {
        self.source.overrun()
    }
    unsafe fn next_segment(&mut self, done: usize) -> bool {
        cancel_point();
        let good = self.source.finished_cleanly() && self.begin_segment();
        if good {
            (self.ready)(done);
        }
        good
    }
}

/// Codes what `run` hands over, `most` bytes at most. Returns how many that takes, or 0 if they are not enough.
///
/// # Safety
/// `out` has `most` bytes. `n` is how many bytes `run` codes, with up to `MOST_SYMBOLS` symbols for each.
pub unsafe fn encode(
    n: usize, out: *mut u8, most: usize, space: &mut Space, run: impl FnOnce(&mut Encoder) -> bool,
) -> usize {
    space.coded.resize((n * MOST_SYMBOLS).min(SEGMENT) + MARGIN);
    space.stream.resize(Collector::<STATES>::worst_bytes(space.coded.len()));
    let mut io = Encoder {
        sink: Collector::default(),
        coded: space.coded.mut_ptr(),
        stream_end: space.stream.mut_ptr().add(space.stream.len()),
        out,
        out_end: out.add(most),
    };
    io.sink.start(io.coded);
    let good = run(&mut io) && io.end_segment();
    if good { io.out.offset_from(out) as usize } else { 0 }
}

/// Restores what `run` asks for. `whole`: that is everything, so all of the input has to be used up. False when it is damaged.
///
/// # Safety
/// `input` can be read SLACK bytes past its end.
pub unsafe fn decode(
    input: *const u8, size: usize, whole: bool, ready: &mut dyn FnMut(usize), run: impl FnOnce(&mut Decoder) -> bool,
) -> bool {
    // what a byte takes at most, and reading a little ahead
    const { assert!(SLACK >= 2 * MOST_SYMBOLS + 4) };
    let mut io = Decoder { source: RansReader::default(), input, input_end: input.add(size), ready };
    io.begin_segment() && run(&mut io) && (!whole || io.source.finished_cleanly() && io.input == io.input_end)
}
