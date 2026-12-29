//! Furl's own archives through the public interface: packed in every way there is, changed, damaged, interrupted.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use furl_engine::archive::group::PATIENCE;
use furl_engine::archive::io::{
    CASE_MATTERS, Disk, File, HAS_LINKS, IN_USE, View, never_map, part_size, pretend, set_part_size,
};
use furl_engine::archive::program::{MARK, PLACE, Settings, settings_of};
use furl_engine::archive::read::KEEP_AT_MOST;
use furl_engine::card::{Program, has_failed};
use furl_engine::*;
use furl_tests::system::{
    LOCKS_FILES, busy_time, hide_link, junction_to, link_to, open_to_write, set_attributes, write_at,
};
use furl_tests::*;

/// One test at a time: they use all processors as it is, and some change how the engine goes about its work.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let guard = ONE.lock().unwrap_or_else(|e| e.into_inner());
    set_part_size(1 << 20); // so that many files have several
    guard
}

/// All ways to pack. What the standard level does depends on how large the files are, how much there is of them, and how much text, so that
/// one comes four times.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Store,
    Fast,
    Balanced,
    /// As for large files.
    Little,
    /// As for much text.
    Much,
    /// As for a large folder, if there are several groups.
    Folder,
    Maximum,
}
use Way::*;
const WAYS: [Way; 7] = [Store, Fast, Balanced, Little, Much, Folder, Maximum];
impl Way {
    fn level(self) -> Level {
        match self {
            Store => Level::Store,
            Fast => Level::Fast,
            Maximum => Level::Maximum,
            _ => Level::Balanced,
        }
    }
    fn options(self) -> CreateOptions {
        let (file, folder) = match self {
            Little | Much => (0, 0),
            Folder => (0, u64::MAX),
            _ => (48 << 10, 2 << 20),
        };
        PATIENCE.file.store(file, Relaxed);
        PATIENCE.folder.store(folder, Relaxed);
        PATIENCE.random.store(if self == Folder { 101 } else { 15 }, Relaxed);
        PATIENCE.text.store(if self == Much { 0 } else { 64 << 20 }, Relaxed);
        PATIENCE.packed.store(if self == Much { 0 } else { 64 << 20 }, Relaxed);
        // as usual, or as if it took no time to open what is packed
        let [content, share, ratio] = if self == Much { [16 << 20, 8, 64] } else { [1 << 30, 1, u64::MAX] };
        PATIENCE.content.store(content, Relaxed);
        PATIENCE.share.store(share, Relaxed);
        PATIENCE.ratio.store(ratio, Relaxed);
        at_level(self.level())
    }
}

#[test]
fn a_folder_with_everything() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("tree"), Content::new("tree"));
    let folder = s.join("in");
    some_files(&folder, &mut c, 60, 900_000);
    fs::create_dir_all(folder.join("empty folder/nested")).unwrap();
    save(folder.join("nothing"), "");
    let same = c.make(Kind::Random, 300_000);
    save(folder.join("docs/same.bin"), &same);
    save(folder.join("src/same again.bin"), &same);
    save(folder.join("locked.txt"), c.make(Kind::Text, 5000));
    set_attributes(&folder.join("locked.txt"), true, true);
    let deep =
        (0..12).fold(folder.clone(), |deep, _| deep.join("a rather long folder name to get beyond the old limit"));
    save(deep.join("at the bottom.txt"), c.make(Kind::Text, 2000));
    for way in WAYS {
        round_trip(&s, &folder, &way.options(), &format!("{way:?}"));
    }
    // reading through a password
    let options = CreateOptions { password: "pass wörd".into(), ..Balanced.options() };
    round_trip(&s, &folder, &options, "encrypted");
}

#[test]
fn every_size() {
    every_size_with("sizes", &[Store, Fast, Balanced, Little]);
}
#[test]
fn every_size_for_much_text_and_large_folders() {
    every_size_with("more sizes", &[Much, Folder, Maximum]);
}
fn every_size_with(name: &str, ways: &[Way]) {
    let _alone = alone();
    let (s, mut c) = (Scratch::new(name), Content::new(name));
    let mut sizes: BTreeSet<usize> = (0..70).collect();
    for p in [128, 256, 512, 1024, 4096, 16384, 32768, 40960, 65536, 262144, 1 << 20, 3 << 19, 1 << 21, 1 << 22] {
        sizes.extend([-65, -64, -63, -1, 0, 1, 63, 64, 65].map(|d| (p + d) as usize));
    }
    if quick() {
        let mut kept = |n: usize| n <= 70 || c.rng.one_in(if n < 100_000 { 3 } else { 6 });
        sizes.retain(|&n| kept(n));
    }
    // beyond the largest pieces and blocks
    sizes.extend([5_900_000, 9_000_001, 17_000_000]);
    let (file, archive) = (s.join("one"), s.join("one.furl"));
    for &way in ways {
        if way == Store && quick() {
            continue;
        }
        for &n in &sizes {
            for _ in 0..or_long(1, 3) {
                let kind = *c.rng.pick(&Kind::ALL);
                let (data, what) = (c.make(kind, n), format!("{way:?}, {n} bytes of {kind:?}"));
                save(&file, &data);
                good(make(&archive, &[input(&file, "f")], &way.options()), &what);
                let a = good(open_with(&archive, ""), &what);
                assert!(good(a.whole(0), &what) == data, "{what}: content differs");
                if n > 100 {
                    let part = 1 + c.rng.below(n);
                    let begin = good(a.read(0, part as u64), &what);
                    assert!(begin == data[..part], "{what}: the first {part} bytes");
                }
            }
        }
    }
}

#[test]
fn passwords() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("passwords"), Content::new("passwords"));
    save(s.join("in/secretname.txt"), c.make(Kind::Text, 200_000));
    let (archive, word) = (s.join("locked.furl"), "correct horse");
    let options = CreateOptions { password: word.into(), ..Balanced.options() };
    good(pack(&archive, &s.join("in"), &options), "create");
    fails(open_with(&archive, ""), Errc::PasswordRequired, "no password");
    fails(open_with(&archive, "wrong"), Errc::WrongPassword, "wrong password");
    good(open_with(&archive, word).and_then(|a| a.extract_all(&s.fresh())), "right password");
    let raw = load(&archive);
    assert!(!raw.windows(10).any(|w| w == b"secretname"), "names are encrypted");
    // damage must not pass as a wrong password or go unnoticed
    let bad_file = s.join("bad.furl");
    for i in 0..or_long(20, 200) {
        let mut bad = raw.clone();
        let at = 40 + c.rng.below(bad.len() - 40);
        bad[at] ^= 1 + c.rng.below(255) as u8;
        save(&bad_file, bad);
        let sound = open_with(&bad_file, word).and_then(|a| a.check());
        assert!(sound.is_err(), "damage at {at} is not found, try {i}");
    }
    // changing an encrypted archive keeps the password
    save(s.join("more.txt"), c.make(Kind::Text, 1000));
    let request = UpdateRequest { add: vec![s.join("more.txt").into()], ..Default::default() };
    fails(change(&archive, &request, &Balanced.options()), Errc::PasswordRequired, "update without password");
    good(change(&archive, &request, &options), "update");
    fails(open_with(&archive, ""), Errc::PasswordRequired, "still locked");
    let a = good(open_with(&archive, word), "open after update");
    assert_eq!(a.entries().len(), 2);
    good(a.check(), "test after update");
}

/// Up to 1.5.5 a password for something new in an archive that has none was taken, and everything stored openly.
#[test]
fn a_password_for_an_archive_without_one() {
    let _alone = alone();
    let s = Scratch::new("no-password");
    let (letter, secret) = (b"nothing special".repeat(20), b"what nobody may see".repeat(20));
    save(s.join("in/letter.txt"), &letter);
    save(s.join("new/secretname.txt"), &secret);
    let locked = CreateOptions { password: "correct horse".into(), ..Balanced.options() };
    let add = UpdateRequest { add: inputs_in(&s.join("new")), ..Default::default() };
    let take = |archive: &Path, o: &CreateOptions| {
        snapshot(archive, &inputs_in(&s.join("new")), o, NO_PROGRESS, &never()).map(|_| ())
    };
    for keeps in [false, true] {
        let (archive, what) = (s.join("plain.furl"), format!("keeps versions: {keeps}"));
        good(pack(&archive, &s.join("in"), &Balanced.options()), &what);
        if keeps {
            good(take(&archive, &Balanced.options()), &what);
        }
        let before = load(&archive);
        for r in [change(&archive, &add, &locked).map(|_| ()), take(&archive, &locked)] {
            let e = fails(r, Errc::InvalidArgument, &what);
            assert!(e.to_string().contains("has no password"), "{what}: {e}");
            assert!(load(&archive) == before, "{what}: it was changed");
        }
        // where nothing is added a password that is not needed does no harm, as when somebody opens the archive
        let remove = UpdateRequest { remove: vec!["letter.txt".into()], ..Default::default() };
        good(open_with(&archive, "correct horse"), &what);
        good(change(&archive, &add, &Balanced.options()), &what);
        good(change(&archive, &remove, &locked), &what);
        let to = s.fresh();
        good(good(open_with(&archive, ""), &what).extract_all(&to), &what);
        same_files(&files_in(&to), &files([("secretname.txt", &secret)]), &what);
    }
    // these can do it
    for name in names_of_kinds().into_iter().filter(|name| ["a.zip", "a.7z"].contains(name)) {
        let archive = s.join(name);
        good(pack(&archive, &s.join("in"), &Balanced.options()), name);
        good(change(&archive, &add, &locked), name);
        let to = s.fresh();
        let without = open_with(&archive, "").and_then(|a| a.extract_all(&to));
        assert!(without.is_err() || !to.join("secretname.txt").exists(), "{name}: it is open to everybody");
        let to = s.fresh();
        good(good(open_with(&archive, "correct horse"), name).extract_all(&to), name);
        same_files(&files_in(&to), &files([("letter.txt", &letter), ("secretname.txt", &secret)]), name);
    }
}

#[test]
fn changes() {
    let _alone = alone();
    change_at_random("update", Balanced);
}
/// Groups stay for as long as somebody needs something of them, if only another group.
#[test]
fn changes_when_groups_copy_from_others() {
    let _alone = alone();
    let _small = SmallGroups::of(1);
    for way in [Fast, Maximum] {
        change_at_random("update groups", way);
    }
}
fn change_at_random(name: &str, way: Way) {
    let (s, mut c) = (Scratch::new(name), Content::new(name));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    some_files(&folder, &mut c, 25, 200_000);
    good(pack(&archive, &folder, &way.options()), "create");
    let mut want = files_in(&folder);
    let verify = |want: &Files, what: &str| {
        let a = good(open_with(&archive, ""), what);
        good(a.check(), what);
        let files = a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder());
        let have: Files = files.map(|(i, e)| (e.path.clone(), good(a.whole(i), what))).collect();
        same_files(&have, want, what);
        a.info().comment.clone()
    };
    verify(&want, "fresh");
    for round in 0..or_long(6, 30) {
        let (what, mut u) = (format!("round {round}"), UpdateRequest::default());
        let some = |c: &mut Content, want: &Files| want.keys().nth(c.rng.below(want.len())).cloned().unwrap();
        for k in 0..c.rng.below(4) {
            let name = if !want.is_empty() && c.rng.one_in(3) {
                some(&mut c, &want)
            } else {
                format!("new/{}.bin", c.rng.below(12))
            };
            let size = c.rng.below(100_000);
            let mut data = c.any(size);
            if !want.is_empty() && c.rng.one_in(3) {
                data.extend_from_slice(&want[&some(&mut c, &want)]);
            }
            let file = s.join(format!("add{round}_{k}"));
            save(&file, &data);
            if u.add.iter().all(|i| i.archive_path != name) {
                u.add.push(input(file, &name));
                want.insert(name, data);
            }
        }
        if !want.is_empty() && c.rng.one_in(2) {
            let gone = some(&mut c, &want);
            if u.add.iter().all(|i| i.archive_path != gone) {
                want.remove(&gone);
                u.remove.push(gone);
            }
        }
        if round == 3 {
            u.remove.push("docs".into());
            want.retain(|name, _| !name.starts_with("docs/") || u.add.iter().any(|i| i.archive_path == *name));
        }
        if c.rng.one_in(4) {
            u.comment = Some(format!("note {round}"));
        }
        good(change(&archive, &u, &way.options()), &what);
        let comment = verify(&want, &what);
        if let Some(wanted) = u.comment {
            assert_eq!(comment, wanted, "{what}");
        }
    }
}

/// Several versions of some files: some as they were, some with changes, some that are only a part of what they were or
/// a part of something larger.
fn save_versions(folder: &Path, c: &mut Content) {
    let kinds = [Kind::Program, Kind::Text, Kind::Table, Kind::Random, Kind::Dense, Kind::Mixed];
    let first: Vec<Vec<u8>> = kinds.iter().map(|k| c.make(*k, 500_000)).collect();
    let mut small: Vec<Vec<u8>> = (0..40).map(|i| c.make(kinds[i % 6], 100 + 300 * i)).collect();
    small.push(vec![0; 300_000]);
    for version in 1..=4 {
        let folder = folder.join(format!("version {version}"));
        for (i, b) in first.iter().enumerate() {
            let at = 1 + c.rng.below(b.len() - 60_000);
            let b = match version {
                2 => [&b[..at], &c.make(kinds[i], 5000), &b[at + i * 10_000..]].concat(),
                3 => b[at..].to_vec(),
                _ => b.clone(),
            };
            save(folder.join(format!("file {i}.dat")), b);
        }
        for (i, b) in small.iter().enumerate() {
            save(folder.join(format!("small/{i}.bin")), b);
        }
    }
    save(folder.join("version 3/all of them.dat"), first.concat());
}

