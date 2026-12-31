//! What is about to become a new archive.
use std::path::{Path, PathBuf};

use furl_engine::*;

use super::archive_model::{MOST_STRIPES, simplify};
use super::job::{JobKind, JobPlan, Work};
use super::names::bare_name;
use super::scan::{ScanTotals, name_of};
use super::settings::Settings;
use crate::gfx::roll::Stripe;

#[derive(Clone, Debug, Default)]
pub struct DraftItem {
    pub path: PathBuf,
    pub folder: bool,
    pub totals: ScanTotals,
    pub counted: bool,
    pub id: u32,
}
/// It lives longer than the view that shows it, so that it survives a trip through the job view.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub items: Vec<DraftItem>,
    pub name: String,
    /// Somebody has chosen it: stop suggesting.
    pub name_typed: bool,
    pub folder: PathBuf,
    pub folder_typed: bool,
    /// As chosen in the menu; see `kind()`.
    pub format: Format,
    pub level: Level,
    pub protect: bool,
    pub password: String,
    pub repeated: String,
    /// Of an archive that unpacks itself: path in there of the file that is opened then.
    pub open_after: String,
    /// It is to keep versions, if it can.
    pub versions: bool,
    /// It becomes another version of this archive, which is all that there is to say about name, folder and password.
    pub next_of: Option<PathBuf>,
    /// What that one has been made with, whatever somebody chooses for the next version.
    pub made_with: Level,
}
impl Draft {
    pub fn new(settings: &Settings) -> Self {
        Self { level: settings.level, format: settings.format, ..Default::default() }
    }
    /// An extension typed at the end of the name counts more than the menu, as long as it stands there.
    pub fn kind(&self) -> &'static FormatInfo {
        let format = format_of(Path::new(&self.name)).unwrap_or(self.format);
        find_format(format).unwrap_or(&CREATABLE_FORMATS[0])
    }
    /// For another version of an archive that is open.
    pub fn next_version(archive: &Path, level: Level, password: &str) -> Self {
        Self {
            name: name_of(archive),
            name_typed: true,
            folder: archive.parent().unwrap_or(Path::new("")).into(),
            folder_typed: true,
            level: match level {
                Level::Store => Level::default(),
                Level::Ultra if !OFFERS_ULTRA => Level::Maximum,
                level => level,
            },
            protect: !password.is_empty(),
            password: password.into(),
            repeated: password.into(),
            versions: true,
            next_of: Some(archive.into()),
            made_with: level,
            ..Default::default()
        }
    }
    /// An archive that was made with Ultra goes on like that, whether the settings offer it or not.
    pub fn has_ultra(&self) -> bool {
        OFFERS_ULTRA && self.next_of.is_some() && self.made_with == Level::Ultra
    }
    /// The settings do not offer Ultra any more.
    pub fn take_ultra_back(&mut self) {
        if !self.has_ultra() {
            self.level = self.level.min(Level::Maximum);
        }
    }
    pub fn keeps_versions(&self) -> bool {
        self.versions && self.kind().format == Format::Furl
    }
    pub fn unpacks_itself(&self) -> bool {
        self.kind().format == Format::SelfExtracting
    }
    /// What a file on this PC is called in the archive, if it goes there.
    pub fn path_inside(&self, file: &Path) -> Option<String> {
        let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>();
        let file = parts(file);
        if file.iter().any(|part| part == "..") {
            return None;
        }
        self.items.iter().find_map(|item| {
            let (own, name) = (parts(&item.path), name_of(&item.path));
            let there =
                file.len() >= own.len() && own.iter().zip(&file).all(|(a, b)| a.to_lowercase() == b.to_lowercase());
            let below = &file[own.len().min(file.len())..];
            // a drive has no name; what is on it comes without
            let first = Some(name).filter(|n| !n.is_empty());
            (there && (item.folder || below.is_empty()))
                .then(|| first.iter().chain(below).cloned().collect::<Vec<_>>().join("/"))
        })
    }
    /// The other way round.
    pub fn file_of(&self, inside: &str) -> Option<PathBuf> {
        let inside = inside.trim().replace('\\', "/");
        let (first, below) = inside.split_once('/').unwrap_or((&inside, ""));
        let item = self.items.iter().find(|item| name_of(&item.path).to_lowercase() == first.to_lowercase())?;
        let file = below.split('/').filter(|part| !part.is_empty()).fold(item.path.clone(), |at, part| at.join(part));
        (file.is_file() && !below.split('/').any(|part| part == "..")).then_some(file)
    }
    pub fn encrypted(&self) -> bool {
        self.protect && self.kind().passwords
    }
    pub fn choose(&mut self, format: Format) {
        self.format = format;
        // An extension that says something else would win.
        while self.kind().format != format {
            self.name = bare_name(&self.name).into();
        }
    }
    /// Name and folder, unless somebody has typed them.
    pub fn suggest(&mut self, settings: &Settings) {
        let Some(first) = self.items.first() else { return };
        let beside = first.path.parent().unwrap_or(Path::new(""));
        if !self.name_typed {
            // One thing: its name. Several: the folder they are in.
            let source = match &self.items[..] {
                [one] if !one.folder => one.path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                [_] => name_of(&first.path),
                _ => name_of(beside),
            };
            // Only what somebody types says what kind of archive is wanted.
            let mut name = &source[..];
            while format_of(Path::new(name)).is_some() {
                name = bare_name(name);
            }
            self.name = if name.is_empty() { "Archive".into() } else { name.into() }; // the same in every language
        }
        if !self.folder_typed {
            let next = settings.beside || settings.folder.as_os_str().is_empty();
            self.folder = if next { beside.into() } else { settings.folder.clone() };
        }
    }
    pub fn target(&self) -> PathBuf {
        if let Some(archive) = &self.next_of {
            return archive.clone();
        }
        let mut file = self.name.clone();
        if format_of(Path::new(&file)).is_none() {
            file += self.kind().extension;
        }
        if self.folder.as_os_str().is_empty() { documents().join(file) } else { self.folder.join(file) }
    }
    /// `options`: what the settings say, see `App::options`.
    pub fn plan(&self, archive: &Path, options: CreateOptions) -> JobPlan {
        // One roll out of the rolls of all items, each as long as it is big.
        let weight = |item: &DraftItem| item.totals.bytes as f64 + 1.0;
        let all: f64 = self.items.iter().map(weight).sum();
        let mut stripes: Vec<Stripe> = Vec::new();
        for item in &self.items {
            let part = (weight(item) / all) as f32;
            for s in &item.totals.stripes {
                match stripes.last_mut() {
                    Some(last) if last.kind == s.kind => last.share += s.share * part,
                    _ => stripes.push(Stripe { kind: s.kind, share: s.share * part }),
                }
            }
        }
        let options = CreateOptions {
            // whoever wants to replace something has said so when it was there already
            keep_existing: !archive.exists(),
            format: Some(self.kind().format),
            level: self.level,
            password: if self.encrypted() { self.password.clone() } else { String::new() },
            open_after: if self.unpacks_itself() { self.open_after.trim().into() } else { String::new() },
            ..options
        };
        let inputs = self.items.iter().map(|item| item.path.clone().into()).collect();
        let kind = if self.keeps_versions() { JobKind::Snapshot } else { JobKind::Create };
        let work = Work { kind, archive: archive.into(), inputs, options, ..Default::default() };
        JobPlan { work, subject: name_of(archive), stripes: simplify(&stripes, MOST_STRIPES), ..Default::default() }
    }
}
#[cfg(target_os = "linux")]
pub use crate::base::linux::documents;
#[cfg(windows)]
pub fn documents() -> PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    unsafe {
        let Ok(path) = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None) else { return PathBuf::new() };
        let text = path.to_string().unwrap_or_default();
        CoTaskMemFree(Some(path.0.cast()));
        text.into()
    }
}
/// The same place, but with a number in the name if there is something already: "a.tar.gz" becomes "a (2).tar.gz".
pub fn free_name(target: &Path) -> PathBuf {
    let numbered = (2..).map(|i| numbered_archive(target, i));
    std::iter::once(target.to_path_buf()).chain(numbered).find(|p| !p.exists()).unwrap()
}

