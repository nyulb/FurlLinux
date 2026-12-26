//! What the desktop does for the app, by way of D-Bus: pickers, colours, showing files, progress in the taskbar. None of this may be called
//! by the thread of the window, because others can take their time to answer.
use std::collections::HashMap;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use furl_engine::ARCHIVE_EXTENSIONS;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::wayland::{APP_ID, files_of, uri_of};
use crate::ui::host::TaskbarState;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";

type Options<'a> = HashMap<&'a str, Value<'a>>;

/// None where there is no D-Bus.
pub fn bus() -> Option<&'static Connection> {
    static BUS: OnceLock<Option<Connection>> = OnceLock::new();
    BUS.get_or_init(|| Connection::session().ok()).as_ref()
}

// ---- pickers

#[derive(Clone, Default)]
pub struct Picker {
    title: String,
    /// On the button.
    accept: Option<&'static str>,
    folders: bool,
    many: bool,
    archives: bool,
    start: PathBuf,
}
impl Picker {
    pub fn files() -> Self {
        Self { title: "Add files".into(), accept: Some("Add"), many: true, ..Self::default() }
    }
    pub fn folders() -> Self {
        Self { title: "Add folders".into(), accept: Some("Add"), many: true, folders: true, ..Self::default() }
    }
    pub fn folder(title: &str, start: &Path) -> Self {
        let (title, start) = (title.into(), start.into());
        Self { title, accept: Some("Select folder"), folders: true, start, ..Self::default() }
    }
    pub fn file(title: &str, start: &Path) -> Self {
        Self { title: title.into(), accept: Some("Select"), start: start.into(), ..Self::default() }
    }
    pub fn archive() -> Self {
        Self { title: "Open archive".into(), archives: true, ..Self::default() }
    }

