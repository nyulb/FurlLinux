//! Archives that keep versions of what is in them: whatever happens, every version comes back as it was.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use furl_engine::archive::group::PATIENCE;
use furl_engine::archive::io::{self, HAS_LINKS, IN_USE, never_map};
use furl_engine::*;
use furl_tests::system::{BrokenListing, add_peculiar_files, junction_to, keep_away_from, link_to};
use furl_tests::*;

/// One test at a time: some change how the engine goes about its work.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn keep(archive: &Path, folder: &Path, options: &CreateOptions) -> Result<Stats> {
    snapshot(archive, &inputs_in(folder), options, NO_PROGRESS, &never())
}
fn drop_versions(archive: &Path, numbers: &[u32], options: &CreateOptions) -> Result<Stats> {
    forget(archive, numbers, options, NO_PROGRESS, &never())
}
fn open_at(archive: &Path, number: u32, password: &str) -> Result<Box<dyn Archive>> {
    open_version(archive, password, number, &never())
}
/// Unpacks a version and compares it with what was there then.
#[track_caller]
fn is_as_it_was(s: &Scratch, archive: &Path, number: u32, password: &str, tree: &Tree, what: &str) {
    let what = format!("{what}, version {number}");
    let a = good(open_at(archive, number, password), &what);
    assert_eq!(a.info().version, number, "{what}");
    good(a.check(), &what);
    let to = s.fresh();
    let r = good(a.extract_all(&to), &what);
    assert!(r.skipped.is_empty(), "{what}: {:?}", r.skipped);
    same(tree, &look(&to), &what);
    remove_all(&to).unwrap();
}

/// A folder that somebody works in. Its files are old, or every one would be read again because it may have changed a moment ago.
struct Desk {
    folder: PathBuf,
    c: Content,
    time: u64,
}
const YEAR_2020: u64 = 132_223_104_000_000_000;
impl Desk {
    fn new(folder: PathBuf, name: &str) -> Self {
        fs::create_dir_all(&folder).unwrap();
        Self { folder, c: Content::new(name), time: YEAR_2020 }
    }
    fn write(&mut self, path: &Path, data: impl AsRef<[u8]>) {
        save(path, data);
        self.touch(path);
    }
    fn touch(&mut self, path: &Path) {
        self.time += 10_000_000 * 60;
        io::set_folder_times(path, self.time).unwrap();
    }
    fn files(&self) -> Vec<PathBuf> {
        files_in(&self.folder).keys().map(|name| self.folder.join(name)).collect()
    }
    fn new_path(&mut self) -> PathBuf {
        let folders = ["", "docs", "docs/deep/er", "Größe ünïcode", "src/a b c", "photos"];
        let ends = [".txt", ".cpp", ".dat", ".exe", "", ".zip"];
        let (folder, end) = (*self.c.rng.pick(&folders), *self.c.rng.pick(&ends));
        self.folder.join(folder).join(format!("file {}{end}", self.c.rng.below(1000)))
    }
    fn work(&mut self) -> String {
        let files = self.files();
        let old = if files.is_empty() { None } else { Some(self.c.rng.pick(&files).clone()) };
        let (how, new) = (self.c.rng.below(12), self.new_path());
        let name = |p: &Path| p.strip_prefix(&self.folder).unwrap().display().to_string();
        let (what, Some(old)) = (name(&new), old) else { return String::new() };
        let from = name(&old);
        match how {
            0 | 1 => {
                let size = if self.c.rng.one_in(6) { 3_000_000 } else { 1 + self.c.rng.size(300_000) };
                let data = self.c.any(size);
                self.write(&new, data);
                format!("{what} is new, {size} bytes")
            }
            2..=5 => {
                let mut data = load(&old);
                let kind = self.c.rng.below(4);
                for _ in 0..1 + self.c.rng.below(5) {
                    let at = self.c.rng.below(data.len() + 1);
                    let n = 1 + self.c.rng.size(2000);
                    let more = self.c.any(n);
                    match kind {
                        0 => drop(data.splice(at..at, more)),
                        1 => drop(data.drain(at..(at + n).min(data.len()))),
                        2 => data.iter_mut().skip(at).zip(more).for_each(|(a, b)| *a = b),
                        _ => data.extend(more),
                    }
                }
                self.write(&old, data);
                format!("{from} has changed ({kind})")
            }
            6 => {
                fs::remove_file(&old).unwrap();
                format!("{from} is gone")
            }
            7 | 8 => {
                fs::create_dir_all(new.parent().unwrap()).unwrap();
                fs::rename(&old, &new).unwrap(); // with its date
                format!("{from} is {what} now")
            }
            9 => {
                let data = load(&old);
                self.write(&new, data);
                format!("{what} is a copy of {from}")
            }
            10 => {
                self.touch(&old);
                format!("{from} has another date")
            }
            _ => {
                let other = load(self.c.rng.pick(&files));
                let data = [load(&old), other].concat();
                let stream = Packer::any(&mut self.c.rng).pack(&data, &mut self.c.rng);
                let wrap = *self.c.rng.pick(&Wrap::ALL);
                let packed = wrap.around(&stream, &data, &mut self.c.rng);
                self.write(&new, packed);
                format!("{what} has {from} and more, packed")
            }
        }
    }
    /// Folders have dates of their own, which change with what is in them.
    fn settle(&mut self) -> Tree {
        for (name, _) in look(&self.folder).iter().rev().filter(|(_, x)| x.folder) {
            io::set_folder_times(&self.folder.join(name), YEAR_2020).unwrap();
        }
        look(&self.folder)
    }
}

/// A folder changes and changes, some versions go, and all others are what they were.
fn live_with_it(name: &str, options: impl Fn(usize) -> CreateOptions, rounds: usize) {
    let s = Scratch::new(name);
    let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join("in"), name));
    some_files(&desk.folder, &mut desk.c, 25, 150_000);
    for p in desk.files() {
        desk.touch(&p);
    }
    let mut trees: BTreeMap<u32, Tree> = BTreeMap::new();
    let mut story = String::new();
    for round in 1..=rounds {
        let mut o = options(round);
        if round > 1 {
            for _ in 0..desk.c.rng.below(6) {
                story += &format!("; {}", desk.work());
            }
        }
        o.read_all = desk.c.rng.one_in(5);
        o.comment = if desk.c.rng.one_in(3) { format!("note {round}") } else { String::new() };
        story += &format!("; snapshot {round} at {:?}{}", o.level, if o.read_all { ", all read" } else { "" });
        let what = &format!("{name}{story}")[..];
        let tree = desk.settle();
        let r = good(keep(&archive, &desk.folder, &o), what);
        assert!(r.skipped.is_empty(), "{what}: {:?}", r.skipped);
        let v = r.version.unwrap();
        assert_eq!((v.number, &v.comment), (round as u32, &o.comment), "{what}");
        assert_eq!(r.bytes_packed, fs::metadata(&archive).unwrap().len(), "{what}");
        trees.insert(v.number, tree);
        if desk.c.rng.one_in(3) && trees.len() > 1 {
            let mut gone: Vec<u32> = trees.keys().copied().filter(|_| desk.c.rng.one_in(3)).collect();
            gone.truncate(trees.len() - 1);
            if !gone.is_empty() {
                story += &format!("; without {gone:?}");
                let before = fs::metadata(&archive).unwrap().len();
                let r = good(drop_versions(&archive, &gone, &o), &format!("{name}{story}"));
                // a list may have to be complete now that was told as a difference before
                assert!(r.bytes_packed <= before + 3000, "{story}: {before} bytes before, {} now", r.bytes_packed);
                assert_eq!(r.bytes_packed, fs::metadata(&archive).unwrap().len(), "{story}");
                gone.iter().for_each(|n| drop(trees.remove(n)));
            }
        }
        let what = &format!("{name}{story}")[..];
        let a = good(open_with(&archive, &o.password), what);
        let there: Vec<u32> = a.info().versions.iter().map(|v| v.number).collect();
        assert!(there.iter().eq(trees.keys()), "{what}: {there:?}");
        good(a.check(), what);
        drop(a);
        let some = *trees.keys().nth(desk.c.rng.below(trees.len())).unwrap();
        for n in [some, *trees.keys().last().unwrap()] {
            is_as_it_was(&s, &archive, n, &o.password, &trees[&n], what);
        }
    }
    let password = options(1).password;
    for (n, tree) in &trees {
        is_as_it_was(&s, &archive, *n, &password, tree, &format!("in the end, {name}{story}"));
    }
    // the last one alone takes about as much as if it was the first
    let last = *trees.keys().last().unwrap();
    let gone: Vec<u32> = trees.keys().copied().filter(|n| *n != last).collect();
    let o = CreateOptions { password, ..options(rounds) };
    if !gone.is_empty() {
        good(drop_versions(&archive, &gone, &o), "all but the last one");
    }
    is_as_it_was(&s, &archive, last, &o.password, &trees[&last], "alone");
    let fresh = s.join("fresh.furl");
    good(keep(&fresh, &desk.folder, &o), "fresh");
    let [size, best] = [&archive, &fresh].map(|p| fs::metadata(p).unwrap().len());
    // Many small groups cannot do as well as a few large ones, a little waste stays, and what is in packed files of earlier versions can be there
    // once more, if that is less than 64 KB or somebody has left it closed.
    let one_level = (1..=rounds).all(|round| options(round).level == o.level);
    assert!(!one_level || size < 2 * best + 5000, "{name}: {size} bytes are left of it, and {best} would do{story}");
}

#[test]
fn versions_at_the_usual_level() {
    let _alone = alone();
    live_with_it("usual", |_| at_level(Level::Balanced), or_long(14, 80));
}
#[test]
fn versions_in_small_groups() {
    let _alone = alone();
    let _small = SmallGroups::of(1);
    live_with_it("groups", |_| at_level(Level::Balanced), or_long(14, 80));
}
#[test]
fn versions_with_a_password() {
    let _alone = alone();
    let _small = SmallGroups::of(2);
    let options = |_| CreateOptions { password: "pass wörd".into(), ..at_level(Level::Fast) };
    live_with_it("locked", options, or_long(10, 60));
}
#[test]
fn versions_at_all_levels() {
    let _alone = alone();
    live_with_it("levels", |round| at_level(Level::ALL[round % 4]), or_long(12, 60));
}
#[test]
fn versions_without_mappings() {
    let _alone = alone();
    PATIENCE.text.store(0, Relaxed);
    PATIENCE.file.store(0, Relaxed);
    PATIENCE.folder.store(0, Relaxed);
    never_map(true);
    live_with_it("unmapped", |_| at_level(Level::Balanced), or_long(8, 40));
    never_map(false);
    PATIENCE.file.store(48 << 10, Relaxed);
    PATIENCE.folder.store(2 << 20, Relaxed);
    PATIENCE.text.store(64 << 20, Relaxed);
}

