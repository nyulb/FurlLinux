//! Places of a file that its disk refuses to read.
//!
//! A disk with bad sectors still has everything else. What it refuses becomes bytes that mean nothing here, and whoever reads an archive finds out by its checksums what
//! that costs, as with any other damage. But a drive that has gone refuses everything, and then it makes no sense to go on.
//!
//! Every refusal can take seconds, as a disk tries again and again. So nobody asks for the same place twice, nor looks closer than is of use to anybody,
//! and if a disk has refused everything for a minute, some megabytes are passed over. Between two bad places there can be other files, so what lies there is read as well, until refusals there have taken a minute in total.
use core::ops::Range;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{File, is_refusal};
use crate::base::heap::Roomy;
use crate::base::pool::lock;
use crate::base::{Fault, Res};
use crate::{Errc, Error, StopToken};

/// Where a stretch is refused, it is read again in such steps, and one that is refused in these. Disks have sectors of 512 bytes or 4 KB.
const STEP: usize = 64 << 10;
const FINE: usize = 4 << 10;
/// In place of what is refused. Zeros would be the end of a TAR archive, or a page that nobody has written.
pub const NOTHING: u8 = 0xff;
/// So much is passed over at first when it has taken too long, and twice as much every time that this did not help.
const LEAP: u64 = 16 << 20;
/// So many refusals in a row, and somebody looks whether the drive is still there.
const MANY: u32 = 8;
/// Of milliseconds without anything that could be read.
static PATIENCE: AtomicU64 = AtomicU64::new(60_000);
/// For tests: a minute is long.
pub fn set_patience(time: Duration) {
    PATIENCE.store(time.as_millis() as u64, Ordering::Relaxed);
}

/// What is known of a file.
#[derive(Default)]
pub struct Refused {
    /// In order, and apart from each other.
    places: Mutex<Vec<Range<u64>>>,
    any: AtomicBool,
    /// Since when it has refused everything, and how much is passed over next.
    now: Mutex<Option<(Instant, u64)>>,
    waits: AtomicBool,
    /// How long it has taken to refuse places between two others, in microseconds.
    between: AtomicU64,
    /// How often it has refused since it has read something.
    in_a_row: AtomicU32,
    /// It does not read anything any more, and what it has said.
    gone: OnceLock<Error>,
    /// The place that it has read last, and one more. 0: none so far.
    good: AtomicU64,
    /// Nothing is made of it: whoever reads hears what the disk says.
    strict: bool,
    /// Whether many threads read the file at the same time, see `File::read()`.
    together: bool,
}
const NOTHING_WAS_CHANGED: &str =
    "The disk can't read part of this archive, so nothing was changed. Copy important files to another disk first.";
/// What whoever wants to change an archive hears instead of what the disk says.
pub fn cannot_be_changed(archive: &Path) -> Error {
    Error::new(Errc::Unsupported, NOTHING_WAS_CHANGED, archive)
}
pub fn nothing_was_changed(why: impl Into<Fault>) -> Fault {
    match why.into() {
        Fault::Error(e) if is_refusal(e.os_code) => cannot_be_changed(&e.path).into(),
        fault => fault,
    }
}
/// Whether an error comes from a place that the disk cannot read, in whatever words.
pub fn is_about_refused(e: &Error) -> bool {
    is_refusal(e.os_code) || e.detail == NOTHING_WAS_CHANGED
}
enum Got {
    Read(usize),
    Refused,
    /// That has gone on for too long.
    Enough(u64),
}
impl Refused {
    /// For Furl's own archives, which many threads read at the same time.
    pub fn together() -> Self {
        Self { together: true, ..Self::default() }
    }
    /// The same for whoever changes one. Then the first refusal is the end.
    pub fn strict() -> Self {
        Self { strict: true, ..Self::together() }
    }
    /// Somebody has asked by himself, and `e` is what the disk has said. If this is strict, that is the end.
    pub fn note(&self, part: Range<u64>, e: Error) -> Res {
        if self.strict {
            return Err(nothing_was_changed(e));
        }
        self.add(part);
        Ok(())
    }
    /// Somebody has read there by himself.
    pub fn has_read(&self, at: u64) {
        self.good.store(at + 1, Ordering::Relaxed);
        self.in_a_row.store(0, Ordering::Relaxed);
    }
    /// Whether the disk has refused anything so far.
    pub fn any(&self) -> bool {
        self.any.load(Ordering::Relaxed)
    }
    fn touches(&self, part: &Range<u64>) -> bool {
        self.first_in(part).is_some()
    }
    /// The first byte of a stretch that has been refused.
    pub fn first_in(&self, part: &Range<u64>) -> Option<u64> {
        if !self.any() {
            return None;
        }
        let all = lock(&self.places);
        let next = all.get(all.partition_point(|x| x.end <= part.start))?;
        (next.start < part.end).then_some(next.start.max(part.start))
    }
    fn add(&self, part: Range<u64>) {
        let mut all = lock(&self.places);
        let first = all.partition_point(|x| x.end < part.start);
        let last = all.partition_point(|x| x.start <= part.end);
        let mut whole = part;
        for x in &all[first..last] {
            whole = whole.start.min(x.start)..whole.end.max(x.end);
        }
        all.make_room(1);
        all.splice(first..last, [whole]);
        self.any.store(true, Ordering::Relaxed);
    }

