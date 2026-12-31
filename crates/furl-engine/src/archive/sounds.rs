//! Sounds in the files of a group. What the head of a WAV or AIFF file says about its samples is better than any guess, and where they begin
//! and end nobody could guess at all.
use core::ops::Range;

use super::group::{FilePart, Job, RawBytes};
use super::index::{LiveMap, Remake};
use super::photos::{Photo, candidates};
use crate::base::heap::{self, Roomy};
use crate::base::pool::Priority;
use crate::base::{Res, trace};
use crate::codec::samples::{MAX_CHANNELS, Shape};

/// Samples that lie in one piece in the group, in live bytes: sounds, or the dots of pictures.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub offset: u64,
    pub size: u64,
    shape: Shape,
}
impl Known {
    pub fn end(&self) -> u64 {
        self.offset + self.size
    }
    /// How the samples lie from a place within it on.
    pub fn shape_at(&self, offset: u64) -> Shape {
        self.shape.moved((offset - self.offset) as usize)
    }
}

/// Shorter ones are not worth a block of their own.
pub const LEAST: usize = 32 << 10;

/// Reads a WAV or AIFF header: the sample format, where the samples are, and whether the file has as many as the header says. `b` starts with the header and ends
/// with the file.
fn of(b: &[u8]) -> Option<(Shape, Range<usize>, bool)> {
    let kind = b.get(8..12)?;
    let big = b[0] == b'F';
    let is_one = match &b[..4] {
        b"RIFF" | b"RF64" => kind == b"WAVE",
        b"FORM" => kind == b"AIFF" || kind == b"AIFC",
        _ => false,
    };
    if !is_one {
        return None;
    }
    let number = |at: usize, bytes: usize| -> Option<u32> {
        let mut v = 0;
        for (i, x) in b.get(at..at + bytes)?.iter().enumerate() {
            v |= u32::from(*x) << (8 * if big { bytes - 1 - i } else { i });
        }
        Some(v)
    };
    let (mut at, mut shape, mut data) = (12, None, None);
    // samples may come before what tells about them
    for _ in 0..64 {
        if shape.is_some() && data.is_some() {
            break;
        }
        let Some(size) = number(at + 4, 4) else { break };
        let own = at + 8;
        let end = own.saturating_add(size as usize).min(b.len());
        let is_whole = size as usize <= b.len().saturating_sub(own);
        match &b[at..at + 4] {
            b"fmt " => {
                let mut tag = number(own, 2)?;
                if tag == 0xfffe {
                    tag = number(own + 24, 2)?;
                }
                let (channels, frame, bits) = (number(own + 2, 2)?, number(own + 12, 2)?, number(own + 14, 2)?);
                shape = Some(Shape {
                    width: bits.div_ceil(8).min(255) as u8,
                    negative: bits > 8,
                    channels: channels.min(255) as u8,
                    float: tag == 3,
                    ..Default::default()
                });
                if !matches!(tag, 1 | 3) || frame != channels * bits.div_ceil(8) {
                    return None;
                }
            }
            b"COMM" => {
                let (channels, bits) = (number(own, 2)?, number(own + 6, 2)?);
                let coding = if kind == b"AIFC" { b.get(own + 18..own + 22)? } else { b"NONE" };
                shape = Some(Shape {
                    width: bits.div_ceil(8).min(255) as u8,
                    big: coding != b"sowt",
                    negative: true,
                    channels: channels.min(255) as u8,
                    float: matches!(coding, b"fl32" | b"FL32"),
                    ..Default::default()
                });
                if !matches!(coding, b"NONE" | b"twos" | b"sowt" | b"fl32" | b"FL32") {
                    return None;
                }
            }
            b"data" => data = Some((own..end, is_whole)),
            b"SSND" => data = Some((own.checked_add(8 + number(own, 4)? as usize)?.min(end)..end, is_whole)),
            _ => {}
        }
        at = own.saturating_add(size as usize).saturating_add(size as usize & 1);
    }
    let (shape, (data, is_whole)) = (shape?, data?);
    let good = shape.channels >= 1 && usize::from(shape.channels) <= MAX_CHANNELS && shape.valid();
    (good && data.len() >= LEAST).then_some((shape, data, is_whole))
}