/// What groups have in common is only there once, and every file comes back, whether together with the others or not.
#[test]
fn groups_that_copy_from_others() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("versions"), Content::new("versions"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    save_versions(&folder, &mut c);
    let all = files_in(&folder);
    let first: Files =
        all.iter().filter(|(p, _)| p.starts_with("version 1")).map(|(p, b)| (p.clone(), b.clone())).collect();
    for (n, b) in &first {
        save(s.join("first").join(n), b);
    }
    for (round, way) in [Fast, Balanced, Little, Much, Folder, Maximum].into_iter().enumerate() {
        let what = format!("{way:?}");
        let password = if round % 2 == 0 { "" } else { "secret" };
        let options = CreateOptions { password: password.into(), ..way.options() };
        let once = good(pack(&archive, &s.join("first"), &options), &what).bytes_packed;
        let _small = SmallGroups::of(1 + round as u64 % 3);
        good(pack(&archive, &folder, &options), &what);
        let a = good(open_with(&archive, password), &what);
        let packed = a.info().bytes_packed;
        assert!(packed * 10 < once * 15, "{what}: {packed} bytes, and {once} for the first version alone");
        for keep in [u64::MAX, 0] {
            KEEP_AT_MOST.store(keep, Relaxed);
            let what = format!("{what}, {}", if keep == 0 { "restored again" } else { "kept" });
            good(a.check(), &what);
            let to = s.fresh();
            never_map(round % 2 != 0);
            let extracted = a.extract_all(&to);
            never_map(false);
            good(extracted, &what);
            same_files(&files_in(&to), &all, &what);
            remove_all(&to).unwrap();
            for (i, e) in a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder()) {
                if quick() && !c.rng.one_in(if e.size > 100_000 { 2 } else { 12 }) {
                    continue;
                }
                let want = &all[&e.path];
                assert!(good(a.whole(i), &what) == *want, "{what}: {} differs", e.path);
                let n = c.rng.below(want.len() + 1);
                assert!(good(a.read(i as u32, n as u64), &what) == want[..n], "{what}: {n} bytes of {}", e.path);
            }
        }
        KEEP_AT_MOST.store(u64::MAX, Relaxed);
    }
}
/// Lists of keys look random, and no sample shows that the same ones come again all over them. They must not keep what is random
/// indeed from going out as it is.
#[test]
fn lists_of_keys() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("keys"), Content::new("keys"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    let random = c.make(Kind::Random, 5 << 20);
    save(folder.join("random.bin"), &random);
    for (width, numbered) in [(16, false), (32, false), (24, true)] {
        let values = c.make(Kind::Random, 16384 * width);
        let mut list = Vec::new();
        for i in 0..200_000u32 {
            let at = c.rng.below(16384) * width;
            list.extend_from_slice(&values[at..at + width]);
            if numbered {
                list.extend_from_slice(&i.to_le_bytes());
            }
        }
        save(folder.join("list.bin"), &list);
        for way in [Balanced, Little, Much, Maximum] {
            let what = format!("{way:?}, {width} bytes{}", if numbered { " and a number" } else { "" });
            let packed = good(pack(&archive, &folder, &way.options()), &what).bytes_packed as usize;
            assert!(packed > random.len(), "{what}");
            // the values themselves, and three bytes for each time that one comes
            let most = values.len() + 200_000 * if numbered { 6 } else { 3 };
            assert!(packed - random.len() < most, "{what}: {} bytes for {}", packed - random.len(), list.len());
            let a = good(open_with(&archive, ""), &what);
            good(a.check(), &what);
            assert!(good(a.whole(0), &what) == list && good(a.whole(1), &what) == random, "{what}");
        }
        if !numbered {
            let _small = SmallGroups::of(2);
            for way in [Little, Folder, Maximum] {
                round_trip(&s, &folder, &way.options(), &format!("{way:?}, {width} bytes, small groups"));
            }
        }
    }
}
/// The models of photos see nothing of what lies outside, and no other lane sees a photo. What a picture has in common with another one
/// must not be stored twice for that.
#[test]
fn variants_of_a_photo() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("variants"), Content::new("variants"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    // the smaller ones are the upper part of the first one
    let picture = |height| {
        let shape = vec![(1, 1)];
        let camera = Camera {
            width: 640,
            height,
            shape,
            detail: 40,
            restart: 0,
            progressive: false,
            together: true,
            usual: true,
            ones: true,
        };
        camera.shoot(&mut Rng::from(5))
    };
    let [first, second, third] = [900, 700, 500].map(picture);
    let middle = &second[second.len() / 2..][..2000];
    assert!(first.windows(2000).any(|x| x == middle), "they have nothing in common");
    save(folder.join("a.jpg"), &first);
    save(folder.join("other.jpg"), photo(&mut c.rng));
    let before = good(pack(&archive, &folder, &Maximum.options()), "one of them").bytes_packed as usize;
    save(folder.join("b.jpg"), &second);
    save(folder.join("c.jpg"), &third);
    let all = good(pack(&archive, &folder, &Maximum.options()), "all of them").bytes_packed as usize;
    let (more, size) = (all.saturating_sub(before), second.len() + third.len());
    assert!(more < size / 20, "{size} bytes that are there already take {more}");
    for way in WAYS {
        round_trip(&s, &folder, &way.options(), &format!("{way:?}"));
    }
}
/// Programs that record into a pipe do not know how long that is going to take, so the head says that the sound never ends. In an archive or the image of a disc
/// photos may come behind it. Up to 1.5.5 nobody could have opened such an archive of the highest level again, and Furl refused to make it.
#[test]
fn photos_behind_an_endless_sound() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("endless"), Content::new("endless"));
    let folder = s.join("in");
    let mut sound =
        b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data\xff\xff\xff\xff"
            .to_vec();
    for i in 0..60_000 {
        let wave = |pitch: i32| ((i * pitch % 4096 - 2048).abs() - 1024) * 9;
        let noise = c.rng.below(32) as i32;
        [wave(37) + noise, wave(53) - noise].iter().for_each(|x| sound.extend((*x as i16).to_le_bytes()));
    }
    let camera = Camera { width: 320, height: 200, restart: 0, progressive: false, ..Camera::any(&mut c.rng) };
    let photos = [camera.shoot(&mut c.rng), camera.shoot(&mut c.rng)];
    let text = c.make(Kind::Text, 90_000);
    save(folder.join("disc.iso"), [&sound[..], &photos[0], &text, &sound, &[0; 700], &photos[1], &photos[0]].concat());
    save(folder.join("sound.wav"), &sound);
    for way in WAYS {
        round_trip(&s, &folder, &way.options(), &format!("{way:?}"));
    }
}
/// Two previews in every file, each behind the same words, which all files have. The second one repeats the words of another file and the preview of its own,
/// and what is copied has to come from the right one.
#[test]
fn photos_with_previews() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("previews"), Content::new("previews"));
    let folder = s.join("in");
    let words = c.make(Kind::Random, 526);
    for i in 0..6 {
        let camera = Camera {
            width: 160,
            height: 120,
            shape: vec![(1, 1)],
            detail: 30,
            restart: 0,
            progressive: false,
            together: true,
            usual: true,
            ones: true,
        };
        let (preview, large) = (camera.shoot(&mut c.rng), Camera::any(&mut c.rng).shoot(&mut c.rng));
        save(folder.join(format!("{i}.jpg")), with_previews(&large, &words, &preview));
    }
    for way in WAYS {
        round_trip(&s, &folder, &way.options(), &format!("{way:?}"));
    }
}
/// Folders as people have them, where the same files lie in several places, each time with other neighbours: in copies, backups, images of discs. Furl 1.5.0
/// packed one in eight of these at the highest level so that nobody could open the archive again.
#[test]
fn files_in_several_places() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("places"), Content::new("places"));
    for round in 0..or_long(80, 4000) {
        let folder = s.fresh();
        a_folder(&mut c).iter().for_each(|(name, data)| save(folder.join(name), data));
        // photos are for the highest level alone; and sometimes there are several groups
        let way = if round % 4 == 3 { *c.rng.pick(&WAYS) } else { Maximum };
        let _small = (round % 8 == 0).then(|| SmallGroups::of(1));
        round_trip(&s, &folder, &way.options(), &format!("folder {round}, {way:?}"));
        remove_all(&folder).unwrap();
    }
}
/// If the first files of a group have too much content, it takes fewer of them. Files below a megabyte are never cut, so half of
/// these two is both of them once more.
#[test]
fn small_files_with_much_in_them() {
    let _alone = alone();
    let _small = SmallGroups::of(1);
    let (s, mut c) = (Scratch::new("much"), Content::new("much"));
    let folder = s.join("in");
    for (name, size) in [("a.gz", 900_000), ("b.gz", 2_700_000)] {
        let text = c.make(Kind::Text, size);
        save(folder.join(name), Wrap::Gzip.around(&Packer::usual(0).pack(&text, &mut c.rng), &text, &mut c.rng));
    }
    for way in [Balanced, Little, Folder, Maximum] {
        round_trip(&s, &folder, &way.options(), &format!("{way:?}"));
    }
}
/// A block of DEFLATE may have more content than Furl opens at once. What comes behind it copies from its end and has to find that there.
#[test]
fn blocks_with_too_much_in_them() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("too-much"), Content::new("too-much"));
    let folder = s.join("in");
    let all = [vec![b'a'; 18_000_000], c.make(Kind::Text, 3_000_000)].concat();
    let packer = Packer { block: 72_000, kinds: &[1], ..Packer::usual(0) };
    save(folder.join("a.gz"), Wrap::Gzip.around(&packer.pack(&all, &mut c.rng), &all, &mut c.rng));
    for way in [Balanced, Little, Folder, Maximum] {
        round_trip(&s, &folder, &way.options(), &format!("{way:?}"));
    }
}
/// Whatever a released version of Furl has made can be opened for ever, changed and unpacked. Checksums tell whether it is all right. See
/// `released/make.py` for what is in there.
#[test]
fn released_archives() {
    let _alone = alone();
    let s = Scratch::new("released");
    let mut count = 0;
    for e in fs::read_dir("tests/released").unwrap() {
        let path = e.unwrap().path();
        let what = path.file_name().unwrap().to_string_lossy().into_owned();
        if !what.ends_with(".furl") {
            continue;
        }
        count += 1;
        let password = if what.contains("secret") { "secret" } else { "" };
        let a = good(open_with(&path, password), &what);
        assert!((1..=4).contains(&a.info().format_version), "{what}: version {}", a.info().format_version);
        good(a.check(), &what);
        let versions: Vec<u32> = a.info().versions.iter().map(|v| v.number).collect();
        let how_many = [("versions", 4), ("notes", 2), ("image", 1)].iter().find(|x| what.contains(x.0));
        assert_eq!(versions.len(), how_many.map_or(0, |x| x.1), "{what}");
        for n in &versions {
            good(good(open_version(&path, password, *n, &never()), &what).check(), &what);
        }
        // one after the other goes, and all others stay as they are
        let fewer = s.join("fewer.furl");
        save(&fewer, load(&path));
        for (i, n) in versions.iter().enumerate().take(versions.len().saturating_sub(1)) {
            let o = CreateOptions { password: password.into(), ..Balanced.options() };
            good(forget(&fewer, &[*n], &o, NO_PROGRESS, &never()), &format!("{what} without {n}"));
            for n in &versions[i + 1..] {
                good(good(open_version(&fewer, password, *n, &never()), &what).check(), &what);
            }
        }
        // some of it, which takes other ways
        for (i, e) in a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder() && e.size < 1 << 20) {
            assert_eq!(good(a.whole(i), &what).len() as u64, e.size, "{what}");
        }
        // old groups and new ones in one archive
        let changed = s.join("changed.furl");
        save(&changed, load(&path));
        let add = vec![input("Cargo.toml", "one more")];
        let u = UpdateRequest { add, remove: vec![a.entries()[0].path.clone()], ..Default::default() };
        good(change(&changed, &u, &CreateOptions { password: password.into(), ..Balanced.options() }), &what);
        let a = good(open_with(&changed, password), &what);
        assert!(a.info().format_version > 3, "{what}");
        good(a.check(), &what);
    }
    assert_eq!(count, 24);
}

/// What nobody needs any more goes, and what others copy from stays.
#[test]
fn groups_that_others_need() {
    let _alone = alone();
    let _small = SmallGroups::of(1);
    let (s, mut c) = (Scratch::new("format"), Content::new("format"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    let size = || fs::metadata(&archive).unwrap().len();
    let remove = |names: &[&str]| {
        let u = UpdateRequest { remove: names.iter().map(|n| n.to_string()).collect(), ..Default::default() };
        good(change(&archive, &u, &Balanced.options()), "remove");
        good(good(open_with(&archive, ""), "open").check(), "test");
    };
    for i in 0..4 {
        save(folder.join(format!("{i}.dat")), c.make(Kind::Random, 1 << 20)); // each is a group
    }
    save(folder.join("5.dat"), load(folder.join("0.dat")));
    good(pack(&archive, &folder, &Balanced.options()), "create");
    assert!((4 << 20..4_300_000).contains(&size()), "a file that comes twice");
    // It is made right in a mapping of the file, which has to stay as long as somebody copies from it, also when the file is complete.
    // Then once more with a file that has several parts.
    let usual = part_size();
    for part in [usual, 256 << 10] {
        set_part_size(part);
        let out = s.join(format!("out {part}"));
        good(good(open_with(&archive, ""), "open").extract_all(&out), "extract");
        same_files(&files_in(&out), &files_in(&folder), &format!("extracted in parts of {part}"));
    }
    set_part_size(usual);
    // the group of the first one has to stay as long as the other one is there
    remove(&["0.dat"]);
    assert!(size() > 4 << 20, "without the first one");
    assert!(good(good(open_with(&archive, ""), "open").whole(3), "read") == load(folder.join("5.dat")));
    remove(&["5.dat"]);
    assert!(size() < 3_300_000, "what nobody needs any more is still there");
}

/// Files of a few kinds in the folder `plain`, and in the folder `in` the same once more with all kinds of files that have them inside, packed.
/// Returns how many bytes are packed and how many come out of them.
fn packed_and_plain(s: &Scratch, c: &mut Content) -> (u64, usize) {
    let (plain, folder) = (s.join("plain"), s.join("in"));
    let kinds = [Kind::Code, Kind::Text, Kind::Table, Kind::Program, Kind::Foreign, Kind::Picture];
    let contents: Vec<Vec<u8>> = kinds.iter().map(|k| c.make(*k, 300_000)).collect();
    for (i, b) in contents.iter().enumerate() {
        save(plain.join(format!("{i}.dat")), b);
        save(folder.join(format!("plain/{i}.dat")), b);
    }
    let mut streams = 0;
    for (i, wrap) in Wrap::ALL.into_iter().enumerate() {
        let mut file = Vec::new();
        for b in &contents {
            let stream = Packer::usual(i).pack(b, &mut c.rng);
            streams += stream.len() as u64;
            file.extend(wrap.around(&stream, b, &mut c.rng));
        }
        save(folder.join(format!("packed {i}.dat")), file);
    }
    (streams, 4 * contents.iter().map(Vec::len).sum::<usize>())
}
/// What is packed in files is opened: what lies beside it as well is only there once, and the rest is packed better.
#[test]
fn files_that_are_packed_already() {
    packed_files("packed", &[Balanced, Little]);
}
#[test]
fn files_that_are_packed_already_in_large_folders() {
    packed_files("more packed", &[Folder, Maximum]);
}
fn packed_files(name: &str, ways: &[Way]) {
    let _alone = alone();
    let (s, mut c) = (Scratch::new(name), Content::new(name));
    let (plain, folder, archive) = (s.join("plain"), s.join("in"), s.join("a.furl"));
    let (streams, _) = packed_and_plain(&s, &mut c);
    let all = files_in(&folder);
    for &way in ways {
        // files are cut at whole megabytes, so there is not much choice in groups of one
        for (megabytes, password) in [(0, ""), (1, "secret"), (4, "")] {
            let _small = (megabytes != 0).then(|| SmallGroups::of(megabytes));
            let what = format!("{way:?}, groups of {megabytes} MB");
            let options = CreateOptions { password: password.into(), ..way.options() };
            let least = good(pack(&archive, &plain, &options), &what).bytes_packed;
            let packed = good(pack(&archive, &folder, &options), &what).bytes_packed;
            // Balanced does not try everything to recognise a packer. One stream in some hundreds stays closed because of that, which are up to 50 KB here: there are 24 of them, and some
            // contents come from this program itself, so they are others with every build.
            let one = if way == Maximum { 0 } else { 60_000 };
            let most = least / 100 * if megabytes == 0 { 105 } else { 110 } + 9000 + one;
            assert!(megabytes == 1 || packed < most, "{what}: {packed} bytes, and {least} without what is packed");
            let a = good(open_with(&archive, password), &what);
            let opened = a.info().bytes_opened;
            assert_ne!(opened, 0, "{what}");
            assert!(megabytes == 1 || opened > streams / 100 * 95, "{what}: {opened} bytes opened of {streams}");
            good(a.check(), &what);
            for keep in [u64::MAX, 0] {
                KEEP_AT_MOST.store(keep, Relaxed);
                let to = s.fresh();
                good(a.extract_all(&to), &what);
                same_files(&files_in(&to), &all, &what);
                remove_all(&to).unwrap();
                for (i, e) in a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder()) {
                    let (want, n) = (&all[&e.path], c.rng.below(e.size as usize + 1));
                    assert!(good(a.whole(i), &what) == *want, "{what}: {} differs", e.path);
                    assert!(good(a.read(i as u32, n as u64), &what) == want[..n], "{what}: {n} bytes of {}", e.path);
                }
            }
            KEEP_AT_MOST.store(u64::MAX, Relaxed);
        }
    }
}
/// The standard level opens no more than it has time for, and first what has the least content for its packed bytes.
#[test]
fn only_what_is_worth_its_time() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("worth"), Content::new("worth"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    let (_, content) = packed_and_plain(&s, &mut c);
    let options = Much.options();
    let mut before = 0;
    for part in [0, content / 5, content / 2, content] {
        PATIENCE.content.store(part as u64, Relaxed);
        PATIENCE.share.store(u64::MAX, Relaxed);
        round_trip(&s, &folder, &options, &format!("content of {part} bytes"));
        good(pack(&archive, &folder, &options), "some");
        let opened = good(open_with(&archive, ""), "some").info().bytes_opened;
        assert!(
            if part == 0 { opened == 0 } else { opened > before },
            "{opened} bytes opened, {before} with less content"
        );
        before = opened;
    }
    for (ratio, opens) in [(1, false), (100, true)] {
        PATIENCE.ratio.store(ratio, Relaxed);
        good(pack(&archive, &folder, &options), "ratio");
        assert_eq!(good(open_with(&archive, ""), "ratio").info().bytes_opened != 0, opens);
    }
}
/// Streams that are longer than a group, some with a thousand times as much content.
#[test]
fn long_streams() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("streams"), Content::new("streams"));
    let archive = s.join("a.furl");
    let zeros = vec![0; 30 << 20];
    // the standard level judges a stream by how it begins (`sizes_by_looking`), and leaves it closed if that is all zeros
    let mut some = c.make(Kind::Text, 300_000);
    while some.len() < 24 << 20 {
        let n = 1 + c.rng.below(900_000);
        let kind = *c.rng.pick(&[Kind::Code, Kind::Text, Kind::Table, Kind::Zeros, Kind::Random]);
        some.extend(c.make(kind, n));
    }
    for (name, bytes) in [("zeros.gz", &zeros), ("all kinds.gz", &some)] {
        let stream = Packer { block: 1000, ..Packer::usual(0) }.pack(bytes, &mut c.rng);
        let file = Wrap::Gzip.around(&stream, bytes, &mut c.rng);
        let folder = s.join(name);
        save(folder.join(name), &file);
        save(folder.join("small.txt"), c.make(Kind::Text, 1000));
        for (way, megabytes) in [(Balanced, 0), (Balanced, 4), (Much, 5), (Maximum, 1), (Maximum, 4), (Maximum, 0)] {
            let _small = (megabytes != 0).then(|| SmallGroups::of(megabytes));
            let what = format!("{name}, {way:?}, groups of {megabytes} MB");
            good(pack(&archive, &folder, &way.options()), &what);
            let a = good(open_with(&archive, ""), &what);
            let info = a.info();
            let (size, opened) = (file.len() as u64, info.bytes_opened);
            // What crosses the border of a group stays closed, which is much in small ones. And a small file with that many
            // zeros does not fit into them.
            let share = match megabytes {
                0 => 97,
                4 if name != "zeros.gz" => 45,
                _ => 0,
            };
            assert!(opened >= size / 100 * share, "{what}: {opened} bytes opened of {size}");
            let most = size / 100 * if share == 0 { 100 } else { 98 } + 3000;
            assert!(info.bytes_packed < most, "{what}: {} bytes of {size}", info.bytes_packed);
            let to = s.fresh();
            good(a.extract_all(&to), &what);
            same(&look(&folder), &look(&to), &what);
            remove_all(&to).unwrap();
        }
    }
}