    /// Reads like `File::read()`, but what the disk refuses becomes `NOTHING`. An error if it has gone, or if that is something else. `whole`: a part of it is of no use to anybody, so nobody looks for one.
    pub fn read(&self, file: &File, at: u64, to: &mut [u8], whole: bool, stop: &StopToken) -> Res<usize> {
        if self.strict {
            return file.read(at, to, self.together).map_err(nothing_was_changed);
        }
        let mut leap = None;
        if !self.touches(&(at..at + to.len() as u64)) {
            match self.ask(file, at, to, false, stop)? {
                Got::Read(n) => return Ok(n),
                Got::Enough(n) => leap = Some(n),
                Got::Refused => {}
            }
        }
        // Whoever asks for more than there is has to hear where the file ends, also if something in front of that is refused.
        let there = file.size().map_or(to.len() as u64, |size| size.saturating_sub(at).min(to.len() as u64));
        let to = &mut to[..there as usize];
        if whole || leap.is_some() {
            self.add(at..at + there.max(leap.unwrap_or(0)));
            to.fill(NOTHING);
            return Ok(to.len());
        }
        self.pick(file, at, to, STEP, false, stop)
    }
    /// Reads from the front and then from the back, up to the first step that is refused, and then what lies between these. `between`: this is such a place itself.
    fn pick(&self, file: &File, at: u64, to: &mut [u8], step: usize, between: bool, stop: &StopToken) -> Res<usize> {
        let end = at + to.len() as u64;
        // they begin at multiples, as sectors do
        let borders = |x: u64| (x / step as u64 * step as u64).max(at)..((x / step as u64 + 1) * step as u64).min(end);
        let one = |part: &Range<u64>, to: &mut [u8], between: bool| -> Res<Option<usize>> {
            let to = &mut to[(part.start - at) as usize..(part.end - at) as usize];
            if !self.touches(part) {
                match self.ask(file, part.start, to, between, stop)? {
                    Got::Read(n) => return Ok(Some(n)),
                    Got::Enough(leap) => self.add(part.start..part.end.max(part.start + leap)),
                    Got::Refused => {}
                }
            }
            if step == FINE {
                // also what lies beside a place that is known already: whoever asks later has to hear of everything that nobody has read
                self.add(part.clone());
                to.fill(NOTHING);
            } else {
                let n = self.pick(file, part.start, to, FINE, between, stop)?;
                if n < to.len() {
                    return Ok(Some(n)); // the file ends in there
                }
            }
            Ok(None)
        };
        let mut front = at;
        while front < end {
            let part = borders(front);
            let n = (part.end - part.start) as usize;
            front = part.end;
            match one(&part, to, between)? {
                // the file ends here
                Some(got) if got < n => return Ok((part.start - at) as usize + got),
                Some(_) => {}
                None => break,
            }
        }
        // where the file ends, if somebody has made it shorter meanwhile
        let mut there = to.len();
        let mut end_at = |part: &Range<u64>, got: Option<usize>| {
            if let Some(got) = got.filter(|got| (*got as u64) < part.end - part.start) {
                there = there.min((part.start - at) as usize + got);
            }
            got.is_some()
        };
        let mut back = end;
        while back > front {
            let part = borders(back - 1);
            back = part.start.max(front);
            let part = back..part.end;
            if !end_at(&part, one(&part, to, between)?) {
                break;
            }
        }
        while front < back && self.between.load(Ordering::Relaxed) < 1000 * PATIENCE.load(Ordering::Relaxed) {
            let part = front..borders(front).end.min(back);
            front = part.end;
            end_at(&part, one(&part, to, true)?);
        }
        if front < back {
            self.add(front..back);
            to[(front - at) as usize..(back - at) as usize].fill(NOTHING);
        }
        Ok(there)
    }