/// Adds what is left of some samples when copies have been taken out of them.
fn add(shape: Shape, all: Range<u64>, least: u64, live: &LiveMap, out: &mut Vec<Known>) {
    let mut at = all.start;
    while let Some((offset, from, size)) = live.stretch_from(at).filter(|x| x.1 < all.end) {
        let size = size.min(all.end - from);
        if size >= least {
            out.add(Known { offset, size, shape: shape.moved((from - all.start) as usize) });
        }
        at = from + size;
    }
}
/// Pictures with less share pieces with others.
pub const LEAST_DOTS: u64 = 8 << 10;
/// The dots of all pictures whose lines have been undone, unless they are small.
pub fn dots(remakes: &[Remake], live: &LiveMap) -> Vec<Known> {
    let mut out = Vec::new();
    let mut last = 0;
    for p in remakes.iter().filter_map(|x| x.picture).filter(|p| p.lines.shape().valid()) {
        if core::mem::replace(&mut last, p.at) != p.at {
            add(p.lines.shape(), p.at + p.lines.count as u64..p.end(), LEAST_DOTS, live, &mut out);
        }
    }
    out
}

/// What looks like a sound within a picture is none.
pub fn leave_to_pictures(sounds: &mut Vec<Known>, pictures: &[Known]) {
    sounds.retain(|s| {
        pictures.get(pictures.partition_point(|p| p.end() <= s.offset)).is_none_or(|p| p.offset >= s.end())
    });
}

/// Whoever records without knowing how long it is going to take writes a head that says for ever. Such a sound ends where the first photo begins: that has a lane of its own, and
/// nothing can be in two of them.
pub fn end_at_photos(sounds: &mut Vec<Known>, photos: &[Photo], live: &LiveMap) {
    for s in sounds.iter_mut() {
        let next = photos.partition_point(|x| live.live_at(x.at) + x.size <= s.offset);
        if let Some(x) = photos.get(next) {
            s.size = s.size.min(live.live_at(x.at).saturating_sub(s.offset));
        }
    }
    sounds.retain(|s| s.size >= LEAST as u64);
}

