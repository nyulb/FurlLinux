//! Looks at files and folders on disk before they go into an archive: how many, how big, what kind.
use std::fs::{self, DirEntry, Metadata};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use furl_engine::StopToken;
use furl_engine::archive::io::{Entered, HAS_LINKS, Lead, Links};

use super::archive_model::{MOST_STRIPES, StripeBuilder};
use crate::base::kinds::{KindTotals, kind_of};
use crate::gfx::roll::Stripe;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ScanTotals {
    pub bytes: u64,
    pub files: u32,
    pub folders: u32,
    pub kinds: KindTotals,
    pub stripes: Vec<Stripe>,
}
impl ScanTotals {
    /// Everything but the stripes.
    pub fn add(&mut self, o: &ScanTotals) {
        self.bytes += o.bytes;
        self.files += o.files;
        self.folders += o.folders;
        self.kinds.iter_mut().zip(o.kinds).for_each(|(a, b)| *a += b);
    }
    fn count(&mut self, stripes: &mut StripeBuilder, name: &str, bytes: u64) {
        let kind = kind_of(name);
        self.files += 1;
        self.bytes += bytes;
        self.kinds[kind as usize] += bytes;
        stripes.add(kind, bytes);
    }
}

#[cfg(windows)]
use on_windows::{attributes_of, is_folder};
#[cfg(windows)]
mod on_windows {
    use std::fs::Metadata;
    use std::os::windows::fs::MetadataExt;

    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;

    pub fn attributes_of(m: &Metadata) -> u32 {
        m.file_attributes()
    }
    /// Links to folders are folders as well.
    pub fn is_folder(m: &Metadata) -> bool {
        attributes_of(m) & FILE_ATTRIBUTE_DIRECTORY.0 != 0
    }
}
#[cfg(target_os = "linux")]
fn attributes_of(_: &Metadata) -> u32 {
    0
}
/// Links to folders are no folders themselves on Linux.
#[cfg(target_os = "linux")]
fn is_folder(m: &Metadata) -> bool {
    m.is_dir()
}
/// What lies directly in a folder. That comes with the names, so nothing else has to be asked for.
fn inside(folder: &Path) -> impl Iterator<Item = (DirEntry, Metadata)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|e| e.metadata().ok().map(|m| (e, m)))
}
pub fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// `news` hears about the running totals a few times a second. Stops early when asked to.
pub fn scan(source: &Path, stop: &StopToken, news: &dyn Fn(&ScanTotals)) -> ScanTotals {
    let (mut totals, mut stripes) = (ScanTotals::default(), StripeBuilder::default());
    let Ok(root) = fs::metadata(source) else { return totals };
    if !is_folder(&root) {
        totals.count(&mut stripes, &name_of(source), root.len());
        totals.stripes = stripes.finish(MOST_STRIPES);
        return totals;
    }
    let mut last_news = Instant::now();
    // links are followed as the engine does it: those behind others in the end
    let links = Links::of([source.to_path_buf()].into_iter(), &[]);
    let (mut entered, mut later) = (Entered::default(), Vec::new());
    let mut open = vec![(source.to_path_buf(), false)];
    totals.folders = 1;
    while let Some((folder, behind)) = open.pop().filter(|_| !stop.stopped()) {
        for (e, m) in inside(&folder) {
            if stop.stopped() {
                break;
            }
            if !is_folder(&m) {
                // Where archives keep links, one is packed as it is. Elsewhere it has no size of its own, and if it leads to nothing it is
                // left out.
                let real = if m.is_symlink() && !HAS_LINKS { fs::metadata(e.path()) } else { Ok(m) };
                if let Ok(real) = real {
                    totals.count(&mut stripes, &e.file_name().to_string_lossy(), real.len());
                }
                continue;
            }
            totals.folders += 1;
            let path = e.path();
            if !m.is_symlink() {
                open.push((path, behind));
            } else if let Ok(Lead::To(to)) = links.look(&path, attributes_of(&m), &folder) {
                if behind {
                    later.push((path, to));
                } else {
                    entered.add(to);
                    open.push((path, true));
                }
            }
        }
        if open.is_empty() {
            // in the order of their names in the archive, as there
            later.sort_by_cached_key(|(path, _): &(PathBuf, _)| path.to_string_lossy().replace('\\', "/"));
            let new = later.drain(..).filter_map(|(path, to)| entered.enter(to, &links).then_some((path, true)));
            open.extend(new);
        }
        if last_news.elapsed() > Duration::from_millis(120) {
            last_news = Instant::now();
            totals.stripes = stripes.finish(MOST_STRIPES);
            news(&totals);
        }
    }
    totals.stripes = stripes.finish(MOST_STRIPES);
    totals
}

/// A guess from the names alone, quick enough to run while files are being dragged over the window.
pub fn glance(paths: &[PathBuf]) -> Vec<Stripe> {
    let mut stripes = StripeBuilder::default();
    let mut budget = 400usize; // names looked at in total
    for path in paths {
        if budget == 0 {
            break;
        }
        budget -= 1;
        if !path.is_dir() {
            stripes.add(kind_of(&name_of(path)), 65536);
            continue;
        }
        for (e, m) in inside(path).take(budget) {
            budget -= 1;
            if !is_folder(&m) {
                stripes.add(kind_of(&e.file_name().to_string_lossy()), m.len() + 4096);
            }
        }
    }
    stripes.finish(12)
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use std::os::unix::fs::{symlink as symlink_dir, symlink as symlink_file};
    #[cfg(windows)]
    use std::os::windows::fs::{symlink_dir, symlink_file};

    use furl_engine::{CreateOptions, Input, NO_PROGRESS};

    use super::*;

    /// What the app says beforehand is what the engine packs, links included.
    #[test]
    fn counts_as_the_engine() {
        let base = std::env::temp_dir().join(format!("furl-scan-{}", std::process::id()));
        let (folder, far) = (base.join("in"), base.join("far"));
        for path in [folder.join("sub"), folder.join("other"), far.join("more")] {
            fs::create_dir_all(path).unwrap();
        }
        fs::write(folder.join("sub/a.txt"), [b'a'; 5000]).unwrap();
        fs::write(far.join("b.txt"), [b'b'; 700]).unwrap();
        fs::write(far.join("more/c.txt"), [b'c'; 90]).unwrap();
        if symlink_file(far.join("b.txt"), folder.join("file")).is_ok() {
            symlink_file(base.join("none"), folder.join("to nothing")).unwrap();
            for (to, link) in [
                (&far, folder.join("far")),
                (&far, folder.join("other/far")),
                (&folder, folder.join("sub/circle")),
                (&folder, far.join("back")),
                (&far, far.join("more/up")),
            ] {
                symlink_dir(to, link).unwrap();
            }
        }
        let totals = scan(&folder, &StopToken::new(), &|_| {});
        let input = Input { source: folder, ..Default::default() };
        let archive = base.join("a.furl");
        let stats =
            furl_engine::create(&archive, &[input], &CreateOptions::default(), NO_PROGRESS, &StopToken::new()).unwrap();
        _ = fs::remove_dir_all(&base);
        assert_eq!((totals.files, totals.folders, totals.bytes), (stats.files, stats.folders, stats.bytes_in));
        assert!(stats.skipped.iter().all(|x| x.path.ends_with("to nothing")));
    }
}