/// Large files: only what is new in them goes into the archive, also when they have moved, and when a part of them has.
#[test]
fn large_files() {
    let _alone = alone();
    let s = Scratch::new("large");
    let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join("in"), "large"));
    let o = at_level(Level::Balanced);
    let mut data = desk.c.make(Kind::Random, 12 << 20);
    let mut trees = Vec::new();
    let mut added = |desk: &mut Desk, what: &str| {
        trees.push(desk.settle());
        let r = good(keep(&archive, &desk.folder, &o), what);
        assert_eq!(r.bytes_packed, fs::metadata(&archive).unwrap().len());
        r.version.unwrap().added
    };
    let big = desk.folder.join("big.bin");
    desk.write(&big, &data);
    assert!(added(&mut desk, "first") > 12 << 20);
    for i in 0..10 {
        data[i << 20 | 12_345..][..100].fill(i as u8);
    }
    desk.write(&big, &data);
    let n = added(&mut desk, "ten changes");
    assert!(n < 12_000, "ten changes take {n} bytes");
    data.splice(0..0, *b"something in front");
    desk.write(&big, &data);
    let n = added(&mut desk, "something in front");
    assert!(n < 12_000, "eighteen bytes in front take {n}");
    fs::rename(&big, desk.folder.join("moved.bin")).unwrap();
    let n = added(&mut desk, "moved");
    assert!(n < 2000, "another name takes {n} bytes");
    let half = [&data[5 << 20..], &data[..3 << 20]].concat();
    desk.write(&desk.folder.join("parts.bin"), half);
    let n = added(&mut desk, "parts of it in another file");
    assert!(n < 60_000, "a file made of parts takes {n} bytes");
    let all = [&data[..], &data].concat();
    desk.write(&desk.folder.join("twice.bin"), all);
    let n = added(&mut desk, "all of it twice in another file");
    assert!(n < 60_000, "a file that has another one twice takes {n} bytes");
    for (i, tree) in trees.iter().enumerate() {
        is_as_it_was(&s, &archive, i as u32 + 1, "", tree, "large files");
    }
}

/// What has the same size and date is not even opened. What cannot be opened stays as it was, and somebody says so.
#[test]
fn only_what_has_changed_is_read() {
    let _alone = alone();
    let s = Scratch::new("locked files");
    let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join("in"), "locked files"));
    let o = at_level(Level::Balanced);
    let [a, b, c] = ["a.txt", "b.txt", "deep/c.txt"].map(|n| desk.folder.join(n));
    for p in [&a, &b, &c] {
        let text = desk.c.make(Kind::Text, 5000);
        desk.write(p, text);
    }
    let first = desk.settle();
    good(keep(&archive, &desk.folder, &o), "first");
    if keep_away_from(&a).is_none() {
        return println!("nothing keeps others from a file here");
    }
    let nobody = |p: &Path| keep_away_from(p).unwrap();
    {
        let _locked = [nobody(&a), nobody(&b), nobody(&c)];
        let r = good(keep(&archive, &desk.folder, &o), "nothing has changed");
        let v = r.version.unwrap();
        assert!(r.skipped.is_empty() && (v.read, v.files, v.left_out) == (0, 3, 0) && v.added < 100, "{v:?}");
        let r =
            good(keep(&archive, &desk.folder, &CreateOptions { read_all: true, ..o.clone() }), "all are to be read");
        assert_eq!((r.skipped.len(), r.version.unwrap().left_out), (3, 3));
    }
    is_as_it_was(&s, &archive, 3, "", &first, "what cannot be read is as it was");
    let text = desk.c.make(Kind::Text, 6000);
    desk.write(&b, text);
    let mut expected = desk.settle();
    expected.insert("b.txt".into(), first["b.txt"].clone());
    {
        let _locked = nobody(&b);
        let r = good(keep(&archive, &desk.folder, &o), "one that is locked has changed");
        assert_eq!((r.skipped.len(), r.version.unwrap().files), (1, 3));
        fails(
            keep(&archive, &desk.folder, &CreateOptions { skip_unreadable: false, ..o.clone() }),
            Errc::AccessDenied,
            "not without it",
        );
    }
    is_as_it_was(&s, &archive, 4, "", &expected, "the old content of a locked file");
    let tree = desk.settle();
    good(keep(&archive, &desk.folder, &o), "now it can be read");
    is_as_it_was(&s, &archive, 5, "", &tree, "now it can be read");
    // a change that neither size nor date tell of: only who reads everything notices
    let (mut data, time) = (load(&a), look(&desk.folder)["a.txt"].modified);
    data[100] ^= 1;
    save(&a, &data);
    io::set_folder_times(&a, time).unwrap();
    assert_eq!(good(keep(&archive, &desk.folder, &o), "in secret").version.unwrap().read, 0);
    let r = good(keep(&archive, &desk.folder, &CreateOptions { read_all: true, ..o }), "all read");
    assert!(r.version.unwrap().read > 10_000);
    is_as_it_was(&s, &archive, 7, "", &desk.settle(), "what was changed in secret");
}

/// Files that have changed while a snapshot was made have a date that says nothing.
/// Files with another date that have not changed are not stored again. Nobody may copy from the places that they had in memory, not even a byte
/// that happens to be the same.
#[test]
fn beside_files_that_stay() {
    let _alone = alone();
    let s = Scratch::new("beside");
    for level in [Level::Fast, Level::Balanced, Level::Maximum] {
        let (archive, what) = (s.join(format!("{level:?}.furl")), format!("{level:?}"));
        let mut desk = Desk::new(s.join(format!("{level:?}")), "beside");
        let [a, b, c] = ["a.dat", "b.dat", "c.dat"].map(|n| desk.folder.join(n));
        // with the byte before it that is a multiple of 16, as copies are cut to
        let (part, mut stays) = (desk.c.make(Kind::Random, 19_999), desk.c.make(Kind::Random, 30_000));
        // what stands before and behind the part is the same in both places
        (stays[0], stays[29_999]) = (b'x', b'x');
        for (path, data) in [(&a, &stays), (&b, &part[..100].to_vec()), (&c, &stays)] {
            desk.write(path, data);
        }
        let mut trees = vec![desk.settle()];
        good(keep(&archive, &desk.folder, &at_level(level)), &what);
        [&a, &c].into_iter().for_each(|x| desk.touch(x));
        desk.write(&b, [&part[..], b"x", &part].concat());
        trees.push(desk.settle());
        let added = good(keep(&archive, &desk.folder, &at_level(level)), &what).bytes_packed;
        assert!(added < 100_000, "{what}: {added} bytes, so nothing was left out");
        for (n, tree) in trees.iter().enumerate() {
            is_as_it_was(&s, &archive, n as u32 + 1, "", tree, &what);
        }
    }
}
#[test]
fn files_of_this_moment() {
    let _alone = alone();
    let s = Scratch::new("moment");
    let (archive, folder) = (s.join("a.furl"), s.join("in"));
    save(folder.join("x"), "one");
    let time = look(&folder)["x"].modified;
    good(keep(&archive, &folder, &at_level(Level::Fast)), "first");
    save(folder.join("x"), "two");
    io::set_folder_times(&folder.join("x"), time).unwrap(); // as on a disk that counts in steps of two seconds
    good(keep(&archive, &folder, &at_level(Level::Fast)), "second");
    assert_eq!(good(good(open_with(&archive, ""), "open").whole(0), "read"), b"two");
}

/// An ordinary archive that gets a snapshot keeps versions from then on, and what it had is the first one.
#[test]
fn ordinary_archives_begin_to_keep_versions() {
    let _alone = alone();
    for (round, password) in ["", "secret"].into_iter().enumerate() {
        let _small = (round == 1).then(|| SmallGroups::of(1));
        let s = Scratch::new("ordinary");
        let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join("in"), "ordinary"));
        some_files(&desk.folder, &mut desk.c, 20, 200_000);
        for p in desk.files() {
            desk.touch(&p);
        }
        let o = CreateOptions { password: password.into(), comment: "the old one".into(), ..at_level(Level::Balanced) };
        let first = desk.settle();
        good(pack(&archive, &desk.folder, &o), "an ordinary one");
        let size = fs::metadata(&archive).unwrap().len();
        assert!(good(open_with(&archive, password), "open").info().versions.is_empty());
        fails(open_at(&archive, 1, password), Errc::InvalidArgument, "it has no versions yet");
        fails(drop_versions(&archive, &[1], &o), Errc::InvalidArgument, "nor can they go");
        if !password.is_empty() {
            let wrong = CreateOptions { password: "wrong".into(), ..o.clone() };
            fails(keep(&archive, &desk.folder, &wrong), Errc::WrongPassword, "wrong password");
        }
        for _ in 0..5 {
            desk.work();
        }
        let second = desk.settle();
        let r =
            good(keep(&archive, &desk.folder, &CreateOptions { comment: String::new(), ..o.clone() }), "a snapshot");
        assert_eq!(r.version.as_ref().unwrap().number, 2);
        assert!(r.bytes_packed < size + 3_600_000, "{} bytes, and there were {size}", r.bytes_packed);
        is_as_it_was(&s, &archive, 1, password, &first, "what it had");
        is_as_it_was(&s, &archive, 2, password, &second, "what is new");
        let a = good(open_with(&archive, password), "open");
        assert_eq!(a.info().versions[0].comment, "the old one");
        assert!(a.info().comment.is_empty() && a.info().encrypted != password.is_empty());
    }
}

