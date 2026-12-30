//! Codec for tables of numbers: records of the same size that have the same fields at the same places.
//!
//! LZ and sorting see bytes, and those of a measured number hardly ever repeat. Here every column is coded by itself, as what it is: whole numbers by how far they
//! are from the one above, few different values byte by byte with the bytes around them as contexts.
//!
//! **Hidden units.** Floating point numbers look like noise down to the last bit, but often there is little in them: an instrument has counted in steps, or
//! somebody has rounded to three decimals and then converted the numbers to another unit. Then all of them are multiples of one number. `plan.rs` finds it,
//! and what is coded is how many times it goes in there, with a correction of the last bits for how it was calculated. What does not fit is coded as it is.
//!
//! All columns of a block go into one stream, one after the other. Encoder and decoder share one kernel over an `Io`; a third one only adds up what everything
//! would cost.
mod plan;

use crate::base::simd::*;

pub use plan::find;

use super::cdf::*;
use crate::base::bytes::{ByteReader, ByteWriter};
use crate::base::heap::{self, Roomy};
use crate::base::pool::cancel_point;
use crate::base::{Buffer, SLACK, load, store, unlikely};

pub const MAX_BLOCK: usize = 4 << 20;
/// Bytes of a record.
pub const MOST_RECORD: usize = 256;

/// What a number is compared with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Nothing.
    Itself,
    /// The one above.
    Last,
    /// Where the last two would go on.
    Trend,
    /// The mean of those above, of which the latest count most.
    Mean,
}
impl Way {
    const ALL: [Way; 4] = [Way::Itself, Way::Last, Way::Trend, Way::Mean];
}
/// What makes floating point numbers whole.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    /// They are multiples of this.
    Times(f64),
    /// They are whole numbers divided by this, such as 100 for two decimals.
    Over(f64),
}
impl Unit {
    fn is_valid(self) -> bool {
        let (Unit::Times(x) | Unit::Over(x)) = self;
        (1e-200..=1e200).contains(&x)
    }
    #[inline(always)]
    fn count(self, x: f64) -> f64 {
        match self {
            Unit::Times(step) => (x / step).round_ties_even(),
            Unit::Over(parts) => (x * parts).round_ties_even(),
        }
    }
    #[inline(always)]
    fn value(self, count: u64) -> f64 {
        match self {
            Unit::Times(step) => count as f64 * step,
            Unit::Over(parts) => count as f64 / parts,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The same byte in every record.
    Same(u8),
    /// Byte by byte from the last one on, each foretold by the one before it and the one above. `beside`: the first one knows the byte in front of the field.
    Bytes { beside: bool },
    /// With a sign.
    Whole(Way),
    /// Floating point numbers.
    Float(Unit, Way),
}
/// A column.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Field {
    /// Bytes: 1, 2, 4 or 8.
    pub width: u8,
    /// The highest byte of a number comes first.
    pub big: bool,
    pub kind: Kind,
}
/// Fields follow each other without gaps.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Layout {
    /// Bytes before the first record.
    pub skip: usize,
    pub fields: Vec<Field>,
}
impl Layout {
    pub fn record(&self) -> usize {
        self.fields.iter().map(|f| usize::from(f.width)).sum()
    }
    /// The same records, seen from so many bytes further on.
    pub fn moved(&self, by: i64) -> Self {
        let skip = (self.skip as i64 - by).rem_euclid(self.record() as i64) as usize;
        Self { skip, fields: heap::copy_of(&self.fields) }
    }
    fn serialize(&self, w: &mut ByteWriter) {
        w.number(self.fields.len() as u64);
        for f in &self.fields {
            let (kind, unit) = match f.kind {
                Kind::Same(x) => (0, Some(u64::from(x))),
                Kind::Bytes { beside } => (1 + u32::from(beside), None),
                Kind::Whole(way) => (3 + way as u32, None),
                Kind::Float(Unit::Times(x), way) => (7 + way as u32, Some(x.to_bits())),
                Kind::Float(Unit::Over(x), way) => (11 + way as u32, Some(x.to_bits())),
            };
            w.byte(kind | f.width.trailing_zeros() << 4 | u32::from(f.big) << 6);
            match (f.kind, unit) {
                (Kind::Same(x), _) => w.byte(x.into()),
                (_, Some(unit)) => w.bytes(&unit.to_le_bytes()),
                _ => {}
            }
        }
        w.number(self.skip as u64);
    }
    /// None if it makes no sense.
    fn parse(r: &mut ByteReader, content: usize) -> Option<Self> {
        let count = r.number_up_to(MOST_RECORD as u64) as usize;
        let mut fields = heap::list(count);
        for _ in 0..count {
            let head = r.byte();
            let (width, big) = (1u8 << (head >> 4 & 3), head >> 6 & 1 != 0);
            let way = |first: u8| Way::ALL[usize::from((head & 15) - first)];
            let mut unit = || r.bytes(8).try_into().ok().map(|x| f64::from_bits(u64::from_le_bytes(x)));
            let kind = match head & 15 {
                0 => Kind::Same(r.byte()),
                x @ 1..=2 => Kind::Bytes { beside: x == 2 },
                3..=6 => Kind::Whole(way(3)),
                7..=10 => Kind::Float(Unit::Times(unit()?), way(7)),
                11..=14 => Kind::Float(Unit::Over(unit()?), way(11)),
                _ => return None,
            };
            let good = match kind {
                Kind::Same(_) => width == 1 && !big,
                Kind::Bytes { .. } => !big,
                Kind::Whole(_) => width >= 2,
                Kind::Float(unit, _) => width >= 4 && unit.is_valid(),
            };
            if !good || head >> 7 != 0 {
                return None;
            }
            fields.push(Field { width, big, kind });
        }
        let skip = r.number_up_to(content as u64) as usize;
        let all = Self { skip, fields };
        (r.ok() && (1..=MOST_RECORD).contains(&all.record())).then_some(all)
    }
}

