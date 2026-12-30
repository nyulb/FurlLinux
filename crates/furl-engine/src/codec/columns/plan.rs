//! Finds out whether something is a table of numbers, and what its columns are. Nothing depends on what comes out of this but how well a block is packed.
use crate::base::simd::*;

use super::*;
use crate::codec::quick;

// How far apart equal bytes are shows in some places.
const WINDOWS: usize = 3;
const WINDOW: usize = 4096;
/// So many records are looked at, from so many places, and no fewer than that.
const ROWS: usize = 512;
const PLACES: usize = 4;
const LEAST_ROWS: usize = 128;
/// How far off a floating point number of this size may be, in relation to it: some steps of calculating.
fn noise(width: usize) -> f64 {
    if width == 4 { 2f64.powi(-24) } else { 2f64.powi(-50) }
}

/// After how many bytes the records of a table repeat their kind of content: bytes are more often the same there than elsewhere. Those that are most likely come
/// first. In a table that is so from beginning to end; in programs and the like it changes from place to place.
fn records_in(data: &[u8]) -> Vec<usize> {
    if data.len() < WINDOWS * (WINDOW + MOST_RECORD) {
        return Vec::new();
    }
    let mut clear = [[0u32; MOST_RECORD + 1]; WINDOWS];
    for (w, clear) in clear.iter_mut().enumerate() {
        let at = (data.len() - WINDOW - MOST_RECORD) * w / (WINDOWS - 1);
        let d = &data[at..at + WINDOW + MOST_RECORD];
        for (gap, same) in clear.iter_mut().enumerate().skip(1) {
            for i in (0..WINDOW).step_by(32) {
                unsafe {
                    let (a, b): (__m256i, __m256i) = (load(d.as_ptr().add(i)), load(d.as_ptr().add(i + gap)));
                    *same += (_mm256_movemask_epi8(_mm256_cmpeq_epi8(a, b)) as u32).count_ones();
                }
            }
        }
        let mut sorted = *clear;
        sorted.sort_unstable();
        let usual = sorted[MOST_RECORD / 2];
        // what is the same everywhere is no table, or an empty one
        if usual > WINDOW as u32 * 3 / 4 {
            return Vec::new();
        }
        clear.iter_mut().for_each(|n| *n = n.saturating_sub(usual));
    }
    let all = |gap: usize| clear.iter().map(|x| x[gap]).sum::<u32>();
    let most = (1..=MOST_RECORD).map(all).max().unwrap_or(0);
    let is_even = |gap: usize| {
        let (least, most) = clear.iter().fold((u32::MAX, 0), |(a, b), x| (a.min(x[gap]), b.max(x[gap])));
        least * 3 >= most && least >= WINDOW as u32 / 40
    };
    // a table is as much one of two records at a time, but the shortest one says most
    let mut found: Vec<usize> = heap::gather((2..=MOST_RECORD).filter(|&gap| all(gap) * 5 >= most * 4 && is_even(gap)));
    found.truncate(2);
    found
}