#[test]
fn parts_of_an_archive() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("partial"), Content::new("partial"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    some_files(&folder, &mut c, 80, 700_000);
    let twin = c.make(Kind::Mixed, 400_000);
    save(folder.join("docs/twin a"), &twin);
    save(folder.join("src/twin b"), &twin);
    let all = files_in(&folder);
    for way in [Fast, Balanced, Little, Much] {
        good(pack(&archive, &folder, &way.options()), "create");
        let a = good(open_with(&archive, ""), "open");
        let entries = a.entries();
        for round in 0..or_long(10, 60) {
            let which: BTreeSet<u32> = (0..=c.rng.below(5)).map(|_| c.rng.below(entries.len()) as u32).collect();
            let which: Vec<u32> = which.into_iter().collect();
            let (to, what) = (s.fresh(), format!("{way:?}, selection {round}"));
            good(a.extract(&which, &to, &ExtractOptions::default(), NO_PROGRESS, &never()), &what);
            let wanted = |path: &str| {
                let inside = |i: &u32| {
                    let rest = path.strip_prefix(&entries[*i as usize].path[..]);
                    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                };
                which.iter().any(inside)
            };
            let want: Files =
                all.iter().filter(|(path, _)| wanted(path)).map(|(p, d)| (p.clone(), d.clone())).collect();
            same_files(&files_in(&to), &want, &what);
        }
    }
}

#[test]
fn damage() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("damage"), Content::new("damage"));
    let (folder, archive, bad_file) = (s.join("in"), s.join("a.furl"), s.join("bad.furl"));
    some_files(&folder, &mut c, 30, 120_000);
    let all = files_in(&folder);
    for way in [Store, Balanced, Little, Much] {
        good(pack(&archive, &folder, &way.options()), "create");
        let sound = load(&archive);
        let (rounds, mut noticed) = (or_long(60, 1500), 0);
        for i in 0..rounds {
            let (mut bad, how, r) = (sound.clone(), c.rng.below(8), &mut c.rng);
            let size = bad.len();
            match how {
                0 => bad.truncate(r.below(size)),
                1 => bad.resize(size + 1 + r.below(1000), 7),
                2 if size > 5000 => {
                    let (at, n) = (r.below(size - 4096), r.below(4096));
                    bad[at..at + n].fill(0);
                }
                3 => {
                    if i % 2 == 0 {
                        bad[..64].iter_mut().for_each(|b| *b = r.number() as u8);
                    }
                    bad[r.below(64)] ^= 1;
                }
                _ => {
                    // the end holds the index: hit it often
                    let at = if how < 6 { size - 1 - r.below(size.min(3000)) } else { r.below(size) };
                    bad[at] ^= 1 + r.below(255) as u8;
                }
            }
            save(&bad_file, &bad);
            let Ok(a) = open_with(&bad_file, "") else {
                noticed += 1;
                continue;
            };
            if a.check().is_ok() {
                assert!(how == 1 || bad == sound, "{way:?}: damage of kind {how} went unnoticed");
                continue;
            }
            noticed += 1;
            // what can still be read must be right, and nothing may crash
            for _ in 0..3 {
                let entries = a.entries();
                let Some(e) = entries.get(c.rng.below(entries.len().max(1))) else { break };
                let at = entries.iter().position(|x| x.path == e.path).unwrap();
                if let Some(Ok(data)) = (!e.is_folder()).then(|| a.whole(at)) {
                    assert!(all.get(&e.path) == Some(&data), "a file read from a damaged archive is right");
                }
            }
        }
        assert!(noticed > rounds / 2, "most damage is noticed: {noticed} of {rounds}");
    }
    for n in [0, 1, 7, 8, 63, 64, 65, 1000] {
        save(s.join("junk.furl"), c.make(Kind::Random, n));
        fails(open_with(s.join("junk.furl"), ""), Errc::NotAnArchive, &format!("junk of {n} bytes"));
    }
    fails(open_with(s.join("none.furl"), ""), Errc::NotFound, "missing file");
}

/// Sets it off after some time, up to that many microseconds.
fn stop_later(c: &mut Content, most: usize) -> StopToken {
    let (stop, delay) = (StopToken::new(), Duration::from_micros(c.rng.below(most) as u64));
    let mine = stop.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        mine.stop();
    });
    stop
}
#[test]
fn cancelling() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("cancel"), Content::new("cancel"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    for (i, &kind) in Kind::ALL[..6].iter().enumerate() {
        save(folder.join(format!("f{i}")), c.make(kind, 12_000_000));
    }
    let code = c.make(Kind::Code, 12_000_000);
    save(folder.join("f.gz"), Wrap::Gzip.around(&Packer::usual(1).pack(&code, &mut c.rng), &code, &mut c.rng));
    good(pack(&archive, &folder, &Balanced.options()), "create");
    let (before, inputs, all) = (load(&archive), inputs_in(&folder), files_in(&folder));
    let mut cancelled = 0;
    for _ in 0..or_long(6, 40) {
        let stop = stop_later(&mut c, 90_000);
        match create(&archive, &inputs, &Balanced.options(), NO_PROGRESS, &stop) {
            Ok(_) => save(&archive, &before),
            Err(e) => {
                assert_eq!(e.code, Errc::Cancelled);
                assert!(load(&archive) == before, "the old archive is untouched");
                cancelled += 1;
            }
        }
        let files = fs::read_dir(s.path()).unwrap().filter(|e| e.as_ref().unwrap().path().is_file());
        assert_eq!(files.count(), 1, "no temporary files stay");
    }
    let a = good(open_with(&archive, ""), "open");
    for _ in 0..or_long(6, 40) {
        let (stop, to) = (stop_later(&mut c, 60_000), s.fresh());
        if let Err(e) = a.extract(&[], &to, &ExtractOptions::default(), NO_PROGRESS, &stop) {
            assert_eq!(e.code, Errc::Cancelled);
            cancelled += 1;
            // whatever is there is complete
            for (name, data) in files_in(&to) {
                assert!(all[&name] == data, "{name} is complete");
            }
        }
    }
    assert!(cancelled > 0);
}