// ---- the coder

// rANS states: one per kind of symbol, so that those of a number overlap in the processor.
const FIRST: usize = 0;
const SECOND: usize = 1;
const THIRD: usize = 2;
const PLAIN: usize = 3;
const STATES: usize = 4;
/// So many symbols are coded before the coder starts anew.
const SEGMENT: usize = 1 << 16;
/// What a number takes at most.
const MOST_SYMBOLS: usize = 16;

/// The kernel is written once; an `Io` either codes what is known, or decodes and returns it.
trait Io {
    const DECODES: bool;
    unsafe fn symbol<const STATE: usize>(&mut self, dist: __m256i, known: u32) -> u32;
    /// `p`: how probable no is, in 1/32768.
    unsafe fn flag(&mut self, p: u32, known: bool) -> bool;
    /// At most fifteen bits as they are.
    unsafe fn plain(&mut self, known: u32, n: u32) -> u32;
    /// To be called before every number. False if the input is damaged, or there is no room for the output.
    unsafe fn goes_on(&mut self) -> bool;

    #[inline(always)]
    unsafe fn bits(&mut self, known: u64, n: u32) -> u64 {
        let (mut v, mut left) = (0, n);
        while left != 0 {
            let now = left.min(15);
            left -= now;
            v = v << now | u64::from(self.plain((known >> left) as u32 & ((1 << now) - 1), now));
        }
        v
    }
}

struct Encoder {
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
    unsafe fn symbol<const STATE: usize>(&mut self, dist: __m256i, known: u32) -> u32 {
        self.sink.put::<STATE>(dist, known);
        known
    }
    #[inline(always)]
    unsafe fn flag(&mut self, p: u32, known: bool) -> bool {
        self.sink.flag_in(PLAIN, p, known.into());
        known
    }
    #[inline(always)]
    unsafe fn plain(&mut self, known: u32, n: u32) -> u32 {
        self.sink.bits::<PLAIN>(known, n);
        known
    }
    #[inline(always)]
    unsafe fn goes_on(&mut self) -> bool {
        if unlikely(self.sink.len() >= SEGMENT) {
            cancel_point();
            let good = self.end_segment();
            self.sink.start(self.coded);
            return good;
        }
        true
    }
}