/// The largest number of which all of these are multiples, as long as that is clear. Each of them may be `off` by that much.
fn common_divisor(all: &[f64], off: f64) -> Option<f64> {
    let (mut unit, mut unit_off) = (*all.first()?, off);
    for &x in all {
        // Euclid's way, with an eye on how large the error gets
        let ((mut a, mut a_off), (mut b, mut b_off)) = ((x, off), (unit, unit_off));
        loop {
            let n = (a / b).round_ties_even();
            let (rest, rest_off) = ((a - b * n).abs(), a_off + b_off * n);
            if rest <= 2.0 * rest_off {
                break;
            }
            ((a, a_off), (b, b_off)) = ((b, b_off), (rest, rest_off));
        }
        if b < 8.0 * b_off {
            return None;
        }
        (unit, unit_off) = (b, b_off);
    }
    Some(unit)
}
/// Whether it is clear how often the unit goes in there: then that often.
#[inline(always)]
fn multiple(x: f64, unit: f64) -> Option<f64> {
    let n = (x / unit).round_ties_even();
    ((x / unit - n).abs() < 0.15).then_some(n)
}
/// One divided by a whole number, or a whole number, if it is nearly that.
fn exact(unit: f64) -> Option<Unit> {
    let near = |x: f64| Some(x.round_ties_even()).filter(|n| *n >= 1.0 && (x - n).abs() < (n * 1e-6).min(0.01));
    near(1.0 / unit).map(Unit::Over).or(near(unit).map(Unit::Times))
}
/// The number of which most of these are multiples. `values`: without zeros and signs, in order, each only once. `noise`: how far off they may be, in relation to
/// their size. `bits`: what a number takes that is no multiple. Some may be something else, such as a sign that nothing was measured, so several guesses are made.
fn unit_of(values: &[f64], noise: f64, bits: u32) -> Option<f64> {
    const GUESSES: usize = 8;
    const TOGETHER: usize = 6;
    let n = values.len();
    if n < 8 {
        return None; // so few different ones are easier told in another way
    }
    let off = values[n - 1 - n / 40] * noise;
    // The smallest distances between them are the smallest multiples. What is closer than that is the same number, calculated in another way.
    let mut gaps: Vec<f64> = heap::gather(values.windows(2).map(|x| x[1] - x[0]).filter(|x| *x > 8.0 * off));
    gaps.sort_unstable_by(f64::total_cmp);
    let mut best: Option<(u32, f64)> = None;
    for (k, gaps) in gaps.chunks(TOGETHER).take(GUESSES).enumerate() {
        let Some(mut unit) = common_divisor(gaps, 2.0 * off) else { continue };
        // Now more and more exactly: the longer a distance is, the better it tells the unit, as long as it is clear how often that goes in there.
        let mut refine = |x: f64| {
            if let Some(n) = multiple(x, unit).filter(|n| *n > 0.0) {
                unit = x / n;
            }
        };
        gaps.iter().for_each(|x| refine(*x));
        let from = (k + 1) * n / (GUESSES + 1);
        for step in (0..usize::BITS).map(|i| 1 << i).take_while(|x| *x < n) {
            if let Some(x) = values.get(from + step) {
                refine(x - values[from]);
            }
            if let Some(x) = from.checked_sub(step) {
                refine(values[from] - values[x]);
            }
        }
        if let Some(Unit::Over(parts)) = exact(unit) {
            unit = 1.0 / parts;
        }
        let cost = |x: &f64| multiple(*x, unit).map_or(bits + 6, |n| 64 - (n as u64).leading_zeros());
        let sum = values.iter().map(cost).sum();
        if sum < bits * n as u32 && best.is_none_or(|b| sum < b.0) {
            best = Some((sum, unit));
        }
    }
    // what fits all of them best
    let unit = best?.1;
    let all = values.iter().filter_map(|x| multiple(*x, unit).map(|n| (x * n, n * n)));
    let (above, below) = all.fold((0.0, 0.0), |(a, b), x| (a + x.0, b + x.1));
    // hardly anybody measures in others
    Some(above / below).filter(|x| (1e-12..=1e12).contains(x))
}

/// Floating point numbers of a column without zeros and signs, in order, each only once. None if too many of them are out of the ordinary.
unsafe fn sizes_of(rows: Rows, at: usize, width: usize, big: bool) -> Option<Vec<f64>> {
    let mut values: Vec<f64> = heap::list(rows.count);
    let mut odd = 0;
    for row in 0..rows.count {
        let x = value_of(read(rows.at(row, at), width, big), width);
        if (1e-100..=1e100).contains(&x) {
            values.add(x);
        } else if x != 0.0 {
            odd += 1;
            if odd * 10 > rows.count {
                return None;
            }
        }
    }
    values.sort_unstable_by(f64::total_cmp);
    values.dedup();
    Some(values)
}
/// Without its sign.
fn value_of(bits: u64, width: usize) -> f64 {
    if width == 4 { f32::from_bits(bits as u32).abs().into() } else { f64::from_bits(bits).abs() }
}