/// On Windows links are followed. Up to 1.5.4 those to files came out as empty files, and nobody was told.
#[test]
fn links_are_followed() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("links"), Content::new("links"));
    let (folder, far) = (s.join("in"), s.join("far"));
    let (inside, outside) = (c.make(Kind::Text, 300_000), c.make(Kind::Code, 200_000));
    save(folder.join("sub/real"), &inside);
    save(far.join("below/file"), &outside);
    if HAS_LINKS || !link_to(&far.join("below/file"), &folder.join("to a file")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    save(s.join("gone"), "");
    for (there, link) in [
        (folder.join("sub/real"), folder.join("to one of ours")),
        (far.clone(), folder.join("to a folder")),
        (folder.join("sub"), folder.join("to a folder of ours")),
        (folder.clone(), folder.join("sub/in circles")),
        (folder.clone(), far.join("back")),
        (far.clone(), far.join("below/up")),
        (s.join("gone"), folder.join("to nothing")),
    ] {
        assert!(link_to(&there, &link), "{}", link.display());
    }
    fs::remove_file(s.join("gone")).unwrap();
    let want = files([
        ("sub/real", &inside),
        ("to one of ours", &inside),
        ("to a folder of ours/real", &inside),
        ("to a file", &outside),
        ("to a folder/below/file", &outside),
    ]);
    let look_at = |archive: &Path, r: Result<Stats>, want: &Files, what: &str| {
        let r = good(r, what);
        let left_out: Vec<_> = r.skipped.iter().map(|x| x.path.clone()).collect();
        // what holds these inputs is not packed itself, so somebody has to be told: once, although three links lead there
        assert_eq!(left_out, [folder.join("to nothing"), folder.join("sub/in circles")], "{what}");
        let to = s.fresh();
        good(open_with(archive, "").and_then(|a| a.extract_all(&to)), what);
        same_files(&files_in(&to), want, what);
    };
    for name in ["a.furl", "a.zip", "a.7z", "a.tar"] {
        for way in [Fast, Balanced, Maximum] {
            let archive = s.join(name);
            let r = pack(&archive, &folder, &way.options());
            look_at(&archive, r, &want, &format!("{name}, {way:?}"));
        }
    }
    // a link that is named itself, and a file that changes behind one
    good(make(s.join("one.furl"), &[input(folder.join("to a file"), "x")], &Balanced.options()), "one");
    assert!(good(open_with(s.join("one.furl"), ""), "one").whole(0).unwrap() == outside);
    let versions = s.join("v.furl");
    let keep = || snapshot(&versions, &inputs_in(&folder), &Balanced.options(), NO_PROGRESS, &never());
    look_at(&versions, keep(), &want, "a version");
    let (changed, mut want) = (c.make(Kind::Code, 200_000), want);
    save(far.join("below/file"), &changed);
    want.insert("to a file".into(), changed.clone());
    want.insert("to a folder/below/file".into(), changed);
    look_at(&versions, keep(), &want, "the next version");
}
/// What people have not chosen themselves only gets into an archive if they want that: links that lead out of it can be left out, or the job asks.
#[test]
fn links_that_lead_outside() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("outside"), Content::new("outside"));
    let (folder, far) = (s.join("in"), s.join("far"));
    let (inside, outside) = (c.make(Kind::Text, 50_000), c.make(Kind::Code, 40_000));
    save(folder.join("sub/real"), &inside);
    save(far.join("below/file"), &outside);
    if HAS_LINKS || !link_to(&far.join("below/file"), &folder.join("to a file")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    ["gone", "in/gone"].iter().for_each(|name| save(s.join(name), ""));
    for (there, link) in [
        (folder.join("sub/real"), "to one of ours"),
        (folder.join("sub"), "to a folder of ours"),
        (folder.clone(), "sub/in circles"),
        (folder.join("gone"), "sub/to nothing of ours"),
        // the others lead outside
        (far.clone(), "to a folder"),
        (far.join("below"), "sub/out"), // which is also found behind the link to that folder
        (s.join("gone"), "to nothing"),
        (s.join("."), "up"),
    ] {
        assert!(link_to(&there, &folder.join(link)), "{link}");
    }
    assert!(junction_to(&far, &folder.join("for old programs")));
    hide_link(&folder.join("for old programs"));
    ["gone", "in/gone"].iter().for_each(|name| fs::remove_file(s.join(name)).unwrap());

    let out = |links: &[(&str, &Path)]| -> Vec<LinkOutside> {
        links.iter().map(|(link, to)| LinkOutside { path: folder.join(link), to: to.to_path_buf() }).collect()
    };
    // `far` and the like may be written in another way
    let real = |x: &[LinkOutside]| -> Vec<LinkOutside> {
        let real = |x: &Path| fs::canonicalize(x).unwrap_or_else(|_| fs::canonicalize(s.path()).unwrap().join("gone"));
        x.iter().map(|x| LinkOutside { path: x.path.clone(), to: real(&x.to) }).collect()
    };
    let (one, below, gone) = (far.join("below/file"), far.join("below"), s.join("gone"));
    let can_follow = out(&[("sub\\out", &below), ("to a file", &one), ("to a folder", &far)]);
    let all_out = out(&[
        ("sub\\out", &below),
        ("to a file", &one),
        ("to a folder", &far),
        ("to nothing", &gone),
        ("up", s.path()),
    ]);
    let ours =
        files([("in/sub/real", &inside), ("in/to one of ours", &inside), ("in/to a folder of ours/real", &inside)]);
    let mut with_all = ours.clone();
    for name in ["in/to a file", "in/to a folder/below/file", "in/sub/out/file"] {
        with_all.insert(name.into(), outside.clone());
    }
    let options = |links: LinksOutside| CreateOptions { links_outside: links, ..Fast.options() };
    // hears of everything that was asked
    let asked = Arc::new(Mutex::new(Vec::new()));
    let ask = |answer: AboutLinks| {
        let asked = asked.clone();
        LinksOutside::Ask(Arc::new(move |links: &[LinkOutside], more| {
            assert!(!more, "behind these there are no others");
            asked.lock().unwrap().push(links.to_vec());
            answer
        }))
    };
    let look_at = |archive: &Path, want: &Files, what: &str| {
        let to = s.fresh();
        good(open_with(archive, "").and_then(|a| a.extract_all(&to)), what);
        same_files(&files_in(&to), want, what);
        let a = good(open_with(archive, ""), what);
        let folders: BTreeSet<_> = a.entries().iter().filter(|e| e.is_folder()).map(|e| e.path.clone()).collect();
        for name in ["in/to a folder", "in/sub/out"] {
            assert_eq!(folders.contains(name), want.len() > 3, "{what}: nothing is left of {name}");
        }
    };
    for name in ["a.furl", "a.zip", "a.7z", "a.tar", "versions"] {
        let archive = s.join(name);
        let make = |links: LinksOutside| match name {
            "versions" => snapshot(&s.join("v.furl"), &[input(&folder, "")], &options(links), NO_PROGRESS, &never()),
            _ => make(&archive, &[input(&folder, "")], &options(links)),
        };
        let archive = if name == "versions" { s.join("v.furl") } else { archive.clone() };
        let contents = |what: &str, links: LinksOutside, want: &Files, told: &[LinkOutside], skipped: usize| {
            let what = format!("{name}, {what}");
            let r = good(make(links), &what);
            assert_eq!(real(&r.links_outside), real(told), "{what}");
            let as_people_know_it = |x: &LinkOutside| !x.to.to_string_lossy().starts_with(r"\\?\");
            assert!(r.links_outside.iter().all(as_people_know_it), "{what}: {:?}", r.links_outside);
            let left_out: Vec<_> = r.skipped.iter().map(|x| x.path.display().to_string()).collect();
            assert_eq!(left_out.len(), skipped, "{what}: {left_out:?}");
            look_at(&archive, want, &what);
            if name == "a.furl" { contents_of(&archive) } else { load(&archive) }
        };
        // twice nothing of ours, in a folder and behind the link to it; then also nothing outside, and up
        let followed = contents("follow", LinksOutside::Follow, &with_all, &can_follow, 4);
        contents("leave out", LinksOutside::LeaveOut, &ours, &all_out, 2);
        assert!(asked.lock().unwrap().is_empty());
        // whatever the answer is, people hear of the links that nobody could follow, and that were not in the question
        for (answer, want) in [(AboutLinks::Follow, &with_all), (AboutLinks::LeaveOut, &ours)] {
            let what = format!("{answer:?} is the answer");
            let all = contents(&what, ask(answer), want, &can_follow, 4);
            // versions become more, and how 7-Zip packs is up to 7-Zip
            let same = all == followed || ["versions", "a.7z"].contains(&name);
            assert!(same || answer == AboutLinks::LeaveOut, "{name}, {what}: not the same archive");
            let asked = std::mem::take(&mut *asked.lock().unwrap());
            assert_eq!(asked.iter().map(|x| real(x)).collect::<Vec<_>>(), [real(&can_follow)], "{name}, {what}");
        }
        let before = load(&archive);
        fails(make(ask(AboutLinks::Abort)), Errc::Cancelled, name);
        assert!(load(&archive) == before, "{name}: nothing happens to the archive");
        asked.lock().unwrap().clear();
    }
    // what is still to be done counts everything once
    let seen = Mutex::new(Progress::default());
    let note = |p: &Progress| *seen.lock().unwrap() = p.clone();
    let (archive, ask_first) = (s.join("p.furl"), options(ask(AboutLinks::Follow)));
    let r = good(create(&archive, &[input(&folder, "")], &ask_first, Some(&note), &never()), "with a question");
    let seen = seen.into_inner().unwrap();
    assert_eq!((seen.bytes_total, seen.files_total), (r.bytes_in, r.files));
    asked.lock().unwrap().clear();
    // Nobody is asked about links that nobody could follow, or about none.
    for name in ["to a file", "to a folder", "sub/out", "up", "to nothing"] {
        let link = folder.join(name);
        if name != "up" && name != "to nothing" {
            fs::remove_dir(&link).or_else(|_| fs::remove_file(&link)).unwrap();
        }
    }
    for left in [2, 0] {
        let r = good(make(s.join("b.furl"), &[input(&folder, "")], &options(ask(AboutLinks::Abort))), "nothing to ask");
        assert_eq!((r.links_outside.len(), r.skipped.len()), (0, 2 + left));
        ["up", "to nothing"].iter().for_each(|name| {
            _ = fs::remove_dir(folder.join(name)).or_else(|_| fs::remove_file(folder.join(name)));
        });
    }
    assert!(asked.lock().unwrap().is_empty());
    // whoever names a link has chosen what is behind it
    assert!(link_to(&far, &s.join("chosen")));
    let r = good(make(s.join("c.furl"), &[s.join("chosen").into()], &options(LinksOutside::LeaveOut)), "a chosen link");
    assert_eq!((r.files, r.links_outside.len(), r.skipped.len()), (1, 0, 0));
}
/// While somebody thinks about the answer, somebody else lets a link lead to another place. Whatever the answer is, nothing goes in from there: nobody has heard of it.
#[test]
fn links_that_change_while_somebody_is_asked() {
    let _alone = alone();
    // The first link that is changed was in no question, as it leads to something that is packed anyway. `at`: the question after which that happens.
    for (link, was, at, answers, want) in [
        ("in/inner", "in/own", 0, &[AboutLinks::LeaveOut][..], &["in/own"][..]),
        ("in/inner folder", "in/sub", 0, &[AboutLinks::LeaveOut], &["in/inner", "in/own"]),
        ("in/plans", "far", 0, &[AboutLinks::Follow, AboutLinks::LeaveOut], &["in/inner", "in/own"]),
        (
            "in/inner",
            "in/own",
            1,
            &[AboutLinks::Follow, AboutLinks::Follow, AboutLinks::LeaveOut],
            &["in/own", "in/plans/file"],
        ),
        (
            "in/plans",
            "far",
            1,
            &[AboutLinks::Follow, AboutLinks::Follow, AboutLinks::LeaveOut],
            &["in/inner", "in/own"],
        ),
        (
            "far/more",
            "other",
            1,
            &[AboutLinks::Follow, AboutLinks::Follow, AboutLinks::LeaveOut],
            &["in/inner", "in/own", "in/plans/file"],
        ),
    ] {
        for kind in ["a.furl", "a.zip", "v.furl"] {
            let what = format!("{kind}, {link} after question {at}");
            let s = Scratch::new("links-change");
            for name in ["in/own", "in/sub/file", "far/file", "other/file"] {
                save(s.join(name), name);
            }
            // the same names, and the same size
            save(s.join("private/file"), "PRIVATE");
            save(s.join("private/letter"), "PRIVATE");
            if HAS_LINKS || !link_to(&s.join("in/own"), &s.join("in/inner")) {
                return println!("Links go into archives as links here, or nobody may make any");
            }
            for (link, there) in [("in/inner folder", "in/sub"), ("in/plans", "far"), ("far/more", "other")] {
                assert!(link_to(&s.join(there), &s.join(link)), "{link}");
            }
            assert!(real(&s.join(link)) == real(&s.join(was)));
            let asked = Arc::new(Mutex::new(Vec::new()));
            let (count, says) = (asked.clone(), answers.to_vec());
            let (path, to) = (s.join(link), s.join(if s.join(was).is_dir() { "private" } else { "private/letter" }));
            let ask = LinksOutside::Ask(Arc::new(move |links: &[LinkOutside], _| {
                let mut asked = count.lock().unwrap();
                if asked.len() == at {
                    fs::remove_dir(&path).or_else(|_| fs::remove_file(&path)).unwrap();
                    assert!(link_to(&to, &path));
                }
                asked.push(links.iter().map(|x| x.path.clone()).collect::<Vec<_>>());
                says.get(asked.len() - 1).copied().unwrap_or(AboutLinks::Abort)
            }));
            let options = CreateOptions { links_outside: ask, ..at_level(Level::Fast) };
            let (archive, inputs) = (s.join(kind), [Input::from(s.join("in"))]);
            let r = match kind {
                "v.furl" => snapshot(&archive, &inputs, &options, NO_PROGRESS, &never()),
                _ => make(&archive, &inputs, &options),
            };
            let (r, asked) = (good(r, &what), asked.lock().unwrap().clone());
            let to = s.fresh();
            good(good(open_with(&archive, ""), &what).extract_all(&to), &what);
            let there = files_in(&to);
            assert!(!there.values().any(|x| x == b"PRIVATE"), "{what}: nobody has agreed to this: {:?}", there.keys());
            for name in want {
                assert!(there.contains_key(*name), "{what}: {name} is missing: {:?}", there.keys());
            }
            assert_eq!(asked.len(), answers.len(), "{what}: {asked:?}");
            // whoever said no in the end is told what has been left out, and whoever was asked once more, about this link
            assert!(
                r.links_outside.iter().any(|x| x.path.ends_with(Path::new(link).file_name().unwrap())),
                "{what}: {:?}",
                r.links_outside
            );
        }
    }
}
/// Links to one place, and in there others to other places. Whoever has agreed to the first one has not heard of those, so there is a second question about them, and nothing goes in that nobody has seen.
#[test]
fn links_behind_links() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("behind-links"), Content::new("behind-links"));
    let names = ["in/own", "far/file", "far/sub/deep", "private/letter", "other/file", "last/file"];
    let data: Vec<_> = names.iter().map(|_| c.make(Kind::Text, 5_000)).collect();
    names.iter().zip(&data).for_each(|(name, data)| save(s.join(name), data));
    if HAS_LINKS || !link_to(&s.join("far/sub/deep"), &s.join("in/note")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    save(s.join("gone"), "");
    for (link, there) in [
        ("in/plans", "far"),
        ("far/letter", "private/letter"),
        ("far/other", "other"),
        ("other/further", "last"),
        // nothing new, or nothing at all
        ("far/sub again", "far/sub"),
        ("other/deep", "far/sub/deep"),
        ("far/home", "in"),
        ("far/to nothing", "gone"),
    ] {
        assert!(link_to(&s.join(there), &s.join(link)), "{link}");
    }
    fs::remove_file(s.join("gone")).unwrap();
    let first = ["in/note", "in/plans"];
    let second = ["in/plans/letter", "in/plans/other", "in/plans/other/further"];
    let ours = files([("in/own", &data[0])]);
    let mut agreed = ours.clone();
    agreed.extend(files([("in/note", &data[2]), ("in/plans/file", &data[1]), ("in/plans/sub/deep", &data[2])]));
    let mut all = agreed.clone();
    all.extend(files([
        ("in/plans/letter", &data[3]),
        ("in/plans/other/file", &data[4]),
        ("in/plans/other/deep", &data[2]),
        ("in/plans/other/further/file", &data[5]),
    ]));
    let options = |links: LinksOutside| CreateOptions { links_outside: links, ..Fast.options() };
    let inputs = [input(s.join("in"), "")];
    let add = UpdateRequest { add: inputs.to_vec(), ..Default::default() };
    // a new archive of two kinds, one that something is added to, and a new version
    for kind in ["new.furl", "new.zip", "added.furl", "versions.furl"] {
        let archive = s.join(kind);
        let make = |links: LinksOutside| match kind {
            "added.furl" => {
                save(s.join("before"), "before");
                good(make(&archive, &[s.join("before").into()], &Fast.options()), kind);
                update(&archive, &add, &options(links), NO_PROGRESS, &never())
            }
            "versions.furl" => snapshot(&archive, &inputs, &options(links), NO_PROGRESS, &never()),
            _ => make(&archive, &inputs, &options(links)),
        };
        for (answers, want, left) in [
            (&[AboutLinks::LeaveOut][..], &ours, &first[..]),
            (&[AboutLinks::Follow, AboutLinks::LeaveOut], &agreed, &second[..2]),
            (&[AboutLinks::Follow, AboutLinks::Follow], &all, &[]),
        ] {
            let what = format!("{kind}, {answers:?}");
            let questions = Arc::new(Mutex::new(Vec::new()));
            let (asked, answer) = (questions.clone(), answers.to_vec());
            let ask = LinksOutside::Ask(Arc::new(move |links: &[LinkOutside], more| {
                let mut asked = asked.lock().unwrap();
                asked.push((more, links.to_vec()));
                answer[asked.len() - 1]
            }));
            let r = good(make(ask), &what);
            // which links, and where they lead
            let link = |name: &&str| (s.join(name), real(&s.join(name)).unwrap());
            let shown = |links: &[LinkOutside]| -> Vec<_> {
                links.iter().map(|x| (x.path.clone(), real(&x.to).unwrap())).collect()
            };
            let questions: Vec<_> = questions.lock().unwrap().iter().map(|(more, x)| (*more, shown(x))).collect();
            let want_asked = [(false, &first[..]), (true, &second[..])];
            let want_asked: Vec<_> =
                want_asked.iter().take(answers.len()).map(|(more, x)| (*more, x.iter().map(link).collect())).collect();
            assert_eq!(questions, want_asked, "{what}");
            for name in left {
                assert!(r.links_outside.iter().any(|x| x.path == s.join(name)), "{what}: nobody says what is missing");
            }
            // what leads to nothing is missing as soon as somebody wants to go there, whatever else is left out
            let missing: Vec<_> = r.skipped.iter().map(|x| x.path.clone()).collect();
            let goes_there = answers[0] == AboutLinks::Follow;
            assert_eq!(missing, Vec::from_iter(goes_there.then(|| s.join("in/plans/to nothing"))), "{what}");
            let to = s.fresh();
            good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), &what);
            let mut found = files_in(&to);
            found.retain(|name, _| name.starts_with("in/"));
            same_files(&found, want, &what);
            let entries = good(open_with(&archive, ""), &what);
            for name in left {
                assert!(entries.entries().iter().all(|e| e.path != *name), "{what}: something is left of {name}");
            }
        }
        // whoever is not asked gets the same as somebody who agrees to everything
        good(make(LinksOutside::Follow), kind);
        let to = s.fresh();
        good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), kind);
        let mut found = files_in(&to);
        found.retain(|name, _| name.starts_with("in/"));
        same_files(&found, &all, kind);
        // and nothing happens if somebody has second thoughts
        let before = load(&archive);
        let ask = LinksOutside::Ask(Arc::new(
            |_: &[LinkOutside], more| {
                if more { AboutLinks::Abort } else { AboutLinks::Follow }
            },
        ));
        if kind != "added.furl" {
            fails(make(ask), Errc::Cancelled, kind);
            assert!(load(&archive) == before, "{kind}");
        }
    }
}
/// All files that can be reached from a folder without going to something that is `left_out` by its name, as they are really called. `told`: what is missing, and somebody has been told.
fn all_behind(folder: &Path, left_out: &str, told: &[Skipped]) -> BTreeSet<PathBuf> {
    let real = |x: &Skipped| fs::canonicalize(x.path.parent().unwrap()).unwrap().join(x.path.file_name().unwrap());
    let links: BTreeSet<_> = told.iter().map(real).collect();
    let places: BTreeSet<_> = told.iter().filter_map(|x| fs::canonicalize(&x.path).ok()).collect();
    let (mut open, mut seen, mut all) = (vec![fs::canonicalize(folder).unwrap()], BTreeSet::new(), BTreeSet::new());
    while let Some(at) = open.pop() {
        if !seen.insert(at.clone()) {
            continue;
        }
        for path in entries_of(&at, left_out) {
            match fs::canonicalize(&path) {
                Err(_) => assert!(links.contains(&path), "nobody says that {} leads to nothing", path.display()),
                Ok(there) if !there.is_dir() => _ = all.insert(there),
                Ok(there) if !places.contains(&there) => open.push(there),
                Ok(_) => {}
            }
        }
    }
    all
}
fn real(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}
/// The link itself, not what it leads to.
fn real_link(path: &Path) -> PathBuf {
    real(path.parent().unwrap()).unwrap().join(path.file_name().unwrap())
}
fn entries_of(folder: &Path, left_out: &str) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).unwrap().map(|e| e.unwrap().path());
    all.filter(|path| path.file_name().unwrap() != left_out).collect()
}
/// All files that can be reached without leaving the inputs, except to where somebody has agreed to go, and all links that lead out of these, also those to nothing, as they are really called. What is
/// `left_out` by its name, and everything in there, is outside as well.
fn all_inside(inputs: &[Input], left_out: &str, agreed: &BTreeSet<PathBuf>) -> (BTreeSet<PathBuf>, BTreeSet<PathBuf>) {
    let named = inputs.iter().filter(|x| x.source.file_name().unwrap() != left_out);
    let roots: Vec<PathBuf> = named.filter_map(|x| real(&x.source)).collect();
    let has = |root: &Path, to: &Path| to.strip_prefix(root).is_ok_and(|rest| rest.iter().all(|x| x != left_out));
    let (mut open, mut seen) = (roots.clone(), BTreeSet::new());
    let (mut files, mut out) = (BTreeSet::new(), BTreeSet::new());
    while let Some(at) = open.pop() {
        if !seen.insert(at.clone()) {
            continue;
        }
        if at.is_file() {
            files.insert(at);
            continue;
        }
        for path in entries_of(&at, left_out) {
            match real(&path) {
                Some(to) if roots.iter().chain(agreed).any(|root| has(root, &to)) => open.push(to),
                _ => _ = out.insert(path),
            }
        }
    }
    (files, out)
}
/// Links at random, inside and outside, in circles, across and to nothing: it comes to an end, every file is what stands under its name on the disk, and
/// nothing is missing that nobody is told about.
#[test]
fn links_at_random() {
    let _alone = alone();
    let mut c = Content::new("random-links");
    for round in 0..or_long(12, 100) {
        let s = Scratch::new("random-links");
        let (root, mut folders, mut all) = (s.join("in"), vec![s.join("in"), s.join("far")], Vec::new());
        for i in 0..c.rng.below(12) + 2 {
            let folder = folders[c.rng.below(folders.len())].join(format!("d{i}"));
            folders.push(folder);
        }
        for (i, folder) in folders.iter().enumerate() {
            save(folder.join("own"), format!("of folder {i} in round {round}"));
            all.push(folder.join("own"));
        }
        if HAS_LINKS || !link_to(&all[0], &root.join("first")) {
            return println!("Links go into archives as links here, or nobody may make any");
        }
        for i in 0..c.rng.below(40) {
            let link = folders[c.rng.below(folders.len())].join(format!("l{i}"));
            let made = match c.rng.below(6) {
                0 => link_to(&all[c.rng.below(all.len())], &link),
                1 => junction_to(&folders[c.rng.below(folders.len())], &link),
                2 => link_to_nothing(&s, c.rng.one_in(2), &link),
                _ => link_to(&folders[c.rng.below(folders.len())], &link),
            };
            assert!(made);
        }
        let inputs = if c.rng.one_in(3) { inputs_in(&root) } else { vec![input(&root, "")] };
        // a folder that is left out by its name, with all that is in there, and now and then one of the inputs
        let left_out = *c.rng.pick(&["", "", "d0", "d1", "d2"]);
        let beside = if inputs.len() == 1 && inputs[0].source == root { s.path() } else { &root };
        let look_at = |archive: &Path, stats: &Stats| {
            assert!(stats.files < 20_000, "round {round}: {} files", stats.files);
            let (to, options) = (s.fresh(), ExtractOptions { threads: 2, ..Default::default() });
            good(open_with(archive, "").and_then(|a| a.extract(&[], &to, &options, NO_PROGRESS, &never())), "extract");
            let mut packed = BTreeSet::new();
            for (name, data) in files_in(&to) {
                assert!(load(beside.join(&name)) == data, "round {round}: {name}");
                packed.insert(data);
            }
            for path in all_behind(&root, left_out, &stats.skipped) {
                let what = path.display();
                assert!(packed.contains(&load(&path)), "round {round}: {what} is missing, and nobody says so");
            }
        };
        // a few are enough for so little, and no number of them may change anything
        let exclude = if left_out.is_empty() { vec![] } else { vec![left_out.to_string()] };
        let with = |threads| CreateOptions { threads, exclude: exclude.clone(), ..Fast.options() };
        let archive = s.join("a.furl");
        let stats = good(make(&archive, &inputs, &with(1)), "pack");
        look_at(&archive, &stats);
        let again = good(make(s.join("b.furl"), &inputs, &with(5)), "pack again");
        assert!(contents_of(&archive) == contents_of(&s.join("b.furl")), "round {round}: not the same every time");
        assert_eq!(stats.skipped.len(), again.skipped.len());
        // Without links that lead outside: nothing is there that lies elsewhere, everything else is, and each of them is named, once.
        let stay = |threads| CreateOptions { links_outside: LinksOutside::LeaveOut, ..with(threads) };
        let stats = good(make(&archive, &inputs, &stay(1)), "stay inside");
        let again = good(make(s.join("b.furl"), &inputs, &stay(5)), "stay inside again");
        assert!(contents_of(&archive) == contents_of(&s.join("b.furl")), "round {round}: not the same every time");
        assert_eq!(stats.links_outside, again.links_outside, "round {round}");
        let to = s.fresh();
        good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), "extract");
        let packed: BTreeSet<_> = files_in(&to).keys().map(|name| real(&beside.join(name)).unwrap()).collect();
        let (there, out) = all_inside(&inputs, left_out, &BTreeSet::new());
        assert!(packed == there, "round {round}: {:?} in the archive, but {:?} on the disk", packed, there);
        let named: Vec<_> = stats.links_outside.iter().map(|x| real_link(&x.path)).collect();
        assert_eq!(named.len(), named.iter().collect::<BTreeSet<_>>().len(), "round {round}: some come twice");
        assert_eq!(named.into_iter().collect::<BTreeSet<_>>(), out, "round {round}");
        // Whoever is asked: nothing is in the archive that lies elsewhere and was not shown, and nothing is missing that somebody has agreed to and is not told about.
        for last in [AboutLinks::Follow, AboutLinks::LeaveOut] {
            let what = format!("round {round}, in the end {last:?}");
            let shown = Arc::new(Mutex::new(Vec::new()));
            let asked = shown.clone();
            let ask = LinksOutside::Ask(Arc::new(move |links: &[LinkOutside], more| {
                asked.lock().unwrap().push((more, links.iter().map(|x| real(&x.to).unwrap()).collect::<Vec<_>>()));
                if more { last } else { AboutLinks::Follow }
            }));
            let stats = good(make(&archive, &inputs, &CreateOptions { links_outside: ask, ..with(3) }), &what);
            let mut agreed = BTreeSet::new();
            for (i, (more, places)) in shown.lock().unwrap().iter().enumerate() {
                assert!(*more == (i == 1) && i < 2 && !places.is_empty(), "{what}: question {i}");
                let is_open = |rest: &Path| rest.iter().all(|x| x != left_out);
                let known = |to: &Path| agreed.iter().any(|x: &PathBuf| to.strip_prefix(x).is_ok_and(is_open));
                assert!(!more || places.iter().all(|to| !known(to)), "{what}: asked again about what is known");
                if !more || last == AboutLinks::Follow {
                    agreed.extend(places.iter().cloned());
                }
            }
            let to = s.fresh();
            good(open_with(&archive, "").and_then(|a| a.extract_all(&to)), &what);
            let packed: BTreeSet<_> = files_in(&to).keys().map(|name| real(&beside.join(name)).unwrap()).collect();
            let (there, _) = all_inside(&inputs, left_out, &agreed);
            let strange: Vec<_> = packed.difference(&there).collect();
            assert!(strange.is_empty(), "{what}: nobody has agreed to {strange:?}");
            let told: Vec<_> = stats.skipped.iter().filter_map(|x| real(&x.path)).collect();
            let missing = there.difference(&packed).find(|x| !told.iter().any(|to| x.starts_with(to)));
            assert_eq!(missing, None, "{what}: it is missing, and nobody says so");
            if last == AboutLinks::Follow {
                good(make(s.join("b.furl"), &inputs, &with(2)), &what);
                assert!(contents_of(&archive) == contents_of(&s.join("b.furl")), "{what}: not as without questions");
            }
        }
        // What changes behind a link is noticed. Links that have never led anywhere are nothing that anybody misses, unless they are named.
        let versions = s.join("v.furl");
        for _ in 0..3 {
            let stats = good(snapshot(&versions, &inputs, &with(3), NO_PROGRESS, &never()), "a version");
            look_at(&versions, &stats);
            assert!(
                stats.stale.is_none() || inputs.iter().any(|x| stats.stale.as_ref() == Some(&x.source)),
                "round {round}"
            );
            for _ in 0..c.rng.below(4) {
                save(&all[c.rng.below(all.len())], format!("changed to {} in round {round}", c.rng.number()));
            }
        }
    }
}
/// What is left out by its name does not come in through a link either, unless somebody wants what lies outside.
#[test]
fn links_to_what_is_left_out() {
    let _alone = alone();
    let s = Scratch::new("omitted-links");
    ["in/own", "in/omitted/deep/secret", "omitted/letter", "in/x.tmp"].iter().for_each(|name| save(s.join(name), name));
    if HAS_LINKS || !link_to(&s.join("in/omitted/deep/secret"), &s.join("in/note")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    for (link, there) in
        [("in/all", "in/omitted"), ("in/there", "omitted"), ("in/one", "omitted/letter"), ("in/y", "in/x.tmp")]
    {
        assert!(link_to(&s.join(there), &s.join(link)), "{link}");
    }
    // somebody has named both folders, and then left one of them out
    let inputs = [s.join("in").into(), s.join("omitted").into()];
    for kind in ["a.furl", "a.zip", "versions.furl"] {
        for (links_outside, count, told) in [(LinksOutside::LeaveOut, 1, 5), (LinksOutside::Follow, 6, 5)] {
            let what = format!("{kind}, {links_outside:?}");
            let exclude = ["omitted", "*.tmp"].map(String::from).to_vec();
            let options = CreateOptions { links_outside, exclude, ..Fast.options() };
            let r = match kind {
                "versions.furl" => snapshot(&s.join(kind), &inputs, &options, NO_PROGRESS, &never()),
                _ => make(s.join(kind), &inputs, &options),
            };
            let r = good(r, &what);
            assert_eq!((r.files, r.links_outside.len(), r.skipped.len()), (count, told, 0), "{what}");
            let to = s.fresh();
            good(open_with(s.join(kind), "").and_then(|a| a.extract_all(&to)), &what);
            let names: Vec<_> = files_in(&to).into_keys().collect();
            let all = ["in/all/deep/secret", "in/note", "in/one", "in/own", "in/there/letter", "in/y"];
            assert_eq!(names, if count == 1 { &all[3..4] } else { &all[..] }, "{what}");
        }
    }
}
/// An archive never has itself in it, whatever it is called where it was found.
#[test]
fn links_to_the_archive_itself() {
    let _alone = alone();
    for disk in [Disk::AsItIs, Disk::Poor] {
        pretend(disk);
        the_archive_in_itself(disk);
        pretend(Disk::AsItIs);
    }
}
fn the_archive_in_itself(disk: Disk) {
    let s = Scratch::new("in-itself");
    let folder = s.join("in");
    save(folder.join("own"), "own");
    save(folder.join("empty"), "");
    let names = |archive: &Path, what: &str| {
        let to = s.fresh();
        good(open_with(archive, "").and_then(|a| a.extract_all(&to)), what);
        files_in(&to)
    };
    // One that keeps versions is changed where it lies, so all of its names lead to it. A new one takes the place of the old one, whose other names are ordinary files from then on.
    for (kind, stays) in [("v.furl", true), ("a.furl", false), ("a.zip", false)] {
        if kind == "a.zip" && !with_library() {
            continue;
        }
        let archive = folder.join(kind);
        let again = |what: &str| {
            let r = match stays {
                true => snapshot(&archive, &[folder.clone().into()], &Fast.options(), NO_PROGRESS, &never()),
                false => make(&archive, &[folder.clone().into()], &Fast.options()),
            };
            assert!(good(r, what).skipped.is_empty(), "{what}");
            names(&archive, what)
        };
        let want = files([("in/own", "own"), ("in/empty", "")]);
        same_files(&again(kind), &want, kind);
        same_files(&again(kind), &want, &format!("{kind}, once more"));
        let before = load(&archive);
        fs::hard_link(&archive, folder.join("another name")).unwrap();
        for _ in 0..2 {
            let mut want = want.clone();
            // without numbers nobody can tell that it is the same file
            if cfg!(windows) && disk == Disk::Poor && stays {
                break;
            }
            if !stays {
                want.insert("in/another name".into(), before.clone());
            }
            same_files(&again(kind), &want, &format!("{kind} with another name"));
        }
        fs::remove_file(folder.join("another name")).unwrap();
        // links with other names, to the file and to its folder
        if HAS_LINKS || !link_to(&archive, &folder.join("latest")) {
            println!("Links go into archives as links here, or nobody may make any");
        } else {
            fs::create_dir(s.join("beside")).unwrap();
            assert!(link_to(&folder, &s.join("beside/way")) && link_to(&s.join("beside"), &folder.join("beside")));
            same_files(&again(kind), &want, &format!("{kind} with links to it"));
            fs::remove_file(folder.join("latest")).unwrap();
            fs::remove_dir(folder.join("beside")).unwrap();
            remove_all(&s.join("beside")).unwrap();
        }
        fs::remove_file(&archive).unwrap();
    }
    // A link in the place of the archive gives way to it. What it leads to does not.
    if HAS_LINKS || !link_to(&s.join("far/old"), &folder.join("a.furl")) {
        return;
    }
    save(s.join("far/old"), "something old");
    good(make(folder.join("a.furl"), &[folder.clone().into(), s.join("far").into()], &Fast.options()), "a link");
    let want = files([("in/own", "own"), ("in/empty", ""), ("far/old", "something old")]);
    same_files(&names(&folder.join("a.furl"), "a link"), &want, "a link in its place");
    assert!(load(s.join("far/old")) == b"something old");
}
fn link_to_nothing(s: &Scratch, folder: bool, link: &Path) -> bool {
    let gone = s.join("gone");
    if folder {
        fs::create_dir(&gone).unwrap()
    } else {
        save(&gone, "")
    }
    let made = link_to(&gone, link);
    if folder { fs::remove_dir(&gone) } else { fs::remove_file(&gone) }.unwrap();
    made
}
/// Windows has some in every profile that lead old programs to the new places. Nobody has to be told of them.
#[test]
fn links_for_old_programs() {
    let _alone = alone();
    let s = Scratch::new("old-links");
    let folder = s.join("in");
    save(folder.join("Documents/file"), "contents");
    if HAS_LINKS {
        return println!("There are none here");
    }
    assert!(junction_to(&folder.join("Documents"), &folder.join("My Documents")));
    let count = |what: &str| {
        let stats = good(make(s.join("a.furl"), &[input(&folder, "in")], &Fast.options()), what);
        assert!(stats.skipped.is_empty(), "{what}");
        (stats.files, stats.folders)
    };
    assert_eq!(count("an ordinary junction"), (2, 3));
    hide_link(&folder.join("My Documents"));
    assert_eq!(count("one of Windows"), (1, 3));
}
/// Projects of many parts that all have links to each other have more ways through them than there are atoms.
#[test]
fn links_to_each_other() {
    let _alone = alone();
    const PARTS: usize = 25;
    let s = Scratch::new("each-other");
    let part = |i: usize| s.join("project").join(format!("part {i}"));
    for i in 0..PARTS {
        save(part(i).join("code"), format!("of part {i}"));
    }
    if HAS_LINKS || !link_to(&part(1), &part(0).join("needs 1")) {
        return println!("Links go into archives as links here, or nobody may make any");
    }
    for (i, k) in (0..PARTS).flat_map(|i| (0..PARTS).map(move |k| (i, k))) {
        assert!(i == k || (i, k) == (0, 1) || link_to(&part(k), &part(i).join(format!("needs {k}"))));
    }
    let start = Instant::now();
    // all of it: every link once
    let stats = good(make(s.join("all.furl"), &[input(s.join("project"), "")], &Fast.options()), "all");
    assert_eq!((stats.files as usize, stats.skipped.len()), (PARTS * PARTS, 0));
    // one part alone: every other one is there
    let stats = good(make(s.join("one.furl"), &[input(part(0), "")], &Fast.options()), "one");
    assert_eq!((stats.files as usize, stats.skipped.len()), (PARTS, 0));
    assert!(start.elapsed() < Duration::from_secs(60));
}

/// Waits until the processors have nothing to do for this program any more. How long that took.
fn stands_still() -> Duration {
    let start = Instant::now();
    loop {
        let (before, since) = (busy_time(), start.elapsed());
        std::thread::sleep(Duration::from_millis(60));
        if busy_time() - before < Duration::from_millis(10) {
            return since;
        }
        assert!(since < Duration::from_secs(20), "it goes on, although it is paused");
    }
}
/// What comes out does not depend on pauses, wherever they fall.
#[test]
fn pausing() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("pause"), Content::new("pause"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    for (i, &kind) in Kind::ALL.iter().enumerate() {
        save(folder.join(format!("f{i}")), c.make(kind, or_long(1_500_000, 12_000_000)));
    }
    let code = c.make(Kind::Code, 2_000_000);
    save(folder.join("f.gz"), Wrap::Gzip.around(&Packer::usual(1).pack(&code, &mut c.rng), &code, &mut c.rng));
    save(folder.join("photo.jpg"), photo(&mut c.rng));
    let (inputs, all) = (inputs_in(&folder), files_in(&folder));
    let _small = SmallGroups::of(4);
    for way in WAYS {
        let options = way.options();
        good(pack(&archive, &folder, &options), "create");
        let before = contents_of(&archive);
        let (r, pauses) = with_pauses(|stop| create(&archive, &inputs, &options, NO_PROGRESS, stop));
        good(r, "create with pauses");
        assert!(pauses != 0 && contents_of(&archive) == before, "{way:?}: {pauses} pauses have changed the archive");
        let (a, to) = (good(open_with(&archive, ""), "open"), s.fresh());
        good(with_pauses(|stop| a.test(NO_PROGRESS, stop)).0, "test with pauses");
        let extract = |stop: &StopToken| a.extract(&[], &to, &ExtractOptions::default(), NO_PROGRESS, stop);
        good(with_pauses(extract).0, "extract with pauses");
        same_files(&files_in(&to), &all, "extracted with pauses");
    }
}
/// Nobody works meanwhile, the clock stands, and it can be cancelled.
#[test]
fn a_long_pause() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("long-pause"), Content::new("long-pause"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    for i in 0..8 {
        save(folder.join(format!("f{i}")), c.make(if i % 2 == 0 { Kind::Text } else { Kind::Code }, 12_000_000));
    }
    let options = Maximum.options();
    good(pack(&archive, &folder, &options), "create");
    let inputs = inputs_in(&folder);
    for cancel in [false, true] {
        let before = (contents_of(&archive), load(&archive));
        let (stop, seen, over) = (StopToken::new(), Mutex::new(Progress::default()), AtomicBool::new(false));
        let watch = |p: &Progress| *seen.lock().unwrap() = p.clone();
        let begun = Instant::now();
        let (r, asleep) = std::thread::scope(|scope| {
            let job = scope.spawn(|| {
                let r = create(&archive, &inputs, &options, Some(&watch), &stop);
                over.store(true, Relaxed);
                r
            });
            let _let_go = LetGo(&stop);
            while !matches!(seen.lock().unwrap().phase, Phase::Compressing) {
                std::thread::sleep(Duration::from_millis(1));
            }
            stop.pause();
            let pause = Instant::now();
            stands_still();
            std::thread::sleep(Duration::from_millis(250)); // the news come less often now
            let first = seen.lock().unwrap().clone();
            std::thread::sleep(Duration::from_millis(500));
            let second = seen.lock().unwrap().clone();
            assert!(stop.paused() && !stop.cancelled() && !over.load(Relaxed), "it was over before the pause");
            assert_eq!((first.bytes_done, first.seconds), (second.bytes_done, second.seconds), "the clock stands");
            let asleep = pause.elapsed();
            if cancel {
                stop.stop()
            } else {
                stop.resume()
            }
            let r = job.join().unwrap();
            assert!(!cancel || pause.elapsed() - asleep < Duration::from_secs(10), "it can be cancelled at any time");
            (r, asleep)
        });
        assert!(!stop.paused());
        if cancel {
            fails(r, Errc::Cancelled, "cancelled during a pause");
        } else {
            let worked = Duration::from_secs_f64(good(r, "create").seconds);
            assert!(worked <= begun.elapsed() - asleep, "{worked:?} of work, {asleep:?} of sleep");
        }
        assert!(contents_of(&archive) == before.0 && (!cancel || load(&archive) == before.1), "it is as it was");
        assert_eq!(fs::read_dir(s.path()).unwrap().count(), 2, "nothing else stays");
    }
    // paused before it has begun, and no pause for what has been cancelled
    let stop = StopToken::new();
    stop.pause();
    std::thread::scope(|scope| {
        let job = scope.spawn(|| create(&archive, &inputs, &Fast.options(), NO_PROGRESS, &stop));
        let _let_go = LetGo(&stop);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!job.is_finished());
        stop.resume();
        assert!(good(job.join().unwrap(), "create").seconds > 0.0);
    });
    stop.stop();
    stop.pause();
    assert!(!stop.paused() && stop.stopped());
}