/// Who adds something to such an archive or takes something out makes another version.
#[test]
fn changes_are_versions() {
    let _alone = alone();
    let s = Scratch::new("changes");
    let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join("in"), "changes"));
    let o = at_level(Level::Balanced);
    some_files(&desk.folder, &mut desk.c, 15, 50_000);
    let first = desk.settle();
    good(keep(&archive, &desk.folder, &o), "first");
    save(s.join("more.txt"), "more");
    let u = UpdateRequest { add: vec![s.join("more.txt").into()], comment: Some("more".into()), ..Default::default() };
    let r = good(change(&archive, &u, &o), "add");
    assert_eq!((r.version.unwrap().number, r.files), (2, first.values().filter(|x| !x.folder).count() as u32 + 1));
    let gone = first.keys().find(|n| first[*n].folder).unwrap().clone();
    let u = UpdateRequest { remove: vec![gone.clone()], ..Default::default() };
    good(change(&archive, &u, &o), "remove");
    is_as_it_was(&s, &archive, 1, "", &first, "before");
    let mut expected: Files =
        first.iter().filter(|(_, x)| !x.folder).map(|(n, x)| (n.clone(), x.data.clone())).collect();
    expected.insert("more.txt".into(), b"more".to_vec());
    let have = |n: u32| {
        let to = s.fresh();
        good(good(open_at(&archive, n, ""), "open").extract_all(&to), "extract");
        files_in(&to)
    };
    same_files(&have(2), &expected, "with more");
    expected.retain(|n, _| !n.starts_with(&format!("{gone}/")));
    same_files(&have(3), &expected, "without a folder");
}

/// What such an archive cannot be, and what nobody can do with it.
#[test]
fn what_does_not_work() {
    let _alone = alone();
    let s = Scratch::new("wrong");
    let folder = s.join("in");
    save(folder.join("x.txt"), "x");
    let o = at_level(Level::Fast);
    for name in ["a.zip", "a.7z", "a.tar.gz", "a.furl.exe", "a.rar"] {
        fails(keep(&s.join(name), &folder, &o), Errc::InvalidArgument, name);
        assert!(!s.join(name).exists());
    }
    good(pack(s.join("a.zip"), &folder, &o), "a ZIP file");
    let before = load(s.join("a.zip"));
    fails(keep(&s.join("a.zip"), &folder, &o), Errc::InvalidArgument, "a ZIP file");
    assert!(load(s.join("a.zip")) == before);
    let archive = s.join("a.furl");
    fails(snapshot(&archive, &[], &o, NO_PROGRESS, &never()), Errc::InvalidArgument, "of nothing");
    fails(drop_versions(&archive, &[1], &o), Errc::NotFound, "no archive");
    for _ in 0..3 {
        good(keep(&archive, &folder, &o), "make");
    }
    let before = load(&archive);
    for (numbers, what) in [(&[4][..], "it does not have that one"), (&[1, 2, 3], "all of them"), (&[0], "no number")] {
        fails(drop_versions(&archive, numbers, &o), Errc::InvalidArgument, what);
        assert!(load(&archive) == before, "{what}");
    }
    fails(open_at(&archive, 4, ""), Errc::InvalidArgument, "it does not have that one");
    good(drop_versions(&archive, &[2], &o), "forget");
    good(keep(&archive, &folder, &o), "another one");
    let a = good(open_with(&archive, ""), "open");
    let numbers: Vec<u32> = a.info().versions.iter().map(|v| v.number).collect();
    assert_eq!(numbers, [1, 3, 4], "a number never comes back");
    // nothing moves under somebody who is reading
    fails(drop_versions(&archive, &[1], &o), Errc::AccessDenied, "somebody has it open");
    good(keep(&archive, &folder, &o), "but another version can come");
    good(a.check(), "and nobody notices");
    // cancelled before it has begun
    let stop = StopToken::new();
    stop.stop();
    let before = load(&archive);
    let r = snapshot(&archive, &inputs_in(&folder), &o, NO_PROGRESS, &stop);
    fails(r, Errc::Cancelled, "cancelled");
    assert!(load(&archive) == before);
}

/// Whoever makes or deletes a version can be paused at any moment.
#[test]
fn pausing() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("pause-versions"), Content::new("pause-versions"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    let _small = SmallGroups::of(2);
    let o = at_level(Level::Balanced);
    some_files(&folder, &mut c, 30, 400_000);
    let mut was = BTreeMap::new();
    for number in 1..=5 {
        save(folder.join(format!("new {number}")), c.make(Kind::Text, 900_000));
        save(folder.join("changes"), c.make(Kind::Mixed, 700_000));
        was.insert(number, files_in(&folder));
        let make = |stop: &StopToken| snapshot(&archive, &inputs_in(&folder), &o, NO_PROGRESS, stop);
        good(with_pauses(make).0, "a version with pauses");
    }
    for gone in [&[2][..], &[1, 4]] {
        good(with_pauses(|stop| forget(&archive, gone, &o, NO_PROGRESS, stop)).0, "forget with pauses");
        was.retain(|number, _| !gone.contains(number));
        for (number, files) in &was {
            let (a, to) = (good(open_at(&archive, *number, ""), "open"), s.fresh());
            good(a.extract_all(&to), "extract");
            same_files(&files_in(&to), files, &format!("version {number} without {gone:?}"));
        }
    }
}

/// Rights, links and names that Windows does not know.
#[test]
fn peculiar_files() {
    let _alone = alone();
    let s = Scratch::new("peculiar versions");
    let (archive, all, folder) = (s.join("a.furl"), s.join("all"), s.join("all/in"));
    if !add_peculiar_files(&folder, false) {
        return println!("there is nothing of that kind here");
    }
    let keep = |what: &str| {
        let r = snapshot(&archive, &[folder.clone().into()], &at_level(Level::Balanced), NO_PROGRESS, &never());
        (good(r, what).version.unwrap().read, look(&all))
    };
    let (_, first) = keep("first");
    assert_eq!(keep("nothing has changed"), (0, first.clone()));
    add_peculiar_files(&folder, true);
    let (_, second) = keep("other rights, another link");
    for (number, tree) in [(1, &first), (2, &first), (3, &second)] {
        is_as_it_was(&s, &archive, number, "", tree, "peculiar files");
    }
}

/// Several that want to add a version at the same time: every one that succeeds is there.
#[test]
fn two_at_once() {
    let _alone = alone();
    let s = Scratch::new("two");
    let archive = s.join("a.furl");
    for t in 0..4 {
        save(s.join(format!("in{t}/{t}.txt")), format!("this is {t}").repeat(1000 * t + 1));
    }
    good(keep(&archive, &s.join("in0"), &at_level(Level::Fast)), "first");
    let made = Mutex::new(BTreeMap::from([(1, 0)]));
    std::thread::scope(|scope| {
        for t in 0..4 {
            let (made, archive, folder) = (&made, &archive, s.join(format!("in{t}")));
            scope.spawn(move || {
                // Until all have had their turn, however often others were quicker: with few processors a number of tries is over in no time.
                let mut left = or_long(3, 15);
                while left != 0 {
                    match keep(archive, &folder, &at_level(Level::Fast)) {
                        Ok(r) => {
                            left -= 1;
                            assert!(made.lock().unwrap().insert(r.version.unwrap().number, t).is_none());
                        }
                        Err(e) => assert_eq!((e.code, e.os_code), (Errc::AccessDenied, IN_USE[0]), "{e}"),
                    }
                }
            });
        }
    });
    let (made, a) = (made.into_inner().unwrap(), good(open_with(&archive, ""), "open"));
    assert_eq!(made.len(), 1 + 4 * or_long(3, 15));
    let there: Vec<u32> = a.info().versions.iter().map(|v| v.number).collect();
    assert!(there.iter().eq(made.keys()), "there is {there:?}, but these have been made: {made:?}");
    for (n, t) in made {
        let a = good(open_at(&archive, n, ""), "open one");
        assert_eq!(good(a.whole(0), "read"), load(s.join(format!("in{t}/{t}.txt"))), "version {n}");
    }
}

/// What is left out of a group is empty for whoever reads it, so nothing in there may be copied from, even if its bytes are at hand while
/// the group is packed.
#[test]
fn nothing_is_copied_from_holes() {
    let _alone = alone();
    let s = Scratch::new("holes");
    let mut c = Content::new("holes");
    let mut noise = |n: usize| (0..n).map(|_| c.rng.number() as u8).collect::<Vec<u8>>();
    let (block, end) = (noise(20_000), noise(100));
    let whole = |archive: &Path, what: &str| good(good(open_with(archive, ""), what).check(), what);
    for level in [Level::Fast, Level::Balanced, Level::Maximum] {
        let (o, archive) = (at_level(level), s.join(format!("{level:?}.furl")));
        // A file has moved, so an earlier version has all of it. The one behind it has a block twice, and in front of the second one stands
        // what the first file ends with: the copy goes back as far as it can.
        let folder = s.join(format!("moved at {level:?}"));
        save(folder.join("a.dat"), [&noise(30_000)[..], &end].concat());
        good(keep(&archive, &folder, &o), "first");
        fs::rename(folder.join("a.dat"), folder.join("b1.dat")).unwrap();
        save(folder.join("b2.dat"), [&block[..], &end, &block].concat());
        good(keep(&archive, &folder, &o), "moved");
        whole(&archive, &format!("{level:?}: a file has moved"));

        // One file is a copy of another, which goes, together with one that is large enough for the group to be packed again.
        let archive = s.join(format!("{level:?}, forgotten.furl"));
        let folder = s.join(format!("forgotten at {level:?}"));
        save(folder.join("a.dat"), &block);
        save(folder.join("b.dat"), [&noise(50)[..], &block, &noise(50)].concat());
        save(folder.join("c.dat"), noise(200_000));
        good(keep(&archive, &folder, &o), "both");
        fs::remove_file(folder.join("a.dat")).unwrap();
        fs::remove_file(folder.join("c.dat")).unwrap();
        good(keep(&archive, &folder, &o), "one");
        whole(&archive, &format!("{level:?}: before"));
        let size = good(drop_versions(&archive, &[1], &o), "forget").bytes_packed;
        assert!(size < 60_000, "{level:?}: {size} bytes are left, so nothing was packed again");
        whole(&archive, &format!("{level:?}: a file is gone from which another one was copied"));
    }
}

/// All that is still needed of a group can be copies from earlier ones. Up to 1.5.2 nobody could take out such versions.
#[test]
fn groups_with_nothing_of_their_own() {
    let _alone = alone();
    let s = Scratch::new("nothing");
    for level in Level::ALL {
        let what = &format!("{level:?}")[..];
        let (archive, mut desk) = (s.join(format!("{what}.furl")), Desk::new(s.join(what), "nothing"));
        let o = at_level(level);
        let [old, new, part] = ["old.dat", "new.dat", "part.dat"].map(|n| desk.folder.join(n));
        let data = desk.c.make(Kind::Random, 1_000_000);
        desk.write(&old, &data);
        good(keep(&archive, &desk.folder, &o), what);
        let more = desk.c.make(Kind::Random, 400_000);
        desk.write(&new, more);
        desk.write(&part, &data[300_000..]);
        good(keep(&archive, &desk.folder, &o), what);
        fs::remove_file(&new).unwrap();
        let tree = desk.settle();
        good(keep(&archive, &desk.folder, &o), what);
        let size = good(drop_versions(&archive, &[2], &o), what).bytes_packed;
        assert!(size < 1_020_000, "{what}: {size} bytes are left");
        is_as_it_was(&s, &archive, 3, "", &tree, what);
    }
}