    /// One request. `between`: see `pick`.
    fn ask(&self, file: &File, at: u64, to: &mut [u8], between: bool, stop: &StopToken) -> Res<Got> {
        if stop.stopped() {
            return Err(Fault::Cancelled);
        }
        if let Some(e) = self.gone.get() {
            return Err(e.clone().into());
        }
        let began = Instant::now();
        match file.read(at, to, self.together) {
            Ok(n) => {
                self.has_read(at);
                if self.waits.swap(false, Ordering::Relaxed) {
                    *lock(&self.now) = None;
                }
                Ok(Got::Read(n))
            }
            Err(e)
                if is_refusal(e.os_code)
                    && self.in_a_row.fetch_add(1, Ordering::Relaxed) % MANY == MANY - 1
                    && !self.answers(file, at..at + to.len() as u64) =>
            {
                // It has gone, and refuses everything at once. In a minute all of the archive would pass for damaged.
                Err(self.gone.get_or_init(|| e).clone().into())
            }
            Err(e) if is_refusal(e.os_code) && between => {
                // The ends of such a place are known, so nothing is passed over. Nor does the time that it takes say anything about what lies behind it.
                let took = began.elapsed();
                self.between.fetch_add(took.as_micros() as u64, Ordering::Relaxed);
                if let Some((since, _)) = &mut *lock(&self.now) {
                    *since += took;
                }
                Ok(Got::Refused)
            }
            Err(e) if is_refusal(e.os_code) => self.refusal(file, at..at + to.len() as u64, e),
            Err(e) => Err(e.into()),
        }
    }
    fn refusal(&self, file: &File, part: Range<u64>, e: Error) -> Res<Got> {
        let patience = Duration::from_millis(PATIENCE.load(Ordering::Relaxed));
        let mut now = lock(&self.now);
        let (is_first, leap) = match &mut *now {
            None => {
                *now = Some((Instant::now(), LEAP));
                self.waits.store(true, Ordering::Relaxed);
                (true, 0)
            }
            Some((since, leap)) if since.elapsed() >= patience => {
                let this = *leap;
                (*since, *leap) = (Instant::now(), 2 * this);
                (false, this)
            }
            Some(_) => return Ok(Got::Refused),
        };
        drop(now);
        // Is that a bad place, or has the drive gone? Whoever can read another place knows. Others have gone on meanwhile, and take it for damage, so the next one who asks has to hear it as well.
        if !self.answers(file, part) {
            return Err(self.gone.get_or_init(|| e).clone().into());
        }
        Ok(if is_first { Got::Refused } else { Got::Enough(leap) })
    }
    /// Whether the disk reads another place of the file, and not only what is in the memory of the PC. First of all where it could do so before: there may be hardly any other place left.
    fn answers(&self, file: &File, part: Range<u64>) -> bool {
        let good = self.good.load(Ordering::Relaxed).checked_sub(1).map(|at| at / FINE as u64 * FINE as u64);
        if good.is_some_and(|at| file.answers_at(at)) {
            return true;
        }
        let size = file.size().unwrap_or(0);
        let places = [0, 4, 8, 2, 6, 1, 3, 5, 7].map(|eighth| (size / 8 * eighth).min(size.saturating_sub(1)));
        let places = places.map(|at| at / FINE as u64 * FINE as u64);
        let known = |at: &u64| self.touches(&(*at..*at + FINE as u64));
        // What has been refused just now can be nearly all of the file, and a single place in it is bad. So that comes last, but it does come.
        let is_apart = |at: &u64| at + FINE as u64 <= part.start || *at >= part.end;
        let (apart, within): (Vec<u64>, Vec<u64>) = places.into_iter().filter(|at| !known(at)).partition(is_apart);
        apart.into_iter().chain(within).any(|at| file.answers_at(at))
    }
}

// ---- for tests