#[test]
fn files_that_are_there_already() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("conflicts"), Content::new("conflicts"));
    let (ours, theirs) = (c.make(Kind::Text, 1000), c.make(Kind::Text, 2000));
    save(s.join("in/a.txt"), &ours);
    save(s.join("in/b.txt"), &ours);
    good(pack(s.join("a.furl"), &s.join("in"), &Balanced.options()), "create");
    let a = good(open_with(s.join("a.furl"), ""), "open");
    for choice in [Conflict::Replace, Conflict::Skip, Conflict::Rename, Conflict::Abort] {
        let (to, asked) = (s.fresh(), AtomicU32::new(0));
        save(to.join("a.txt"), &theirs);
        let ask = |i: &ConflictInfo| {
            asked.fetch_add(1, Relaxed);
            assert_eq!((i.existing_size, i.incoming.path.as_str()), (2000, "a.txt"));
            choice
        };
        let options = ExtractOptions { on_conflict: Some(&ask), ..Default::default() };
        let r = a.extract(&[], &to, &options, NO_PROGRESS, &never());
        assert_eq!(asked.load(Relaxed), 1, "asked once");
        if choice == Conflict::Abort {
            fails(r, Errc::Cancelled, "abort");
            assert!(load(to.join("a.txt")) == theirs, "abort leaves the file");
            continue;
        }
        good(r, "extract");
        let files = files_in(&to);
        assert!(files["b.txt"] == ours, "the other file");
        assert!(files["a.txt"] == if choice == Conflict::Replace { &ours[..] } else { &theirs });
        assert_eq!(files.len(), if choice == Conflict::Rename { 3 } else { 2 });
    }
}

