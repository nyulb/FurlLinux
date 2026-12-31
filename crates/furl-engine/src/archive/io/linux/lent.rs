//! Files that somebody lends to an app: on Android it is told what they are called, and gets each of them opened, but there is no path to them. Here they have one, `/lent/7/12/name`, of which only the numbers matter: that of the
//! lender and that of the file. They are opened when their turn comes, for there can be more of them than an app may have open.
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::super::scan::Facts;
use super::from_mode;
use crate::base::pool::lock;

/// Opens the file of this number to read it, from several threads at once. None if that does not work.
pub type Opener = Arc<dyn Fn(usize) -> Option<OwnedFd> + Send + Sync>;

struct Lender {
    files: Vec<Facts>,
    open: Opener,
}
static LENDERS: Mutex<Option<HashMap<u64, Arc<Lender>>>> = Mutex::new(None);

/// One of the files, or a folder, that is lent. What is in a folder is lent by itself.
#[derive(Clone, Copy)]
pub struct Lent {
    pub folder: bool,
    pub size: u64,
    pub modified: u64,
}
/// The files are there until this goes.
pub struct Lending(u64);
impl Lending {
    /// `number` is not in use.
    pub fn new(number: u64, files: impl Iterator<Item = Lent>, open: Opener) -> Self {
        let facts = |x: Lent| Facts {
            size: if x.folder { 0 } else { x.size },
            modified: x.modified,
            // the app is not told
            since: 0,
            which: 0,
            attributes: from_mode(if x.folder { 0o40755 } else { 0o100644 }).unwrap_or_default(),
            folder: x.folder,
            go_inside: false,
            link: false,
        };
        let lender = Lender { files: files.map(facts).collect(), open };
        lock(&LENDERS).get_or_insert_default().insert(number, Arc::new(lender));
        Self(number)
    }
    pub fn path(&self, file: usize, name: &str) -> PathBuf {
        PathBuf::from(format!("/lent/{}/{file}", self.0)).join(name.trim_start_matches('/'))
    }
}
impl Drop for Lending {
    fn drop(&mut self) {
        let gone = lock(&LENDERS).as_mut().and_then(|all| all.remove(&self.0));
        drop(gone); // not while the others wait
    }
}

