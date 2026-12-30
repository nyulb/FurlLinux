//! What can still be had from a damaged archive.
//!
//! `decode_items` takes it for granted that all is in order, and ends at the first mistake. If the target keeps a list of what has gone wrong, `decode` looks at the group in which that happened: which of its blocks
//! are not what they were, and what cannot be restored without them. The index tells how that goes on, through copies, copies in later groups, and files that are made again from their contents. The files that it
//! reaches are refused, and all that are still to come begin once more. Stored bytes do not need each other: there the checksums of the files decide which of them are good.
//!
//! An archive that is in order never gets here, and what comes out of a damaged one has gone the same way as always, with all of its checks.
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::container::Container;
use super::contents::{Request, Target};
use super::decode::{Ranges, lost_blocks};
use super::group::Job;
use super::index::{Codec, Group, Item, LiveMap, WORDS, group_at};
use super::read::{Way, decode_on};
use crate::base::Res;
use crate::base::hash::hash_leaf;
use crate::base::heap::{self, Roomy};
use crate::*;

/// How often files are tried apart from others at most, if something is wrong although every block has its checksum. An archive that somebody has made up can do that, and maybe a stored block with wrong bytes that something is to be made of.
const MOST_TRIES: usize = 200;
/// How often that has happened so far. Tests look at it.
pub static TRIES: AtomicUsize = AtomicUsize::new(0);

/// Notes which items are done with, one way or another.
struct Watch<'a> {
    target: &'a dyn Target,
    closed: Vec<AtomicBool>,
    /// Whether the target has heard of any that is not good.
    is_told: AtomicBool,
}
impl Watch<'_> {
    fn is_closed(&self, item: u32) -> bool {
        self.closed[item as usize].load(Ordering::Relaxed)
    }
    fn done(&self, item: u32, good: bool) {
        self.closed[item as usize].store(true, Ordering::Relaxed);
        if !good {
            self.is_told.store(true, Ordering::Relaxed);
        }
    }
}
impl Target for Watch<'_> {
    unsafe fn write(&self, item: u32, offset: u64, data: &[u8]) -> Res {
        self.target.write(item, offset, data)
    }
    fn direct(&self, item: u32, offset: u64) -> Res<Option<*mut u8>> {
        self.target.direct(item, offset)
    }
    fn let_go(&self, item: u32, part: usize) {
        self.target.let_go(item, part);
    }
    fn makes_wait(&self) -> bool {
        self.target.makes_wait()
    }
    fn close(&self, item: u32, good: bool) -> Res {
        self.done(item, good);
        self.target.close(item, good)
    }
    fn refuse(&self, item: u32, why: Error) -> Res {
        self.done(item, false);
        self.target.refuse(item, why)
    }
}

/// What is known of the damage.
struct Damage<'a> {
    c: &'a Container,
    /// As in the index, but for the checksums of stored blocks that are damaged: they are those of what is there. One bad byte in such a block costs the file that has it, and not all that lie beside that one: every file has a
    /// checksum of its own.
    groups: Vec<Group>,
    /// Of every group that has been looked at: what is lost with its own blocks. In the bytes of the group.
    own: Vec<Option<Ranges>>,
    /// Of every group: all that is lost, also because of others.
    all: Vec<Ranges>,
}
impl<'a> Damage<'a> {
    fn new(c: &'a Container) -> Self {
        let groups = heap::gather(c.index.groups.iter().map(Group::copy));
        let count = groups.len();
        Self { c, groups, own: heap::filled(None, count), all: heap::filled(Ranges::default(), count) }
    }
    /// Reads all of a group to find out what is wrong with it. False if that is known.
    fn look_at(&mut self, k: usize, job: Job) -> Res<bool> {
        if self.own[k].is_some() {
            return Ok(false);
        }
        let g = &self.c.index.groups[k];
        let lost = lost_blocks(g, &|b| self.c.read(g, b), job)?;
        let live = LiveMap::new(&g.repeats, g.whole());
        let no_words = g.blocks.iter().zip(&lost).any(|(b, &lost)| lost && b.codec == Codec::Dictionary);
        let mut own = Ranges::default();
        for (i, (b, &lost)) in g.blocks.iter().zip(&lost).enumerate() {
            // encrypted ones are all or nothing
            if lost && b.codec == Codec::Stored {
                match self.c.read(g, i) {
                    Ok(there) => {
                        self.groups[k].blocks[i].check = hash_leaf(&there, 0) as u32;
                        continue;
                    }
                    Err(e) if e.is_damage() => {}
                    // the disk fails: that is no damage
                    Err(e) => return Err(e),
                }
            }
            for p in b.pieces.iter().filter(|p| lost || (no_words && p.transform & WORDS != 0)) {
                live.each(p.offset, p.size.into(), |at, n| own.add(at, n));
            }
        }
        self.own[k] = Some(own);
        Ok(true)
    }
    /// The same for some of those behind it, in case that these are damaged as well: every one that is found later costs another round. What cannot be read there may be something that nobody needs.
    fn look_ahead(&mut self, k: usize, count: usize, job: Job) {
        let mut left = count;
        for next in k + 1..self.own.len() {
            if left == 0 {
                break;
            }
            match self.look_at(next, job) {
                Ok(true) => left -= 1,
                Ok(false) => {}
                Err(_) => break,
            }
        }
    }
    /// How far it reaches, from group number `first` on: they only copy from earlier ones.
    fn follow(&mut self, first: usize) {
        let groups = &self.c.index.groups;
        for (k, g) in groups.iter().enumerate().skip(first) {
            let mut lost = self.own[k].clone().unwrap_or_default();
            for c in g.far_copies() {
                let at = g.source_of(c);
                if let Some(from) = group_at(groups, at) {
                    let begin = at - groups[from].held;
                    self.all[from].each(begin, c.size, |x, n| lost.add(c.to + (x - begin), n));
                }
            }
            if !lost.is_empty() {
                follow_within(g, &mut lost);
            }
            self.all[k] = lost;
        }
    }
    /// Whether a file has a part in what is lost.
    fn reaches(&self, f: &Item) -> bool {
        let (groups, end) = (&self.c.index.groups, f.start + f.size);
        let first = groups.partition_point(|g| g.end() <= f.start);
        let its = groups[first..].iter().zip(&self.all[first..]).take_while(|(g, _)| g.start < end);
        its.into_iter().any(|(g, lost)| {
            let (from, to) = (f.start.max(g.start), end.min(g.end()));
            from < to && lost.touches(from - g.start, to - from)
        })
    }
}
/// Adds what is copied from there within the group, and what is made again from it.
fn follow_within(g: &Group, lost: &mut Ranges) {
    // A copy only takes from what lies before it. The decoder only makes whole ones, also for a file that has nothing but the end of one.
    for c in g.repeats.iter().filter(|c| !c.is_hole() && !c.is_far()) {
        if lost.touches(c.from as u64, c.size) {
            lost.add(c.to, c.size);
        }
    }
    // nobody copies from these
    for x in &g.remakes {
        if lost.touches(x.notes, x.notes_size) || x.needs().into_iter().any(|(at, size)| lost.touches(at, size)) {
            x.places().for_each(|(at, n)| lost.add(at, n));
        }
    }
}

