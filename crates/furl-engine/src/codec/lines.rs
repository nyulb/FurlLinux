//! Lines of PNG pictures. Each begins with a byte that tells which of five filters it went through: what is left of every byte when a guess
//! from its neighbours has been taken away. That helps DEFLATE, but models for pictures do better with the dots themselves.
//!
//! `undo()` puts the filters of all lines first and the dots behind them; `redo()` makes any of the lines again.
use core::ops::Range;

use super::samples::{MAX_ROW, MIN_ROW, Shape};

/// How the lines of a picture lie in the content of a stream.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Lines {
    pub count: usize,
    /// Bytes of a line without the filter.
    pub size: usize,
    /// From a byte to the same one of the next dot; 1 if a dot takes less than a byte.
    pub step: usize,
}
/// The largest dots have four values of 16 bits.
pub const MOST_STEP: usize = 8;
impl Lines {
    /// With filters.
    pub const fn whole(&self) -> usize {
        self.count * (self.size + 1)
    }
    /// Where a line lies when it has been undone, without its filter.
    const fn dots(&self, line: usize) -> Range<usize> {
        let at = self.count + line * self.size;
        at..at + self.size
    }
    /// What the dots are for a codec of samples. Lines that are too short or too long count as one.
    pub fn shape(&self) -> Shape {
        // more than four bytes are values of 16 bits
        let width = if self.step > 4 { 2 } else { 1 };
        let row = Some((self.size / self.step) as u32).filter(|row| (MIN_ROW..=MAX_ROW).contains(row));
        let row = row.filter(|_| self.size.is_multiple_of(self.step)).unwrap_or(0);
        Shape { width, big: width == 2, channels: (self.step as u8) / width, row, ..Default::default() }
    }
    /// The lines that have these bytes of the content.
    pub fn with(&self, content: Range<usize>) -> Range<usize> {
        content.start / (self.size + 1)..content.end.div_ceil(self.size + 1)
    }
    /// What `redo()` reads for some lines: their filters, and their dots with those of the line above.
    pub fn needed(&self, lines: &Range<usize>) -> [Range<usize>; 2] {
        let (first, last) = (self.dots(lines.start.saturating_sub(1)), self.dots(lines.end));
        [lines.clone(), if lines.is_empty() { 0..0 } else { first.start..last.start }]
    }
}

/// The neighbour that is closest to left + above - the one between them.
#[inline(always)]
fn closest(a: u8, b: u8, c: u8) -> u8 {
    let (x, y, z) = (i16::from(a), i16::from(b), i16::from(c));
    let (to_a, to_b, to_c) = ((y - z).abs(), (x - z).abs(), (x + y - 2 * z).abs());
    let or_c = if to_b <= to_c { b } else { c };
    if to_a <= to_b && to_a <= to_c { a } else { or_c }
}
#[inline(always)]
const fn middle(a: u8, b: u8) -> u8 {
    ((a as u16 + b as u16) >> 1) as u8
}

/// `content`: all lines as they are in the stream. False if there is a filter that nobody knows.
pub fn undo(content: &[u8], l: &Lines, to: &mut [u8]) -> bool {
    assert!(l.size != 0 && (1..=MOST_STEP).contains(&l.step) && content.len() == l.whole() && to.len() == l.whole());
    let (filters, dots) = to.split_at_mut(l.count);
    let mut above: &mut [u8] = &mut [];
    for ((line, own), to) in content.chunks_exact(l.size + 1).zip(dots.chunks_exact_mut(l.size)).zip(filters) {
        let (filter, from) = (line[0], &line[1..]);
        *to = filter;
        // the first line has nothing above it, and that counts as zeros
        let up = |i: usize| above.get(i).copied().unwrap_or(0);
        let first = l.step.min(l.size);
        match filter {
            0 => own.copy_from_slice(from),
            1 => {
                own[..first].copy_from_slice(&from[..first]);
                (first..l.size).for_each(|i| own[i] = from[i].wrapping_add(own[i - l.step]));
            }
            2 if above.is_empty() => own.copy_from_slice(from),
            2 => (own.iter_mut().zip(from)).zip(&*above).for_each(|((to, x), up)| *to = x.wrapping_add(*up)),
            3 => {
                (0..first).for_each(|i| own[i] = from[i].wrapping_add(up(i) / 2));
                (first..l.size).for_each(|i| own[i] = from[i].wrapping_add(middle(own[i - l.step], up(i))));
            }
            4 => {
                (0..first).for_each(|i| own[i] = from[i].wrapping_add(up(i)));
                for i in first..l.size {
                    own[i] = from[i].wrapping_add(closest(own[i - l.step], up(i), up(i - l.step)));
                }
            }
            _ => return false,
        }
        above = own;
    }
    true
}