struct Decoder {
    source: RansReader<STATES>,
    input: *const u8,
    input_end: *const u8,
    /// Symbols since the coder has started.
    count: usize,
}
impl Decoder {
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
        (self.input, self.count) = (p.add(size), 0);
        true
    }
}
impl Io for Decoder {
    const DECODES: bool = true;
    #[inline(always)]
    unsafe fn symbol<const STATE: usize>(&mut self, dist: __m256i, _: u32) -> u32 {
        self.count += 1;
        self.source.decode::<STATE>(dist)
    }
    #[inline(always)]
    unsafe fn flag(&mut self, p: u32, _: bool) -> bool {
        self.count += 1;
        self.source.flag_in(PLAIN, p) != 0
    }
    #[inline(always)]
    unsafe fn plain(&mut self, _: u32, n: u32) -> u32 {
        self.count += 1;
        self.source.bits::<PLAIN>(n)
    }
    #[inline(always)]
    unsafe fn goes_on(&mut self) -> bool {
        if unlikely(self.count >= SEGMENT) {
            cancel_point();
            return self.source.finished_cleanly() && self.begin_segment();
        }
        !self.source.overrun()
    }
}

/// 64 * log2(x), rounded down; 0 for 0.
const fn log(x: u32) -> u16 {
    if x == 0 {
        return 0;
    }
    let whole = x.ilog2();
    // squaring brings the digits behind the point to light one by one
    let (mut x, mut part, mut bit) = ((x as u64) << (32 - whole), 0, 32);
    while bit != 0 {
        x = ((x as u128 * x as u128) >> 32) as u64;
        if x >= 1 << 33 {
            x >>= 1;
            part += bit;
        }
        bit /= 2;
    }
    whole as u16 * 64 + part
}
/// Only adds up what everything would cost, in 1/64 bit.
#[derive(Default)]
struct Price(u64);
impl Price {
    /// By the upper ten bits of a probability.
    const COST: [u16; 1024] = {
        let mut t = [0; 1024];
        let mut i = 0;
        while i < 1024 {
            t[i] = 11 * 64 - log(2 * i as u32 + 1);
            i += 1;
        }
        t
    };
    #[inline(always)]
    fn add(&mut self, p: u32) {
        static COST: [u16; 1024] = Price::COST;
        self.0 += u64::from(COST[(p >> 5 & 1023) as usize]);
    }
}
impl Io for Price {
    const DECODES: bool = false;
    #[inline(always)]
    unsafe fn symbol<const STATE: usize>(&mut self, dist: __m256i, known: u32) -> u32 {
        let mut all = [0u16; 17];
        store(all.as_mut_ptr().cast(), dist);
        all[16] = PROB_ONE as u16;
        self.add(u32::from(all[known as usize + 1]) - u32::from(all[known as usize]));
        known
    }
    #[inline(always)]
    unsafe fn flag(&mut self, p: u32, known: bool) -> bool {
        self.add(if known { PROB_ONE - p } else { p });
        known
    }
    #[inline(always)]
    unsafe fn plain(&mut self, known: u32, n: u32) -> u32 {
        self.0 += u64::from(n) * 64;
        known
    }
    #[inline(always)]
    unsafe fn goes_on(&mut self) -> bool {
        true
    }
}

// ---- numbers

/// Numbers with more bits than that go out as they are.
const MOST_BITS: u32 = 59;
/// In place of the upper part of a size: this one is odd.
const ODD: u32 = 15;
/// More than that is no correction any more.
const MOST_CORRECTION: u32 = ODD + 255;

#[repr(C)]
struct NumberModels {
    size_by_last: [Cdf16; 64],        // upper part of the number of bits: that of the number before
    size_by_two: [Cdf16; 64],         //   the mean of the last two
    rest_by_size: [Cdf16; 16],        // lower part, and the two bits below the first one: upper part
    rest_by_last: [Cdf16; 80],        //   upper part, and that of the number before if it was the same
    more: [Cdf16; 64],                // four more bits: number of bits
    correction_by_last: [Cdf16; 16],  // the last one
    correction_by_power: [Cdf16; 16], // the exponent
}
unsafe impl Models for NumberModels {}

