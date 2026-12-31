//! The engine as the app for Android calls it (`android/`, in Kotlin): one function takes the number of a request and what belongs to it as bytes, and
//! gives bytes back. So nearly nothing of Java's interface is needed here, and no crate for it. `Native.kt` is the other side: whoever changes
//! one of them changes both.
#![cfg(target_os = "android")]
mod java;
mod kinds;

use std::collections::{HashMap, VecDeque};
use std::os::fd::{FromRawFd, OwnedFd};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use furl_engine::archive::group::GROUP_SIZES;
use furl_engine::archive::index::path_is_plain;
use furl_engine::archive::io::{Lending, Lent, name_of_lent};
use furl_engine::base::memory::installed;
use furl_engine::{
    Archive, CreateOptions, Errc, Error, ExtractOptions, Input, Level, Progress, Skipped, Stats, StopToken,
    UpdateRequest, VERSION, create, forget, open, open_version, snapshot, update,
};

/// Something that takes a while. The app looks at it whenever it draws.
#[derive(Default)]
struct Job {
    stop: StopToken,
    progress: Mutex<Progress>,
    desk: Arc<Desk>,
    /// How many may work for it, 0 for as many as there are processors.
    threads: u32,
    /// See `CreateOptions::prove`.
    prove: bool,
}
/// Only the app can open the files that are lent to it, and only from its own side. So its threads wait here until one is wanted, and bring it.
#[derive(Default)]
struct Desk {
    state: Mutex<Orders>,
    changed: Condvar,
}
#[derive(Default)]
struct Orders {
    wanted: VecDeque<(u64, usize)>,
    brought: HashMap<u64, Option<OwnedFd>>,
    last: u64,
    closed: bool,
}
impl Desk {
    fn wait<'a>(&self, state: MutexGuard<'a, Orders>) -> MutexGuard<'a, Orders> {
        self.changed.wait(state).unwrap_or_else(PoisonError::into_inner)
    }
    fn order(&self, file: usize) -> Option<OwnedFd> {
        let mut s = lock(&self.state);
        s.last += 1;
        let ticket = s.last;
        s.wanted.push_back((ticket, file));
        self.changed.notify_all();
        loop {
            if let Some(file) = s.brought.remove(&ticket) {
                return file;
            }
            if s.closed {
                return None;
            }
            s = self.wait(s);
        }
    }
    /// None when nothing is wanted any more.
    fn next(&self) -> Option<(u64, usize)> {
        let mut s = lock(&self.state);
        while !s.closed {
            if let Some(next) = s.wanted.pop_front() {
                return Some(next);
            }
            s = self.wait(s);
        }
        None
    }
    fn bring(&self, ticket: u64, file: Option<OwnedFd>) {
        let mut s = lock(&self.state);
        if !s.closed {
            s.brought.insert(ticket, file);
        }
        self.changed.notify_all();
    }
    fn close(&self) {
        lock(&self.state).closed = true;
        self.changed.notify_all();
    }
}
/// Nobody waits for ever, whatever has happened.
struct Closing<'a>(&'a Desk);
impl Drop for Closing<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}
#[derive(Default)]
struct Known {
    archives: HashMap<u64, Arc<dyn Archive>>,
    jobs: HashMap<u64, Arc<Job>>,
}
static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);
static NUMBER: AtomicU64 = AtomicU64::new(1);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn number() -> u64 {
    NUMBER.fetch_add(1, Ordering::Relaxed)
}
fn archive(number: u64) -> Result<Arc<dyn Archive>, Error> {
    lock(&KNOWN).archives.get(&number).cloned().ok_or(Errc::InvalidArgument.into())
}
fn job(number: u64) -> Result<Arc<Job>, Error> {
    lock(&KNOWN).jobs.get(&number).cloned().ok_or(Errc::InvalidArgument.into())
}

