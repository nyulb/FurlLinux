//! A file, or several ones that have been cut from one and are called a.001, a.002 and so on.
use std::path::{Path, PathBuf};

use crate::archive::io::{File, Readable};
use crate::archive::program::{archive_behind, sections};
use crate::base::Res;
use crate::{Errc, Result};

pub struct Volumes {
    files: Vec<File>,
    /// Where each of them ends in the whole.
    ends: Vec<u64>,
    /// What is in front of the archive: a program that unpacks it.
    front: u64,
}
fn is_first(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "001")
}
/// Behind a.999 comes a.1000.
fn part(first: &Path, number: u32) -> PathBuf {
    first.with_extension(format!("{number:03}"))
}
/// All that belong to the first one.
pub fn other_parts(first: &Path) -> Vec<PathBuf> {
    if is_first(first) { (2..).map(|n| part(first, n)).take_while(|p| p.exists()).collect() } else { Vec::new() }
}
/// The one that is not there although a later one is.
pub fn missing(first: &Path) -> Option<PathBuf> {
    let n = (2..).find(|&n| !part(first, n).exists()).filter(|_| is_first(first))?;
    (n + 1..n + 10).any(|later| part(first, later).exists()).then(|| part(first, n))
}
impl Readable for Volumes {
    fn size(&self) -> Result<u64> {
        Ok(self.size())
    }
    fn read_at(&self, offset: u64, to: &mut [u8]) -> Result<usize> {
        self.read_at(offset, to)
    }
}
impl Volumes {
    /// All of them that lie next to the first one.
    pub fn open(path: &Path) -> Result<Self> {
        let mut v = Self::single(path)?;
        let mut n = 2;
        while is_first(path) {
            match File::open(&part(path, n)) {
                Err(e) if e.code == Errc::NotFound => break,
                file => v.add(file?)?,
            }
            n += 1;
        }
        Ok(v)
    }
    /// Just this file.
    pub fn single(path: &Path) -> Result<Self> {
        let mut v = Self { files: Vec::new(), ends: Vec::new(), front: 0 };
        v.add(File::open(path)?)?;
        Ok(v)
    }
    /// From where on it is an archive, if it begins with a program.
    pub fn without_program(self) -> Res<Self> {
        let front = archive_behind(&self)?.map_or(0, |behind| behind.start);
        Ok(self.from(front))
    }
    /// What lies behind the program, whatever that is.
    pub fn behind_program(self) -> Res<Self> {
        let front = sections(&self)?.map_or(0, |(_, end)| end);
        Ok(self.from(front))
    }
    const fn from(mut self, front: u64) -> Self {
        self.front = front;
        self
    }
    /// It says that there are others, and none of them is there.
    pub fn is_alone(&self, path: &Path) -> bool {
        is_first(path) && self.files.len() == 1
    }
    pub fn has_program(&self) -> bool {
        self.front != 0
    }
    fn add(&mut self, file: File) -> Result {
        let end = self.ends.last().copied().unwrap_or(0) + file.size()?;
        self.ends.push(end);
        self.files.push(file);
        Ok(())
    }
    pub fn size(&self) -> u64 {
        self.ends.last().map_or(0, |end| end.saturating_sub(self.front))
    }
    /// Returns fewer bytes only at the end.
    pub fn read_at(&self, offset: u64, to: &mut [u8]) -> Result<usize> {
        let (mut at, mut done) = (offset.saturating_add(self.front), 0);
        for k in self.ends.partition_point(|&end| end <= at)..self.files.len() {
            let begin = if k != 0 { self.ends[k - 1] } else { 0 };
            let n = ((to.len() - done) as u64).min(self.ends[k] - at) as usize;
            let got = self.files[k].read_at(at - begin, &mut to[done..done + n])?;
            (at, done) = (at + got as u64, done + got);
            if got != n || done == to.len() {
                break;
            }
        }
        Ok(done)
    }
    /// What it was called before it was cut.
    pub fn name(path: &Path) -> PathBuf {
        if is_first(path) { path.with_extension("") } else { path.to_path_buf() }
    }
    /// Whether it is the first of several files that have been cut from one. What replaces it would not fit to the others.
    pub fn is_in_parts(path: &Path) -> bool {
        is_first(path)
    }
}