/// Another job makes files where this one is about to, when it has looked already and found nothing. Nobody has said that these may go, so whoever decides is asked about them as well. The question about the last
/// file is where the other job comes in: by then the others have been looked at, and nothing has been written.
#[test]
fn files_that_come_after_a_look() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("come-later"), Content::new("come-later"));
    let folder = s.join("in");
    save(folder.join("empty.txt"), "");
    save(folder.join("large.bin"), c.make(Kind::Random, 3_000_000));
    save(folder.join("small.txt"), "small");
    save(folder.join("w.txt"), "w");
    save(folder.join("z.txt"), "z");
    let new = files_in(&folder);
    let late = ["empty.txt", "large.bin", "small.txt"];
    for name in names_of_kinds() {
        good(pack(s.join(name), &folder, &Fast.options()), name);
        let a = good(open_with(s.join(name), ""), name);
        for choice in [Conflict::Skip, Conflict::Rename, Conflict::Replace, Conflict::Abort] {
            let (what, to, asked) = (format!("{name}, {choice:?}"), s.fresh(), Mutex::new(Vec::new()));
            save(to.join("w.txt"), "mine");
            save(to.join("z.txt"), "mine");
            let ask = |i: &ConflictInfo| {
                asked.lock().unwrap().push(i.incoming.path.clone());
                match &i.incoming.path[..] {
                    "w.txt" => return Conflict::Rename,
                    "z.txt" => {}
                    _ => {
                        assert_eq!(i.existing_size, 6, "{what}");
                        return choice;
                    }
                }
                late.iter().for_each(|name| save(to.join(name), "theirs"));
                // the first number that is free, and the next one
                save(to.join("w (2).txt"), "theirs");
                save(to.join("w (3).txt"), "theirs");
                Conflict::Skip
            };
            let options = ExtractOptions { on_conflict: Some(&ask), ..Default::default() };
            let r = a.extract(&[], &to, &options, NO_PROGRESS, &never());
            let mut asked = asked.into_inner().unwrap();
            let mut expected = files(["w.txt", "z.txt"].map(|name| (name, "mine")));
            expected.extend(files(late.iter().chain(&["w (2).txt", "w (3).txt"]).map(|name| (name, "theirs"))));
            if choice == Conflict::Abort {
                fails(r, Errc::Cancelled, &what);
                assert_eq!(asked.len(), 3, "{what}: nobody is asked again after that");
                let mut there = files_in(&to);
                there.remove("w (4).txt"); // it may have been complete already
                same_files(&there, &expected, &what);
                continue;
            }
            let r = good(r, &what);
            asked.sort();
            assert!(asked.iter().eq(new.keys()), "{what}: {asked:?}");
            expected.insert("w (4).txt".into(), b"w".to_vec());
            for name in late {
                match choice {
                    Conflict::Rename => expected.insert(name.replace('.', " (2)."), new[name].clone()),
                    Conflict::Replace => expected.insert(name.into(), new[name].clone()),
                    _ => None,
                };
            }
            same_files(&files_in(&to), &expected, &what);
            assert!(r.skipped.is_empty(), "{what}: {:?}", r.skipped);
            assert_eq!(r.files, if choice == Conflict::Skip { 1 } else { 4 }, "{what}");
            remove_all(&to).unwrap();
        }
    }
}

/// Kinds of archives that can be made here, by their names.
fn names_of_kinds() -> Vec<&'static str> {
    let all = ["a.furl", "a.zip", "a.7z", "a.tar", "a.tar.gz"];
    let is_there = |name: &&str| match *name {
        "a.7z" => with_7zip(),
        name => !name.contains(".tar") || with_library(),
    };
    all.into_iter().filter(is_there).collect()
}
/// Somebody has said that older files may be replaced. That does not mean that they may be gone when nothing comes of the new ones: the archive is
/// damaged, or somebody cancels. Up to 1.5.1 the old file was deleted first.
#[test]
fn older_files_stay_until_new_ones_are_complete() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("older"), Content::new("older"));
    let folder = s.join("in");
    save(folder.join("a.txt"), c.make(Kind::Text, 3000));
    save(folder.join("large.bin"), c.make(Kind::Random, 9_000_000));
    let new = files_in(&folder);
    let with_old = || {
        let to = s.fresh();
        new.keys().for_each(|name| save(to.join(name), "old"));
        set_attributes(&to.join("a.txt"), true, false);
        to
    };
    let old_or_new = |to: &Path, what: &str| {
        let there = files_in(to);
        assert!(there.keys().eq(new.keys()), "{what}: there is {:?}", there.keys());
        for (name, data) in &there {
            assert!(data == b"old" || *data == new[name], "{what}: {name} is neither the old one nor the new one");
        }
        there
    };
    for name in names_of_kinds() {
        good(pack(s.join(name), &folder, &at_level(Level::Store)), name);
        // if all is well they are replaced, also one that is read-only
        let to = with_old();
        good(good(open_with(s.join(name), ""), name).extract_all(&to), name);
        assert!(files_in(&to) == new, "{name}: not replaced");
        // a byte in the middle of the large one
        let mut bytes = load(s.join(name));
        let at = bytes.len() / 2;
        bytes[at] ^= 1;
        let bad = s.join(format!("bad {name}"));
        save(&bad, bytes);
        if name == "a.tar" {
            continue; // it has no checksums, so nobody can know
        }
        let (a, to) = (good(open_with(&bad, ""), name), with_old());
        let r = a.extract_all(&to);
        assert!(r.map_or(true, |r| !r.skipped.is_empty()), "{name}: nobody complains");
        let there = old_or_new(&to, &format!("{name}, damaged"));
        assert!(there["large.bin"] == b"old", "{name}: the old one is gone");
    }
    // cancelled as soon as something of the new ones is there, under another name
    save(folder.join("large.bin"), c.make(Kind::Random, 60_000_000));
    let new = files_in(&folder);
    for name in ["b.furl", "b.zip"] {
        good(pack(s.join(name), &folder, &at_level(Level::Store)), name);
        let a = good(open_with(s.join(name), ""), name);
        let mut cancelled = 0;
        for _ in 0..or_long(6, 60) {
            let (to, stop, over) = (s.fresh(), StopToken::new(), AtomicBool::new(false));
            new.keys().for_each(|name| save(to.join(name), "old"));
            let r = std::thread::scope(|scope| {
                scope.spawn(|| {
                    while !over.load(Relaxed) {
                        if fs::read_dir(&to).unwrap().count() > new.len() {
                            return stop.stop();
                        }
                    }
                });
                let r = a.extract(&[], &to, &ExtractOptions::default(), NO_PROGRESS, &stop);
                over.store(true, Relaxed);
                r
            });
            let there = files_in(&to);
            assert!(there.keys().eq(new.keys()), "{name}: there is {:?}", there.keys());
            assert!(there.iter().all(|(name, data)| data == b"old" || *data == new[name]), "{name}: cancelled");
            if let Err(e) = r {
                assert_eq!(e.code, Errc::Cancelled, "{name}");
                cancelled += 1;
            }
            remove_all(&to).unwrap();
        }
        assert!(cancelled != 0, "{name}: it was always too quick");
    }
}

/// Several that add something to the same archive at the same time, while others read it: every one that says it has worked is there in the end, and whoever reads sees all of one state.
#[test]
fn several_that_change_the_same() {
    let _alone = alone();
    let s = Scratch::new("same-time");
    save(s.join("in/first.txt"), "first");
    let count = or_long(4, 20);
    for name in names_of_kinds() {
        let archive = s.join(name);
        good(pack(&archive, &s.join("in"), &at_level(Level::Fast)), name);
        let (over, refused) = (AtomicBool::new(false), AtomicU32::new(0));
        std::thread::scope(|scope| {
            let adding: Vec<_> = (0..3)
                .map(|t| {
                    let (s, archive, refused) = (&s, &archive, &refused);
                    scope.spawn(move || {
                        for i in 0..count {
                            let new = format!("{t} {i}.txt");
                            save(s.join(&new), &new);
                            let add = UpdateRequest { add: vec![s.join(&new).into()], ..Default::default() };
                            while let Err(e) = change(archive, &add, &at_level(Level::Fast)) {
                                assert_eq!((e.code, e.os_code), (Errc::AccessDenied, IN_USE[0]), "{name}: {e}");
                                refused.fetch_add(1, Relaxed);
                            }
                        }
                    })
                })
                .collect();
            scope.spawn(|| {
                let mut most = 0;
                while !over.load(Relaxed) {
                    let a = good(open_with(&archive, ""), &format!("{name}: read meanwhile"));
                    let files = a.entries().len();
                    assert!(files > most || files == most.max(1), "{name}: there were {most}, and now {files}");
                    most = files;
                    good(a.whole(files - 1), &format!("{name}: read meanwhile"));
                }
            });
            let ends: Vec<_> = adding.into_iter().map(|t| t.join()).collect();
            over.store(true, Relaxed);
            assert!(ends.iter().all(|end| end.is_ok()), "{name}");
        });
        let all = (0..3).flat_map(|t| (0..count).map(move |i| format!("{t} {i}.txt")));
        let mut want: Files = all.map(|name| (name.clone(), name.into_bytes())).collect();
        want.insert("first.txt".into(), b"first".to_vec());
        let to = s.fresh();
        good(good(open_with(&archive, ""), name).extract_all(&to), name);
        same_files(&files_in(&to), &want, name);
        assert!(refused.into_inner() != 0, "{name}: nobody came in anybody's way, so this says nothing");
    }
}

/// Not every disk can replace a file while somebody has it open, and not every one has locks: see `Disk`. Furl has the old archive open itself, so that nobody else changes it, and must not be
/// in its own way. `tools/disks.py` tries the same on such disks.
#[test]
fn where_no_open_file_is_replaced() {
    let _alone = alone();
    let s = Scratch::new("open-stays");
    let o = at_level(Level::Fast);
    save(s.join("in/first.txt"), "first");
    for (disk, name) in
        [Disk::Pool, Disk::Poor].into_iter().flat_map(|d| names_of_kinds().into_iter().map(move |x| (d, x)))
    {
        pretend(disk);
        let archive = s.join(name);
        _ = fs::remove_file(&archive);
        good(pack(&archive, &s.join("in"), &o), name);
        let add = |file: String| {
            save(s.join(&file), &file);
            change(&archive, &UpdateRequest { add: vec![s.join(&file).into()], ..Default::default() }, &o)
        };
        good(add("second.txt".into()), name);
        good(change(&archive, &UpdateRequest { remove: vec!["first.txt".into()], ..Default::default() }, &o), name);
        std::thread::scope(|scope| {
            for t in 0..3 {
                let add = &add;
                scope.spawn(move || {
                    for i in 0..3 {
                        // Somebody else can come in just when Furl lets go of it, and then it hears of that in the end.
                        while let Err(e) = add(format!("{t} {i}.txt")) {
                            let is_told = e.os_code == IN_USE[0] || e.to_string().contains("in the meantime");
                            assert!(is_told, "{name}: {e}");
                        }
                    }
                });
            }
        });
        let all = (0..3).flat_map(|t| (0..3).map(move |i| format!("{t} {i}.txt"))).chain(["second.txt".into()]);
        let want: Files = all.map(|name| (name.clone(), name.into_bytes())).collect();
        let to = s.fresh();
        good(good(open_with(&archive, ""), name).extract_all(&to), name);
        same_files(&files_in(&to), &want, name);
        if name.ends_with(".furl") {
            // from now on it keeps versions, for which it is made anew once
            let inputs = [Input::from(s.join("in/first.txt"))];
            good(snapshot(&archive, &inputs, &o, NO_PROGRESS, &never()), name);
            good(open_with(&archive, "").and_then(|a| a.check()), name);
        }
    }
    pretend(Disk::AsItIs);
}