/// Behind the contents of packed files lie notes about their packers. A file can go on with the same byte by chance, but nobody may copy from there:
/// that would nail the notes to their place, and versions could not be taken out any more.
#[test]
fn notes_are_nobodys_neighbours() {
    let _alone = alone();
    let s = Scratch::new("notes");
    for level in [Level::Balanced, Level::Maximum] {
        let what = &format!("{level:?}")[..];
        let (archive, mut desk) = (s.join(format!("{what}.furl")), Desk::new(s.join(what), "notes"));
        let o = at_level(level);
        // with that byte they are a multiple of four, or it would be cut off again
        let digits: Vec<u8> = (0..150_003).map(|_| b"0123456789abcdef"[desk.c.rng.below(16)]).collect();
        let packed = Wrap::Gzip.around(&Packer::usual(0).pack(&digits, &mut desk.c.rng), &digits, &mut desk.c.rng);
        let noise = desk.c.make(Kind::Random, 300_000);
        desk.write(&desk.folder.join("packed.gz"), packed);
        desk.write(&desk.folder.join("noise.dat"), &noise);
        good(keep(&archive, &desk.folder, &o), what);
        // one of them is the first byte of the notes
        for (b, more) in (0..=255u8).zip(noise.chunks(100)) {
            desk.write(&desk.folder.join(format!("{b}.txt")), [&digits[..], &[b], more].concat());
        }
        fs::remove_file(desk.folder.join("noise.dat")).unwrap();
        let tree = desk.settle();
        let before = good(keep(&archive, &desk.folder, &o), what).bytes_packed;
        let size = good(drop_versions(&archive, &[1], &o), what).bytes_packed;
        assert!(size + 290_000 < before, "{what}: {before} bytes before, {size} now");
        is_as_it_was(&s, &archive, 2, "", &tree, what);
    }
}

/// What is packed inside of a file is remembered like a file, and looked up like one: whether it comes packed first or plain, and whoever has packed it.
#[test]
fn contents_of_packed_files_are_known() {
    let _alone = alone();
    let s = Scratch::new("contents");
    let mut c = Content::new("contents");
    let digits: Vec<u8> = (0..400_000).map(|_| b"0123456789abcdef"[c.rng.below(16)]).collect();
    let mut packed =
        |manner: usize, wrap: Wrap| wrap.around(&Packer::usual(manner).pack(&digits, &mut c.rng), &digits, &mut c.rng);
    let (one, other) = (packed(0, Wrap::Gzip), packed(1, Wrap::Zip));
    let all = [("plain.txt", &digits), ("one.gz", &one), ("other.zip", &other)];
    let ways = [(1, 0), (0, 1), (1, 2), (2, 1)];
    for (level, (first, second)) in [Level::Balanced, Level::Maximum].into_iter().flat_map(|l| ways.map(|w| (l, w))) {
        let what = format!("{level:?}, {} and then {}", all[first].0, all[second].0);
        let (folder, archive) = (s.fresh(), s.fresh().join("a.furl"));
        let o = at_level(level);
        save(folder.join(all[first].0), all[first].1);
        let v = good(keep(&archive, &folder, &o), &what).version.unwrap();
        assert!(v.added > 200_000, "{what}: {} bytes for half a byte from each of 400,000", v.added);
        save(folder.join(all[second].0), all[second].1);
        let v = good(keep(&archive, &folder, &o), &what).version.unwrap();
        assert!(v.added < 20_000, "{what}: the second one adds {} bytes", v.added);
        // under another name
        fs::rename(folder.join(all[second].0), folder.join("renamed")).unwrap();
        let v = good(keep(&archive, &folder, &o), &what).version.unwrap();
        assert!(v.added < 1_000, "{what}: {} bytes for another name", v.added);
        // nothing is left of the first one but what the second one needs
        fs::remove_file(folder.join(all[first].0)).unwrap();
        good(keep(&archive, &folder, &o), &what);
        let left = good(drop_versions(&archive, &[1, 2, 3], &o), &what).bytes_packed;
        assert!(left < 260_000, "{what}: {left} bytes are left");
        good(good(open_with(&archive, ""), &what).check(), &what);
        save(folder.join(all[first].0), all[first].1);
        let v = good(keep(&archive, &folder, &o), &what).version.unwrap();
        assert!(v.added < 20_000, "{what}: {} bytes after versions have gone", v.added);
        good(good(open_with(&archive, ""), &what).check(), &what);
    }
}

/// Cases that have nothing to do with each other: most of their time they wait for the disk.
fn side_by_side<T: Sync>(cases: &[T], look: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some(case) = cases.get(next.fetch_add(1, Relaxed)) {
            look(case);
        }
    };
    std::thread::scope(|s| (0..8).for_each(|_| _ = s.spawn(work)));
}

/// The power fails while a version is written. What has reached the disk by then is any part of it, but the page that makes it count comes
/// last. Or that page itself is torn.
#[test]
fn torn_writes() {
    let _alone = alone();
    let s = Scratch::new("torn");
    for password in ["", "secret"] {
        let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join(format!("in{password}")), "torn"));
        let o = CreateOptions { password: password.into(), ..at_level(Level::Balanced) };
        some_files(&desk.folder, &mut desk.c, 12, 60_000);
        let mut trees = vec![desk.settle()];
        good(keep(&archive, &desk.folder, &o), "first");
        for round in 0..or_long(4, 20) {
            let before = load(&archive);
            for _ in 0..4 {
                desk.work();
            }
            trees.push(desk.settle());
            let number = good(keep(&archive, &desk.folder, &o), "make").version.unwrap().number;
            let after = load(&archive);
            // the first sectors that differ are those of the page
            let page = (0..after.len()).find(|&i| before.get(i) != Some(&after[i])).unwrap() / 4096;
            assert!((1..3).contains(&page), "only a page is written over");
            let old = before.len();
            assert!(
                before[..page * 4096] == after[..page * 4096]
                    && before[(page + 1) * 4096..] == after[(page + 1) * 4096..old]
            );
            let mut cases = Vec::new();
            for i in 0..or_long(8, 40) {
                let what = format!("password {password:?}, round {round}, case {i}");
                let torn = i % 2 == 0;
                let mut bytes = before.clone();
                bytes.extend_from_slice(&after[old..]);
                if !torn {
                    // some of the new sectors are there, others not, and the file may be shorter
                    for sector in bytes[old..].chunks_mut(512) {
                        match desk.c.rng.below(4) {
                            0 => sector.fill(0),
                            1 => sector.iter_mut().for_each(|b| *b = desk.c.rng.number() as u8),
                            _ => {}
                        }
                    }
                    bytes.truncate(old + desk.c.rng.below(after.len() - old + 1));
                } else {
                    // all data, and some sectors of the page
                    let mut whole = true;
                    for k in (0..4096).step_by(512) {
                        let place = page * 4096 + k..page * 4096 + k + 512;
                        if before[place.clone()] != after[place.clone()] {
                            match desk.c.rng.below(3) {
                                0 => whole = false,
                                1 => {
                                    bytes[place].iter_mut().for_each(|b| *b = desk.c.rng.number() as u8);
                                    whole = false;
                                }
                                _ => bytes[place.clone()].copy_from_slice(&after[place]),
                            }
                        }
                    }
                    if whole {
                        continue;
                    }
                }
                let n = 1 + desk.c.rng.below(number as usize - 1) as u32;
                cases.push((what, bytes, n));
            }
            side_by_side(&cases, |(what, bytes, n)| {
                let bad = s.fresh().join("torn.furl");
                save(&bad, bytes);
                let a = good(open_with(&bad, password), what);
                assert_eq!(a.info().versions.len() as u32, number - 1, "{what}");
                assert!(!a.info().damaged, "{what}: it is not damage");
                drop(a);
                is_as_it_was(&s, &bad, *n, password, &trees[*n as usize - 1], what);
                // and life goes on
                let r = good(keep(&bad, &desk.folder, &o), what);
                assert_eq!(r.version.unwrap().number, number, "{what}");
                assert!(r.skipped.is_empty() && fs::metadata(&bad).unwrap().len() == r.bytes_packed, "{what}");
                is_as_it_was(&s, &bad, number, password, &trees[number as usize - 1], what);
                remove_all(bad.parent().unwrap()).unwrap();
            });
        }
        fs::remove_file(&archive).unwrap();
    }
}

/// Damage anywhere: either it does not matter for a version, or that is not called good.
#[test]
fn damage_is_found() {
    let _alone = alone();
    let s = Scratch::new("damage");
    let (archive, mut desk) = (s.join("a.furl"), Desk::new(s.join("in"), "damage"));
    let o = at_level(Level::Balanced);
    some_files(&desk.folder, &mut desk.c, 12, 60_000);
    let mut trees = vec![desk.settle()];
    good(keep(&archive, &desk.folder, &o), "first");
    for _ in 0..3 {
        for _ in 0..3 {
            desk.work();
        }
        trees.push(desk.settle());
        good(keep(&archive, &desk.folder, &o), "make");
    }
    let bytes = load(&archive);
    let mut place = |i: usize| if i % 3 == 0 { desk.c.rng.below(3 * 4096) } else { desk.c.rng.below(bytes.len()) };
    let places: Vec<usize> = (0..or_long(60, 1000)).map(&mut place).collect();
    let cases: Vec<(usize, u32)> = places.into_iter().map(|at| (at, desk.c.rng.below(8) as u32)).collect();
    side_by_side(&cases, |&(at, bit)| {
        let mut b = bytes.clone();
        b[at] ^= 1 << bit;
        let bad = s.fresh().join("bad.furl");
        save(&bad, &b);
        let Ok(a) = open_with(&bad, "") else { return };
        let all_good = a.check().is_ok();
        assert!(!a.info().damaged || !all_good, "damage at {at} is passed over");
        let there: Vec<u32> = a.info().versions.iter().map(|v| v.number).collect();
        drop(a);
        for n in there {
            let to = s.fresh();
            let r = open_at(&bad, n, "").and_then(|a| a.extract_all(&to));
            if r.is_ok_and(|r| r.skipped.is_empty()) {
                same(&trees[n as usize - 1], &look(&to), &format!("damage at {at}, version {n}"));
            } else {
                assert!(!all_good, "damage at {at}: the test has not found it");
            }
            remove_all(&to).unwrap();
        }
        remove_all(bad.parent().unwrap()).unwrap();
    });
}

