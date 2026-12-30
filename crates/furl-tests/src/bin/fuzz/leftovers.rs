//! Archives that have been damaged on their way, as by a bad disk or a broken download: some bytes are others, a stretch of them is gone, or there are zeros. Whatever can be had if somebody takes the files out one by one has to
//! come out at once, all else has to be named, and nothing may be wrong or half there.
use std::fs;
use std::sync::atomic::Ordering::Relaxed;

use furl_engine::archive::group::PATIENCE;
use furl_engine::archive::read::KEEP_AT_MOST;
use furl_engine::*;
use furl_tests::{Content, Rng, SmallGroups, a_folder, all_that_is_left, inputs_in, make, open_with, save};

use crate::desk::{Desk, Unmapped};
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

pub fn run(seconds: f64) {
    let desk = Desk::new();
    let folder = desk.more.join("folder");
    let mut content = Content::new("leftovers");
    let usual = [PATIENCE.file.load(Relaxed), PATIENCE.folder.load(Relaxed)];
    run_cases("leftovers", seconds, |rng| {
        content.rng = Rng::from(rng.number());
        clear(&folder);
        let all = a_folder(&mut content);
        all.iter().for_each(|(name, data)| save(folder.join(name), data));
        let level = *rng.pick(&Level::ALL);
        let megabytes = *rng.pick(&[0, 1, 1, 2]);
        let _small = (megabytes != 0).then(|| SmallGroups::of(megabytes));
        PATIENCE.file.store(*rng.pick(&[usual[0], 0]), Relaxed);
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
        KEEP_AT_MOST.store(if rng.one_in(2) { 0 } else { u64::MAX }, Relaxed);
        for _ in 0..4 {
            let mut bad = sound.clone();
            spoil(&mut bad, rng);
            save_file(&desk.archive, &bad);
            let _unmapped = Unmapped::if_(rng.one_in(4));
            begin_case();
            match open_with(&desk.archive, password) {
                Ok(a) => match all_that_is_left(&*a, &all, &desk.out, versions) {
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
                    check(sensible || locked, format!("open fails with {}", full(&e)));
                }
            }
            end_case();
            clear(&desk.out);
        }
        KEEP_AT_MOST.store(u64::MAX, Relaxed);
    });
    PATIENCE.file.store(usual[0], Relaxed);
    PATIENCE.folder.store(usual[1], Relaxed);
    clear(&folder);
    print_tally();
}
