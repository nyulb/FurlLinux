//! What has to come out of a damaged archive.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;

use furl_engine::archive::salvage;
use furl_engine::*;

use crate::folders::{Files, Quietly, files_in, never, remove_all, save};

/// Extracts all of it over older files. Whatever can be read one by one has to come out at once, and what comes out has to be as it was (`sound`). All else has to be named, and to be as it was before. Returns the names of what is lost,
/// or what is wrong. `to`: an empty folder. `versions`: the archive has others as well, so a test can name more.
pub fn all_that_is_left(
    a: &dyn Archive, sound: &Files, to: &Path, versions: bool,
) -> std::result::Result<Vec<String>, String> {
    // to read one file ends at the first mistake, so it says nothing about others
    let files = || a.entries().iter().enumerate().filter(|(_, e)| !e.is_folder());
    let all: Vec<usize> = files().map(|(i, _)| i).collect();
    let read = |some: &[usize]| -> Vec<(String, bool)> {
        some.iter().map(|&i| (a.entries()[i].path.clone(), a.whole(i).is_ok())).collect()
    };
    let alone: BTreeMap<String, bool> = std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(all.len().div_ceil(8).max(1)).map(|some| s.spawn(move || read(some))).collect();
        parts.into_iter().flat_map(|x| x.join().unwrap()).collect()
    });
    if !alone.keys().eq(sound.keys()) {
        return Err(format!("the archive lists {:?}", alone.keys()));
    }
    // some take the place of an older one, and others are new
    let had: BTreeSet<&String> = alone.keys().step_by(2).collect();
    had.iter().for_each(|name| save(to.join(name), "old"));
    let tries = salvage::TRIES.load(Relaxed);
    // Somebody only wants some of them. Then the damage can be in a group of which nothing is wanted but what others copy.
    let half = files().count() / 2;
    let some: Vec<u32> = files().map(|(i, _)| i as u32).skip(half).collect();
    let part = to.with_extension("some");
    let r = a.extract(&some, &part, &ExtractOptions::default(), NO_PROGRESS, &never());
    let r = r.map_err(|e| format!("to extract some of it ends with {e}"))?;
    let of_some = files_in(&part);
    remove_all(&part).unwrap();
    if of_some.len() + r.skipped.len() != some.len() || of_some.iter().any(|(name, data)| sound[name] != *data) {
        return Err(format!("of some of them {:?} came out, and {:?} were named", of_some.keys(), r.skipped));
    }
    let r = a.extract_all(to).map_err(|e| format!("to extract all of it ends with {e}"))?;
    if salvage::TRIES.load(Relaxed) != tries {
        return Err("the index did not tell which files are lost: some of them had to be tried".into());
    }
    let there = files_in(to);
    if let Some(name) = there.keys().find(|name| !alone.contains_key(*name)) {
        return Err(format!("{name} is there, and nobody knows it"));
    }
    let mut lost: Vec<String> = Vec::new();
    for (name, can_be_read) in &alone {
        let (old, is) = (had.contains(name).then_some(&b"old"[..]), there.get(name).map(|x| &x[..]));
        match is {
            Some(is) if is == sound[name] => {}
            is if is != old => return Err(format!("{name} is neither what it was nor what was there before")),
            _ if *can_be_read => return Err(format!("{name} has not come out, although it can be read")),
            _ => lost.push(name.clone()),
        }
    }
    let names = |skipped: &[Skipped], from: &Path| {
        let mut names = Vec::new();
        for x in skipped {
            if x.reason.code != Errc::Corrupt || x.reason.detail.is_empty() {
                return Err(format!("{}: {:?}", x.path.display(), x.reason));
            }
            let name = x.path.strip_prefix(from).unwrap_or(&x.path);
            names.push(name.to_string_lossy().replace('\\', "/"));
        }
        names.sort();
        Ok(names)
    };
    let told = names(&r.skipped, to)?;
    if told != lost {
        return Err(format!("{told:?} are named, but {lost:?} are lost"));
    }
    let more = files().map(|(_, e)| &e.path).skip(half).filter(|x| of_some.contains_key(*x) == lost.contains(x));
    if let Some(name) = more.into_iter().next() {
        return Err(format!("it makes a difference for {name} whether others are extracted with it"));
    }
    let size: usize = sound.iter().filter(|(name, _)| !lost.contains(name)).map(|(_, data)| data.len()).sum();
    if (r.files as usize, r.bytes_in) != (alone.len() - lost.len(), size as u64) {
        return Err(format!("{} files and {} bytes are said to be there", r.files, r.bytes_in));
    }
    match a.test(NO_PROGRESS, &never()) {
        Ok(t) => {
            let told = names(&t.skipped, Path::new(""))?;
            if told.windows(2).any(|x| x[0] == x[1]) {
                return Err(format!("the test names something twice: {told:?}"));
            }
            let right = if versions { lost.iter().all(|x| told.contains(x)) } else { told == lost };
            if !right {
                return Err(format!("the test names {told:?}, but {lost:?} are lost"));
            }
        }
        // damage in a place that no file needs
        Err(e) if e.code == Errc::Corrupt && lost.is_empty() => {}
        Err(e) => return Err(format!("the test ends with {e}, and {lost:?} are lost")),
    }
    Ok(lost)
}