/// The same contents can have one name in one version and another one in the next, and then both of them. In the archive they lie at one place, and only one file of a version can have that.
#[test]
fn names_that_come_back() {
    let _alone = alone();
    let s = Scratch::new("names-come-back");
    let (archive, folder) = (s.join("a.furl"), s.join("in"));
    let mut c = Content::new("names-come-back");
    // a small one, and one that has fingerprints
    let data = [c.make(Kind::Text, 40_000), c.make(Kind::Code, 400_000)];
    let mut desk = Desk::new(folder.clone(), "names-come-back");
    let name = |i: usize, name: &str| folder.join(format!("{name} {i}"));
    for (i, data) in data.iter().enumerate() {
        desk.write(&name(i, "sub/old"), data);
        desk.write(&name(i, "other"), format!("something else {i}"));
    }
    let inputs = [Input::from(folder.join("sub")), folder.join("other 0").into(), folder.join("other 1").into()];
    let new = [Input::from(folder.join("new 0")), folder.join("new 1").into()];
    let keep = |inputs: &[Input], what: &str| {
        let r = good(snapshot(&archive, inputs, &at_level(Level::Balanced), NO_PROGRESS, &never()), what);
        let a = good(open_with(&archive, ""), what);
        good(a.check(), what);
        let to = s.fresh();
        good(a.extract_all(&to), what);
        (r, files_in(&to))
    };
    let all = |names: &[&str]| -> Files {
        let one = |name: &str, i: usize| {
            (
                format!("{name} {i}"),
                if name == "other" { format!("something else {i}").into_bytes() } else { data[i].clone() },
            )
        };
        names.iter().flat_map(|name| [one(name, 0), one(name, 1)]).collect()
    };
    for (way, what) in
        ["renamed, and copied back", "copied back while the new one is out of reach", "copied back into what stays"]
            .iter()
            .enumerate()
    {
        _ = fs::remove_file(&archive);
        same_files(&keep(&inputs, what).1, &all(&["sub/old", "other"]), what);
        for i in 0..2 {
            fs::rename(name(i, "sub/old"), name(i, "new")).unwrap(); // with its date
        }
        let both = [&inputs[..], &new[..]].concat();
        same_files(&keep(&both, what).1, &all(&["new", "other"]), what);
        let before = fs::metadata(&archive).unwrap().len();
        // a copy has the date of the original
        for i in 0..2 {
            save(name(i, "sub/old"), &data[i]);
            let date = fs::metadata(name(i, "new")).unwrap().modified().unwrap();
            fs::File::options().write(true).open(name(i, "sub/old")).unwrap().set_modified(date).unwrap();
        }
        let now = match way {
            0 => keep(&both, what).1,
            1 => {
                (0..2).for_each(|i| fs::rename(name(i, "new"), s.join(format!("away {i}"))).unwrap());
                let (r, now) = keep(&both, what);
                assert!(r.stale.is_some(), "{what}");
                (0..2).for_each(|i| fs::rename(s.join(format!("away {i}")), name(i, "new")).unwrap());
                now
            }
            _ => {
                let add = UpdateRequest { add: vec![folder.join("sub").into()], ..Default::default() };
                good(update(&archive, &add, &at_level(Level::Balanced), NO_PROGRESS, &never()), what);
                let to = s.fresh();
                good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), what);
                files_in(&to)
            }
        };
        same_files(&now, &all(&["sub/old", "new", "other"]), what);
        let grown = fs::metadata(&archive).unwrap().len() - before;
        assert!(grown < 1000, "{what}: {grown} bytes more for what is in there already");
        (0..2).for_each(|i| fs::remove_file(name(i, "new")).unwrap());
    }
}
/// The listing of a folder breaks off in the middle, as when a connection is lost. Nobody knows what else is in there, so nothing in it has been deleted, and no version may go now. What is new is only in
/// the next version if somebody has seen it. In which order folders are listed is up to the disk.
#[test]
fn a_listing_that_breaks_off() {
    let _alone = alone();
    let old = files(
        ["a", "b", "k", "y", "z", "deep/er/x", "deep/one"]
            .map(|name| (format!("in/{name}"), format!("the old {name}"))),
    );
    for (broken, folder) in [("k", "in"), ("one", "in/deep"), ("er", "in/deep")] {
        for ordinary in [false, true] {
            let what = format!("at {broken}, ordinary: {ordinary}");
            let s = Scratch::new("breaks-off");
            let (archive, input) = (s.join("v.furl"), [Input::from(s.join("in"))]);
            old.iter().for_each(|(name, data)| save(s.join(name), data));
            let o = at_level(Level::Fast);
            good(
                if ordinary {
                    make(&archive, &input, &o)
                } else {
                    snapshot(&archive, &input, &o, NO_PROGRESS, &never())
                },
                &what,
            );
            // some come, some go, some change
            for name in ["c", "x", "deep/new"] {
                save(s.join("in").join(name), "new");
            }
            for name in ["b", "y", "deep/er/x"] {
                fs::remove_file(s.join("in").join(name)).unwrap();
            }
            save(s.join("in/a"), "a has changed");
            save(s.join("in/z"), "z has changed");
            let now =
                files_in(&s.join("in")).into_iter().map(|(name, data)| (format!("in/{name}"), data)).collect::<Files>();
            let contents = |number: u32| {
                let to = s.fresh();
                good(good(open_at(&archive, number, ""), &what).extract_all(&to), &what);
                files_in(&to)
            };
            let listing = BrokenListing::at(broken);
            let r = good(snapshot(&archive, &input, &o, NO_PROGRESS, &never()), &what);
            drop(listing);
            let told: Vec<&Path> = r.skipped.iter().map(|x| &*x.path).collect();
            assert_eq!(told, [s.join(folder)], "{what}: {:?}", r.skipped);
            assert_eq!(r.stale, Some(s.join(folder)), "{what}: versions could go now");
            same_files(&contents(1), &old, &what);
            let there = contents(2);
            for (name, data) in &there {
                assert!([old.get(name), now.get(name)].contains(&Some(data)), "{what}: where does {name} come from?");
            }
            for name in old.keys() {
                let is_known = !name.starts_with(&format!("{folder}/"));
                let is_gone = is_known && !now.contains_key(name);
                assert_eq!(there.contains_key(name), !is_gone, "{what}: {name}");
                assert!(!is_known || there.get(name) == now.get(name), "{what}: {name} could be read");
            }
            // what lies elsewhere is as it is now
            assert!(
                now.iter().all(|(name, data)| name.starts_with(&format!("{folder}/")) || there[name] == *data),
                "{what}"
            );
            // once more, and everything is known
            let r = good(snapshot(&archive, &input, &o, NO_PROGRESS, &never()), &what);
            assert!(r.stale.is_none() && r.skipped.is_empty(), "{what}: {:?}", r.skipped);
            same_files(&contents(3), &now, &what);
            good(drop_versions(&archive, &[1, 2], &o), &what);
            same_files(&contents(3), &now, &what);
        }
    }
}