/// A number as it is coded.
#[derive(Clone, Copy, Default)]
struct Number {
    size: u64,
    negative: bool,
    odd: bool,
}
impl Number {
    #[inline(always)]
    fn of(x: i64) -> Self {
        let size = x.unsigned_abs();
        Self { size, negative: x < 0, odd: size >> MOST_BITS != 0 }
    }
    #[inline(always)]
    fn value(self) -> i64 {
        let x = self.size as i64;
        if self.negative { x.wrapping_neg() } else { x }
    }
}

/// A column of numbers on its way.
struct Numbers<'a> {
    m: &'a mut NumberModels,
    size: Weights<2>,
    rest: Weights<2>,
    correction: Weights<2>,
    /// How probable a plus is, in 1/65536: by the sign before, and for zeros.
    plus: [u32; 4],
    was_negative: bool,
    // number of bits
    last: u32,
    before: u32,
    last_correction: u32,
    count: u32,
}
const WEIGHT_EVERY: u32 = 8;
const WEIGHT_RATE: u32 = 4;
impl<'a> Numbers<'a> {
    fn new(room: &'a mut Buffer<Cdf16>) -> Self {
        room.resize(NumberModels::COUNT);
        let m = unsafe { &mut *room.mut_ptr().cast::<NumberModels>() };
        m.reset();
        let (size, rest, correction) = Default::default();
        Self {
            m,
            size,
            rest,
            correction,
            plus: [1 << 15; 4],
            was_negative: false,
            last: 8,
            before: 8,
            last_correction: 0,
            count: 0,
        }
    }
    #[inline(always)]
    unsafe fn two<I: Io, const STATE: usize>(
        io: &mut I, a: *mut Cdf16, b: *mut Cdf16, w: &mut Weights<2>, learn: bool, known: u32,
    ) -> u32 {
        let both: [*const Cdf16; 2] = [a, b];
        let s = io.symbol::<STATE>(mix(both, w), known);
        if learn {
            w.learn::<WEIGHT_RATE>(both, s);
        }
        adapt_warm::<6>(&mut *a, s);
        adapt_warm::<6>(&mut *b, s);
        s
    }
    /// `ZERO`: whether zeros have a sign.
    #[inline(always)]
    unsafe fn code<I: Io, const ZERO: bool>(&mut self, io: &mut I, known: Number) -> Number {
        self.count += 1;
        let learn = self.count % WEIGHT_EVERY == 0;
        let bits = 64 - known.size.leading_zeros();
        let upper = if known.odd { ODD } else { bits >> 2 & 15 };
        let m = &mut *self.m;
        let by_last = &raw mut m.size_by_last[(self.last & 63) as usize];
        let by_two = &raw mut m.size_by_two[((self.last + self.before).div_ceil(2) & 63) as usize];
        let upper = Self::two::<I, FIRST>(io, by_last, by_two, &mut self.size, learn, upper);
        self.before = self.last;
        if unlikely(upper == ODD) {
            self.last = MOST_BITS + 1;
            return Number { odd: true, ..Default::default() };
        }
        // the lower part of the number of bits, and what follows the first bit
        let next = match bits {
            0 | 1 => 0,
            2 => (known.size as u32 & 1) << 1,
            _ => (known.size >> (bits - 3)) as u32 & 3,
        };
        let near = if self.before >> 2 == upper { 1 + (self.before & 3) } else { 0 };
        let by_size = &raw mut m.rest_by_size[upper as usize];
        let by_last = &raw mut m.rest_by_last[(upper * 5 + near) as usize];
        let rest = Self::two::<I, SECOND>(io, by_size, by_last, &mut self.rest, learn, (bits & 3) << 2 | next);
        let bits = upper << 2 | rest >> 2;
        self.last = bits;
        let mut size = match bits {
            0 | 1 => u64::from(bits),
            2 => u64::from(2 | rest >> 1 & 1),
            _ => u64::from(4 | rest & 3),
        };
        if bits > 3 {
            let mut left = bits - 3;
            let some = left.min(4);
            left -= some;
            let model = &mut m.more[(bits & 63) as usize];
            let known_bits = (known.size >> left) as u32 & ((1 << some) - 1);
            let s = io.symbol::<THIRD>(alone(model), known_bits << (4 - some));
            adapt_warm::<6>(model, s);
            size = size << some | u64::from(s >> (4 - some));
            size = size << left | io.bits(known.size & ((1 << left) - 1), left);
        }
        let mut negative = false;
        if ZERO || size != 0 {
            let plus = &mut self.plus[usize::from(size == 0) << 1 | usize::from(self.was_negative)];
            negative = io.flag((*plus >> 1).clamp(64, PROB_ONE - 64), known.negative);
            *plus = plus.wrapping_add_signed((if negative { 0 } else { 65535 } - *plus as i32) >> 5);
            self.was_negative = negative;
        }
        Number { size, negative, odd: false }
    }
    /// `power`: of the number that is corrected.
    #[inline(always)]
    unsafe fn code_correction<I: Io>(&mut self, io: &mut I, power: u32, known: u32) -> u32 {
        let learn = self.count % WEIGHT_EVERY == 0;
        let by_last = &raw mut self.m.correction_by_last[(self.last_correction & 15) as usize];
        let by_power = &raw mut self.m.correction_by_power[(power & 15) as usize];
        let s = Self::two::<I, THIRD>(io, by_last, by_power, &mut self.correction, learn, known.min(ODD));
        self.last_correction = s;
        if unlikely(s == ODD) { ODD + io.plain(known.wrapping_sub(ODD) & 255, 8) } else { s }
    }
}