/// A unit up to its last bits, so that as few numbers as possible have to be corrected.
fn exactly(unit: f64, mut values: Vec<f64>, width: usize) -> Unit {
    let count = |x: f64| (x / unit).round_ties_even();
    // without those that hardly fit
    let miss = |x: &f64| (x / unit - count(*x)).abs();
    values.sort_unstable_by(|a, b| miss(a).total_cmp(&miss(b)));
    values.truncate(values.len() - values.len() / 16);
    // Decimals and the like are fractions, and those are exact. Else the unit is one that the largest numbers tell, or what fits all of them best.
    let mut all: Vec<Unit> = Vec::new();
    all.add_each(exact(unit));
    all.add(Unit::Times(unit));
    let (above, below) = values.iter().fold((0.0, 0.0), |(a, b), x| (a + x * count(*x), b + count(*x) * count(*x)));
    all.add(Unit::Times(above / below));
    values.sort_unstable_by(f64::total_cmp);
    all.add_each(values.iter().rev().take(24).map(|x| Unit::Times(x / count(*x))));
    let bits = |x: f64| if width == 4 { (x as f32).to_bits().into() } else { x.to_bits() };
    let off = |unit: &Unit| {
        let of = |x: &f64| bits(*x).abs_diff(bits(unit.value(unit.count(*x).min(1e15) as u64))).min(100);
        values.iter().map(of).sum::<u64>()
    };
    all.into_iter().filter(|x| x.is_valid()).min_by_key(off).unwrap_or(Unit::Times(unit))
}

/// What so many different symbols take, each by how often it is there, in 1/64 bit.
fn entropy(counts: &[u16]) -> u64 {
    static LOG: [u16; ROWS + 1] = {
        let mut t = [0; ROWS + 1];
        let mut i = 0;
        while i <= ROWS {
            t[i] = log(i as u32);
            i += 1;
        }
        t
    };
    let of = |n: u16| u64::from(n) * u64::from(LOG[usize::from(n)]);
    of(counts.iter().sum()) - counts.iter().map(|n| of(*n)).sum::<u64>()
}
/// The way that takes least, and about how much that is, in 1/64 bit: as if the models had known everything from the beginning. `together`: see `Rows`.
fn best_way(numbers: &[i64], together: usize) -> (Way, u64) {
    let of = |way: Way| {
        // like `Numbers`: number of bits and the next two, four more by the number of bits, signs
        let (mut heads, mut more, mut signs) = ([0u16; 256], [[0u16; 16]; 64], [0u16; 2]);
        let (mut plain, mut used) = (0, 0u64);
        let mut past = Past::default();
        for (i, &x) in numbers.iter().enumerate() {
            if i % together == 0 {
                past = Past::after(x);
                continue;
            }
            let n = Number::of(x.wrapping_sub(past.expects(way)));
            past.add(x);
            let bits = if n.odd { MOST_BITS + 1 } else { 64 - n.size.leading_zeros() };
            let next = if bits > 2 { n.size >> (bits - 3) & 3 } else { n.size & 1 };
            heads[(bits << 2) as usize | next as usize] += 1;
            signs[usize::from(n.negative)] += u16::from(n.size != 0);
            if bits > 3 {
                let left = bits - 3;
                more[bits as usize][(n.size << 4 >> left & 15) as usize] += 1;
                used |= 1 << bits;
                plain += if n.odd { 64 } else { left.saturating_sub(4) };
            }
        }
        let mut sum = u64::from(plain) * 64 + entropy(&heads) + entropy(&signs);
        while used != 0 {
            sum += entropy(&more[used.trailing_zeros() as usize]);
            used &= used - 1;
        }
        (way, sum)
    };
    Way::ALL.map(of).into_iter().min_by_key(|x| x.1).unwrap()
}