/// Somebody leaves out a folder by its name, but at that moment nobody can look where it lies. The last good copy of everything else stays, and that folder goes.
#[test]
fn left_out_of_a_missing_folder() {
    let _alone = alone();
    let (s, exclude) = (Scratch::new("missing-omitted"), vec!["omitted".to_string(), "*.tmp".into()]);
    let options = CreateOptions { exclude, ..at_level(Level::Fast) };
    // one that is called like that itself, but in the archive only
    let inputs = [input(s.join("in"), ""), input(s.join("other"), "back/omitted")];
    for name in
        ["in/a", "in/omitted/b", "in/sub/omitted/deep/c", "in/sub/d.tmp", "in/sub/e", "other/f", "other/x/omitted/g"]
    {
        save(s.join(name), name);
    }
    let archive = s.join("a.furl");
    good(snapshot(&archive, &inputs, &at_level(Level::Fast), NO_PROGRESS, &never()), "all of it");
    for x in ["in", "other"] {
        fs::rename(s.join(x), s.join(format!("{x} is away"))).unwrap();
    }
    for round in 0..2 {
        let r = good(snapshot(&archive, &inputs, &options, NO_PROGRESS, &never()), "nothing is there");
        assert_eq!((r.stale, r.skipped.len()), (Some(s.join("in")), 2), "{round}");
        let a = good(open_with(&archive, ""), "open");
        let names: Vec<_> = a.entries().iter().map(|e| &e.path[..]).collect();
        let want = ["back/omitted", "back/omitted/f", "back/omitted/x", "in", "in/a", "in/sub", "in/sub/e"];
        assert_eq!(names, want, "{round}");
    }
}
/// The same with what is there, but cannot be read: a file that somebody has open, or the rest of a folder whose listing breaks off.
#[test]
fn another_way_to_what_nobody_can_read() {
    let _alone = alone();
    for (broken, copy) in [(false, false), (true, false), (false, true)] {
        let s = Scratch::new("other-way");
        ["in/own", "shared/a", "shared/file", "shared/more/deep"].iter().for_each(|name| save(s.join(name), name));
        ["first", "second"].iter().for_each(|name| fs::create_dir(s.join(name)).unwrap());
        if HAS_LINKS || !link_to(&s.join("first"), &s.join("in/m")) {
            return println!("Links go into archives as links here, or nobody may make any");
        }
        ["first/x", "second/x"].iter().for_each(|link| assert!(link_to(&s.join("shared"), &s.join(link))));
        let archive = s.join("a.furl");
        let shot = |what: &str, breaks_off: bool| {
            let inputs = [s.join("in").into()];
            let listing = breaks_off.then(|| BrokenListing::at("file"));
            let r = good(snapshot(&archive, &inputs, &at_level(Level::Fast), NO_PROGRESS, &never()), what);
            drop(listing);
            let to = s.fresh();
            good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), what);
            (r.stale.is_some(), files_in(&to))
        };
        assert_eq!(shot("one way", false).1.len(), 4);
        assert!(link_to(&s.join("second"), &s.join("in/a")));
        if copy {
            save(s.join("in/copy"), "shared/file"); // this gets the place of the old one
        }
        let lock = if broken { None } else { keep_away_from(&s.join("shared/file")) };
        for round in 0..2 {
            let what = format!("another way, broken {broken}, copy {copy}, round {round}");
            let (stale, there) = shot(&what, broken);
            let all: BTreeSet<&[u8]> = there.values().map(|x| &x[..]).collect();
            for name in ["in/own", "shared/a", "shared/file", "shared/more/deep"] {
                assert!(all.contains(name.as_bytes()), "{what}: the last copy of {name} is gone, stale: {stale}");
            }
            // after that nothing is lost with the version before: its contents are there as a copy
            assert!(stale || (copy && round == 1), "{what}: versions could go now");
        }
        drop(lock);
        let (stale, mut there) = shot("all of it can be read", false);
        assert_eq!(there.remove("in/copy").is_some(), copy);
        assert!(
            !stale && there.keys().eq(["in/a/x/a", "in/a/x/file", "in/a/x/more/deep", "in/own"]),
            "{:?}",
            there.keys()
        );
    }
}
/// Two ways lead to the same place, and only one of them is followed. If that is the other one this time, and a drive in there is gone, the version before has its files under a name where nobody looks.
#[test]
fn links_that_lead_to_the_same_place() {
    let _alone = alone();
    let s = Scratch::new("same-place");
    ["in/own", "shared/file", "drive/letter", "drive/folder/deep"].iter().for_each(|name| save(s.join(name), name));
    ["first", "second"].iter().for_each(|name| fs::create_dir(s.join(name)).unwrap());
    if HAS_LINKS || !link_to(&s.join("first"), &s.join("in/m")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    for (link, there) in [
        ("first/x", "shared"),
        ("second/x", "shared"),
        ("shared/letter", "drive/letter"),
        ("shared/folder", "drive/folder"),
    ] {
        assert!(link_to(&s.join(there), &s.join(link)), "{link}");
    }
    let archive = s.join("a.furl");
    let shot = |what: &str| {
        let inputs = [s.join("in").into()];
        let r = good(snapshot(&archive, &inputs, &at_level(Level::Fast), NO_PROGRESS, &never()), what);
        let to = s.fresh();
        good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), what);
        (r.stale, files_in(&to))
    };
    let below = |way: &str| {
        files([
            ("in/own".to_string(), "in/own"),
            (format!("in/{way}/x/file"), "shared/file"),
            (format!("in/{way}/x/letter"), "drive/letter"),
            (format!("in/{way}/x/folder/deep"), "drive/folder/deep"),
        ])
    };
    assert_eq!(shot("one way"), (None, below("m")));
    // another one whose name comes first
    assert!(link_to(&s.join("second"), &s.join("in/a")));
    fs::rename(s.join("drive"), s.join("unplugged")).unwrap();
    for _ in 0..2 {
        let (stale, now) = shot("another way, and the drive is gone");
        let mut want = below("m");
        want.remove("in/m/x/file");
        want.insert("in/a/x/file".into(), b"shared/file".to_vec());
        same_files(&now, &want, "the drive is gone");
        assert!(stale.is_some());
    }
    fs::rename(s.join("unplugged"), s.join("drive")).unwrap();
    assert_eq!(shot("it is back"), (None, below("a")));
}
/// Somebody says no to one link while nobody can follow another. That is no answer about the other one: what it led to is still in the new version, and the versions before have to stay.
#[test]
fn links_out_of_reach_while_somebody_is_asked() {
    let _alone = alone();
    let s = Scratch::new("out-of-reach");
    ["drive/file", "drive/folder/deep", "in/own", "else/new"].iter().for_each(|name| save(s.join(name), name));
    if HAS_LINKS || !link_to(&s.join("drive/file"), &s.join("in/to a file")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    assert!(link_to(&s.join("drive/folder"), &s.join("in/to a folder")));
    let archive = s.join("a.furl");
    let shot = |answer: AboutLinks, right: &[&str]| {
        let right: Vec<PathBuf> = right.iter().map(|name| s.join(name)).collect();
        let ask = LinksOutside::Ask(Arc::new(move |links: &[LinkOutside], _| {
            assert!(links.iter().map(|x| &x.path).eq(&right), "{links:?}");
            answer
        }));
        let options = CreateOptions { links_outside: ask, ..at_level(Level::Fast) };
        let r = good(snapshot(&archive, &[s.join("in").into()], &options, NO_PROGRESS, &never()), "a snapshot");
        let to = s.fresh();
        good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), "extract");
        (r.stale, r.skipped.len(), files_in(&to))
    };
    let all =
        files([("in/own", "in/own"), ("in/to a file", "drive/file"), ("in/to a folder/deep", "drive/folder/deep")]);
    let both = ["in/to a file", "in/to a folder"];
    assert_eq!(shot(AboutLinks::Follow, &both), (None, 0, all.clone()));
    // the drive is unplugged, and there is something else to ask about
    fs::rename(s.join("drive"), s.join("unplugged")).unwrap();
    assert!(link_to(&s.join("else"), &s.join("in/unrelated")));
    for answer in [AboutLinks::LeaveOut, AboutLinks::LeaveOut, AboutLinks::Follow] {
        let (stale, skipped, now) = shot(answer, &["in/unrelated"]);
        let mut want = all.clone();
        if answer == AboutLinks::Follow {
            want.insert("in/unrelated/new".into(), b"else/new".to_vec());
        }
        same_files(&now, &want, &format!("{answer:?}"));
        assert!(stale.is_some_and(|x| x == s.join(both[0])) && skipped == 2, "{answer:?}: {skipped}");
    }
    // it is there again, and now they are among those that somebody says no to
    fs::rename(s.join("unplugged"), s.join("drive")).unwrap();
    let all_three = [both[0], both[1], "in/unrelated"];
    assert_eq!(shot(AboutLinks::LeaveOut, &all_three), (None, 0, files([("in/own", "in/own")])));
}
/// A drive can go away in the middle of a snapshot. Then its files are not deleted, but out of reach.
#[test]
fn links_and_a_drive_that_goes_meanwhile() {
    let _alone = alone();
    let s = Scratch::new("goes-away");
    ["in/changes", "in/stays", "in/sub/goes", "far/file"].iter().for_each(|name| save(s.join(name), name));
    if HAS_LINKS || !link_to(&s.join("far/file"), &s.join("in/to a file")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    // a folder that is packed itself, and once more through a link
    save(s.join("beside/deep"), "beside/deep");
    assert!(link_to(&s.join("beside"), &s.join("in/way")));
    let (archive, inputs) = (s.join("a.furl"), [Input::from(s.join("in")), s.join("beside").into()]);
    good(snapshot(&archive, &inputs, &at_level(Level::Fast), NO_PROGRESS, &never()), "the first one");
    save(s.join("in/changes"), "another text");
    save(s.join("in/new"), "new");
    // everything has been listed, and somebody is asked about the link
    let (one, folder, away) = (s.join("in/sub/goes"), s.join("in"), s.join("away"));
    let ask = |what: &'static str| {
        let (one, folder, away) = (one.clone(), folder.clone(), away.clone());
        LinksOutside::Ask(Arc::new(move |_: &[LinkOutside], _| {
            match what {
                "a file" => fs::remove_file(&one).unwrap(),
                "what a link leads to" => fs::rename(folder.with_file_name("beside"), &away).unwrap(),
                _ => fs::rename(&folder, &away).unwrap(),
            }
            AboutLinks::LeaveOut
        }))
    };
    let shot = |what: &'static str| {
        let options = CreateOptions { links_outside: ask(what), read_all: true, ..at_level(Level::Fast) };
        let r = good(snapshot(&archive, &inputs, &options, NO_PROGRESS, &never()), what);
        let a = good(open_with(&archive, ""), what);
        let all = a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder());
        (r.stale, r.skipped.len(), all.map(|(i, e)| (e.path.clone(), a.whole(i).unwrap())).collect::<Files>())
    };
    let (stale, skipped, now) = shot("a drive");
    let beside = [("beside/deep", "beside/deep"), ("in/way/deep", "beside/deep")];
    let with = |more: &[(&str, &str)]| files(beside.iter().chain(more).copied());
    let old = [("in/changes", "in/changes"), ("in/stays", "in/stays"), ("in/sub/goes", "in/sub/goes")];
    same_files(&now, &with(&old), "a drive");
    assert!(stale.is_some_and(|x| x.starts_with(&folder)) && skipped == 5, "{skipped}");
    fs::rename(&away, &folder).unwrap();
    // the link is still there, but nothing behind it
    let new = [("in/changes", "another text"), ("in/new", "new"), ("in/stays", "in/stays")];
    let (stale, skipped, now) = shot("what a link leads to");
    same_files(&now, &with(&[&new[..], &old[2..]].concat()), "what a link leads to");
    assert!(stale.is_some() && skipped == 2, "{skipped}");
    fs::rename(&away, s.join("beside")).unwrap();
    // but a file is deleted if its folder is still there
    let (stale, skipped, now) = shot("a file");
    same_files(&now, &with(&new), "a file");
    assert_eq!((stale, skipped), (None, 1));
}

// ---- all of it together

fn real(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}
fn is_left_out(name: &str, exclude: &[String]) -> bool {
    exclude.iter().any(|x| x == name || x.strip_prefix('*').is_some_and(|end| name.ends_with(end)))
}
/// Behind the name of an input, which counts whatever it is called.
fn has_left_out(name: &str, exclude: &[String]) -> bool {
    name.split('/').skip(1).any(|x| is_left_out(x, exclude))
}