/// Closes an archive that is about to be changed, and says how it was packed. Somebody may still be reading a picture from it.
fn let_go(number: u64, stop: &StopToken) -> Result<Level, Error> {
    let a = lock(&KNOWN).archives.remove(&number).ok_or(Errc::InvalidArgument)?;
    let (level, still) = (a.info().level, Arc::downgrade(&a));
    drop(a);
    let begin = Instant::now();
    while still.strong_count() != 0 {
        if stop.cancelled() {
            return Err(Errc::Cancelled.into());
        }
        if begin.elapsed() > Duration::from_secs(10) {
            return Err(Error::new(Errc::AccessDenied, "The archive is still being read.", ""));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(level)
}

/// What belongs to a request, in the order in which it was put there. All numbers begin with their lowest byte.
struct Request<'a>(&'a [u8]);
impl<'a> Request<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let (part, rest) = self.0.split_at_checked(n).ok_or(Errc::InvalidArgument)?;
        self.0 = rest;
        Ok(part)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn text(&mut self) -> Result<String, Error> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn numbers(&mut self) -> Result<Vec<u32>, Error> {
        (0..self.u32()?).map(|_| self.u32()).collect()
    }
}
#[derive(Default)]
struct Answer(Vec<u8>);
impl Answer {
    fn u8(&mut self, x: u8) -> &mut Self {
        self.0.push(x);
        self
    }
    fn u32(&mut self, x: u32) -> &mut Self {
        self.0.extend(x.to_le_bytes());
        self
    }
    fn u64(&mut self, x: u64) -> &mut Self {
        self.0.extend(x.to_le_bytes());
        self
    }
    fn f64(&mut self, x: f64) -> &mut Self {
        self.u64(x.to_bits())
    }
    fn text(&mut self, x: &str) -> &mut Self {
        self.u32(x.len() as u32).0.extend(x.as_bytes());
        self
    }
}

const VERSION_OF_FURL: u32 = 0;
const OPEN: u32 = 1;
const ENTRIES: u32 = 2;
const CLOSE: u32 = 3;
const NEW_JOB: u32 = 4;
const PROGRESS: u32 = 5;
const STOP: u32 = 6;
const PAUSE: u32 = 7;
const RESUME: u32 = 8;
const END_JOB: u32 = 9;
const EXTRACT: u32 = 10;
const TEST: u32 = 11;
const KINDS: u32 = 12;
const CREATE: u32 = 13;
const WANTED: u32 = 14;
const BRING: u32 = 15;
const CHANGE: u32 = 16;
const FORGET: u32 = 17;
const READ: u32 = 18;

