//! Developer aid: records what every thread does. Compiled in only with the feature `trace`; writes to the file
//! named by the environment variable FURL_TRACE when `write()` is called.

/// `let _span = span("sort");` marks what this thread does until the value goes away.
#[cfg(not(feature = "trace"))]
#[inline(always)]
pub fn span(_name: &'static str) -> Span {
    Span
}
#[cfg(not(feature = "trace"))]
#[must_use]
pub struct Span;
#[cfg(not(feature = "trace"))]
#[inline(always)]
pub fn allocated(_block: *const u8, _bytes: usize, _fresh: bool) {}
#[cfg(not(feature = "trace"))]
#[inline(always)]
pub fn given_back(_block: *const u8, _kept: bool) {}
#[cfg(not(feature = "trace"))]
#[inline(always)]
pub fn no_longer_kept(_bytes: usize) {}
#[cfg(not(feature = "trace"))]
#[inline(always)]
pub fn committed(_bytes: isize) {}
#[cfg(not(feature = "trace"))]
#[inline(always)]
pub fn write() {}

#[cfg(feature = "trace")]
pub use on::{Span, allocated, committed, given_back, no_longer_kept, span, write};

#[cfg(feature = "trace")]
mod on {
    use core::cell::Cell;
    use std::collections::BTreeMap;
    use std::fmt::Write;
    use std::sync::Mutex;
    use std::time::Instant;

    use crate::base::system::{ThreadClock, memory_in_use, thread_time};

    struct Event {
        name: &'static str,
        thread: usize,
        start: Instant,
        end: Instant,
        running: u64,
    }
    #[derive(Default)]
    struct Memory {
        fresh: usize,
        reused: usize,
        count: usize,
    }
    struct Log {
        zero: Instant,
        clock: ThreadClock,
        events: Vec<Event>,
        threads: usize,
        memory: BTreeMap<&'static str, Memory>,
        /// Blocks that somebody has, and for which stage they were taken.
        blocks: BTreeMap<usize, (&'static str, usize)>,
        in_use: usize,
        kept: usize,
        arenas: isize,
        /// Every millisecond: milliseconds, working set, its private part, private bytes, and what the lines above say.
        course: Vec<[f64; 7]>,
        /// What the blocks were for when the working set was largest, by stage and size.
        most: (f64, usize, BTreeMap<(&'static str, usize), usize>),
    }
    static LOG: Mutex<Option<Log>> = Mutex::new(None);
    thread_local! {
        static THREAD: Cell<usize> = const { Cell::new(usize::MAX) };
        static SPAN: Cell<&'static str> = const { Cell::new("-") };
    }

    fn with_log<R>(f: impl FnOnce(&mut Log) -> R) -> R {
        let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
        f(log.get_or_insert_with(|| Log {
            zero: Instant::now(),
            clock: ThreadClock::new(),
            events: Vec::new(),
            threads: 0,
            memory: BTreeMap::new(),
            blocks: BTreeMap::new(),
            in_use: 0,
            kept: 0,
            arenas: 0,
            course: Vec::new(),
            most: Default::default(),
        }))
    }
    /// A thread that looks every millisecond.
    fn watch() {
        static WATCH: std::sync::Once = std::sync::Once::new();
        WATCH.call_once(|| {
            std::thread::spawn(|| {
                loop {
                    let [all, private, asked] = memory_in_use();
                    with_log(|log| {
                        let ms = log.zero.elapsed().as_secs_f64() * 1e3;
                        let own = [log.in_use as f64, log.kept as f64, log.arenas as f64];
                        log.course.push([ms, all as f64, private as f64, asked as f64, own[0], own[1], own[2]]);
                        if all > log.most.1 + log.most.1 / 50 {
                            let mut by_stage: BTreeMap<(&'static str, usize), usize> = BTreeMap::new();
                            log.blocks.values().for_each(|x| *by_stage.entry(*x).or_default() += 1);
                            log.most = (ms, all, by_stage);
                        }
                    });
                    std::thread::sleep(std::time::Duration::from_micros(700));
                }
            });
        });
    }

    #[must_use]
    pub struct Span {
        name: &'static str,
        outer: &'static str,
        start: Instant,
        running: u64, // how long the thread has really been running before
    }
    pub fn span(name: &'static str) -> Span {
        with_log(|_| ());
        watch();
        Span { name, outer: SPAN.replace(name), start: Instant::now(), running: thread_time() }
    }
    impl Drop for Span {
        fn drop(&mut self) {
            SPAN.set(self.outer);
            let end = Instant::now();
            let running = thread_time() - self.running;
            with_log(|log| {
                if THREAD.get() == usize::MAX {
                    THREAD.set(log.threads);
                    log.threads += 1;
                }
                log.events.push(Event { name: self.name, thread: THREAD.get(), start: self.start, end, running });
            });
        }
    }

    /// Counts memory fetched from the system or from the recycler for the innermost span of the thread.
    pub fn allocated(block: *const u8, bytes: usize, fresh: bool) {
        with_log(|log| {
            let m = log.memory.entry(SPAN.get()).or_default();
            *if fresh { &mut m.fresh } else { &mut m.reused } += bytes;
            m.count += 1;
            log.blocks.insert(block as usize, (SPAN.get(), bytes));
            log.in_use += bytes;
            log.kept -= if fresh { 0 } else { bytes };
        });
    }
    /// `kept`: for whoever asks next.
    pub fn given_back(block: *const u8, kept: bool) {
        with_log(|log| {
            let bytes = log.blocks.remove(&(block as usize)).map_or(0, |x| x.1);
            log.in_use -= bytes;
            log.kept += if kept { bytes } else { 0 };
        });
    }
    pub fn no_longer_kept(bytes: usize) {
        with_log(|log| log.kept -= bytes);
    }
    /// By an arena.
    pub fn committed(bytes: isize) {
        with_log(|log| log.arenas += bytes);
    }

    pub fn write() {
        let Some(path) = std::env::var_os("FURL_TRACE") else { return };
        with_log(|log| {
            let ms = |t: Instant| t.duration_since(log.zero).as_secs_f64() * 1e3;
            let per_ms = log.clock.per_millisecond();
            let mut out = String::new();
            for e in &log.events {
                let _ = writeln!(
                    out,
                    "{}\t{}\t{:.3}\t{:.3}\t{:.3}",
                    e.name,
                    e.thread,
                    ms(e.start),
                    ms(e.end),
                    e.running as f64 / per_ms
                );
            }
            let _ = std::fs::write(&path, out);
            let mut out = String::new();
            for (name, m) in &log.memory {
                let _ = writeln!(
                    out,
                    "{name:<16} {:5} blocks, {:8.1} MB fresh, {:8.1} MB reused",
                    m.count,
                    m.fresh as f64 / 1e6,
                    m.reused as f64 / 1e6
                );
            }
            let mut memory = path.clone();
            memory.push(".mem");
            let _ = std::fs::write(memory, out);
            let mut out = String::new();
            let (at, all, by_stage) = &log.most;
            let _ = writeln!(out, "most\t{at:.1}\t{all}");
            for ((name, bytes), count) in by_stage {
                let _ = writeln!(out, "stage\t{name}\t{bytes}\t{count}");
            }
            for x in &log.course {
                let _ = writeln!(out, "at\t{}", x.map(|n| format!("{n:.0}")).join("\t"));
            }
            let mut ram = path.clone();
            ram.push(".ram");
            let _ = std::fs::write(ram, out);
        });
    }
}
