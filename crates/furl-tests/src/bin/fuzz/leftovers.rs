//! Archives that have been damaged on their way, as by a broken download: some bytes are others, a stretch of them is gone, or there are zeros. Or their disk does not read some places any more. Whatever can be had if somebody takes
//! the files out one by one has to come out at once, all else has to be named, and nothing may be wrong or half there.
use std::fs;
use std::ops::Range;
use std::sync::atomic::Ordering::Relaxed;

use furl_engine::archive::group::PATIENCE;
use furl_engine::archive::io::{BadDisk, pretend_bad, repair};
use furl_engine::archive::read::KEEP_AT_MOST;
use furl_engine::*;
use furl_tests::{
    BAD_SECTOR, Content, Files, Quietly, Rng, SmallGroups, a_folder, all_that_is_left, inputs_in, make, open_with, save,
};

use crate::desk::{Desk, Unmapped};
use crate::model::{honestly, unlikely, write};
use crate::watch::{begin_case, check, clear, count, end_case, full, note, print_tally, run_cases, save_file};

/// Something happens to a few places.
fn spoil(file: &mut [u8], rng: &mut Rng) {
    for _ in 0..*rng.pick(&[1, 1, 1, 2, 4, 12]) {
        let at = rng.below(file.len());
        let most = *rng.pick(&[1, 1, 8, 600, 4096, 100_000]);
        let n = (1 + rng.below(most)).min(file.len() - at);
        let place = &mut file[at..at + n];
        match rng.below(3) {
            0 => place.fill(0),
            1 => place.iter_mut().for_each(|x| *x ^= 1 << (at % 8)),
            _ => place.reverse(),
        }
        note(format!("{n} bytes at {at}"));
    }
}

/// Places that a disk refuses. `sector`: what it reads at once. Bad ones like company.
pub fn refused(size: usize, sector: u64, rng: &mut Rng) -> Vec<Range<u64>> {
    let count = *rng.pick(&[1, 1, 1, 2, 4, 12]);
    let mut one = |_| {
        let at = rng.below(size) as u64 / sector * sector;
        let n = (512 << rng.below(9)).max(sector);
        note(format!("the disk refuses {n} bytes at {at}"));
        at..at + n
    };
    (0..count).map(&mut one).collect()
}

/// Damages an archive again and again, and looks at what is left of it. `all`: what is in there.
fn damage(desk: &Desk, sound: &[u8], all: &Files, password: &str, versions: bool, rng: &mut Rng) {
    KEEP_AT_MOST.store(if rng.one_in(2) { 0 } else { u64::MAX }, Relaxed);
    for _ in 0..4 {
        let (mut bad, by_disk) = (sound.to_vec(), rng.one_in(2));
        if !by_disk {
            spoil(&mut bad, rng);
        }
        save_file(&desk.archive, &bad);
        if by_disk {
            // Where nothing can be read any more, the drive counts as gone. To find that out, somebody asks for 4 KB, and a small archive has hardly any place for which a bad sector less than that would not count.
            let sector = if sound.len() < 2 << 20 { 4096 } else { *rng.pick(&[512, 4096]) };
            let (file, places) = (desk.archive.clone(), refused(sound.len(), sector, rng));
            pretend_bad(BadDisk { file, places, code: BAD_SECTOR, ..Default::default() });
        }
        let _unmapped = Unmapped::if_(rng.one_in(4));
        begin_case();
        match open_with(&desk.archive, password) {
            Ok(a) => match all_that_is_left(&*a, all, &desk.out, versions) {
                Ok(lost) => {
                    let files = a.entries().iter().filter(|e| !e.is_folder()).count();
                    count(match lost.len() {
                        0 => "nothing is lost",
                        n if n == files => "all is lost",
                        _ => "a part is lost",
                    });
                }
                Err(e) => _ = check(false, e),
            },
            Err(e) => {
                count("it cannot be opened");
                let sensible = matches!(e.code, Errc::Corrupt | Errc::NotAnArchive | Errc::UnsupportedVersion);
                // the mark that says that there is a password can be damaged as well
                let locked = matches!(e.code, Errc::PasswordRequired | Errc::WrongPassword);
                // without its beginning or its index the disk itself says why
                let refused = by_disk && e.code == Errc::Io && e.os_code == BAD_SECTOR;
                check(sensible || locked || refused, format!("open fails with {}", full(&e)));
            }
        }
        repair(&desk.archive);
        end_case();
        clear(&desk.out);
    }
    KEEP_AT_MOST.store(u64::MAX, Relaxed);
}

pub fn run(seconds: f64) {
    let desk = Desk::new();
    let folder = desk.more.join("folder");
    let mut content = Content::new("leftovers");
    let usual = [&PATIENCE.file, &PATIENCE.folder, &PATIENCE.few].map(|x| x.load(Relaxed));
    run_cases("leftovers", seconds, |rng| {
        content.rng = Rng::from(rng.number());
        if rng.one_in(4) {
            note("an unlikely archive");
            // There all that is packed in files, and the notes about it, lie in the archive as they are.
            let mut model = unlikely::make(&mut content, rng);
            if unlikely::needs_too_many_lines(&model) {
                return count("nobody may open it");
            }
            let sound = write(&mut model, &mut honestly);
            save_file(&desk.archive, &sound);
            let a = open_with(&desk.archive, "");
            if !check(a.is_ok(), "a good archive is refused") {
                return;
            }
            let a = a.unwrap();
            let all = a.entries().iter().enumerate().map(|(i, e)| (e.path.clone(), a.whole(i).unwrap_or_default()));
            let all: Files = all.collect();
            drop(a);
            return damage(&desk, &sound, &all, "", false, rng);
        }
        clear(&folder);
        let all = a_folder(&mut content);
        all.iter().for_each(|(name, data)| save(folder.join(name), data));
        let level = *rng.pick(&Level::ALL);
        let megabytes = *rng.pick(&[0, 1, 1, 2]);
        let _small = (megabytes != 0).then(|| SmallGroups::of(megabytes));
        let are_large = rng.one_in(2);
        PATIENCE.file.store(if are_large { 0 } else { usual[0] }, Relaxed);
        PATIENCE.few.store(if are_large { 0 } else { usual[2] }, Relaxed);
        PATIENCE.folder.store(*rng.pick(&[usual[1], u64::MAX]), Relaxed);
        let (password, versions) = (if rng.one_in(6) { "secret" } else { "" }, rng.one_in(4));
        let options = CreateOptions { level, password: password.into(), ..Default::default() };
        note(format!("{level:?}, groups of {megabytes} MB, versions: {versions}"));
        _ = fs::remove_file(&desk.archive);
        let made = match versions {
            true => snapshot(&desk.archive, &inputs_in(&folder), &options, NO_PROGRESS, &StopToken::new()),
            false => make(&desk.archive, &inputs_in(&folder), &options),
        };
        if !check(made.is_ok(), format!("cannot be packed: {}", full(&made.err()))) {
            return;
        }
        let sound = fs::read(&desk.archive).unwrap();
        damage(&desk, &sound, &all, password, versions, rng);
    });
    PATIENCE.file.store(usual[0], Relaxed);
    PATIENCE.folder.store(usual[1], Relaxed);
    PATIENCE.few.store(usual[2], Relaxed);
    clear(&folder);
    print_tally();
}