/// A field that could begin somewhere, and what it costs in all records that are looked at.
#[derive(Clone, Copy)]
struct Choice {
    field: Field,
    price: u64,
}
/// Some records of a table, from several places.
struct Extract<'a> {
    rows: Rows,
    room: &'a mut Buffer<Cdf16>,
    /// What every byte of a record costs: by itself, with the one in front, and with the one behind.
    planes: [Vec<u64>; 3],
}
impl Extract<'_> {
    unsafe fn price(&mut self, at: usize, field: Field) -> Choice {
        let mut io = Price::default();
        column(&mut io, self.room, self.rows, at, field);
        Choice { field, price: io.0 }
    }
    /// `beside`: see `bytes()`.
    unsafe fn price_of_byte(&mut self, at: usize, beside: isize) -> u64 {
        let is_same = (1..self.rows.count).all(|row| *self.rows.at(row, at) == *self.rows.at(0, at));
        let mut io = Price::default();
        if !is_same {
            bytes(&mut io, self.room, self.rows, at, beside);
        }
        io.0
    }
    /// Fills the first of the `planes`. False as soon as it is clear that all bytes together cost more than `most`.
    unsafe fn look_at_bytes(&mut self, most: u64) -> bool {
        let mut sum = 0;
        (0..self.rows.record).all(|at| {
            let price = self.price_of_byte(at, 0);
            self.planes[0].add(price);
            sum += price;
            sum <= most
        })
    }
    /// Fills the other two. What counts of each byte is the least that it costs in one of the three ways.
    unsafe fn look_beside(&mut self, most: u64) -> bool {
        let mut sum = 0;
        (0..self.rows.record).all(|at| {
            let (front, behind) = (self.price_of_byte(at, -1), self.price_of_byte(at, 1));
            self.planes[1].add(front);
            self.planes[2].add(behind);
            sum += self.planes[0][at].min(front).min(behind);
            sum <= most
        })
    }
    /// What could begin at this place of a record. Nothing but bytes does before `certain`: there somebody else goes on.
    unsafe fn choices(&mut self, at: usize, certain: &mut usize) -> Vec<Choice> {
        let rows = self.rows;
        let place = |k: usize| (at + k) % rows.record;
        let mut out = Vec::new();
        for width in [1usize, 2, 4, 8].into_iter().filter(|w| *w <= rows.record) {
            let bytes = Field { width: width as u8, big: false, kind: Kind::Bytes { beside: false } };
            let inner: u64 = (0..width - 1).map(|k| self.planes[2][place(k)]).sum();
            let as_bytes = inner + self.planes[0][place(width - 1)];
            out.add(Choice { field: bytes, price: as_bytes });
            if width == 1 {
                let field = Field { kind: Kind::Bytes { beside: true }, ..bytes };
                out.add(Choice { field, price: self.planes[1][at] });
                continue;
            }
            if at < *certain {
                continue;
            }
            let mut least = as_bytes;
            let busiest = (0..width).map(|k| self.planes[0][place(k)]).max().unwrap_or(0);
            for (big, highest) in [(false, width - 1), (true, 0)] {
                // the highest byte of a number is calmer than others
                if self.planes[0][place(highest)] * 8 >= busiest * 7 {
                    continue;
                }
                let each = |row: usize| read(rows.at(row, at), width, big);
                let shift = 64 - 8 * width as u32;
                let whole = heap::gather((0..rows.count).map(|row| (each(row) << shift) as i64 >> shift));
                let (way, about) = best_way(&whole, rows.together);
                if about < least {
                    let choice = self.price(at, Field { big, kind: Kind::Whole(way), ..bytes });
                    least = least.min(choice.price);
                    out.add(choice);
                }
                if width < 4 {
                    continue;
                }
                let Some(values) = sizes_of(rows, at, width, big) else { continue };
                let Some(unit) = unit_of(&values, noise(width), 8 * width as u32) else { continue };
                let counts = heap::gather((0..rows.count).map(|row| {
                    let n = (value_of(each(row), width) / unit).clamp(0.0, 1e15).round_ties_even() as i64;
                    if each(row) >> (8 * width - 1) != 0 { -n } else { n }
                }));
                let (way, about) = best_way(&counts, rows.together);
                if about < least {
                    let kind = Kind::Float(exactly(unit, values, width), way);
                    let choice = self.price(at, Field { big, kind, ..bytes });
                    least = least.min(choice.price);
                    out.add(choice);
                    // where a unit saves half and more, there certainly are such numbers
                    if choice.price * 2 < as_bytes {
                        *certain = at + width;
                    }
                }
            }
        }
        out
    }
}
/// The cheapest way through a record, wherever it begins: price, first place, fields.
fn cheapest(choices: &[Vec<Choice>]) -> Option<(u64, usize, Vec<Field>)> {
    let record = choices.len();
    let mut best: Option<(u64, usize, Vec<Field>)> = None;
    for begin in 0..record {
        let mut costs: Vec<(u64, Option<Field>)> = heap::filled((u64::MAX, None), record + 1);
        costs[0].0 = 0;
        for at in 0..record {
            let here = costs[at].0;
            if here == u64::MAX {
                continue;
            }
            for c in &choices[(begin + at) % record] {
                let end = at + usize::from(c.field.width);
                // the first byte of a record knows nothing in front of it
                let is_first = at == 0 && c.field.kind == Kind::Bytes { beside: true };
                if end <= record && !is_first && here + c.price < costs[end].0 {
                    costs[end] = (here + c.price, Some(c.field));
                }
            }
        }
        let total = costs[record].0;
        if best.as_ref().is_none_or(|b| total < b.0) {
            let (mut fields, mut at) = (Vec::new(), record);
            while at != 0 {
                let field = costs[at].1?;
                fields.add(field);
                at -= usize::from(field.width);
            }
            fields.reverse();
            best = Some((total, begin, fields));
        }
    }
    best
}