/// Folders on several drives, with links between all of them. The first two are packed.
const DRIVES: [&str; 4] = ["one", "two", "far", "else"];
const PACKED: [&str; 2] = ["one", "two"];
struct World {
    s: Scratch,
    /// Its folder, as it is really called.
    root: PathBuf,
    c: Content,
    /// Those that are none of links, below `s`, also while their drive is away.
    folders: Vec<PathBuf>,
    /// No two files ever have the same in them, so that everything in an archive says where it comes from.
    files: BTreeMap<PathBuf, Vec<u8>>,
    links: Vec<PathBuf>,
    /// All names of the archive.
    itself: Vec<PathBuf>,
    count: usize,
    story: String,
    /// How often something was kept, and why.
    kept: BTreeMap<&'static str, usize>,
}
/// How a snapshot was made, and what became of it.
struct Shot {
    exclude: Vec<String>,
    /// None: all links are followed. Otherwise the places outside to which somebody has agreed to go.
    agreed: Option<BTreeSet<PathBuf>>,
    /// Nobody was asked, and nothing outside was wanted.
    stays_inside: bool,
    /// Somebody was shown some links, and wanted none of them.
    declined: bool,
    /// A file that somebody else had open.
    locked: Option<PathBuf>,
    /// A drive went away when the files had been listed. It is back now.
    in_between: bool,
    /// Folders whose listing broke off in the middle.
    broken: Vec<PathBuf>,
    stats: Stats,
}
/// What there is to say about a name that the version before has.
#[derive(Debug, PartialEq)]
enum State {
    There,
    Deleted,
    /// Out of reach, and it may be back tomorrow.
    Away,
    /// Behind a link that nobody follows this time.
    Declined,
}
impl World {
    fn new(round: usize) -> Self {
        let (s, c) = (Scratch::new("world"), Content::new(&format!("world {round}")));
        let root = real(s.path()).unwrap();
        let (files, story) = (BTreeMap::new(), format!("world {round}"));
        let mut w = Self {
            s,
            root,
            c,
            folders: Vec::new(),
            files,
            links: Vec::new(),
            itself: Vec::new(),
            count: 0,
            story,
            kept: BTreeMap::new(),
        };
        for drive in DRIVES {
            fs::create_dir(w.s.join(drive)).unwrap();
            w.folders.push(drive.into());
            for _ in 0..2 {
                w.add_folder(drive.into());
            }
        }
        for _ in 0..12 {
            w.write();
        }
        for _ in 0..w.c.rng.below(12) {
            w.link();
        }
        w
    }
    fn is_there(&self, path: &Path) -> bool {
        self.s.join(path.iter().next().unwrap()).exists()
    }
    /// One of those that can be reached.
    fn pick(&mut self, from: &[PathBuf]) -> Option<PathBuf> {
        let there: Vec<_> = from.iter().filter(|x| self.is_there(x)).cloned().collect();
        if there.is_empty() { None } else { Some(self.c.rng.pick(&there).clone()) }
    }
    fn a_folder(&mut self) -> Option<PathBuf> {
        self.pick(&self.folders.clone())
    }
    fn a_file(&mut self) -> Option<PathBuf> {
        self.pick(&self.files.keys().cloned().collect::<Vec<_>>())
    }
    fn tell(&mut self, what: &str) {
        self.story += "; ";
        self.story += what;
    }
    fn add_folder(&mut self, into: PathBuf) {
        let folder = into.join(*self.c.rng.pick(&["a", "b", "omitted"]));
        if fs::create_dir(self.s.join(&folder)).is_ok() {
            self.tell(&format!("+ {}", folder.display()));
            self.folders.push(folder);
        }
    }
    /// A new file, or an old one that changes.
    fn write(&mut self) {
        let Some(folder) = self.a_folder() else { return };
        let file = folder.join(*self.c.rng.pick(&["x", "y", "z.tmp"]));
        self.count += 1;
        let data = format!("{} of {}", self.count, file.display()).into_bytes();
        save(self.s.join(&file), &data);
        // some are read again because they may have changed a moment ago, and others are not
        if self.c.rng.one_in(2) {
            io::set_folder_times(&self.s.join(&file), YEAR_2020 + self.count as u64 * 10_000_000).unwrap();
        }
        self.tell(&format!("{}: {}", file.display(), self.count));
        self.files.insert(file, data);
    }
    fn link(&mut self) {
        let Some(folder) = self.a_folder() else { return };
        self.count += 1;
        let link = folder.join(format!("l{}", self.count));
        let to = match self.c.rng.below(4) {
            0 => self.a_file(),
            1 => Some(PathBuf::from("nowhere")),
            _ => self.a_folder(),
        };
        let Some(to) = to else { return };
        let (there, at) = (self.s.join(&to), self.s.join(&link));
        let is_folder = there.is_dir();
        assert!(if is_folder && self.c.rng.one_in(2) { junction_to(&there, &at) } else { link_to(&there, &at) });
        self.tell(&format!("{} -> {}", link.display(), to.display()));
        self.links.push(link);
    }
    /// Something happens on the disk.
    fn go_on(&mut self, archive: &Path) {
        match self.c.rng.below(14) {
            0..=3 => self.write(),
            4..=7 => self.link(),
            8 => {
                let Some(file) = self.a_file() else { return };
                fs::remove_file(self.s.join(&file)).unwrap();
                self.files.remove(&file);
                self.tell(&format!("- {}", file.display()));
            }
            9 => {
                let Some(link) = self.pick(&self.links.clone()) else { return };
                let path = self.s.join(&link);
                fs::remove_dir(&path).or_else(|_| fs::remove_file(&path)).unwrap();
                self.links.retain(|x| *x != link);
                self.tell(&format!("- {}", link.display()));
            }
            10 => {
                let Some(folder) = self.a_folder() else { return };
                self.add_folder(folder);
            }
            11 if archive.exists() && self.itself.len() < 4 => {
                let Some(folder) = self.a_folder() else { return };
                self.count += 1;
                let name = folder.join(format!("again{}", self.count));
                let is_link = self.c.rng.one_in(2);
                if is_link {
                    assert!(link_to(archive, &self.s.join(&name)))
                } else {
                    fs::hard_link(archive, self.s.join(&name)).unwrap()
                }
                self.tell(&format!("{} is the archive ({is_link})", name.display()));
                self.itself.push(name);
            }
            _ => {
                let drive = *self.c.rng.pick(&DRIVES);
                self.plug(drive);
            }
        }
    }
    /// A drive goes away, or comes back.
    fn plug(&mut self, drive: &str) {
        let (here, away) = (self.s.join(drive), self.s.join(format!("{drive} (away)")));
        let goes = here.exists();
        if goes { fs::rename(&here, &away) } else { fs::rename(&away, &here) }.unwrap();
        self.tell(&format!("{drive} {}", if goes { "is away" } else { "is back" }));
    }
    /// Below `s`, as it is really called.
    fn own(&self, real_path: &Path) -> PathBuf {
        real_path.strip_prefix(&self.root).unwrap().into()
    }

    /// Whether what is there is packed without following links that lead outside, except to where somebody has agreed to go.
    fn is_inside(&self, to: &Path, shot: &Shot) -> bool {
        let named = PACKED.iter().filter(|x| !is_left_out(x, &shot.exclude)).map(PathBuf::from);
        let agreed = shot.agreed.iter().flatten().map(|x| self.own(x));
        let is_open = |rest: &Path| !rest.iter().any(|x| is_left_out(x.to_str().unwrap(), &shot.exclude));
        named.chain(agreed).any(|root| to.strip_prefix(root).is_ok_and(is_open))
    }
    /// Whether somebody goes through this link, which leads to something that is there.
    fn goes(&self, to: &Path, shot: &Shot) -> bool {
        // of all links that lead back to the same folder, people only hear of one
        let mut told = shot.stats.skipped.iter().filter(|x| !shot.broken.contains(&x.path));
        let leads_back = to.is_dir() && told.any(|x| real(&x.path).as_deref() == Some(to));
        !leads_back && (shot.agreed.is_none() || self.is_inside(&self.own(to), shot))
    }
    /// All files that somebody finds who walks through what is packed.
    fn found(&self, shot: &Shot) -> BTreeSet<PathBuf> {
        let named = PACKED.iter().filter(|x| !is_left_out(x, &shot.exclude));
        let mut open: Vec<PathBuf> = named.filter_map(|x| real(&self.s.join(x))).collect();
        let (mut seen, mut all) = (BTreeSet::new(), BTreeSet::new());
        while let Some(at) = open.pop() {
            if !seen.insert(at.clone()) {
                continue;
            }
            if at.is_file() {
                all.insert(self.own(&at));
                continue;
            }
            for e in fs::read_dir(&at).unwrap().map(|e| e.unwrap()) {
                let (path, is_link) = (e.path(), e.file_type().unwrap().is_symlink());
                if !is_left_out(e.file_name().to_str().unwrap(), &shot.exclude)
                    && let Some(to) = real(&path)
                    && (!is_link || self.goes(&to, shot))
                {
                    open.push(to);
                }
            }
        }
        all
    }
    fn state(&self, name: &str, shot: &Shot) -> State {
        let mut at = self.s.path().to_path_buf();
        for (i, x) in name.split('/').enumerate() {
            at.push(x);
            let Ok(m) = fs::symlink_metadata(&at) else { return if i == 0 { State::Away } else { State::Deleted } };
            if !m.is_symlink() {
                continue;
            }
            let follows = match real(&at) {
                Some(to) => self.goes(&to, shot),
                // nobody was asked about it
                None if !shot.stays_inside => return State::Away,
                None => {
                    let to = io::usual_path(&fs::read_link(&at).unwrap());
                    let to = to.strip_prefix(self.s.path()).map_or(to.clone(), Path::to_path_buf);
                    return if self.is_inside(&to, shot) { State::Away } else { State::Declined };
                }
            };
            if !follows {
                return State::Declined;
            }
        }
        State::There
    }