/// All sounds in the files of a group. The bytes of the group stay for as long as this takes. `members`: where the files begin and end that others
/// have inside. `everywhere`: not only at the beginning of all these.
pub fn find(
    raw: RawBytes, files: &[FilePart], members: &[Range<u64>], live: &LiveMap, everywhere: bool, job: &Job,
) -> Res<Vec<Known>> {
    let _span = trace::span("(find sounds)");
    // everybody who calls this holds the owner of the group
    let file = |f: &FilePart| unsafe { raw.part(f.offset as usize, f.size as usize) };
    let mut places: Vec<(usize, usize)> = Vec::new();
    if everywhere {
        const SLICE: usize = 1 << 20;
        let slices = |(i, f): (usize, &FilePart)| {
            let size = f.size as usize;
            (0..if size < LEAST { 0 } else { size }).step_by(SLICE).map(move |at| (i, at..(at + SLICE).min(size)))
        };
        let slices: Vec<(usize, Range<usize>)> = heap::gather(files.iter().enumerate().flat_map(slices));
        let mut found: Vec<Vec<usize>> = heap::gather(slices.iter().map(|_| Vec::new()));
        job.pool.each_of(&mut found, Priority::Urgent, |t, found| {
            job.check()?;
            let _span = trace::span("find sounds");
            let (i, part) = &slices[t];
            candidates(file(&files[*i]), part.clone(), [b"RIFF", b"RF64", b"FORM"], found);
            Ok(())
        })?;
        for ((i, _), found) in slices.iter().zip(found) {
            places.add_each(found.into_iter().map(|at| (*i, at)));
        }
    } else {
        for (i, f) in files.iter().enumerate().filter(|(_, f)| f.size >= LEAST as u64) {
            places.add((i, 0));
            let first = members.partition_point(|m| m.start < f.offset);
            let own = members[first..].iter().take_while(|m| m.end <= f.offset + f.size);
            places.add_each(own.map(|m| (i, (m.start - f.offset) as usize)));
        }
    }
    let mut out: Vec<Known> = Vec::new();
    let mut done = 0;
    for (i, at) in places {
        let Some((shape, data, is_whole)) = of(&file(&files[i])[at..]) else { continue };
        // Programs that record sound contain a header with an unlimited length. Without this check the rest of the program would be packed as sound, at 3x the size.
        let begins = files[i].offset + at as u64;
        if !is_whole && at != 0 && members.binary_search_by_key(&begins, |m| m.start).is_err() {
            continue;
        }
        let raw = files[i].offset + (at + data.start) as u64;
        let end = files[i].offset + (at + data.end) as u64;
        // what a sound has inside is no sound
        if raw < done {
            continue;
        }
        done = end;
        add(shape, raw..end, LEAST as u64, live, &mut out);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::AtomicU64;

    use super::super::index::Repeat;
    use super::super::tar;
    use super::*;
    use crate::base::pool::Pool;

    fn chunk(name: &[u8; 4], own: &[u8], big: bool) -> Vec<u8> {
        let size = own.len() as u32;
        let size = if big { size.to_be_bytes() } else { size.to_le_bytes() };
        let mut out = [&name[..], &size, own].concat();
        out.resize(out.len().next_multiple_of(2), 0);
        out
    }
    fn wav(tag: u16, channels: u16, bits: u16, more: &[u8], data: usize) -> Vec<u8> {
        let frame = channels * bits.div_ceil(8);
        let head = [tag, channels, 0xac44, 0, 0, 0, frame, bits].map(u16::to_le_bytes).concat();
        let own =
            [b"WAVE".to_vec(), chunk(b"fmt ", &[&head, more].concat(), false), chunk(b"data", &vec![7; data], false)];
        chunk(b"RIFF", &own.concat(), false)
    }
    #[test]
    fn what_a_picture_has_inside() {
        let some = |places: &[(u64, u64)]| -> Vec<Known> {
            places.iter().map(|&(offset, size)| Known { offset, size, shape: Shape::default() }).collect()
        };
        let mut sounds = some(&[(0, 100), (100, 50), (150, 50), (250, 50), (380, 30), (500, 9)]);
        leave_to_pictures(&mut sounds, &some(&[(100, 100), (200, 50), (400, 100)]));
        assert_eq!(sounds.iter().map(|x| x.offset).collect::<Vec<_>>(), [0, 250, 500]);
        leave_to_pictures(&mut sounds, &[]);
        assert_eq!(sounds.len(), 3);
    }
    #[test]
    fn heads() {
        let (shape, data, _) = of(&wav(1, 2, 16, b"", 40_000)).unwrap();
        assert_eq!((shape.width, shape.channels, shape.big, shape.negative, data), (2, 2, false, true, 44..40_044));
        let (shape, data, _) = of(&wav(0xfffe, 1, 32, &[22, 0, 32, 0, 0, 0, 0, 0, 3, 0], 40_001)).unwrap();
        assert_eq!((shape.width, shape.float, data), (4, true, 54..40_055));
        let (shape, ..) = of(&wav(1, 1, 8, b"", 40_000)).unwrap();
        assert_eq!((shape.width, shape.negative), (1, false));
        // cut off, short, packed, too many channels, a frame that does not fit
        assert_eq!(of(&wav(1, 2, 24, b"", 40_000)[..35_000]).unwrap().1, 44..35_000);
        for b in [
            wav(1, 2, 16, b"", 16_000),
            wav(2, 2, 4, b"", 40_000),
            wav(1, 9, 16, b"", 40_000),
            wav(3, 1, 64, b"", 40_000),
        ] {
            assert!(of(&b).is_none());
        }
        let whole = wav(1, 2, 16, b"", 40_000);
        for n in 0..60 {
            assert!(of(&whole[..n]).is_none(), "{n}");
        }
        // samples before the head, big numbers first
        let comm = [&[0, 2, 0, 0, 0, 9, 0, 24][..], &[0; 10], b"NONE"].concat();
        let ssnd = [&[0, 0, 0, 4, 0, 0, 0, 0][..], &[1; 35_004]].concat();
        let own = [b"AIFC".to_vec(), chunk(b"SSND", &ssnd, true), chunk(b"COMM", &comm, true)].concat();
        let (shape, data, is_whole) = of(&chunk(b"FORM", &own, true)).unwrap();
        assert!(is_whole);
        assert_eq!((shape.width, shape.channels, shape.big, shape.negative, data), (3, 2, true, true, 32..35_032));
    }

    /// Headers with an unlimited length are fine at the start of a recording, but not in the middle of a program.
    #[test]
    fn unlimited_lengths() {
        let sound = |claimed: u32| {
            let mut all = wav(1, 2, 16, b"", 40_000);
            all[40..44].copy_from_slice(&claimed.to_le_bytes());
            all
        };
        for (claimed, is_endless) in [(u32::MAX, true), (0x7fff_ffff, true), (40_001, true), (40_000, false)] {
            let whole = sound(claimed);
            // a WAV file, one inside a TAR file, and one in the middle of other data
            let files = [whole.clone(), tar::member("a.wav", b'0', &whole), [&[9; 5000][..], &whole].concat()];
            for (i, mut all) in files.into_iter().enumerate() {
                let size = all.len() as u64;
                let members = tar::large_members(&all, LEAST).into_iter();
                let members: Vec<_> = members.map(|m| m.start as u64..m.end as u64).collect();
                all.resize(all.len() + crate::base::SLACK, 0);
                let files = [FilePart { offset: 0, size, file_offset: 0 }];
                let raw = RawBytes::new(all.as_ptr(), size as usize);
                let (pool, stop, done) = (Pool::new(2).unwrap(), Default::default(), AtomicU64::new(0));
                let job = Job { pool: &pool, stop: &stop, bytes_done: &done };
                let found = find(raw, &files, &members, &LiveMap::new(&[], size), true, &job).unwrap();
                assert_eq!(found.len(), usize::from(i != 2 || !is_endless), "{claimed}, {i}: {found:?}");
            }
        }
    }

    #[test]
    fn inside_of_others() {
        let member = |name: &str, own: Vec<u8>| tar::member(name, b'0', &own);
        let stereo = wav(1, 2, 24, b"", 120_000);
        let tar = [
            member("a.wav", stereo.clone()),
            member("b", vec![1; 70_000]),
            member("c.wav", wav(1, 1, 16, b"", 80_000)),
        ];
        let mut all = [tar.concat(), b"RIFF and nothing".to_vec(), wav(1, 1, 8, b"", 50_000)].concat();
        let size = all.len() as u64;
        all.resize(all.len() + crate::base::SLACK, 0);
        let files = [FilePart { offset: 0, size, file_offset: 0 }];
        let members = tar::large_members(&all[..size as usize], LEAST).into_iter();
        let members: Vec<_> = members.map(|m| m.start as u64..m.end as u64).collect();
        let raw = RawBytes::new(all.as_ptr(), size as usize);
        let pool = Pool::new(3).unwrap();
        let (stop, done) = (Default::default(), AtomicU64::new(0));
        let job = Job { pool: &pool, stop: &stop, bytes_done: &done };
        // what has been taken out: a piece of the first sound that is not made of whole samples
        let copies = [Repeat { to: 512 + 44 + 40_001, from: 0, size: 20_000 }];
        for everywhere in [false, true] {
            for (copies, sizes) in [(&[][..], [120_000, 0]), (&copies[..], [40_001, 59_999])] {
                let live = LiveMap::new(copies, size);
                let found = find(raw, &files, &members, &live, everywhere, &job).unwrap();
                let count = 2 + usize::from(sizes[1] != 0) + usize::from(everywhere);
                assert_eq!(found.len(), count, "{found:?}");
                assert_eq!((found[0].offset, found[0].size, found[0].shape.skip), (556, sizes[0], 0));
                assert_eq!(found[0].shape_at(556 + 7).skip, 5);
                if sizes[1] != 0 {
                    // 60,001 bytes further on are 10,000 whole frames and one byte
                    assert_eq!((found[1].offset, found[1].size, found[1].shape.skip), (556 + 40_001, sizes[1], 5));
                }
            }
        }
    }
}