/// Makes some lines of the content again, with their filters. `undone`: all of it as `undo()` has left it. False if there is a filter that
/// nobody knows.
pub fn redo(undone: &[u8], l: &Lines, lines: Range<usize>, to: &mut [u8]) -> bool {
    assert!(l.size != 0 && (1..=MOST_STEP).contains(&l.step) && undone.len() == l.whole());
    assert!(lines.end <= l.count && to.len() == lines.len() * (l.size + 1));
    for (line, to) in lines.zip(to.chunks_exact_mut(l.size + 1)) {
        let filter = undone[line];
        let own = &undone[l.dots(line)];
        let above = if line == 0 { &[][..] } else { &undone[l.dots(line - 1)] };
        let (first, to) = to.split_first_mut().unwrap();
        *first = filter;
        // the first dot has nothing to its left
        let n = l.step.min(l.size);
        let (head, rest) = to.split_at_mut(n);
        let (left, own_rest) = (&own[..l.size - n], &own[n..]);
        let without = |to: &mut [u8], own: &[u8], guess: &[u8]| {
            to.iter_mut().zip(own).zip(guess).for_each(|((to, x), g)| *to = x.wrapping_sub(*g));
        };
        match filter {
            0 => {
                head.copy_from_slice(&own[..n]);
                rest.copy_from_slice(own_rest);
            }
            1 => {
                head.copy_from_slice(&own[..n]);
                without(rest, own_rest, left);
            }
            // as if there were zeros above the first line
            2 if above.is_empty() => {
                head.copy_from_slice(&own[..n]);
                rest.copy_from_slice(own_rest);
            }
            2 => {
                without(head, &own[..n], &above[..n]);
                without(rest, own_rest, &above[n..]);
            }
            3 if above.is_empty() => {
                head.copy_from_slice(&own[..n]);
                (rest.iter_mut().zip(own_rest)).zip(left).for_each(|((to, x), a)| *to = x.wrapping_sub(a / 2));
            }
            3 => {
                (head.iter_mut().zip(own)).zip(above).for_each(|((to, x), b)| *to = x.wrapping_sub(b / 2));
                let both = left.iter().zip(&above[n..]);
                (rest.iter_mut().zip(own_rest))
                    .zip(both)
                    .for_each(|((to, x), (a, b))| *to = x.wrapping_sub(middle(*a, *b)));
            }
            // the closest to the left one is the left one then
            4 if above.is_empty() => {
                head.copy_from_slice(&own[..n]);
                without(rest, own_rest, left);
            }
            4 => {
                without(head, &own[..n], &above[..n]);
                let up = above[n..].iter().zip(&above[..l.size - n]);
                (rest.iter_mut().zip(own_rest))
                    .zip(left.iter().zip(up))
                    .for_each(|((to, x), (a, (b, c)))| *to = x.wrapping_sub(closest(*a, *b, *c)));
            }
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All filters, sizes of dots and lines, with contents that make bytes wrap around.
    #[test]
    fn lines_come_back() {
        let mut x = 1u32;
        let mut next = || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 24) as u8
        };
        for step in 1..=MOST_STEP {
            for size in [1, 2, 3, step, step + 1, 31, 32, 100, 257] {
                for count in [1, 2, 9] {
                    let l = Lines { count, size, step };
                    let mut content: Vec<u8> = (0..l.whole()).map(|_| next()).collect();
                    (0..count).for_each(|i| content[i * (size + 1)] = next() % 5);
                    let mut undone = vec![0; l.whole()];
                    assert!(undo(&content, &l, &mut undone));
                    let mut again = vec![0; l.whole()];
                    assert!(redo(&undone, &l, 0..count, &mut again));
                    assert!(again == content, "{l:?}");
                    for first in 0..count {
                        let some = &mut again[..(count - first) * (size + 1)];
                        assert!(redo(&undone, &l, first..count, some) && some == &content[first * (size + 1)..]);
                    }
                    content[(count - 1) * (size + 1)] = 5;
                    assert!(!undo(&content, &l, &mut undone));
                    undone[count - 1] = 77;
                    assert!(!redo(&undone, &l, 0..count, &mut again));
                }
            }
        }
    }
    /// What the standard says about each filter, for one dot.
    #[test]
    fn filters_of_the_standard() {
        let l = Lines { count: 2, size: 2, step: 1 };
        for (filter, left) in [(0, 200), (1, 200 - 100), (2, 200 - 70), (3, 200 - (100 + 70) / 2), (4, 200 - 100)] {
            // above: 50 70, own: 100 200. For the last filter 100 + 70 - 50 = 120 is closest to 100.
            let undone = [0, filter, 50, 70, 100, 200];
            let mut line = [0; 3];
            assert!(redo(&undone, &l, 1..2, &mut line));
            assert_eq!((line[0], line[2]), (filter, left));
        }
    }
}