/// Where no open file can be replaced, Furl lets go of the old archive for each attempt. While it waits for the next one nobody else may begin to change it.
#[cfg(windows)]
#[test]
fn who_waits_keeps_others_away() {
    use furl_engine::archive::io::{NewFile, Original, There};
    let _alone = alone();
    let s = Scratch::new("waits");
    for disk in [Disk::Pool, Disk::Poor] {
        pretend(disk);
        let path = s.join("a.furl");
        save(&path, "old");
        let reader = File::open(&path).unwrap();
        let original = Original::hold(&path).unwrap();
        let new = NewFile::new(&path).unwrap();
        new.file().write_at(0, b"new").unwrap();
        std::thread::scope(|scope| {
            let waits = scope.spawn(move || new.put_in_place(b"", There::IsStill(original)));
            let (mut refused, mut let_in) = (0, 0);
            while refused + let_in < 50 {
                // whoever asks all the time is in the way as well
                std::thread::sleep(Duration::from_millis(1));
                assert!(!waits.is_finished(), "{disk:?}: it did not wait for the one who reads the old one");
                match File::open_to_replace(&path) {
                    Ok(_) => let_in += 1,
                    Err(e) => refused += u32::from(e.os_code == IN_USE[0]),
                }
            }
            assert!(let_in < 25, "{disk:?}: {let_in} of 50 times somebody else could have begun to change it");
            drop(reader);
            waits.join().unwrap().unwrap();
        });
        assert_eq!(load(&path), b"new");
        pretend(Disk::AsItIs);
    }
}

/// Another program changes or makes an archive while Furl is about to replace it, and Furl cannot keep it from that. What the other one has made stays, and nobody hears that all is well.
#[test]
fn an_archive_that_others_change_meanwhile() {
    let _alone = alone();
    let s = Scratch::new("others");
    save(s.join("in/a.txt"), "a");
    save(s.join("new.txt"), "new");
    save(s.join("other/b.txt"), "something that somebody else has added");
    let (inputs, o) = ([Input::from(s.join("new.txt"))], at_level(Level::Fast));
    // The job stands still where it has found the first file, and so has looked at the archive. Then another file takes its place, and it goes on.
    let at_once = |archive: &Path, run: &dyn Fn(ProgressFn, &StopToken) -> Result<Stats>| {
        let (done, stop) = (AtomicBool::new(false), StopToken::new());
        stop.pause();
        let progress = |p: &Progress| {
            if p.files_total != 0 && !done.swap(true, Relaxed) {
                fs::copy(s.join("theirs"), s.join("copy")).unwrap();
                fs::rename(s.join("copy"), archive).unwrap();
                stop.resume();
            }
        };
        (run(&progress, &stop), done.into_inner())
    };
    let is_told = |archive: &Path, (r, done): (Result<Stats>, bool), what: &str| {
        assert!(done, "{what}: it was too quick");
        let e = fails(r, Errc::InvalidArgument, what);
        assert!(e.to_string().contains("in the meantime"), "{what}: {e}");
        assert!(load(archive) == load(s.join("theirs")), "{what}: what somebody else has made is gone");
        let left: Vec<_> = fs::read_dir(s.path()).unwrap().map(|x| x.unwrap().file_name()).collect();
        assert!(!left.iter().any(|x| x.to_string_lossy().ends_with(".tmp")), "{what}: {left:?}");
        fs::remove_file(archive).unwrap();
    };
    for name in names_of_kinds() {
        let archive = s.join(name);
        good(pack(&archive, &s.join("other"), &o), name);
        fs::copy(&archive, s.join("theirs")).unwrap();
        good(pack(&archive, &s.join("in"), &o), name);
        let add = UpdateRequest { add: inputs.to_vec(), ..Default::default() };
        let r = at_once(&archive, &|progress, stop| update(&archive, &add, &o, Some(progress), stop));
        is_told(&archive, r, &format!("{name}, added"));
        let new = CreateOptions { only_new: true, ..o.clone() };
        let r = at_once(&archive, &|progress, stop| create(&archive, &inputs, &new, Some(progress), stop));
        is_told(&archive, r, &format!("{name}, made"));
        // whoever has not looked, or has been asked, wants it replaced
        let (r, _) = at_once(&archive, &|progress, stop| create(&archive, &inputs, &o, Some(progress), stop));
        good(r, name);
        good(open_with(&archive, "").and_then(|a| a.check()), name);
    }
    let archive = s.join("v.furl");
    let r = at_once(&archive, &|progress, stop| snapshot(&archive, &inputs, &o, Some(progress), stop));
    is_told(&archive, r, "the first version");
}

/// An archive can have something in it that is called like itself, and somebody extracts it where it lies.
#[test]
fn an_archive_does_not_replace_itself() {
    let _alone = alone();
    for disk in [Disk::AsItIs, Disk::Poor] {
        pretend(disk);
        extracted_over_itself();
        pretend(Disk::AsItIs);
    }
}
fn extracted_over_itself() {
    let s = Scratch::new("itself");
    for name in names_of_kinds().into_iter().chain((with_7zip() && with_library()).then_some("a.7z.002")) {
        let (from, here) = (s.fresh(), s.fresh());
        save(from.join(name), "something else that is called like it");
        save(from.join("other.txt"), "other");
        // one that has been cut into parts is opened by the first of them
        let first = name.replace(".002", ".001");
        let whole = from.with_extension(name.trim_end_matches(".002"));
        good(pack(&whole, &from, &at_level(Level::Store)), name);
        let bytes = load(&whole);
        if first == name {
            save(here.join(name), &bytes);
        } else {
            save(here.join(&first), &bytes[..100]);
            save(here.join(name), &bytes[100..]);
        }
        let before = files_in(&here);
        for answer in [None, Some(Conflict::Replace), Some(Conflict::Rename)] {
            let what = format!("{name}, {answer:?}");
            let a = good(open_with(here.join(&first), ""), &what);
            let ask = |_: &ConflictInfo| answer.unwrap();
            let on_conflict = answer.map(|_| &ask as &(dyn Fn(&ConflictInfo) -> Conflict + Sync));
            let options = ExtractOptions { on_conflict, ..Default::default() };
            let r = good(a.extract(&[], &here, &options, NO_PROGRESS, &never()), &what);
            drop(a);
            let there = files_in(&here);
            assert!(before.iter().all(|(name, data)| there[name] == *data), "{what}: the archive is not what it was");
            assert!(there["other.txt"] == b"other", "{what}: the rest");
            if answer == Some(Conflict::Rename) {
                assert!(r.skipped.is_empty() && there.len() == before.len() + 2, "{what}: {:?}", there.keys());
            } else {
                assert!(r.skipped.len() == 1 && r.skipped[0].path.ends_with(name), "{what}: {:?}", r.skipped);
                assert!(r.skipped[0].reason.to_string().contains("the archive itself"), "{what}: {:?}", r.skipped);
            }
            fs::remove_file(here.join("other.txt")).unwrap();
        }
    }
}

/// What somebody chooses in an archive is the same for extracting as for deleting. Windows takes "Docs" and "docs" for one folder, but a ZIP file from
/// elsewhere can have both.
#[test]
fn folders_whose_names_differ_in_case() {
    let _alone = alone();
    let s = Scratch::new("case");
    let names = [
        "Docs/",
        "Docs/a.txt",
        "docs/b.txt",
        "docs/deep/c.txt",
        "Docs x/",
        "Docs x/d.txt",
        "docsx",
        "one.txt",
        "ONE.txt",
    ];
    let members: Vec<_> = names.iter().map(|name| handmade::member(name, name.trim_end_matches('/'))).collect();
    // Every file says what it is called. The list calls the second of two names that are the same for Windows "ONE (2).txt".
    let contents = |a: &dyn Archive| -> BTreeSet<Vec<u8>> {
        (0..a.entries().len()).filter(|&i| !a.entries()[i].is_folder()).map(|i| good(a.whole(i), "read")).collect()
    };
    for (chosen, many) in [("Docs", if CASE_MATTERS { 1 } else { 3 }), ("one.txt", 1), ("Docs x", 1)] {
        let archive = s.join("a.zip");
        save(&archive, handmade::zip(&members));
        let a = good(open_with(&archive, ""), chosen);
        let all = contents(&*a);
        let which = a.entries().iter().position(|e| e.path == chosen).unwrap() as u32;
        let to = s.fresh();
        good(a.extract(&[which], &to, &ExtractOptions::default(), NO_PROGRESS, &never()), chosen);
        let extracted: BTreeSet<Vec<u8>> = files_in(&to).into_values().collect();
        drop(a);
        good(
            change(
                &archive,
                &UpdateRequest { remove: vec![chosen.into()], ..Default::default() },
                &at_level(Level::Balanced),
            ),
            chosen,
        );
        let left = contents(&*good(open_with(&archive, ""), chosen));
        let deleted: BTreeSet<Vec<u8>> = all.difference(&left).cloned().collect();
        assert_eq!(extracted.len(), many, "{chosen}: {extracted:?}");
        assert!(extracted == deleted, "{chosen}: extracted {extracted:?}, deleted {deleted:?}");
    }
}

/// Names that would leave the destination or mean something else to Windows.
#[test]
fn hostile_names() {
    let _alone = alone();
    let s = Scratch::new("names");
    save(s.join("f"), "some text");
    let names = [
        "../up.txt",
        "..\\..\\up2.txt",
        "C:/root.txt",
        "/root2.txt",
        "\\\\server\\share\\x",
        "a/../../up3.txt",
        "con",
        "aux.txt",
        "trailing.",
        "space ",
        "a:stream",
        "what?*.txt",
        "./dot",
        "NUL/x",
        "tab\tin name.x",
        "a//b",
        "...",
        "com1.log",
        "\u{202e}fdp.txt",
    ];
    for (i, name) in names.into_iter().enumerate() {
        let (archive, outer) = (s.join("n.furl"), s.join(format!("out{i}")));
        let to = outer.join("inner");
        fs::create_dir_all(&to).unwrap();
        // refusing is fine as well
        if make(&archive, &[input(s.join("f"), name)], &Balanced.options()).is_err() {
            continue;
        }
        let r = open_with(&archive, "").and_then(|a| a.extract_all(&to));
        let (inside, all) = (files_in(&to).len(), files_in(&outer).len());
        assert_eq!(inside, all, "{name:?} stays inside");
        assert!(r.is_err() || inside == 1, "{name:?} is extracted");
    }
    assert!(!Path::new("C:\\root.txt").exists() && !Path::new("C:\\root2.txt").exists());
}

/// Folder listings lag behind for files written through another name, and files may grow while they are read.
#[test]
fn moving_targets() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("moving"), Content::new("moving"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    save(folder.join("a.txt"), "");
    fs::create_dir_all(s.join("other")).unwrap();
    fs::hard_link(folder.join("a.txt"), s.join("other/a.txt")).unwrap();
    for n in [100, 70_000, 6_000_000] {
        let data = c.make(Kind::Text, n);
        save(s.join("other/a.txt"), &data);
        good(pack(&archive, &folder, &Balanced.options()), "create");
        let a = good(open_with(&archive, ""), "open");
        assert!(good(a.whole(0), "read") == data, "the true content is stored");
    }
    // something writes to the file all the time: the archive holds some state of it and is intact
    let (log, done) = (folder.join("log.txt"), AtomicBool::new(false));
    save(&log, c.make(Kind::Text, 500_000));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut log = open_to_write(&log, true, false).unwrap();
            while !done.load(Relaxed) {
                log.write_all(b"another line in the log\r\n").unwrap();
            }
        });
        for _ in 0..10 {
            let made = pack(&archive, &folder, &Balanced.options());
            let sound = made.and_then(|_| open_with(&archive, "")?.check());
            if sound.is_err() {
                done.store(true, Relaxed);
            }
            good(sound, "create while somebody writes");
        }
        done.store(true, Relaxed);
    });
}

/// Somebody waits for a chance to write to a big file. It must not come before the last byte has been read and its checksum
/// made: then the archive would not be what it says.
#[test]
fn a_file_that_somebody_wants_to_change() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("waiting"), Content::new("waiting"));
    let (file, archive) = (s.join("big.txt"), s.join("a.furl"));
    let data = c.make(Kind::Text, 20_000_000);
    for way in [Fast, Balanced, Maximum] {
        save(&file, &data);
        let (begun, done) = (AtomicBool::new(false), AtomicBool::new(false));
        let was_refused = std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                let mut refused = false;
                while !done.load(Relaxed) {
                    if !begun.load(Relaxed) {
                        std::thread::yield_now(); // a file that others have open is copied first, and nobody has to wait
                        continue;
                    }
                    match open_to_write(&file, false, true) {
                        Ok(f) => {
                            for at in (1_000_000..data.len() as u64).step_by(1_000_000) {
                                write_at(&f, at, b"SOMETHING ELSE");
                            }
                            break;
                        }
                        Err(_) => refused = true,
                    }
                    std::thread::yield_now();
                }
                refused
            });
            let options = CreateOptions { threads: 4, ..way.options() };
            let progress = |p: &Progress| begun.store(!p.current.is_empty(), Relaxed);
            let made = create(&archive, &[input(&file, "")], &options, Some(&progress), &StopToken::new());
            done.store(true, Relaxed);
            good(made, &format!("{way:?}: create"));
            waiting.join().unwrap()
        });
        assert!(was_refused || way != Maximum || !LOCKS_FILES, "{way:?}: nobody was refused, so this says nothing");
        good(good(open_with(&archive, ""), "open").check(), &format!("{way:?}: test"));
    }
}

/// Without its header and index, which hold random numbers and the time of creation.
fn contents_of(archive: &Path) -> Vec<u8> {
    let all = load(archive);
    let index_at = u64::from_le_bytes(all[16..24].try_into().unwrap()) as usize;
    all[64..index_at].to_vec()
}

/// On disks that are not run by one of Microsoft's file systems nothing is mapped into memory. Everything has to come out the
/// same.
#[test]
fn without_mappings() {
    struct Pretend;
    impl Pretend {
        fn new() -> Self {
            never_map(true);
            Self
        }
    }
    impl Drop for Pretend {
        fn drop(&mut self) {
            never_map(false);
        }
    }
    let _alone = alone();
    let (s, mut c) = (Scratch::new("unmapped"), Content::new("unmapped"));
    let folder = s.join("in");
    save(folder.join("big.dat"), c.make(Kind::Repeats, (or_long(40, 300) << 20) + 777));
    save(folder.join("middle.txt"), c.make(Kind::Text, (9 << 20) + 1));
    save(folder.join("small.bin"), c.make(Kind::Table, 256 << 10));
    some_files(&folder, &mut c, 60, 1_500_000);
    let all = look(&folder);
    // groups of 12 MB lie inside of the big file, and some copy from others
    let ways = [Store, Fast, Balanced, Little, Much].map(|way| (way, 0));
    for (way, megabytes) in ways.into_iter().chain([Fast, Balanced, Maximum].map(|way| (way, 12))) {
        let _small = (megabytes != 0).then(|| SmallGroups::of(megabytes));
        let what = format!("{way:?}{}", if megabytes != 0 { ", small groups" } else { "" });
        let options = way.options();
        let (usual, plain) = (s.join(format!("usual-{what}.furl")), s.join(format!("plain-{what}.furl")));
        good(pack(&usual, &folder, &options), &what);
        let (to, back) = (s.fresh(), s.fresh());
        {
            let _pretend = Pretend::new();
            let file = File::open(&folder.join("big.dat")).unwrap();
            assert!(View::of(&file, 0, 1 << 20).is_none(), "no views while files are not to be mapped");
            good(pack(&plain, &folder, &options), &format!("{what} without mappings"));
            good(open_with(&usual, "").and_then(|a| a.extract_all(&to)), &format!("{what}: extract without mappings"));
        }
        same(&all, &look(&to), &format!("{what} extracted without mappings"));
        good(open_with(&plain, "").and_then(|a| a.extract_all(&back)), &format!("{what}: extract"));
        same(&all, &look(&back), &format!("{what} made without mappings"));
        assert!(contents_of(&usual) == contents_of(&plain), "{what}: the same archive with and without mappings");
        remove_all(&to).unwrap();
        remove_all(&back).unwrap();
    }
    let _pretend = Pretend::new();
    let options = CreateOptions { password: "secret".into(), ..Fast.options() };
    round_trip(&s, &folder, &options, "with a password and without mappings");
}