/// The numbers above, and what they lead to expect: zero for the first one.
#[derive(Default)]
struct Past {
    has_begun: bool,
    last: i64,
    before: i64,
    /// With four bits behind the point.
    mean: i64,
}
impl Past {
    /// Only this one is known.
    fn after(x: i64) -> Self {
        Self { has_begun: true, last: x, before: x, mean: x.wrapping_shl(4) }
    }
    #[inline(always)]
    fn expects(&self, way: Way) -> i64 {
        match way {
            Way::Itself => 0,
            Way::Last => self.last,
            Way::Trend => self.last.wrapping_mul(2).wrapping_sub(self.before),
            Way::Mean => self.mean >> 4,
        }
    }
    #[inline(always)]
    fn add(&mut self, x: i64) {
        if unlikely(!self.has_begun) {
            *self = Self::after(x);
            return;
        }
        self.before = self.last;
        self.last = x;
        self.mean = self.mean.wrapping_add(x.wrapping_shl(4).wrapping_sub(self.mean) >> 4);
    }
}

/// Where the records are, and how many.
#[derive(Clone, Copy)]
struct Rows {
    first: *mut u8,
    record: usize,
    count: usize,
    /// So many of them follow each other. When only some of a table are looked at, those after that come from somewhere else, and nothing foretells them.
    together: usize,
}
impl Rows {
    #[inline(always)]
    fn is_apart(&self, row: usize) -> bool {
        unlikely(self.together != self.count && row != 0 && row.is_multiple_of(self.together))
    }
    #[inline(always)]
    unsafe fn at(&self, row: usize, place: usize) -> *mut u8 {
        self.first.add(row * self.record + place)
    }
}
#[inline(always)]
unsafe fn read(p: *const u8, width: usize, big: bool) -> u64 {
    let x = match width {
        2 => load::<u16>(p).into(),
        4 => load::<u32>(p).into(),
        _ => load::<u64>(p),
    };
    if big { x.swap_bytes() >> (64 - 8 * width) } else { x }
}
#[inline(always)]
unsafe fn write(p: *mut u8, width: usize, big: bool, x: u64) {
    let x = if big { (x << (64 - 8 * width)).swap_bytes() } else { x };
    match width {
        2 => store(p, x as u16),
        4 => store(p, x as u32),
        _ => store(p, x),
    }
}