/// A disk that does not read everything.
#[derive(Clone, Default, Debug)]
pub struct BadDisk {
    /// The one that has this file.
    pub file: PathBuf,
    pub places: Vec<Range<u64>>,
    /// What it says, as the system counts that.
    pub code: u32,
    /// How long each refusal takes.
    pub takes: Duration,
    /// After so many of them it is gone.
    pub lasts: Option<usize>,
    /// From one request to another one, whatever they are for, it is away, and there again afterwards.
    pub away: Range<usize>,
    /// How many there have been.
    pub asked: usize,
    /// After so many refusals somebody cancels this.
    pub cancels: Option<(usize, StopToken)>,
    /// What it has refused so far.
    pub refused: Vec<Range<u64>>,
}
static BAD_DISKS: Mutex<Vec<BadDisk>> = Mutex::new(Vec::new());
static HAS_BAD_DISKS: AtomicBool = AtomicBool::new(false);
/// From now on this file lies on such a disk.
pub fn pretend_bad(disk: BadDisk) {
    let mut all = lock(&BAD_DISKS);
    all.retain(|x| x.file != disk.file);
    all.push(disk);
    HAS_BAD_DISKS.store(true, Ordering::Relaxed);
}
/// The disk is good again. Returns what it was.
pub fn repair(file: &Path) -> Option<BadDisk> {
    let mut all = lock(&BAD_DISKS);
    let i = all.iter().position(|x| x.file == file)?;
    Some(all.swap_remove(i))
}
/// What a pretended disk says to somebody who wants to read there. Nothing if it can.
pub(super) fn refuses(file: &Path, at: u64, n: usize) -> Option<u32> {
    if !HAS_BAD_DISKS.load(Ordering::Relaxed) {
        return None;
    }
    let part = at..at + n as u64;
    let mut all = lock(&BAD_DISKS);
    let disk = all.iter_mut().find(|x| x.file == file)?;
    let is_gone = disk.lasts.is_some_and(|n| disk.refused.len() >= n) || disk.away.contains(&disk.asked);
    disk.asked += 1;
    if !is_gone && !disk.places.iter().any(|x| x.start < part.end && part.start < x.end) {
        return None;
    }
    disk.refused.push(part);
    if let Some((after, stop)) = &disk.cancels
        && disk.refused.len() >= *after
    {
        stop.stop();
    }
    let (code, takes) = (disk.code, disk.takes);
    drop(all);
    std::thread::sleep(takes);
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever has been filled up is known afterwards, also if somebody has begun in the middle of a sector before.
    #[test]
    fn all_that_was_not_read_is_known() {
        let path = std::env::temp_dir().join(format!("furl-refused-{}", std::process::id()));
        std::fs::write(&path, vec![1; 100_000]).unwrap();
        let (code, sector) = (if cfg!(windows) { 23 } else { 5 }, 28_672..32_768);
        pretend_bad(BadDisk { file: path.clone(), places: Vec::from([sector.clone()]), code, ..Default::default() });
        let (file, r, stop) = (File::open(&path).unwrap(), Refused::default(), StopToken::new());
        for from in [31_546, 0, 30_000, 28_000, 99_000] {
            let mut all = vec![0; 100_000 - from];
            assert_eq!(r.read(&file, from as u64, &mut all, false, &stop).ok(), Some(all.len()));
            for (at, x) in (from..).zip(&all) {
                let is_known = r.touches(&(at as u64..at as u64 + 1));
                assert_eq!(*x, if is_known { NOTHING } else { 1 }, "from {from}: {at}");
            }
        }
        repair(&path);
        drop(file);
        std::fs::remove_file(&path).unwrap();
        assert!(lock(&r.places).iter().eq([&sector]));
    }
    /// Many ask for as much as they have room for, and go by the answer. So bytes behind the end of the file must not count as read, wherever the bad place lies.
    #[test]
    fn where_the_file_ends() {
        let path = std::env::temp_dir().join(format!("furl-ends-{}", std::process::id()));
        std::fs::write(&path, vec![1; 100_000]).unwrap();
        let (code, stop) = (if cfg!(windows) { 23 } else { 5 }, StopToken::new());
        for bad in [81_920..86_016, 90_112..94_208, 98_304..102_400] {
            let disk = BadDisk { file: path.clone(), places: Vec::from([bad.clone()]), code, ..Default::default() };
            pretend_bad(disk);
            let file = File::open(&path).unwrap();
            for whole in [false, true] {
                let r = Refused::default();
                for (at, there) in [(80_000, 20_000), (99_000, 1000), (100_000, 0), (200_000, 0)] {
                    let mut all = vec![7; 200_000];
                    assert_eq!(r.read(&file, at, &mut all, whole, &stop).ok(), Some(there), "{bad:?}, from {at}");
                    assert!(all[..there].iter().all(|x| [1, NOTHING].contains(x)), "{bad:?}, from {at}");
                    let good = all[..there].iter().filter(|x| **x == 1).count();
                    assert!(whole || at != 80_000 || good >= there - FINE, "{bad:?}: only {good} bytes were read");
                }
            }
        }
        repair(&path);
        std::fs::remove_file(&path).unwrap();
    }
    /// A drive that goes away while somebody looks between two bad places has gone, and what it had is no damage.
    #[test]
    fn gone_between_bad_places() {
        let path = std::env::temp_dir().join(format!("furl-gone-between-{}", std::process::id()));
        std::fs::write(&path, vec![1; 1_000_000]).unwrap();
        let (code, stop) = (if cfg!(windows) { 23 } else { 5 }, StopToken::new());
        let sector = |n: u64| n * FINE as u64..(n + 1) * FINE as u64;
        // the first two are the whole file and its first step, and then come both ends
        let places = Vec::from([sector(3), sector(8), sector(15)]);
        for lasts in [4, 5] {
            pretend_bad(BadDisk {
                file: path.clone(),
                places: places.clone(),
                code,
                lasts: Some(lasts),
                ..Default::default()
            });
            let (file, r, mut all) = (File::open(&path).unwrap(), Refused::default(), vec![0; 1_000_000]);
            let done = r.read(&file, 0, &mut all, false, &stop);
            assert!(matches!(&done, Err(Fault::Error(e)) if e.os_code == code), "after {lasts}: {done:?}");
            assert!(r.gone.get().is_some());
        }
        repair(&path);
        std::fs::remove_file(&path).unwrap();
    }
    /// The file gets shorter after somebody has asked how long it is.
    #[test]
    fn a_file_that_gets_shorter() {
        let path = std::env::temp_dir().join(format!("furl-shorter-{}", std::process::id()));
        std::fs::write(&path, vec![1; 300_000]).unwrap();
        let (code, stop) = (if cfg!(windows) { 23 } else { 5 }, StopToken::new());
        for ends in [8192, 200_704] {
            let places = Vec::from([8192..12_288, ends..ends + 4096]);
            pretend_bad(BadDisk { file: path.clone(), places, code, ..Default::default() });
            let (file, r, mut all) = (File::open(&path).unwrap(), Refused::default(), vec![7; 600_000]);
            assert_eq!(r.pick(&file, 0, &mut all, STEP, false, &stop).ok(), Some(300_000));
            assert!(all[..300_000].iter().all(|x| [1, NOTHING].contains(x)));
        }
        repair(&path);
        std::fs::remove_file(&path).unwrap();
    }
    /// The same, wherever the new end lies, and how close to it a sector is bad.
    #[test]
    fn a_file_that_gets_shorter_beside_a_bad_sector() {
        let path = std::env::temp_dir().join(format!("furl-shorter-beside-{}", std::process::id()));
        let (code, stop) = (if cfg!(windows) { 23 } else { 5 }, StopToken::new());
        let sector = |n: u64| n * FINE as u64..(n + 1) * FINE as u64;
        for size in [100_000usize, 65_536, 131_072, 131_073, 300_000, 262_145] {
            std::fs::write(&path, vec![1; size]).unwrap();
            for bad in [
                vec![0],
                vec![2],
                vec![size as u64 / 4096 - 1],
                vec![1, size as u64 / 4096],
                vec![2, 5, size as u64 / 4096 - 1],
            ] {
                let places: Vec<_> = bad.iter().map(|n| sector(*n)).filter(|x| x.start < size as u64).collect();
                pretend_bad(BadDisk { file: path.clone(), places: places.clone(), code, ..Default::default() });
                let (file, r, mut all) = (File::open(&path).unwrap(), Refused::default(), vec![7; 600_000]);
                let got = r.pick(&file, 0, &mut all, STEP, false, &stop).ok().unwrap();
                let stale = all[..got].iter().filter(|x| **x == 7).count();
                assert!(
                    stale == 0,
                    "{size} bytes, bad {bad:?}: says {got}, and {stale} of these are what was in memory before"
                );
            }
        }
        repair(&path);
        std::fs::remove_file(&path).unwrap();
    }
    /// Whatever lies between two bad places is read, as long as the disk has not taken a minute for what it refuses there. Nobody asks for a sector again that has been refused.
    #[test]
    fn between_bad_places() {
        let path = std::env::temp_dir().join(format!("furl-between-{}", std::process::id()));
        std::fs::write(&path, vec![1; 1_000_000]).unwrap();
        let code = if cfg!(windows) { 23 } else { 5 };
        let sectors = |from: u64, to: u64| from * FINE as u64..to * FINE as u64;
        let places = Vec::from([sectors(3, 4), sectors(5, 6), sectors(20, 21), sectors(60, 90), sectors(200, 201)]);
        let disk = BadDisk { file: path.clone(), places: places.clone(), code, ..Default::default() };
        let (file, stop) = (File::open(&path).unwrap(), StopToken::new());
        for is_slow in [false, true] {
            pretend_bad(disk.clone());
            let r = Refused::default();
            r.between.store(if is_slow { 60_000_000 } else { 0 }, Ordering::Relaxed);
            for _ in 0..2 {
                let mut all = vec![0; 1_000_000];
                assert_eq!(r.read(&file, 0, &mut all, false, &stop).ok(), Some(all.len()));
                for (at, x) in (0..).zip(&all) {
                    let is_known = r.touches(&(at..at + 1));
                    assert_eq!(*x, if is_known { NOTHING } else { 1 }, "{at}");
                }
            }
            // the first and the last step are read from both sides in any case
            let given_up = [sectors(3, 6), sectors(16, 192), sectors(200, 201)];
            let known = if is_slow { Vec::from(given_up) } else { places.clone() };
            assert_eq!(*lock(&r.places), known, "slow: {is_slow}");
            let mut asked = repair(&path).unwrap().refused;
            asked.retain(|x| x.end - x.start == FINE as u64);
            let count = asked.len();
            asked.sort_unstable_by_key(|x| x.start);
            asked.dedup();
            assert_eq!(count, asked.len(), "somebody has asked for a sector again");
        }
        drop(file);
        std::fs::remove_file(&path).unwrap();
    }
    /// One place is enough to know that the disk is still there, if everything else is refused. But if that does not answer any more, the drive has gone.
    #[test]
    fn hardly_anything_is_left() {
        let path = std::env::temp_dir().join(format!("furl-hardly-anything-{}", std::process::id()));
        std::fs::write(&path, vec![1; 1_000_000]).unwrap();
        let code = if cfg!(windows) { 23 } else { 5 };
        let places = Vec::from([0..409_600, 413_696..1_000_000]);
        let disk = BadDisk { file: path.clone(), places, code, ..Default::default() };
        let (file, stop) = (File::open(&path).unwrap(), StopToken::new());
        for goes in [false, true] {
            pretend_bad(BadDisk { lasts: goes.then_some(0), ..disk.clone() });
            let (r, mut some, mut all) = (Refused::default(), vec![0; 100], vec![0; 300_000]);
            if goes {
                r.has_read(410_000);
            } else {
                assert!(r.read(&file, 410_000, &mut some, false, &stop).is_ok());
            }
            assert_eq!(r.read(&file, 0, &mut all, false, &stop).is_ok(), !goes);
            assert!(goes || all.iter().all(|x| *x == NOTHING));
        }
        repair(&path);
        drop(file);
        std::fs::remove_file(&path).unwrap();
    }
    #[test]
    fn places_are_kept_together() {
        let r = Refused::default();
        assert!(!r.touches(&(0..u64::MAX)));
        for part in [10..20, 40..50, 30..35, 20..25, 5..7] {
            r.add(part);
        }
        assert_eq!(*lock(&r.places), [5..7, 10..25, 30..35, 40..50]);
        r.add(24..41);
        r.add(100..101);
        assert_eq!(*lock(&r.places), [5..7, 10..50, 100..101]);
        for (part, is) in
            [(0..5, false), (0..6, true), (7..10, false), (49..60, true), (50..100, false), (100..200, true)]
        {
            assert_eq!(r.touches(&part), is, "{part:?}");
        }
    }
}