fn numbers(path: &Path) -> Option<(u64, usize)> {
    let mut parts = path.strip_prefix("/lent").ok()?.components();
    let mut next = || match parts.next() {
        Some(Component::Normal(x)) => x.to_str(),
        _ => None,
    };
    Some((next()?.parse().ok()?, next()?.parse().ok()?))
}
fn lender(path: &Path) -> Option<(Arc<Lender>, usize)> {
    let (lender, file) = numbers(path)?;
    Some((lock(&LENDERS).as_ref()?.get(&lender)?.clone(), file))
}
pub(super) fn facts(path: &Path) -> Option<Facts> {
    let (lender, file) = lender(path)?;
    lender.files.get(file).copied()
}
/// None: this is not lent. Some(None): it is, and cannot be opened.
pub(super) fn open(path: &Path) -> Option<Option<OwnedFd>> {
    let (lender, file) = lender(path)?;
    Some((lender.open)(file))
}
/// What people know such a file by.
pub fn name_of_lent(path: &Path) -> Option<PathBuf> {
    numbers(path)?;
    Some(path.components().skip(4).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CreateOptions, Errc, Input, Level, NO_PROGRESS, StopToken, UpdateRequest, create, open as open_archive,
        open_version, snapshot, update,
    };

    /// Files that are as large as was said, larger, smaller, empty and not to be had: whatever is packed comes out as it was, and nobody hears of a file that is not there.
    #[test]
    fn what_is_lent_comes_out_again() {
        let place = std::env::temp_dir().join(format!("furl-lent-{}", std::process::id()));
        std::fs::create_dir_all(&place).unwrap();
        let content = |i: usize, size: usize| -> Vec<u8> { (0..size).map(|k| (k * (i + 3) / 7) as u8).collect() };
        // name, what there is, and what was said
        let all: [(&str, usize, u64); 6] = [
            ("top", 0, 0),
            ("top/as said.txt", 300_000, 300_000),
            ("top/more.txt", 5000, 700),
            ("top/less.txt", 700, 5000),
            ("top/nothing.txt", 0, 0),
            ("top/gone.txt", 0, 900),
        ];
        for (i, x) in all.iter().enumerate() {
            std::fs::write(place.join(i.to_string()), content(i, x.1)).unwrap();
        }
        let from = place.clone();
        let opener = move |i: usize| match i {
            5 => None,
            _ => std::fs::File::open(from.join(i.to_string())).ok().map(OwnedFd::from),
        };
        let files = all.iter().map(|x| Lent { folder: x.0 == "top", size: x.2, modified: 134_000_000_000_000_000 });
        let number = 1 << 40 | u64::from(std::process::id());
        let lending = Lending::new(number, files, Arc::new(opener));
        let inputs = all.iter().enumerate();
        let inputs: Vec<Input> =
            inputs.map(|(i, x)| Input { source: lending.path(i, x.0), archive_path: x.0.into() }).collect();
        for level in [Level::Fast, Level::Balanced, Level::Maximum] {
            let target = place.join("a.furl");
            let options = CreateOptions { level, ..Default::default() };
            let stats = create(&target, &inputs, &options, NO_PROGRESS, &StopToken::new()).unwrap();
            let left_out: Vec<_> = stats.skipped.iter().filter_map(|s| name_of_lent(&s.path)).collect();
            assert!(left_out.contains(&PathBuf::from("top/gone.txt")), "{left_out:?}");
            let a = open_archive(&target, "", &StopToken::new()).unwrap();
            assert!(a.entries().iter().any(|e| e.path == "top" && e.is_folder()));
            for (i, x) in all.iter().enumerate().skip(1) {
                let there = a.entries().iter().position(|e| e.path == x.0);
                let said = left_out.contains(&PathBuf::from(x.0));
                assert!(there.is_some() != said, "{} is either there or left out", x.0);
                if let Some(e) = there {
                    let e = u32::try_from(e).unwrap();
                    assert!(a.read(e, u64::MAX).unwrap() == content(i, x.1), "{} at {level:?}", x.0);
                }
            }
            assert!(a.entries().iter().any(|e| e.path == "top/as said.txt"));
        }
        // the same files go into an archive that is there already, whether it keeps versions or not
        let (stop, options) = (StopToken::new(), CreateOptions::default());
        for keeps in [false, true] {
            let target = place.join(if keeps { "kept.furl" } else { "plain.furl" });
            let make = if keeps { snapshot } else { create };
            let stats = make(&target, &inputs, &options, NO_PROGRESS, &stop).unwrap();
            let left_out: Vec<_> = stats.skipped.iter().filter_map(|s| name_of_lent(&s.path)).collect();
            assert!(left_out.contains(&PathBuf::from("top/gone.txt")), "{left_out:?}");
            let again = |i: usize, name: &str| Input { source: lending.path(i, all[i].0), archive_path: name.into() };
            // one is new, one takes the place of another, one is not to be had, and two go
            let request = UpdateRequest {
                add: vec![again(1, "new/said.txt"), again(1, "top/nothing.txt"), again(5, "new/gone.txt")],
                remove: vec!["top/as said.txt".into(), "nowhere".into()],
                comment: None,
            };
            let stats = update(&target, &request, &options, NO_PROGRESS, &stop).unwrap();
            let left_out: Vec<_> = stats.skipped.iter().filter_map(|s| name_of_lent(&s.path)).collect();
            assert_eq!(left_out, [PathBuf::from("top/gone.txt")]);
            let a = open_archive(&target, "", &stop).unwrap();
            let find = |name: &str| a.entries().iter().position(|e| e.path == name).map(|e| e as u32);
            for name in ["new/said.txt", "top/nothing.txt"] {
                assert!(a.read(find(name).unwrap(), u64::MAX).unwrap() == content(1, all[1].1), "{name}, {keeps}");
            }
            assert!(find("top/as said.txt").is_none() && find("new/gone.txt").is_none() && find("top").is_some());
            assert_eq!(a.info().versions.len(), if keeps { 2 } else { 0 });
            if keeps {
                let first = open_version(&target, "", 1, &stop).unwrap();
                let e = first.entries().iter().position(|e| e.path == "top/as said.txt").unwrap();
                assert!(first.read(e as u32, u64::MAX).unwrap() == content(1, all[1].1), "earlier versions stay");
            }
        }
        let path = lending.path(1, "x");
        assert!(facts(&path).is_some());
        drop(lending);
        assert!(facts(&path).is_none() && open(&path).is_none());
        assert_eq!(super::super::facts_of(&path).err().map(|e| e.code), Some(Errc::NotFound));
        std::fs::remove_dir_all(place).unwrap();
    }
}