#[inline(always)]
unsafe fn whole_numbers<I: Io, const WIDTH: usize>(
    io: &mut I, n: &mut Numbers, rows: Rows, at: usize, big: bool, way: Way,
) -> bool {
    let shift = 64 - 8 * WIDTH as u32;
    let mut past = Past::default();
    for row in 0..rows.count {
        if !io.goes_on() {
            return false;
        }
        let p = rows.at(row, at);
        let expected = past.expects(way);
        let known = if I::DECODES { 0 } else { (read(p, WIDTH, big) << shift) as i64 >> shift };
        if rows.is_apart(row) {
            past = Past::after(known);
            continue;
        }
        let e = n.code::<I, false>(io, Number::of(known.wrapping_sub(expected)));
        let mut x = expected.wrapping_add(e.value());
        if unlikely(e.odd) {
            x = io.bits(known as u64, 64) as i64;
        }
        if I::DECODES {
            write(p, WIDTH, big, x as u64);
        }
        past.add(x);
    }
    true
}

/// Bits of a floating point number without its sign.
#[inline(always)]
fn bits_of<const WIDTH: usize>(x: f64) -> u64 {
    if WIDTH == 4 { (x as f32).to_bits().into() } else { x.to_bits() }
}
#[inline(always)]
unsafe fn floats<I: Io, const WIDTH: usize>(
    io: &mut I, n: &mut Numbers, rows: Rows, at: usize, big: bool, (unit, way): (Unit, Way),
) -> bool {
    let sign = 1u64 << (8 * WIDTH - 1);
    let power = if WIDTH == 4 { 23 } else { 52 };
    let mut past = Past::default();
    for row in 0..rows.count {
        if !io.goes_on() {
            return false;
        }
        let p = rows.at(row, at);
        let expected = past.expects(way);
        let (mut known, mut known_correction, mut bits) = (Number::default(), 0, 0);
        if !I::DECODES {
            bits = read(p, WIDTH, big);
            let size = bits & !sign;
            let x = if WIDTH == 4 { f32::from_bits(size as u32).into() } else { f64::from_bits(size) };
            let count = unit.count(x);
            // this leaves out infinity and whatever is no number
            let fits = count < (1u64 << 52) as f64;
            let count = if fits { count as u64 } else { 0 };
            let off = size.wrapping_sub(bits_of::<WIDTH>(unit.value(count))) as i64;
            known_correction = (off << 1 ^ off >> 63) as u64;
            let negative = bits & sign != 0;
            known = match way {
                Way::Itself => Number { size: count, negative, odd: false },
                _ => Number::of(if negative { -(count as i64) } else { count as i64 } - expected),
            };
            if rows.is_apart(row) {
                past = Past::after(if negative { -(count as i64) } else { count as i64 });
                continue;
            }
            let no_zero = way != Way::Itself && negative && count == 0;
            known.odd |= !fits || no_zero || known_correction > MOST_CORRECTION.into();
        }
        let e = if way == Way::Itself { n.code::<I, true>(io, known) } else { n.code::<I, false>(io, known) };
        if unlikely(e.odd) {
            bits = io.bits(bits, 8 * WIDTH as u32);
        } else {
            let x = expected.wrapping_add(e.value());
            let (count, negative) = if way == Way::Itself { (e.size, e.negative) } else { (x.unsigned_abs(), x < 0) };
            let near = bits_of::<WIDTH>(unit.value(count));
            let c = u64::from(n.code_correction(io, (near >> power) as u32, known_correction as u32));
            let off = (c >> 1) as i64 ^ -((c & 1) as i64);
            bits = near.wrapping_add_signed(off) & !sign | if negative { sign } else { 0 };
            past.add(x);
        }
        if I::DECODES {
            write(p, WIDTH, big, bits);
        }
    }
    true
}

// ---- bytes

#[repr(C)]
struct ByteModels {
    beside: [CdfByte; 256],
    above: [CdfByte; 256],
    alone: CdfByte,
}
unsafe impl Models for ByteModels {}
impl ByteModels {
    /// So few records use a part of them, and to start all of them anew takes longer than the rest.
    const FEW_ROWS: usize = 1024;
    /// Starts those anew that this column is going to use.
    unsafe fn reset_for(&mut self, rows: Rows, at: usize, beside: isize) {
        let mut done = [[false; 256]; 2];
        self.alone.reset();
        self.above[0].reset();
        done[1][0] = true;
        for row in 0..rows.count {
            let p = rows.at(row, at);
            let near = usize::from(if beside == 0 { 0 } else { *p.offset(beside) });
            let here = usize::from(*p);
            if !core::mem::replace(&mut done[0][near], true) {
                self.beside[near].reset();
            }
            if !core::mem::replace(&mut done[1][here], true) {
                self.above[here].reset();
            }
        }
    }
}