/// The first byte says whether it went well.
fn answer_to(what: u32, given: &[u8]) -> Vec<u8> {
    let mut out = Answer(vec![0]);
    let done = catch_unwind(AssertUnwindSafe(|| handle(what, &mut Request(given), &mut out)));
    let error = match done {
        Ok(Ok(())) => return out.0,
        Ok(Err(e)) => e,
        Err(_) => Error::new(Errc::Io, "Something went wrong inside of Furl.", ""),
    };
    out.0.clear();
    out.u8(1).u32(error.code as u32).text(&error.to_string());
    out.0
}
fn handle(what: u32, given: &mut Request<'_>, out: &mut Answer) -> Result<(), Error> {
    match what {
        VERSION_OF_FURL => {
            out.text(VERSION);
        }
        OPEN => {
            let (job, path, name, password) = (job(given.u64()?)?, given.text()?, given.text()?, given.text()?);
            // 0 for what it has now, else one of the versions that it keeps
            let a = match given.u32()? {
                0 => open(Path::new(&path), &password, &job.stop),
                version => open_version(Path::new(&path), &password, version, &job.stop),
            };
            let a: Arc<dyn Archive> = a.map_err(|e| named(e, &path, &name))?.into();
            let (i, n) = (a.info(), number());
            out.u64(n).u32(i.files).u32(i.folders).u64(i.bytes_unpacked).u64(i.bytes_packed);
            out.u8(i.encrypted.into()).u8(i.damaged.into()).u64(i.created).text(&i.comment).text(&i.flaw);
            out.u32(i.version).u32(i.versions.len() as u32);
            for v in &i.versions {
                out.u32(v.number).u64(v.created).u32(v.files).u64(v.bytes).u64(v.added);
            }
            lock(&KNOWN).archives.insert(n, a);
        }
        ENTRIES => {
            let a = archive(given.u64()?)?;
            out.u32(a.entries().len() as u32);
            for e in a.entries() {
                let kind = if e.is_folder() { u8::MAX } else { kinds::kind_of(&e.path) as u8 };
                out.text(&e.path).u8(kind).u64(e.size).u64(e.packed).u64(e.modified);
            }
        }
        CLOSE => {
            let gone = lock(&KNOWN).archives.remove(&given.u64()?);
            drop(gone); // not while the others wait
        }
        NEW_JOB => {
            let n = number();
            let job = Job { threads: given.u32()?, prove: given.u8()? != 0, ..Default::default() };
            lock(&KNOWN).jobs.insert(n, Arc::new(job));
            out.u64(n);
        }
        PROGRESS => {
            let job = job(given.u64()?)?;
            let p = lock(&job.progress);
            out.u8(p.phase as u8).u64(p.bytes_total).u64(p.bytes_done).u32(p.files_total).u32(p.files_done);
            out.f64(p.seconds).text(&p.current);
        }
        STOP => job(given.u64()?)?.stop.stop(),
        PAUSE => job(given.u64()?)?.stop.pause(),
        RESUME => job(given.u64()?)?.stop.resume(),
        END_JOB => {
            lock(&KNOWN).jobs.remove(&given.u64()?);
        }
        EXTRACT => {
            let (a, job, to) = (archive(given.u64()?)?, job(given.u64()?)?, PathBuf::from(given.text()?));
            let strip_prefix = given.text()?;
            let which = given.numbers()?;
            let options = ExtractOptions { strip_prefix, threads: job.threads, ..Default::default() };
            let watch = |p: &Progress| lock(&job.progress).clone_from(p);
            stats(&a.extract(&which, &to, &options, Some(&watch), &job.stop)?, out);
        }
        TEST => {
            let (a, job) = (archive(given.u64()?)?, job(given.u64()?)?);
            let watch = |p: &Progress| lock(&job.progress).clone_from(p);
            stats(&a.test_with_threads(job.threads, Some(&watch), &job.stop)?, out);
        }
        KINDS => {
            for _ in 0..given.u32()? {
                out.u8(kinds::kind_of(&given.text()?) as u8);
            }
        }
        CREATE => {
            let number = given.u64()?;
            let job = job(number)?;
            let _closing = Closing(&job.desk);
            let level = *Level::ALL.get(given.u8()? as usize).ok_or(Errc::InvalidArgument)?;
            let (password, target) = (given.text()?, PathBuf::from(given.text()?));
            let keeps_versions = given.u8()? != 0;
            let (_lending, inputs, unnamable) = lent(number, &job, given)?;
            fit_into_memory();
            let options = CreateOptions {
                level,
                password,
                threads: job.threads,
                prove: job.prove,
                keep_existing: true,
                ..Default::default()
            };
            let watch = |p: &Progress| lock(&job.progress).clone_from(p);
            let make = if keeps_versions { snapshot } else { create };
            let mut s = make(&target, &inputs, &options, Some(&watch), &job.stop).map_err(lent_by_name)?;
            s.skipped.extend(unnamable);
            stats(&s, out);
            out.u64(s.bytes_packed).text(&s.archive.to_string_lossy());
        }
        WANTED => {
            let (ticket, file) = job(given.u64()?)?.desk.next().unwrap_or((0, 0));
            out.u64(ticket).u32(file as u32);
        }
        BRING => {
            // it is ours from here on, whatever becomes of the job
            let (number, ticket, file) = (given.u64()?, given.u64()?, given.u32()? as i32);
            let file = (file >= 0).then(|| unsafe { OwnedFd::from_raw_fd(file) });
            job(number)?.desk.bring(ticket, file);
        }
        CHANGE => {
            let number = given.u64()?;
            let job = job(number)?;
            let _closing = Closing(&job.desk);
            let level = let_go(given.u64()?, &job.stop)?;
            let (path, password) = (PathBuf::from(given.text()?), given.text()?);
            let (_lending, add, unnamable) = lent(number, &job, given)?;
            let remove = (0..given.u32()?).map(|_| given.text()).collect::<Result<Vec<_>, _>>()?;
            fit_into_memory();
            let options =
                CreateOptions { level, password, threads: job.threads, prove: job.prove, ..Default::default() };
            let request = UpdateRequest { add, remove, comment: None };
            let watch = |p: &Progress| lock(&job.progress).clone_from(p);
            let mut s = update(&path, &request, &options, Some(&watch), &job.stop).map_err(lent_by_name)?;
            s.skipped.extend(unnamable);
            stats(&s, out);
        }
        FORGET => {
            let job = job(given.u64()?)?;
            let level = let_go(given.u64()?, &job.stop)?;
            let (path, password, which) = (PathBuf::from(given.text()?), given.text()?, given.numbers()?);
            fit_into_memory();
            let options =
                CreateOptions { level, password, threads: job.threads, prove: job.prove, ..Default::default() };
            let watch = |p: &Progress| lock(&job.progress).clone_from(p);
            stats(&forget(&path, &which, &options, Some(&watch), &job.stop)?, out);
        }
        READ => {
            let (a, entry, limit) = (archive(given.u64()?)?, given.u32()?, given.u64()?);
            out.0.extend(a.read(entry, limit)?);
        }
        _ => return Err(Errc::InvalidArgument.into()),
    }
    Ok(())
}
/// The files that the app lends for this job, and those whose names do not work.
fn lent(number: u64, job: &Job, given: &mut Request<'_>) -> Result<(Lending, Vec<Input>, Vec<Skipped>), Error> {
    let (mut names, mut files) = (Vec::new(), Vec::new());
    for _ in 0..given.u32()? {
        names.push(given.text()?);
        files.push(Lent { folder: given.u8()? != 0, size: given.u64()?, modified: given.u64()? });
    }
    let desk = job.desk.clone();
    let lending = Lending::new(number, files.into_iter(), Arc::new(move |file| desk.order(file)));
    // One name that does not work would be the end of everything. Nobody has typed these, so only that file is left out.
    let (mut inputs, mut unnamable) = (Vec::new(), Vec::new());
    for (i, name) in names.into_iter().enumerate() {
        let source = lending.path(i, &name);
        if path_is_plain(&name) {
            inputs.push(Input { source, archive_path: name });
        } else {
            let reason = Error::new(Errc::InvalidArgument, "This name cannot be used in an archive.", &source);
            unnamable.push(Skipped { path: source, reason });
        }
    }
    Ok((lending, inputs, unnamable))
}
/// Phones have less memory than PCs, and end an app that takes too much. The engine works on so many bytes of the files at a time, and needs two to thirteen times as much for that, whatever the number of threads. Smaller
/// groups cost a little of what repeats far away would save. It goes by all the memory there is, not by what is free: the same files make the same archive on this phone, always.
fn fit_into_memory() {
    const M: u64 = 1 << 20;
    let group = (installed() / 48).clamp(32 * M, 256 * M) / M * M;
    GROUP_SIZES.set(group, group / 4 * 3, group / 2 * 3, 8 * M);
}
fn lent_by_name(mut e: Error) -> Error {
    if let Some(name) = name_of_lent(&e.path) {
        e.path = name;
    }
    e
}
/// Archives come as open files that have no name here. People know them by one.
fn named(mut e: Error, path: &str, name: &str) -> Error {
    if e.path == Path::new(path) {
        e.path = name.into();
    }
    e
}
fn stats(s: &Stats, out: &mut Answer) {
    const MOST: usize = 100;
    out.u32(s.files).u32(s.folders).u64(s.bytes_in).f64(s.seconds);
    out.u8(s.disk_fails.into()).u8(s.memory_fails.into());
    out.u32(s.skipped.len() as u32).u32(s.skipped.len().min(MOST) as u32);
    for x in s.skipped.iter().take(MOST) {
        let path = name_of_lent(&x.path).unwrap_or_else(|| x.path.clone());
        out.text(&path.to_string_lossy()).text(&lent_by_name(x.reason.clone()).to_string());
    }
}