/// Whatever the graphics card does, the files are right.
#[test]
fn with_a_graphics_card() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("card"), Content::new("card"));
    let (folder, archive) = (s.join("in"), s.join("a.furl"));
    save(folder.join("a book.txt"), c.make(Kind::Text, 20 << 20));
    // Letters of no alphabet that depend on the two before: nothing but the block sort makes much of them.
    let mut chain = vec![0x81u8, 0x92];
    while chain.len() < 24 << 20 {
        let (a, b, r) = (chain[chain.len() - 1], chain[chain.len() - 2], c.rng.number());
        let next = if r % 50 == 0 { r >> 8 } else { u64::from(a) * 5 + u64::from(b >> 4) * 3 + (r >> 8 & 1) };
        chain.push(0x81 + 0x11 * (next % 7) as u8);
    }
    save(folder.join("chain.abc"), chain);
    some_files(&folder, &mut c, 25, 200_000);
    good(pack(&archive, &folder, &Maximum.options()), "create");
    let (all, a) = (look(&folder), good(open_with(&archive, ""), "open"));
    use Mistake::*;
    let note = s.join("notes/card.txt");
    let goes_on = || Program::GoesOn { note: Some(note.clone()) };
    // the last one is what this PC has indeed
    for how in [None, NotThere, Late, Begin, Finish, End, Letter].map(Some).into_iter().chain([Option::None]) {
        let what = format!("{how:?}");
        let program = if c.rng.one_in(3) { Program::EndsSoon } else { goes_on() };
        let _card = Pretended::card(how, 1 << 20, program);
        for threads in [0, 2] {
            let to = s.fresh();
            let options = ExtractOptions { threads, ..Default::default() };
            good(a.extract(&[], &to, &options, NO_PROGRESS, &never()), &what);
            same(&all, &look(&to), &what);
            remove_all(&to).unwrap();
        }
        // on a busy PC it can come too late now and then, as any card can
        for _ in 0..100 {
            if how != Some(None) || Pretended::blocks() > 5 {
                break;
            }
            good(a.check(), &what);
        }
        assert!(how != Some(None) || Pretended::blocks() > 5, "the card has not been asked");
        let fails = matches!(how, Some(NotThere | Begin | Finish | End | Letter));
        assert!(how.is_none() || has_failed() == fails, "{what}: whether it has failed");
        for most in [1, 5000, 60_000] {
            let stop = stop_later(&mut c, most);
            let r = a.extract(&[], &s.fresh(), &ExtractOptions::default(), NO_PROGRESS, &stop);
            assert!(r.is_ok() || r.is_err_and(|e| e.code == Errc::Cancelled), "{what}: cancelled");
        }
        assert!(!note.exists(), "{what}: the note is still there");
    }
    // Somebody else has it, or it has brought down the program: then there is a note, for some time.
    let _card = Pretended::card(Some(None), 1 << 20, goes_on());
    let day = Duration::from_secs(24 * 3600);
    for (version, days, valid) in [(VERSION, 0, true), (VERSION, 29, true), (VERSION, 31, false), ("0.9", 0, false)] {
        save(&note, format!("Furl {version} was here"));
        let file = fs::File::options().write(true).open(&note).unwrap();
        file.set_modified(SystemTime::now() - day * days).unwrap();
        drop(file);
        let before = Pretended::blocks();
        good(a.check(), "with a note");
        assert_eq!(note.exists(), valid, "a note of {version} that is {days} days old");
        assert!(!valid || Pretended::blocks() == before, "it has been used all the same");
    }
    // what the archive itself has wrong stays wrong
    let mut bytes = load(&archive);
    let at = bytes.len() / 2;
    bytes[at] ^= 1;
    save(s.join("bad.furl"), bytes);
    fails(good(open_with(s.join("bad.furl"), ""), "open").check(), Errc::Corrupt, "a damaged one");
}

/// Archives behind a program that unpacks them. This one only looks like a program.
#[test]
fn self_extracting() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("program"), Content::new("program"));
    let (folder, module) = (s.join("in"), s.join("Furl.sfx"));
    save(folder.join("big.dat"), c.make(Kind::Repeats, (2 << 20) + 777));
    save(folder.join("book.txt"), c.make(Kind::Text, 600_000));
    save(folder.join("again/big.dat"), &load(folder.join("big.dat"))[1_000_000..]);
    some_files(&folder, &mut c, 25, 100_000);
    let all = look(&folder);
    let program = handmade::program(70_321, MARK);
    let archive = s.join("a.furl.exe");

    // what Furl.sfx can have
    *PLACE.lock().unwrap() = Some(module.clone());
    fails(pack(&archive, &folder, &Fast.options()), Errc::Unsupported, "no Furl.sfx");
    for (bytes, what) in [
        (program[..70_000].to_vec(), "a part of it"),
        ([&program[..], b"x"].concat(), "with something behind it"),
        (b"MZ".to_vec(), "hardly anything"),
        (handmade::program(70_321, "Furl unpacks itself, 0.9."), "another version"),
    ] {
        save(&module, bytes);
        fails(pack(&archive, &folder, &Fast.options()), Errc::Unsupported, what);
        assert!(!archive.exists(), "{what}");
    }
    save(&module, &program);

    let ways = WAYS.map(|way| (way, 0)).into_iter().chain([Fast, Balanced, Maximum].map(|way| (way, 1)));
    for (way, megabytes) in ways {
        let _small = (megabytes != 0).then(|| SmallGroups::of(megabytes));
        let locked = matches!(way, Balanced | Maximum).then_some((true, "secret"));
        for (mapped, password) in [(true, ""), (false, "")].into_iter().chain(locked) {
            let what = format!("{way:?}, {megabytes} MB, mapped {mapped}, password {password:?}");
            let options = CreateOptions { password: password.into(), ..way.options() };
            never_map(!mapped);
            let packed = pack(&archive, &folder, &options);
            never_map(false);
            good(packed, &what);
            let bytes = load(&archive);
            assert!(bytes.starts_with(&program), "{what}: the program is as it was");
            assert!(is_archive(&archive) && settings_of(&archive) == Settings::default(), "{what}");
            // behind it lies an archive like any other
            let cut = s.join("cut.furl");
            save(&cut, &bytes[program.len()..]);
            for (file, format) in [(&archive, Format::SelfExtracting), (&cut, Format::Furl)] {
                let a = good(open_with(file, password), &what);
                assert_eq!((a.info().format, a.info().can_change), (format, true), "{what}");
                good(a.check(), &what);
                let to = s.fresh();
                good(a.extract_all(&to), &what);
                same(&all, &look(&to), &what);
                remove_all(&to).unwrap();
            }
            if password.is_empty() {
                let usual = s.join("usual.furl");
                good(pack(&usual, &folder, &options), &what);
                assert!(contents_of(&usual) == contents_of(&cut), "{what}: the same archive");
            }
            // it stays a program when something is added
            let new = [input(folder.join("book.txt"), "new.txt")].to_vec();
            let request = UpdateRequest { add: new, remove: vec!["docs".into()], ..Default::default() };
            good(change(&archive, &request, &options), &what);
            assert!(load(&archive).starts_with(&program), "{what}: still a program");
            let a = good(open_with(&archive, password), &what);
            good(a.check(), &what);
            let names: Vec<&str> = a.entries().iter().map(|e| &e.path[..]).collect();
            assert!(names.contains(&"new.txt") && !names.iter().any(|n| n.starts_with("docs")), "{what}: {names:?}");
        }
    }

    // what is opened afterwards has to be there; the settings stay when something is added
    let opens = |open: &str| CreateOptions { open_after: open.into(), ..Fast.options() };
    fails(pack(&archive, &folder, &opens("nothing.txt")), Errc::InvalidArgument, "not there");
    fails(pack(&archive, &folder, &opens("again")), Errc::InvalidArgument, "a folder");
    good(pack(&archive, &folder, &opens("BOOK.TXT")), "opens a book");
    let request = UpdateRequest { remove: vec!["again".into()], ..Default::default() };
    good(change(&archive, &request, &Fast.options()), "without some");
    assert_eq!(settings_of(&archive).open, "book.txt");
    // What another version of Furl has put in front could not read what the archive becomes, so it gets the program of this one.
    let bytes = load(&archive);
    let old = handmade::program(70_321, "Furl unpacks itself, 0.9.");
    let made_before = s.join("old.furl.exe");
    save(&made_before, [&old[..], &bytes[program.len()..]].concat());
    good(open_with(&made_before, "").and_then(|a| a.check()), "of another version");
    good(change(&made_before, &request, &Fast.options()), "of another version, without some");
    assert!(load(&made_before).starts_with(&program), "a new program");
    assert_eq!(settings_of(&made_before).open, "book.txt");
    good(open_with(&made_before, "").and_then(|a| a.check()), "of another version, after that");
    // the end of its name decides, unless somebody has chosen a kind
    good(pack(s.join("b.furl"), &folder, &Fast.options()), "a plain one");
    assert!(load(s.join("b.furl")).starts_with(b"FURL"));
    good(pack(s.join("Typed.Exe"), &folder, &Fast.options()), "a whole name that somebody has typed");
    assert!(load(s.join("Typed.Exe")).starts_with(&program) && is_archive(&s.join("Typed.Exe")));
    let options = CreateOptions { keep_existing: true, ..Fast.options() };
    assert_eq!(good(pack(&archive, &folder, &options), "another").archive, s.join("a (2).furl.exe"));

    // what lies behind it does not matter: whoever signs the whole file puts something there
    good(pack(&archive, &folder, &Balanced.options()), "a new one");
    let bytes = load(&archive);
    let signed = s.join("signed.furl.exe");
    save(&signed, [&bytes[..], &[0x30; 5000]].concat());
    good(open_with(&signed, "").and_then(|a| a.check()), "with something behind it");
    good(change(&signed, &request, &Fast.options()), "changed");
    good(open_with(&signed, "").and_then(|a| a.check()), "after that");
    // damage anywhere in the archive is found, and a file that is cut off as well
    for i in 0..or_long(30, 300) {
        let mut bad = bytes.clone();
        let at = program.len() + c.rng.below(bad.len() - program.len());
        if i % 3 == 0 {
            bad.truncate(at)
        } else {
            bad[at] ^= 1 + c.rng.below(255) as u8
        }
        save(s.join("bad.furl.exe"), bad);
        let sound = open_with(s.join("bad.furl.exe"), "").and_then(|a| a.check());
        assert!(sound.is_err() || (program.len()..program.len() + 30).contains(&at), "damage at {at} is not found");
    }
    *PLACE.lock().unwrap() = None;
}

/// More than one group, and files that continue in the next one.
#[test]
fn big_files() {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("big"), Content::new("big"));
    let folder = s.join("in");
    save(folder.join("a.dat"), c.make(Kind::Table, 150 << 20));
    save(folder.join("b.dat"), c.make(Kind::Repeats, (170 << 20) + 12345));
    save(folder.join("c.txt"), c.make(Kind::Text, 20 << 20));
    save(folder.join("d.txt"), c.make(Kind::Code, 3 << 20));
    round_trip(&s, &folder, &Fast.options(), "three hundred megabytes");
    remove_all(&folder).unwrap();

    // one file of all kinds, with repeats near and far, that goes to the disk part by part
    let size = (or_long(70, 290) << 20) + 4321;
    let mut all: Vec<u8> = Vec::with_capacity(size + (8 << 20));
    while all.len() < size {
        let n = 1 + c.rng.below(5 << 20);
        all.extend(c.any(n));
        if all.len() >= 4 << 20 && c.rng.one_in(3) {
            let n = 1 + c.rng.below(3 << 20);
            let from = c.rng.below(all.len() - n);
            all.extend_from_within(from..from + n);
        }
    }
    all.truncate(size);
    save(folder.join("one.bin"), &all);
    let before = part_size();
    for way in WAYS {
        let options = way.options();
        set_part_size(if way.level() == Level::Balanced { 16 << 20 } else { 1 << 20 });
        round_trip(&s, &folder, &options, &format!("a big file of all kinds, {way:?}"));
    }
    set_part_size(before);
    remove_all(&folder).unwrap();

    // Data that hardly shrink, with repeats in between. What is left of a piece without its repeats has memory of its own;
    // still, such pieces are read once more from the group's, when everybody else may have let go of that.
    let mut some = c.make(Kind::Table, 500_000);
    for _ in 0..6 {
        let part = c.make(Kind::Dense, 400_000);
        some.extend_from_slice(&part);
        some.extend_from_slice(&part[1000..30_000]);
    }
    let all: Vec<u8> = some.iter().copied().cycle().take(20_000_000).collect();
    save(folder.join("again.bin"), all);
    for i in 0..or_long(12, 60) {
        let way = if i % 4 != 0 { Maximum } else { Balanced };
        let options = CreateOptions { threads: 4 + c.rng.below(4) as u32, ..way.options() };
        round_trip(&s, &folder, &options, &format!("data that hardly shrink, {way:?}"));
    }
}

/// The archive is the same whatever the number of threads. In four parts that take the same time, because they take long and need nothing of each other.
#[test]
fn any_number_of_threads() {
    with_any_number_of_threads(&[(Fast, false), (Balanced, false), (Little, false)]);
}
#[test]
fn any_number_of_threads_for_much_text() {
    with_any_number_of_threads(&[(Much, false), (Maximum, false)]);
}
#[test]
fn any_number_of_threads_in_small_groups() {
    with_any_number_of_threads(&[(Fast, true), (Maximum, true)]);
}
#[test]
fn any_number_of_threads_in_small_groups_of_a_folder() {
    with_any_number_of_threads(&[(Little, true), (Folder, true)]);
}
fn with_any_number_of_threads(ways: &[(Way, bool)]) {
    let _alone = alone();
    let (s, mut c) = (Scratch::new("threads"), Content::new("threads"));
    let (folder, archive) = (s.join("in"), s.join("t.furl"));
    save(folder.join("c.txt"), c.make(Kind::Text, 20 << 20));
    save(folder.join("d.txt"), c.make(Kind::Code, 3 << 20));
    some_files(&folder, &mut c, 40, 3_000_000);
    save_versions(&folder.join("again"), &mut c);
    let (all, mut first) = (look(&folder), BTreeMap::new());
    for threads in [1, 2, 5, 32, 100] {
        for &(way, small) in ways {
            let _small = small.then(|| SmallGroups::of(4));
            let what = format!("{way:?}{}, {threads} threads", if small { ", small groups" } else { "" });
            good(pack(&archive, &folder, &CreateOptions { threads, ..way.options() }), &what);
            let (a, to) = (good(open_with(&archive, ""), &what), s.fresh());
            let options = ExtractOptions { threads, ..Default::default() };
            good(a.extract(&[], &to, &options, NO_PROGRESS, &never()), &what);
            same(&all, &look(&to), &what);
            remove_all(&to).unwrap();
            let now = contents_of(&archive);
            let same = first.entry(format!("{way:?} {small}")).or_insert_with(|| now.clone()) == &now;
            assert!(same, "{what}: another archive than with one");
        }
    }
}

/// Files and folders of your own: FURL_REAL=C:\some\folder;D:\and\another
#[test]
fn real_files() {
    let _alone = alone();
    let s = Scratch::new("real");
    for path in std::env::var("FURL_REAL").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
        let path = Path::new(path);
        for way in WAYS {
            let what = format!("{}, {way:?}", path.display());
            let stats = good(make(s.join("real.furl"), &[input(path, "it")], &way.options()), &what);
            let to = s.fresh();
            good(open_with(s.join("real.furl"), "").and_then(|a| a.extract_all(&to)), &what);
            if path.is_dir() {
                same(&look(path), &look(&to.join("it")), &what);
            } else {
                assert!(load(path) == load(to.join("it")), "{what}");
            }
            println!("  {what:<40} {:12} -> {:11}", stats.bytes_in, stats.bytes_packed);
            remove_all(&to).unwrap();
        }
    }
}