/// One byte of every record. `beside`: how far from it that is what foretells it, or 0.
#[inline(always)]
unsafe fn bytes<I: Io>(io: &mut I, room: &mut Buffer<Cdf16>, rows: Rows, at: usize, beside: isize) -> bool {
    room.resize(ByteModels::COUNT);
    let m = &mut *room.mut_ptr().cast::<ByteModels>();
    if I::DECODES || rows.count > ByteModels::FEW_ROWS {
        m.reset();
    } else {
        m.reset_for(rows, at, beside);
    }
    let (mut high, mut low) = (Weights::<3>::new(), Weights::<3>::new());
    let mut above = 0;
    for row in 0..rows.count {
        if !io.goes_on() {
            return false;
        }
        let p = rows.at(row, at);
        let near = if beside == 0 { 0 } else { *p.offset(beside) };
        let known = if I::DECODES { 0 } else { u32::from(*p) };
        let (a, b, c) = (&raw mut m.beside[usize::from(near)], &raw mut m.above[usize::from(above)], &raw mut m.alone);
        let learn = row as u32 % WEIGHT_EVERY == 0;
        let highs: [*mut Cdf16; 3] = [&raw mut (*a).high, &raw mut (*b).high, &raw mut (*c).high];
        let of = highs.map(|x| x.cast_const());
        let h = io.symbol::<FIRST>(mix(of, &high), known >> 4);
        if learn {
            high.learn::<WEIGHT_RATE>(of, h);
        }
        let i = (h & 15) as usize;
        let lows: [*mut Cdf16; 3] = [&raw mut (*a).low[i], &raw mut (*b).low[i], &raw mut (*c).low[i]];
        let of = lows.map(|x| x.cast_const());
        let l = io.symbol::<SECOND>(mix(of, &low), known & 15);
        if learn {
            low.learn::<WEIGHT_RATE>(of, l);
        }
        for (k, (h_model, l_model)) in highs.into_iter().zip(lows).enumerate() {
            if k < 2 {
                adapt_warm::<5>(&mut *h_model, h);
                adapt_warm::<5>(&mut *l_model, l);
            } else {
                adapt_warm::<7>(&mut *h_model, h);
                adapt_warm::<7>(&mut *l_model, l);
            }
        }
        above = (h << 4 | l) as u8;
        if I::DECODES {
            *p = above;
        }
    }
    true
}

// ---- everything together

/// One column in all records.
unsafe fn column<I: Io>(io: &mut I, room: &mut Buffer<Cdf16>, rows: Rows, at: usize, f: Field) -> bool {
    match (f.kind, f.width) {
        (Kind::Same(x), _) => {
            if I::DECODES {
                (0..rows.count).for_each(|row| *rows.at(row, at) = x);
            }
            true
        }
        (Kind::Bytes { beside }, width) => (0..usize::from(width)).rev().all(|k| {
            let near = match k + 1 {
                x if x < usize::from(width) => 1,
                _ if beside && at != 0 => -(k as isize) - 1,
                _ => 0,
            };
            bytes(io, room, rows, at + k, near)
        }),
        (Kind::Whole(way), width) => {
            let n = &mut Numbers::new(room);
            match width {
                2 => whole_numbers::<I, 2>(io, n, rows, at, f.big, way),
                4 => whole_numbers::<I, 4>(io, n, rows, at, f.big, way),
                _ => whole_numbers::<I, 8>(io, n, rows, at, f.big, way),
            }
        }
        (Kind::Float(unit, way), width) => {
            let n = &mut Numbers::new(room);
            match width {
                4 => floats::<I, 4>(io, n, rows, at, f.big, (unit, way)),
                _ => floats::<I, 8>(io, n, rows, at, f.big, (unit, way)),
            }
        }
    }
}
unsafe fn run<I: Io>(io: &mut I, room: &mut Buffer<Cdf16>, rows: Rows, layout: &Layout) -> bool {
    let mut at = 0;
    layout.fields.iter().all(|f| {
        let here = at;
        at += usize::from(f.width);
        column(io, room, rows, here, *f)
    })
}