    /// Another version, in one way or another, and then maybe fewer.
    fn step(&mut self, archive: &Path, versions: &mut BTreeMap<u32, Files>) {
        let exclude: &[&str] = match self.c.rng.below(6) {
            0 => &["omitted"],
            1 => &["*.tmp"],
            2 => &["omitted", "*.tmp", "two"],
            _ => &[],
        };
        let exclude: Vec<String> = exclude.iter().map(|x| x.to_string()).collect();
        // What people answer, and what has been shown to them. While they think about it, a drive can go.
        let answers = match self.c.rng.below(6) {
            0..=2 => None,
            3 | 4 => Some([AboutLinks::LeaveOut; 2]),
            _ => Some([AboutLinks::Follow, *self.c.rng.pick(&[AboutLinks::Follow, AboutLinks::LeaveOut])]),
        };
        let stays_inside = answers.is_none() && self.c.rng.one_in(3);
        let locked = if self.c.rng.one_in(4) { self.a_file() } else { None };
        // not one with an open file, or with the archive
        let leaves = if self.c.rng.one_in(2) { Some(*self.c.rng.pick(&DRIVES[1..])) } else { None };
        let leaves = leaves.filter(|x| locked.as_ref().is_none_or(|file| !file.starts_with(x)));
        let leaves = leaves.map(|x| [self.s.join(x), self.s.join(format!("{x} (away)"))]);
        let (agreed, declined) = (Arc::new(Mutex::new(BTreeSet::new())), Arc::new(AtomicBool::new(false)));
        let links_outside = match answers {
            None if stays_inside => LinksOutside::LeaveOut,
            None => LinksOutside::Follow,
            Some(answers) => {
                let (agreed, declined, leaves) = (agreed.clone(), declined.clone(), leaves.clone());
                LinksOutside::Ask(Arc::new(move |links: &[LinkOutside], more| {
                    let answer = answers[usize::from(more)];
                    match answer {
                        AboutLinks::Follow => agreed.lock().unwrap().extend(links.iter().map(|x| real(&x.to).unwrap())),
                        _ => declined.store(true, Relaxed),
                    }
                    if let Some([here, away]) = leaves.as_ref().filter(|x| !more && x[0].exists()) {
                        fs::rename(here, away).unwrap();
                    }
                    answer
                }))
            }
        };
        let options = CreateOptions {
            links_outside,
            exclude: exclude.clone(),
            threads: 1 + self.c.rng.below(4) as u32,
            read_all: self.c.rng.one_in(8),
            ..at_level(Level::Fast)
        };
        let lock = locked.as_ref().and_then(|x| keep_away_from(&self.s.join(x)));
        let locked = locked.filter(|_| lock.is_some()).and_then(|x| real(&self.s.join(x)));
        let stop = never();
        if self.c.rng.one_in(6) {
            let (stop, delay) = (stop.clone(), Duration::from_micros(self.c.rng.below(6000) as u64));
            std::thread::spawn(move || {
                std::thread::sleep(delay);
                stop.stop();
            });
        }
        let is_open = locked.as_ref().map_or(String::new(), |x| format!(", {} is open", self.own(x).display()));
        let answered = answers.map_or(String::new(), |x| format!(", {x:?}"));
        self.tell(&format!("snapshot with {:?}{answered}, without {exclude:?}{is_open}", options.links_outside));
        let was_there = leaves.as_ref().is_some_and(|x| x[0].exists());
        let inputs: Vec<Input> = PACKED.iter().map(|x| self.s.join(x).into()).collect();
        let breaks_off = self.c.rng.one_in(6).then(|| *self.c.rng.pick(&["a", "b", "x", "y"]));
        if let Some(name) = breaks_off {
            self.tell(&format!("listings break off at {name}"));
        }
        let listing = breaks_off.map(BrokenListing::at);
        let r = snapshot(archive, &inputs, &options, NO_PROGRESS, &stop);
        drop((lock, listing));
        let mut in_between = false;
        if let Some([here, away]) = leaves.filter(|x| was_there && !x[0].exists()) {
            self.tell(&format!("{} went away while somebody was asked", here.file_name().unwrap().display()));
            // Whoever agrees to the links has everything listed once more. Otherwise the list is from before.
            in_between = answers.unwrap()[0] == AboutLinks::LeaveOut;
            if in_between {
                fs::rename(away, here).unwrap();
            }
        }
        let nothing = Files::new();
        match r {
            Err(e) => {
                assert_eq!(e.code, Errc::Cancelled, "{}: {e}", self.story);
                self.tell("cancelled");
            }
            Ok(stats) => {
                let number = stats.version.as_ref().unwrap().number;
                let now = self.contents(archive, number);
                let agreed = (stays_inside || answers.is_some()).then(|| agreed.lock().unwrap().clone());
                let broken = stats.skipped.iter().filter(|x| x.reason.code == Errc::Io).map(|x| x.path.clone());
                let broken: Vec<PathBuf> = broken.collect();
                assert!(broken.is_empty() || breaks_off.is_some(), "{}: {broken:?}", self.story);
                let declined = declined.load(Relaxed);
                let shot = Shot { exclude, agreed, stays_inside, declined, locked, in_between, broken, stats };
                let kept = self.judge(versions.values().last().unwrap_or(&nothing), &now, &shot);
                kept.into_iter().for_each(|why| *self.kept.entry(why).or_default() += 1);
                versions.insert(number, now);
                // as the command line does it
                let keep = self.c.rng.below(4);
                if keep != 0 && shot.stats.stale.is_none() && versions.len() > keep {
                    let gone: Vec<u32> = versions.keys().copied().take(versions.len() - keep).collect();
                    good(drop_versions(archive, &gone, &at_level(Level::Fast)), &self.story);
                    versions.retain(|n, _| !gone.contains(n));
                    self.tell(&format!("without {gone:?}"));
                }
            }
        }
        // all that anybody can still ask for is as it was
        if versions.is_empty() {
            return assert!(!archive.exists(), "{}", self.story);
        }
        let there: Vec<u32> =
            good(open_with(archive, ""), &self.story).info().versions.iter().map(|v| v.number).collect();
        assert!(there.iter().eq(versions.keys()), "{}: {there:?}", self.story);
        for number in [*self.c.rng.pick(&there), *there.last().unwrap()] {
            same_files(
                &self.contents(archive, number),
                &versions[&number],
                &format!("{}, version {number}", self.story),
            );
        }
    }
    fn contents(&self, archive: &Path, number: u32) -> Files {
        let a = good(open_at(archive, number, ""), &self.story);
        let files = a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder());
        files.map(|(i, e)| (e.path.clone(), good(a.whole(i), &self.story))).collect()
    }

    /// `before`: what the last version has.
    fn judge(&self, before: &Files, now: &Files, shot: &Shot) -> BTreeSet<&'static str> {
        let what = &self.story;
        let found = self.found(shot);
        let all: BTreeSet<&[u8]> = now.values().map(|x| &x[..]).collect();
        // What nobody could read, although it is there: somebody had it open, or its drive was gone for a moment. The last good copy of these stays, too.
        let told: BTreeSet<&Path> = shot.stats.skipped.iter().map(|x| &*x.path).collect();
        let unread: BTreeSet<PathBuf> = told.iter().filter_map(|x| real(x)).collect();
        let is_unread = |name: &str| told.contains(&*self.s.join(name)) && self.state(name, shot) == State::There;
        // nobody knows what else is in there, or what has been deleted, and links in there have not been seen
        let is_in_broken = |name: &str| shot.broken.iter().any(|x| self.s.join(name).starts_with(x));
        // the same file, or the same folder, but somebody has gone there through another link this time
        let is_elsewhere = |name: &str| {
            let there = self.s.join(name).ancestors().find_map(real).unwrap();
            let is_broken = shot.broken.iter().filter_map(|x| real(x)).any(|x| there.starts_with(x));
            (is_broken || unread.contains(&there)) && self.state(name, shot) != State::Declined
        };
        assert!(shot.locked.is_some() || shot.in_between || unread.iter().all(|x| x.is_dir()), "{what}: {unread:?}");
        // everything that is there is packed, under one name or another
        for file in &found {
            let is_known = self.files.get(file).is_some_and(|data| all.contains(&data[..]));
            let is_told = unread.contains(&self.root.join(file)) || self.itself.contains(file);
            assert!(
                is_known || is_told || !shot.broken.is_empty(),
                "{what}: {} is missing, and nobody says so",
                file.display()
            );
        }
        let mut stays = PACKED.iter().any(|x| !is_left_out(x, &shot.exclude) && !self.s.join(x).exists());
        for (name, data) in now {
            assert!(!has_left_out(name, &shot.exclude), "{what}: {name} should be left out");
            let file = real(&self.s.join(name)).map(|x| self.own(&x));
            let is_new = file.is_some_and(|x| found.contains(&x) && self.files.get(&x) == Some(data));
            if !is_new || is_unread(name) {
                assert_eq!(before.get(name), Some(data), "{what}: where does {name} come from?");
                let state = self.state(name, shot);
                assert!(
                    state == State::Away || is_unread(name) || is_in_broken(name) || is_elsewhere(name),
                    "{what}: {name} is {state:?}, but still in there"
                );
                stays = true;
            }
        }
        // the last good copy of what nobody can read at the moment
        let mut kept = BTreeSet::new();
        for (name, data) in before.iter().filter(|(name, _)| !has_left_out(name, &shot.exclude)) {
            let input = name.split('/').next().unwrap();
            let is_away = self.state(name, shot) == State::Away;
            if is_left_out(input, &shot.exclude) {
                continue;
            }
            if is_in_broken(name) {
                assert!(now.contains_key(name), "{what}: the last copy of {name} is gone");
                kept.insert("a listing broke off");
            } else if is_away || is_unread(name) {
                assert_eq!(now.get(name), Some(data), "{what}: the last copy of {name} is gone");
                kept.insert(match () {
                    () if shot.in_between => "a drive went away meanwhile",
                    () if is_unread(name) => "a file was open",
                    () if !self.s.join(input).exists() => "a drive was away",
                    () if shot.declined => "a link while others were declined",
                    () => "a link",
                });
            } else if let Some(file) = real(&self.s.join(name)).filter(|_| is_elsewhere(name)) {
                let is_there = |data: &[u8]| all.contains(data);
                assert!(
                    is_there(data) || self.files.get(&self.own(&file)).is_some_and(|x| is_there(x)),
                    "{what}: the last copy of {name} is gone, which is packed under another name"
                );
                kept.insert("another link leads there");
            }
        }
        let stale = shot.stats.stale.as_deref();
        assert!(!stays || stale.is_some(), "{what}: earlier versions have to stay");
        // whatever is named as a reason for that is out of reach, and be it only a folder in there
        let is_reason =
            |x: &Path| told.contains(x) || real(x).is_none_or(|x| unread.iter().any(|folder| x.starts_with(folder)));
        assert!(stale.is_none_or(is_reason), "{what}: earlier versions stay because of {stale:?}");
        kept
    }
}

/// Links, drives that come and go, names that are left out, files that others have open, other names of the archive itself, jobs that are cancelled, and earlier versions that are forgotten: each of
/// these works by itself, but backups were lost when some of them came together. Here all of it comes together, at random. Whatever happens, everything that is there is in the next version, nothing
/// else is, and the last good copy of a file stays for as long as nobody can say that it was deleted or left out on purpose.
#[test]
fn links_and_all_else_together() {
    let _alone = alone();
    {
        let s = Scratch::new("may-link");
        save(s.join("file"), "");
        if HAS_LINKS || !link_to(&s.join("file"), &s.join("link")) {
            return println!("Links go into archives as links here, or nobody may make any");
        }
    }
    let mut kept: BTreeMap<&str, usize> = BTreeMap::new();
    for round in 0..or_long(20, 600) {
        let mut w = World::new(round);
        w.itself.push((*w.c.rng.pick(&["one/v.furl", "v.furl"])).into());
        let archive = w.s.join(&w.itself[0]);
        let mut versions: BTreeMap<u32, Files> = BTreeMap::new();
        for _ in 0..10 {
            for _ in 0..w.c.rng.below(5) {
                w.go_on(&archive);
            }
            if !archive.parent().unwrap().exists() {
                w.plug("one");
            }
            w.step(&archive, &mut versions);
        }
        w.kept.iter().for_each(|(why, n)| *kept.entry(why).or_default() += n);
    }
    println!("{kept:?}");
}
