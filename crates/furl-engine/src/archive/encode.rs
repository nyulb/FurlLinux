//! How a group is packed: what repeats itself is taken out first, then one of the two ways takes over.
use core::ops::Range;
use std::sync::Mutex;

use super::classify::Survey;
use super::direct::encode_directly;
use super::group::{BlockSink, FilePart, Job, PATIENCE, RawGroup, Repeats};
use super::index::{Group, LiveMap, Repeat, pieces_fit};
use super::photos;
use super::pieces::{Border, Pieces, Sequence, Slot, choose_words, least_count};
use super::repeats::{Reach, RepeatFinder, Ways};
use super::sounds;
use super::tar;
use super::thorough::{encode_thoroughly, store_all};
use crate::Level;
use crate::base::aside::Aside;
use crate::base::heap::{self, Roomy};
use crate::base::{Res, trace};
use crate::codec::text::words::Dictionary;

/// Files of this size and more have pieces of their own.
const BIG: u64 = 256 << 10;

/// `survey` must have looked at everything, and so must `repeats` unless there is none, which leaves repeats in. `far`: what
/// earlier groups have already, sorted by target. The result lacks the positions in the stream and in the archive file.
#[expect(clippy::too_many_arguments)]
pub fn encode_group(
    mut from: RawGroup, files: &[FilePart], survey: &Survey, repeats: Option<&RepeatFinder>, far: &[Repeat],
    level: Level, job: Job, sink: BlockSink,
) -> Res<Group> {
    let (raw, owner, view) = (from.bytes, from.owner.take().unwrap(), from.view.take());
    let remakes = core::mem::take(&mut from.remakes);
    let from = &from;
    let size = raw.len() as u64;
    let text = survey.text();
    // a little of it is ready later than the rest
    let order = if !from.thorough && text < size / 4 { Slot::TEXT_LAST } else { Slot::ALL };
    let sequence = Sequence::new(sink, job.pool, order);
    // Nobody else copies to or from there. What lies between files and belongs to none of them becomes a hole, whatever stands there in memory:
    // that may be all of a file that an earlier version has already.
    let mut closed: Vec<Repeat> = heap::list(far.len() + from.holes.len());
    closed.extend_from_slice(far);
    closed.extend_from_slice(from.holes);
    let mut at = 0;
    for f in files.iter().copied().chain([FilePart { offset: size, ..Default::default() }]) {
        if f.offset > at {
            closed.add(Repeat { to: at, from: at as i64, size: f.offset - at });
        }
        at = at.max(f.offset + f.size);
    }
    closed.sort_unstable_by_key(|r| r.to);
    let closed = &closed[..];
    let (mut copies, live, late) = std::thread::scope(|scope| -> Res<(Vec<Repeat>, LiveMap, Vec<Repeat>)> {
        // Nothing depends on both, so they share the time. Whoever counts keeps the data: after an error elsewhere nobody
        // else might need them any more.
        let kept = owner.clone();
        let words = Aside::new(scope, move || {
            let _kept = kept;
            if !from.words.is_empty() {
                let _span = trace::span("dictionary");
                return Dictionary::build(from.words, survey.every(), least_count(text), job.pool);
            }
            if level == Level::Store {
                return Ok(Dictionary::default());
            }
            unsafe { choose_words(raw, survey, closed, &job) }
        })?;
        let one_stream =
            from.thorough || (level == Level::Balanced && from.alone && PATIENCE.has_little_text(text, size));
        let ways = Ways {
            text: if one_stream { Reach::ONE_STREAM } else { Reach::SMALL_BLOCKS },
            other: if from.thorough { Reach::EVERYTHING } else { Reach::ALONE },
            apart: from.thorough && level >= Level::Maximum,
        };
        // Only the highest levels have time for photos.
        let mut photos = if level >= Level::Maximum { photos::find(raw, files, &job)? } else { Vec::new() };
        let mut found = match repeats {
            Some(x) => unsafe { x.find(raw, files, survey, ways, closed, job.pool) }?,
            None => Repeats::default(),
        };
        if !photos.is_empty() {
            photos::leave_to_copies(raw, &mut photos, &mut found, files);
            photos::keep_whole(&mut found.taken, &photos);
        }
        if !closed.is_empty() {
            found.taken.add_all(closed);
            found.taken.sort_unstable_by_key(|r| r.to);
        }
        job.done(found.taken.iter().map(|r| r.size).sum());

        let copies = found.taken;
        let live = LiveMap::new(&copies, size);
        // some are copies of others, and what earlier groups have can end anywhere
        photos.retain(|x| live.in_one_piece(live.live_at(x.at), x.size) == Some(x.at));
        // files in others as well: their neighbours are hardly ever like them
        let mut members: Vec<Range<u64>> = Vec::new();
        if level != Level::Store {
            for f in files.iter().filter(|f| f.size >= 2 * BIG) {
                let own = tar::large_members(unsafe { raw.part(f.offset as usize, f.size as usize) }, sounds::LEAST);
                members.add_each(own.into_iter().map(|m| f.offset + m.start as u64..f.offset + m.end as u64));
            }
        }
        let whole = files.iter().map(|f| f.offset..f.offset + f.size).chain(members.iter().cloned());
        let ends = whole.filter(|x| x.end - x.start >= BIG).flat_map(|x| {
            let size = x.end - x.start;
            [(x.start, true), (x.end, false)].map(|(at, begins)| Border { at, begins, size })
        });
        let mut borders: Vec<Border> = heap::gather(ends);
        borders.sort_unstable();
        let mut sounds = match level {
            Level::Store => Vec::new(),
            _ => sounds::find(raw, files, &members, &live, from.thorough, &job)?,
        };
        let pictures = if level == Level::Store { Vec::new() } else { sounds::dots(&remakes, &live) };
        sounds::leave_to_pictures(&mut sounds, &pictures);
        sounds::end_at_photos(&mut sounds, &photos, &live);
        let (left, between) = (&found.left[..], &found.between[..]);
        let (photos, borders) = (&photos[..], &borders[..]);
        let (sounds, pictures) = (&sounds[..], &pictures[..]);
        let late = Mutex::default();
        let pieces = Pieces {
            raw,
            files,
            live,
            job,
            sequence: &sequence,
            left,
            between,
            late,
            photos,
            sounds,
            pictures,
            borders,
        };
        if level == Level::Store {
            store_all(&pieces, from.scratch, owner)?;
        } else if from.thorough {
            encode_thoroughly(&pieces, from.scratch, survey, level, from.much, &words.get()?, owner)?;
        } else {
            encode_directly(&pieces, from, owner, view, survey, level, words)?;
        }
        Ok((copies, pieces.live, pieces.late.into_inner().unwrap_or_else(|e| e.into_inner())))
    })?;
    let (mut blocks, packed) = sequence.into_blocks();
    if !late.is_empty() {
        // these are no live bytes any more, so everything behind them moves up
        copies.add_all(&late);
        copies.sort_unstable_by_key(|r| r.to);
        let now = LiveMap::new(&copies, size);
        for p in blocks.iter_mut().flat_map(|b| &mut b.pieces) {
            p.offset = now.live_at(live.raw_at(p.offset));
        }
    }
    let (raw_size, opened) = (size - from.opened, from.opened);
    let g = Group { raw_size, opened, size: packed, blocks, repeats: copies, remakes, ..Default::default() };
    // nobody could open the archive otherwise
    assert!(pieces_fit(&g), "something is missing in a group, or is in there twice");
    Ok(g)
}