    /// Shows it and waits. `parent`: the name of the window it belongs to. Nothing when somebody has closed it.
    pub fn run(&self, parent: Option<&str>) -> Vec<PathBuf> {
        self.by_portal(parent).unwrap_or_else(|_| self.by_program())
    }
    fn by_portal(&self, parent: Option<&str>) -> zbus::Result<Vec<PathBuf>> {
        let bus = bus().ok_or(zbus::Error::InvalidReply)?;
        let mut options = Options::new();
        if let Some(accept) = self.accept {
            options.insert("accept_label", accept.into());
        }
        if self.many {
            options.insert("multiple", true.into());
        }
        if self.folders {
            options.insert("directory", true.into());
        }
        if self.start.is_dir() {
            let folder: Vec<u8> = self.start.as_os_str().as_bytes().iter().copied().chain([0]).collect();
            options.insert("current_folder", folder.into());
        }
        if self.archives {
            type Kind = (&'static str, Vec<(u32, String)>);
            let kinds: [Kind; 3] = [
                ("Archives", archive_patterns().into_iter().map(|p| (0, p)).collect()),
                ("Self-extracting archives", vec![(0, "*.exe".into())]),
                ("All files", vec![(0, "*".into())]),
            ];
            options.insert("filters", Value::from(kinds.to_vec()));
        }
        let parent = parent.map_or(String::new(), |name| format!("wayland:{name}"));
        let answer = ask(bus, "org.freedesktop.portal.FileChooser", "OpenFile", &parent, &self.title, options)?;
        let uris = answer.and_then(|mut all| Vec::<String>::try_from(all.remove("uris")?).ok());
        Ok(uris.map_or(Vec::new(), |uris| files_of(uris.join("\n").as_bytes())))
    }
    /// For desktops without portals.
    fn by_program(&self) -> Vec<PathBuf> {
        let run = |program: &str, arguments: &[String]| {
            let out = Command::new(program).args(arguments).stderr(Stdio::null()).output().ok()?;
            let line = |l: &[u8]| (!l.is_empty()).then(|| PathBuf::from(std::ffi::OsString::from_vec(l.to_vec())));
            Some(out.stdout.split(|&c| c == b'\n').filter_map(line).collect::<Vec<_>>())
        };
        let start = if self.start.is_dir() { self.start.to_string_lossy().into_owned() } else { ".".into() };
        let title = ["--title".into(), self.title.clone()];
        let mut kde = title.to_vec();
        kde.push(if self.folders { "--getexistingdirectory" } else { "--getopenfilename" }.into());
        kde.push(start);
        if self.many && !self.folders {
            kde.extend(["--multiple".into(), "--separate-output".into()]);
        }
        let mut others = vec!["--file-selection".into()];
        others.extend(title);
        others.extend(self.folders.then(|| "--directory".into()));
        others.extend(self.many.then(|| ["--multiple".into(), "--separator=\n".into()]).into_iter().flatten());
        run("kdialog", &kde).or_else(|| run("zenity", &others)).unwrap_or_default()
    }
}
/// What the picker for archives shows at first.
fn archive_patterns() -> Vec<String> {
    let all = ARCHIVE_EXTENSIONS.map(|e| e.0);
    // "*.gz" finds "a.tar.gz" as well.
    let covered = |e: &str| all.iter().any(|other| other.len() < e.len() && e.ends_with(other));
    all.iter().filter(|e| !covered(e)).flat_map(|e| [format!("*{e}"), format!("*{}", e.to_uppercase())]).collect()
}
/// Asks the portal for something that needs somebody to answer. None when nobody wanted to.
fn ask(
    bus: &Connection, interface: &str, method: &str, parent: &str, title: &str, mut options: Options,
) -> zbus::Result<Option<HashMap<String, OwnedValue>>> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let token = format!("furl{}", COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let own = bus.unique_name().map_or(String::new(), |name| name.trim_start_matches(':').replace('.', "_"));
    let path = format!("{PORTAL_PATH}/request/{own}/{token}");
    // The answer may be quicker than what the call returns.
    let mut answers = Proxy::new(bus, PORTAL, path, "org.freedesktop.portal.Request")?.receive_signal("Response")?;
    options.insert("handle_token", token.into());
    let portal = Proxy::new(bus, PORTAL, PORTAL_PATH, interface)?;
    let _: OwnedObjectPath = portal.call(method, &(parent, title, options))?;
    let answer = answers.next().ok_or(zbus::Error::InvalidReply)?;
    let (code, values): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize()?;
    Ok((code == 0).then_some(values))
}

// ---- how things should look

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub dark: bool,
    pub contrast: bool,
    pub motion: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self { dark: true, contrast: false, motion: true }
    }
}
type Group = HashMap<String, OwnedValue>;
fn number(v: &OwnedValue) -> Option<f64> {
    match &**v {
        Value::U32(v) => Some((*v).into()),
        Value::I32(v) => Some((*v).into()),
        Value::F64(v) => Some(*v),
        Value::Bool(v) => Some(f64::from(u8::from(*v))),
        Value::Str(v) => v.parse().ok(),
        Value::Value(inner) => number(&inner.try_to_owned().ok()?),
        _ => None,
    }
}
impl Look {
    /// What the desktop says now.
    pub fn read() -> Option<Self> {
        let portal = Proxy::new(bus()?, PORTAL, PORTAL_PATH, SETTINGS).ok()?;
        let wanted = ["org.freedesktop.appearance", "org.gnome.desktop.interface", "org.kde.kdeglobals.KDE"];
        let all: HashMap<String, Group> = portal.call("ReadAll", &(wanted.to_vec(),)).ok()?;
        let get = |group: usize, name: &str| number(all.get(wanted[group])?.get(name)?);
        Some(Self {
            // 1: dark, 2: light, 0: no matter, which means light on most desktops
            dark: get(0, "color-scheme") == Some(1.0),
            contrast: get(0, "contrast") == Some(1.0),
            motion: get(0, "reduced-motion") != Some(1.0)
                && get(1, "enable-animations") != Some(0.0)
                && get(2, "AnimationDurationFactor") != Some(0.0),
        })
    }
    /// Says it whenever it is another one, for ever.
    pub fn watch(mut told: impl FnMut(Self) + Send + 'static) {
        std::thread::spawn(move || {
            let changes =
                || Proxy::new(bus()?, PORTAL, PORTAL_PATH, SETTINGS).ok()?.receive_signal("SettingChanged").ok();
            let Some(changes) = changes() else { return };
            let mut last = None;
            for _ in changes {
                let now = Self::read();
                if now.is_some() && now != last {
                    last = now;
                    now.into_iter().for_each(&mut told);
                }
            }
        });
    }
}

// ---- opening things