/// Restores some files, and of a damaged archive all that can be had. What cannot is refused, with the reason, and counts as told.
pub fn decode(c: &Container, items: &[Item], chained: bool, request: Request) -> Res {
    let Request { items: wanted, target, job, status, limit } = request;
    let closed = heap::gather(items.iter().map(|_| AtomicBool::new(false)));
    let watch = Watch { target, closed, is_told: AtomicBool::new(false) };
    let at = AtomicUsize::new(0);
    let go = |files: &[u32], damage: Option<&Damage>| {
        let request = Request { items: heap::copy_of(files), target: &watch, job, status, limit };
        decode_on(c, items, chained, request, Way { at: &at, groups: damage.map(|d| &d.groups[..]) })
    };
    let first = match go(&wanted, None) {
        Err(e) if e.is_damage() => e,
        done => return done,
    };
    let size = |i: u32| items[i as usize].size;
    let is_open = |i: &u32| !items[*i as usize].folder && size(*i) != 0 && !watch.is_closed(*i);
    let why = || {
        let detail = "The archive is damaged in a place that this file needs.";
        Error { path: c.file.path().to_path_buf(), ..Error::new(Errc::Corrupt, detail, "") }
    };
    let refuse = |i: u32| {
        status.files_done.fetch_add(1, Ordering::Relaxed);
        watch.refuse(i, why())
    };
    let (mut damage, mut tries) = (Damage::new(c), 0);
    // One bad place is all there is in most cases. With each further one more groups are looked at together, or an archive with thousands of them would take as many rounds.
    let mut ahead = 0;
    // Tried together, and that ended with a mistake in group number `at`. Others wait until it is their turn.
    let (mut files, mut todo): (Vec<u32>, Vec<Vec<u32>>) = (wanted, Vec::new());
    loop {
        files.retain(is_open);
        let k = at.load(Ordering::Relaxed);
        if k == c.index.groups.len() {
            // Every group was good, but these never got complete: a part of them belongs to nobody.
            files.drain(..).try_for_each(refuse)?;
        } else if damage.look_at(k, job)? {
            damage.look_ahead(k, ahead, job);
            damage.follow(k);
            ahead = 2 * ahead + 1;
            todo.add(files);
            let reached = todo.iter().flatten().filter(|i| is_open(i) && damage.reaches(&items[**i as usize]));
            let reached: Vec<u32> = heap::gather(reached.copied());
            reached.into_iter().try_for_each(refuse)?;
        } else if files.len() < 2 || tries == MOST_TRIES {
            files.drain(..).try_for_each(refuse)?;
        } else {
            tries += 1;
            TRIES.fetch_add(1, Ordering::Relaxed);
            let half = files.split_off(files.len() / 2);
            todo.add_each([half, files]);
        }
        files = loop {
            let Some(mut next) = todo.pop() else {
                // Nobody needs what is damaged. But whoever asks about the archive has to hear of it.
                let is_told = watch.is_told.load(Ordering::Relaxed);
                return if is_told || !target.is_a_test() { Ok(()) } else { Err(first) };
            };
            next.retain(is_open);
            if next.is_empty() {
                continue;
            }
            // what has been begun begins once more, from the first byte on
            next.iter().try_for_each(|&i| target.again(i))?;
            let open: u64 = next.iter().chain(todo.iter().flatten().filter(|i| is_open(i))).map(|&i| size(i)).sum();
            let all = status.bytes_total.load(Ordering::Relaxed);
            job.bytes_done.store(all.saturating_sub(open), Ordering::Relaxed);
            match go(&next, Some(&damage)) {
                Err(e) if e.is_damage() => break next,
                done => done?,
            }
        };
    }
}