/// How hard a password is to guess, 0 to 4.
pub fn password_strength(password: &str) -> usize {
    if password.is_empty() {
        return 0;
    }
    let has = |kind: fn(&char) -> bool| if password.chars().any(|c| kind(&c)) { 1.0 } else { 0.0 };
    let alphabet = 26.0 * has(char::is_ascii_lowercase)
        + 26.0 * has(char::is_ascii_uppercase)
        + 10.0 * has(char::is_ascii_digit)
        + 32.0 * has(|c| c.is_ascii() && !c.is_ascii_alphanumeric() && *c != '\u{7f}')
        + 100.0 * has(|c| *c > '~');
    // characters that are not just the next or the same as the one before
    let codes: Vec<i64> = password.chars().map(|c| i64::from(u32::from(c))).collect();
    let near = codes.windows(2).filter(|w| (w[1] - w[0]).abs() <= 1).count() as f64;
    let steps = codes.len() as f64 - 0.7 * near;
    let bits = steps * f64::max(2.0, alphabet).log2() * 0.85;
    match bits {
        ..30.0 => 1,
        ..50.0 => 2,
        ..72.0 => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::paths::native;

    fn draft(items: &[(&str, bool)]) -> Draft {
        let item =
            |(path, folder): &(&str, bool)| DraftItem { path: path.into(), folder: *folder, ..Default::default() };
        Draft { items: items.iter().map(item).collect(), ..Default::default() }
    }

    /// What lies in no folder that has a name.
    const ROOT: [&str; 3] =
        if cfg!(windows) { ["C:\\b", "C:\\c", "C:\\Archive.furl"] } else { ["/b", "/c", "/Archive.furl"] };

    #[test]
    fn suggestions() {
        let mut s = Settings::default();
        for (items, name, target) in [
            (&[(native!("C:\\a\\b.txt"), false)][..], "b", native!("C:\\a\\b.furl")),
            (&[(native!("C:\\a\\b.d"), true)], "b.d", native!("C:\\a\\b.d.furl")),
            (&[(native!("C:\\a\\b.tar.gz"), false)], "b", native!("C:\\a\\b.furl")),
            (&[(native!("C:\\a\\b"), false), (native!("C:\\a\\c"), true)], "a", native!("C:\\a\\a.furl")),
            (&[(ROOT[0], false), (ROOT[1], true)], "Archive", ROOT[2]),
            (&[(native!("C:\\x\\photos.zip"), true)], "photos", native!("C:\\x\\photos.furl")),
        ] {
            let mut d = draft(items);
            d.suggest(&s);
            assert_eq!((&d.name[..], d.target()), (name, target.into()));
        }
        s.beside = false;
        s.folder = native!("D:\\out").into();
        let mut d = draft(&[(native!("C:\\a\\b.txt"), false)]);
        d.name = "mine.zip".into();
        d.name_typed = true;
        d.suggest(&s);
        assert_eq!((d.target(), d.kind().format), (native!("D:\\out\\mine.zip").into(), Format::Zip));
        d.choose(Format::TarXz);
        assert_eq!((&d.name[..], d.target()), ("mine", native!("D:\\out\\mine.tar.xz").into()));
        assert!(draft(&[]).target().is_absolute());
    }

    #[test]
    fn what_is_opened_afterwards() {
        let folder = std::env::temp_dir().join(format!("furl-opens-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("App/bin")).unwrap();
        std::fs::write(folder.join("App/bin/Setup.exe"), "").unwrap();
        std::fs::write(folder.join("Read me.txt"), "").unwrap();
        let (app, note) = (folder.join("App"), folder.join("Read me.txt"));
        let d = draft(&[(app.to_str().unwrap(), true), (note.to_str().unwrap(), false)]);
        let setup = folder.join("App/bin/Setup.exe");
        assert_eq!(d.path_inside(&setup).unwrap(), "App/bin/Setup.exe");
        assert_eq!(d.path_inside(&PathBuf::from(setup.to_str().unwrap().to_uppercase())).unwrap(), "App/BIN/SETUP.EXE");
        assert_eq!(d.path_inside(&note).unwrap(), "Read me.txt");
        for other in ["other.txt", "", "App/../Read me.txt"] {
            assert_eq!(d.path_inside(&folder.join(other)), None, "{other}");
        }
        for (inside, there) in [
            ("App/bin/Setup.exe", true),
            (" app\\bin\\Setup.exe ", true),
            ("app/BIN/setup.exe", cfg!(windows)),
            ("read me.txt", true),
            ("App/bin", false),
            ("App", false),
            ("App/../Read me.txt", false),
            ("bin/Setup.exe", false),
            ("", false),
        ] {
            assert_eq!(d.file_of(inside).is_some(), there, "{inside}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn versions() {
        let mut d = draft(&[(native!("C:\\a\\b"), true)]);
        d.suggest(&Settings::default());
        let kind = |d: &Draft| d.plan(&d.target(), Default::default()).work.kind;
        assert_eq!(kind(&d), JobKind::Create);
        d.versions = true;
        assert_eq!(kind(&d), JobKind::Snapshot);
        d.choose(Format::Zip);
        assert!(!d.keeps_versions() && kind(&d) == JobKind::Create, "only Furl's own kind can do that");

        let mut next = Draft::next_version(Path::new(native!("D:\\x\\a.furl")), Level::Maximum, "secret");
        next.items = d.items.clone();
        next.suggest(&Settings::default());
        let plan = next.plan(&next.target(), Default::default());
        assert_eq!((plan.work.archive, plan.work.kind), (native!("D:\\x\\a.furl").into(), JobKind::Snapshot));
        assert_eq!((plan.work.options.level, &plan.work.options.password[..]), (Level::Maximum, "secret"));
        // somebody chooses Ultra for the next version, and then the settings do not offer it any more
        let highest = if OFFERS_ULTRA { Level::Ultra } else { Level::Maximum };
        for (made_with, stays) in [(Level::Balanced, Level::Maximum), (Level::Ultra, highest)] {
            let mut next = Draft::next_version(Path::new(native!("D:\\x\\a.furl")), made_with, "");
            assert_eq!(
                (next.level, next.has_ultra()),
                (made_with.min(highest), made_with.min(highest) == Level::Ultra)
            );
            next.level = Level::Ultra;
            next.take_ultra_back();
            assert_eq!(next.level, stays, "an archive goes on as it was made: {made_with:?}");
            next.next_of = None;
            next.take_ultra_back();
            assert_eq!(next.level, Level::Maximum, "a new one does not");
        }
    }

    #[test]
    fn passwords() {
        for (password, strength) in [
            ("", 0),
            ("abc", 1),
            ("aaaaaaaaaaaa", 1),
            ("1234567890", 1),
            ("sommer24", 2),
            ("Sommer-2024", 3),
            ("correct horse battery", 4),
            ("Straße und Brücke 7", 4),
        ] {
            assert_eq!(password_strength(password), strength, "{password}");
        }
    }

    #[test]
    fn names_that_are_free() {
        let folder = std::env::temp_dir().join(format!("furl-names-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let target = folder.join("a.tar.gz");
        assert_eq!(free_name(&target), target);
        std::fs::write(&target, "").unwrap();
        std::fs::write(folder.join("a (2).tar.gz"), "").unwrap();
        assert_eq!(free_name(&target), folder.join("a (3).tar.gz"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn one_roll_from_all() {
        use crate::base::kinds::Kind::*;
        let mut d = draft(&[(native!("C:\\a"), false), (native!("C:\\b"), false)]);
        let stripe = |kind, share| Stripe { kind, share };
        d.items[0].totals = ScanTotals { bytes: 999, stripes: vec![stripe(Text, 1.0)], ..Default::default() };
        let both = vec![stripe(Text, 0.5), stripe(Media, 0.5)];
        d.items[1].totals = ScanTotals { bytes: 999, stripes: both, ..Default::default() };
        d.protect = true;
        d.password = "x".into();
        let plan =
            d.plan(Path::new(native!("C:\\c.furl")), CreateOptions { threads: 3, prove: true, ..Default::default() });
        assert_eq!(plan.stripes, [stripe(Text, 0.75), stripe(Media, 0.25)]);
        assert_eq!(
            (plan.subject, plan.work.options.password, plan.work.inputs.len()),
            ("c.furl".into(), "x".into(), 2)
        );
    }
}