/// Scratch memory, reusable between calls.
#[derive(Default)]
pub struct Workspace {
    coded: Buffer<Coded>,
    stream: Buffer<u8>,
    models: Buffer<Cdf16>,
}

/// Columns in which every record has the same byte say so. A sample does not tell for certain.
fn settled(data: &[u8], layout: &Layout) -> Layout {
    let (record, mut at) = (layout.record(), layout.skip);
    let mut fields = heap::list(layout.fields.len());
    for f in &layout.fields {
        let is_same = f.width == 1 && at < data.len() && {
            let first = data[at];
            data[at..].iter().step_by(record).all(|x| *x == first)
        };
        let kind = match f.kind {
            _ if is_same => Kind::Same(data[at]),
            Kind::Same(_) => Kind::Bytes { beside: false },
            kind => kind,
        };
        fields.push(Field { kind, ..*f });
        at += usize::from(f.width);
    }
    Layout { skip: layout.skip, fields }
}

/// Everything about a block: its records, what lies before and behind them. None if that takes more than the block has.
///
/// # Safety
/// `data` can be read SLACK bytes past its end.
pub unsafe fn encode(data: &[u8], layout: &Layout, ws: &mut Workspace) -> Option<Vec<u8>> {
    let n = data.len();
    let record = layout.record();
    if n > MAX_BLOCK || layout.skip >= n || !(1..=MOST_RECORD).contains(&record) {
        return None;
    }
    let count = (n - layout.skip) / record;
    let layout = settled(&data[..layout.skip + count * record], layout);
    let mut head = ByteWriter::new();
    layout.serialize(&mut head);
    head.bytes(&data[..layout.skip]);
    head.bytes(&data[layout.skip + count * record..]);
    let before = head.len();
    ws.coded.resize(SEGMENT + MOST_SYMBOLS);
    ws.stream.resize(Collector::<STATES>::worst_bytes(ws.coded.len()));
    let mut out: Vec<u8> = head.into_data();
    if out.len() >= n {
        return None;
    }
    out.stretch(n, 0);
    let mut io = Encoder {
        sink: Collector::default(),
        coded: ws.coded.mut_ptr(),
        stream_end: ws.stream.mut_ptr().add(ws.stream.len()),
        out: out.as_mut_ptr().add(before),
        out_end: out.as_mut_ptr().add(n),
    };
    io.sink.start(io.coded);
    // nobody writes to the records in this direction
    let rows = Rows { first: data.as_ptr().cast_mut().add(layout.skip), record, count, together: count };
    let good = run(&mut io, &mut ws.models, rows, &layout) && io.end_segment();
    let size = io.out.offset_from(out.as_ptr()) as usize;
    good.then(|| {
        out.truncate(size);
        out
    })
}

/// Restores a block and writes nothing past its end. False when the input is damaged.
///
/// # Safety
/// `input` can be read SLACK bytes past its end.
pub unsafe fn decode(input: &[u8], out: &mut [u8], ws: &mut Workspace) -> bool {
    const { assert!(SLACK >= 2 * MOST_SYMBOLS + 4 * STATES) };
    let n = out.len();
    let mut r = ByteReader::new(input);
    let Some(layout) = Layout::parse(&mut r, n) else { return false };
    let record = layout.record();
    let count = (n - layout.skip) / record;
    let tail = n - layout.skip - count * record;
    let (first, last) = (r.bytes(layout.skip as u64), r.bytes(tail as u64));
    if !r.ok() {
        return false;
    }
    out[..layout.skip].copy_from_slice(first);
    out[n - tail..].copy_from_slice(last);
    let body = r.rest();
    let mut io = Decoder {
        source: RansReader::default(),
        input: body.as_ptr(),
        input_end: body.as_ptr().add(body.len()),
        count: 0,
    };
    let rows = Rows { first: out.as_mut_ptr().add(layout.skip), record, count, together: count };
    io.begin_segment()
        && run(&mut io, &mut ws.models, rows, &layout)
        && io.source.finished_cleanly()
        && io.input == io.input_end
}