/// In a file manager, chosen in its folder.
pub fn reveal(path: &Path) {
    let shown = bus().filter(|_| !path.is_dir()).map(|bus| {
        const NAME: &str = "org.freedesktop.FileManager1";
        let there = Proxy::new(bus, NAME, "/org/freedesktop/FileManager1", NAME);
        there.and_then(|there| there.call::<_, _, ()>("ShowItems", &(vec![uri_of(path)], "")))
    });
    if !matches!(shown, Some(Ok(()))) {
        let folder = if path.is_dir() { Some(path) } else { path.parent() };
        folder.map(|folder| open(folder.as_os_str()));
    }
}
/// With whatever is chosen for that. False when there is nothing.
pub fn open(what: &std::ffi::OsStr) -> bool {
    let mut opener = Command::new("xdg-open");
    opener.arg(what).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut running) = opener.spawn() else { return false };
    let start = Instant::now();
    // It may be the program itself that goes on for hours.
    while start.elapsed() < Duration::from_secs(3) {
        if let Ok(Some(end)) = running.try_wait() {
            return end.success();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::spawn(move || running.wait());
    true
}

static ERRANDS: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());
/// Whether everything was fine cannot be told when nobody waits.
pub fn later(work: impl FnOnce() + Send + 'static) {
    let mut all = ERRANDS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|errand| !errand.is_finished());
    all.push(std::thread::spawn(work));
}
/// At the end of the program: a folder that somebody wanted to see still has to open when the window is gone.
pub fn finish_errands(most: Duration) {
    let (start, all) = (Instant::now(), std::mem::take(&mut *ERRANDS.lock().unwrap_or_else(|e| e.into_inner())));
    while start.elapsed() < most && !all.iter().all(JoinHandle::is_finished) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// On the entry in the taskbar, in the way of Unity, which KDE and most docks understand.
pub fn progress(state: TaskbarState, value: f64) {
    type News = (TaskbarState, f64);
    static SENDER: OnceLock<Mutex<Sender<News>>> = OnceLock::new();
    let sender = SENDER.get_or_init(|| {
        let (to, from): (_, Receiver<News>) = channel();
        std::thread::spawn(move || {
            while let Ok(mut news) = from.recv() {
                // only the latest counts
                from.try_iter().for_each(|newer| news = newer);
                let (state, value) = news;
                let there = !matches!(state, TaskbarState::None | TaskbarState::Busy);
                let mut values = Options::new();
                values.insert("progress", value.clamp(0.0, 1.0).into());
                values.insert("progress-visible", there.into());
                values.insert("urgent", (state == TaskbarState::Error).into());
                let body = (format!("application://{APP_ID}.desktop"), values);
                if let Some(bus) = bus() {
                    const NAME: &str = "com.canonical.Unity.LauncherEntry";
                    _ = bus.emit_signal(None::<&str>, "/io/furl/Taskbar", NAME, "Update", &body);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Mutex::new(to)
    });
    _ = sender.lock().unwrap_or_else(|e| e.into_inner()).send((state, value));
}

pub fn own_path() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

// ---- files for others

/// KDE's file manager does not want to have files but tells us where to put them, as it does with Ark.
pub mod for_dolphin {
    use super::*;

    pub const SERVICE: &str = "application/x-kde-ark-dndextract-service";
    pub const PATH: &str = "application/x-kde-ark-dndextract-path";
    const OBJECT: &str = "/DndExtract/1";

    struct Extract(Mutex<Option<Told>>);
    type Told = Box<dyn FnOnce(PathBuf) + Send>;

    #[zbus::interface(name = "org.kde.ark.DndExtract")]
    impl Extract {
        #[zbus(name = "extractSelectedFilesTo")]
        fn extract_selected_files_to(&self, folder: String) {
            let told = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(told) = told {
                told(folder.into());
            }
        }
    }
    /// Names of this program and its object, which go into the data that is dragged.
    pub fn offer(told: impl FnOnce(PathBuf) + Send + 'static) -> Option<(String, String)> {
        let bus = bus()?;
        let objects = bus.object_server();
        _ = objects.remove::<Extract, _>(OBJECT);
        objects.at(OBJECT, Extract(Mutex::new(Some(Box::new(told))))).ok()?;
        Some((bus.unique_name()?.to_string(), OBJECT.into()))
    }
    pub fn take_back() {
        _ = bus().map(|bus| bus.object_server().remove::<Extract, _>(OBJECT));
    }
}

/// Into another folder, under another name if there is something already. Links are moved as they are.
pub fn move_into(from: &Path, folder: &Path) -> std::io::Result<()> {
    let name = from.file_name().unwrap_or_default();
    let (stem, extension) = (Path::new(name).file_stem().unwrap_or_default(), Path::new(name).extension());
    let to = (1..).map(|n| {
        if n == 1 {
            return folder.join(name);
        }
        let mut other = stem.to_os_string();
        other.push(format!(" ({n})"));
        if let Some(extension) = extension {
            other.push(".");
            other.push(extension);
        }
        folder.join(other)
    });
    let to = to.into_iter().find(|to| to.symlink_metadata().is_err()).unwrap_or_default();
    match std::fs::rename(from, &to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {}
        done => return done,
    }
    let done = Command::new("cp").args(["-a", "--no-target-directory", "--"]).arg(from).arg(&to).status()?;
    if !done.success() {
        return Err(std::io::Error::other("cp"));
    }
    if from.is_dir() && !from.is_symlink() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        let all = archive_patterns();
        assert!(all.contains(&"*.furl".into()) && all.contains(&"*.ZIP".into()) && !all.contains(&"*.tar.gz".into()));
    }

    #[test]
    fn moving() {
        let folder = std::env::temp_dir().join(format!("furl move {}", std::process::id()));
        let (from, to) = (folder.join("from"), folder.join("to"));
        std::fs::create_dir_all(from.join("d")).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        for text in ["1", "2"] {
            std::fs::write(from.join("a.txt"), text).unwrap();
            move_into(&from.join("a.txt"), &to).unwrap();
        }
        move_into(&from.join("d"), &to).unwrap();
        assert_eq!(std::fs::read(to.join("a (2).txt")).unwrap(), b"2");
        assert!(to.join("d").is_dir() && !from.join("d").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