/// What a table consists of, and what is left of each of its bytes, in thousandths. None if it does not look like one. `sample`: a part of it, from anywhere.
/// `copy(from, to)` gets some of its `size` bytes.
///
/// # Safety
/// `sample` can be read SLACK bytes past its end.
pub unsafe fn find(
    sample: &[u8], size: usize, copy: &dyn Fn(usize, &mut [u8]), ws: &mut Workspace,
) -> Option<(Layout, u32)> {
    let records = records_in(sample);
    if records.is_empty() {
        return None;
    }
    // In what was measured, bytes tell more about those above and beside them than about others far away. In programs and the like it is the other way around, and nobody has to
    // look any closer.
    let n = sample.len().min(32 << 10);
    let some = &sample[(sample.len() - n) / 2..];
    let mut coded = Buffer::<u8>::with_size(quick::bound(n) + SLACK);
    let coded = match quick::encode(some.as_ptr(), n, coded.mut_ptr(), &mut quick::Workspace::default()) {
        0 => n,
        x => x,
    };
    let most = coded as u64 * 1250 / n as u64;
    let mut hopeless = None;
    for record in records {
        // Several records at a time are no better than one. Only very short ones may be a part of something else.
        if hopeless.is_some_and(|x| x >= 8 && record % x == 0) {
            continue;
        }
        match with_record(record, size, copy, most, ws) {
            Answer::Table(layout, left) => return Some((layout, left)),
            Answer::No => {}
            Answer::Hopeless => hopeless = Some(record),
        }
    }
    None
}
enum Answer {
    /// What it consists of, and what is left of it in thousandths.
    Table(Layout, u32),
    No,
    /// Its bytes alone say so.
    Hopeless,
}
/// `most`: thousandths that may be left of bytes that are looked at one by one.
unsafe fn with_record(
    record: usize, size: usize, copy: &dyn Fn(usize, &mut [u8]), most: u64, ws: &mut Workspace,
) -> Answer {
    // Fields may begin anywhere in a record, and end in the next one. So there is one more in front, and one behind.
    let all = (size / record).saturating_sub(2);
    if all < LEAST_ROWS {
        return Answer::No;
    }
    let count = all.min((ROWS * 64 / record).clamp(LEAST_ROWS, ROWS)) / PLACES * PLACES;
    let together = count / PLACES;
    let mut some = Buffer::<u8>::with_size((count + 2) * record + SLACK);
    copy(0, &mut some[..record]);
    for (i, to) in some[record..(count + 1) * record].chunks_exact_mut(together * record).enumerate() {
        copy((1 + (all - together) * i / (PLACES - 1)) * record, to);
    }
    copy((all + 1) * record, &mut some[(count + 1) * record..(count + 2) * record]);
    some[(count + 2) * record..].fill(0);
    let rows = Rows { first: some.mut_ptr().add(record), record, count, together };
    let mut some = Extract { rows, room: &mut ws.models, planes: Default::default() };
    let whole = 64 * 8 * (count * record) as u64;
    // those beside them seldom save half of it
    if !some.look_at_bytes(most * whole * 2 / 1000) || !some.look_beside(most * whole / 1000) {
        return Answer::Hopeless;
    }
    let mut certain = 0;
    let choices: Vec<Vec<Choice>> = heap::gather((0..record).map(|at| some.choices(at, &mut certain)));
    let Some((price, skip, fields)) = cheapest(&choices) else { return Answer::No };
    let left = price * 1000 / whole;
    // bytes alone are what others are good at
    let has_numbers = fields.iter().any(|f| matches!(f.kind, Kind::Whole(_) | Kind::Float(..)));
    if has_numbers && left < 900 { Answer::Table(Layout { skip, fields }, left as u32) } else { Answer::No }
}
