//! The command line, and handing files to a window that is already collecting them.
use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use crate::core::job::wait_for_all;
use crate::core::settings::{Settings, local_folder};
use crate::core::worker::Inbox;
#[cfg(feature = "dev")]
use crate::dev;
use crate::shell::desktop;
use crate::shell::explorer::ExplorerWish;
use crate::shell::platform::{finish_errands, own_path};
use crate::shell::window::{MakeUpdates, Options, Window};
use crate::ui::widget::next_id;

/// Collect until no more files have arrived for so long (seconds); file managers can take their time with a long selection.
const COLLECTING: f64 = 2.5;

/// Where windows of Furl find each other: a folder that is gone when nobody is logged in any more.
pub fn runtime_folder() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    folder.is_absolute().then(|| folder.join("furl"))
}

/// Some file managers start one process per selected file. The first keeps the window; the others send it their file and leave. The
/// lock says that a first one exists; it goes away a moment after the last file has arrived.
struct Collector {
    lock: File,
    socket: PathBuf,
}
enum Collected {
    First(Collector),
    Sent,
    /// The first one does not answer.
    Alone,
}
impl Collector {
    fn of(verb: &str, paths: &[OsString]) -> Collected {
        let Some(folder) = runtime_folder().filter(|f| std::fs::create_dir_all(f).is_ok()) else {
            return Collected::Alone;
        };
        let name = if verb == "--create-here" { "here" } else { "files" };
        let socket = folder.join(format!("{name}.socket"));
        // The first one may still be busy creating its window, or just be about to stop.
        for _ in 0..150 {
            let Ok(lock) = File::create(folder.join(format!("{name}.lock"))) else { return Collected::Alone };
            if lock.try_lock().is_ok() {
                return Collected::First(Self { lock, socket });
            }
            if Self::send(&socket, paths) {
                return Collected::Sent;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Collected::Alone
    }
    fn send(socket: &PathBuf, paths: &[OsString]) -> bool {
        let full = |p: &OsString| std::path::absolute(p).map_or_else(|_| p.clone(), PathBuf::into_os_string);
        let text: Vec<u8> = paths.iter().flat_map(|p| full(p).into_vec().into_iter().chain([0])).collect();
        let mut taken = [0];
        let sent = UnixStream::connect(socket).and_then(|mut there| {
            there.set_read_timeout(Some(Duration::from_secs(3)))?;
            there.write_all(&text)?;
            there.shutdown(std::net::Shutdown::Write)?;
            there.read_exact(&mut taken)
        });
        sent.is_ok() && taken[0] != 0
    }
}
type Arrived = (Vec<PathBuf>, SyncSender<bool>);
/// Keeps the collector as long as files keep coming.
fn collect(window: &Rc<Window>, collector: Collector, gathers: bool) {
    // whoever was there before did not end well
    _ = std::fs::remove_file(&collector.socket);
    let Ok(listener) = UnixListener::bind(&collector.socket) else { return };
    let from = Rc::downgrade(window);
    let inbox = Inbox::new(move |(files, answer): Arrived| {
        _ = answer.send(from.upgrade().is_some_and(|window| window.take_files(files)));
    });
    let to = inbox.sender(&**window);
    std::thread::spawn(move || {
        for guest in listener.incoming() {
            let Ok(mut guest) = guest else { return };
            let mut text = Vec::new();
            _ = guest.set_read_timeout(Some(Duration::from_secs(2)));
            let read = Read::by_ref(&mut guest).take(1 << 20).read_to_end(&mut text);
            let files = text.split(|&c| c == 0).filter(|p| !p.is_empty());
            let files: Vec<PathBuf> = files.map(|p| OsStr::from_bytes(p).into()).collect();
            if read.is_err() || files.is_empty() {
                continue;
            }
            let (answer, wait) = sync_channel(1);
            to.send((files, answer));
            // no answer: nobody collects any more
            let taken = wait.recv_timeout(Duration::from_secs(3)).unwrap_or(false);
            _ = guest.write_all(&[u8::from(taken)]);
        }
    });
    let all = RefCell::new(Some((collector, inbox)));
    let stop = move || {
        if let Some((collector, inbox)) = all.take() {
            _ = std::fs::remove_file(&collector.socket);
            drop(inbox);
            drop(collector.lock);
        }
    };
    if gathers {
        // It knows best when that was all.
        window.app().on_gathered.set(stop);
        return window.app().wait_for_more();
    }
    fn wait(window: &Rc<Window>, owner: u32, seen: Rc<Cell<u32>>, stop: Rc<dyn Fn()>) {
        let me = Rc::downgrade(window);
        window.app().ui.after(COLLECTING, owner, move || {
            let Some(window) = me.upgrade() else { return };
            if seen.replace(window.files_arrived()) == window.files_arrived() {
                stop()
            } else {
                wait(&window, owner, seen, stop)
            }
        });
    }
    wait(window, next_id(), Rc::default(), Rc::new(stop));
}

/// Takes "--name value" out of the arguments.
fn take(arguments: &mut Vec<OsString>, name: &str) -> Option<OsString> {
    let i = arguments.iter().position(|a| a == name).filter(|i| i + 1 < arguments.len())?;
    arguments.remove(i);
    Some(arguments.remove(i))
}

/// What goes wrong inside the program is written down beside the settings, for somebody who wants to report it.
fn keep_crash_log() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let line = format!("Furl {}, thread \"{}\": {info}", furl_engine::VERSION, thread.name().unwrap_or(""));
        eprintln!("{line}");
        let Some(folder) = local_folder() else { return };
        let file = folder.join("crash.log");
        let long = file.metadata().is_ok_and(|m| m.len() > 256 << 10);
        _ = std::fs::create_dir_all(folder);
        let mut options = File::options();
        if let Ok(mut log) = options.create(true).append(!long).write(true).truncate(long).open(file) {
            _ = writeln!(log, "{line}");
        }
    }));
}

/// Jobs keep every core busy on purpose; the window must stay smooth meanwhile. Nobody may ask for more time than others, but for getting it
/// in smaller pieces, and so sooner. Systems before Linux 6.12 do not know that and leave everything as it is.
fn ask_for_short_waits() {
    #[repr(C)]
    #[derive(Default)]
    struct Attributes {
        size: u32,
        policy: u32,
        flags: u64,
        nice: i32,
        priority: u32,
        runtime: u64,
        deadline: u64,
        period: u64,
    }
    let wish = Attributes { size: size_of::<Attributes>() as u32, runtime: 200_000, ..Attributes::default() };
    _ = unsafe { libc::syscall(libc::SYS_sched_setattr, 0, &raw const wish, 0) };
}

#[cfg(feature = "mock")]
const UPDATES: Option<MakeUpdates> = Some(|changed| dev::pretend_updates::PretendUpdates::new(changed, true));
#[cfg(not(feature = "mock"))]
const UPDATES: Option<MakeUpdates> = None;

const HELP: &str = "Usage: FurlApp [ARCHIVE]
       FurlApp --create | --create-here FILES...
       FurlApp --extract | --extract-here | --test ARCHIVE
       FurlApp --install [open,menu,others]     adds Furl to the programs, and to the file manager what is named
       FurlApp --uninstall                      takes all of that back";

/// The whole program.
pub fn run() -> i32 {
    let mut arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let text = |a: &OsString| a.to_string_lossy().into_owned();
    #[cfg(feature = "dev")]
    if let Some(verb) = arguments.first().map(text)
        && let Some(code) = dev::run(&verb, &arguments[1..].iter().map(text).collect::<Vec<_>>())
    {
        return code;
    }
    // for trying things out without touching the real ones
    let settings = take(&mut arguments, "--settings").map(PathBuf::from).or_else(Settings::default_file);
    let verb = arguments.first().map(text).unwrap_or_default();
    match &verb[..] {
        "--install" => {
            let wish = arguments.get(1).map(|wish| ExplorerWish::from_text(&text(wish)));
            return i32::from(!desktop::install(wish, &own_path()));
        }
        "--uninstall" => return i32::from(!desktop::uninstall(&own_path())),
        "--help" | "-h" => {
            println!("{HELP}");
            return 0;
        }
        "--version" => {
            println!("Furl {}", furl_engine::VERSION);
            return 0;
        }
        _ => {}
    }
    let note = local_folder().map(|folder| folder.join("graphics card.txt"));
    furl_engine::allow_card(furl_engine::ProgramWithCard::GoesOn { note });
    keep_crash_log();

    let mut collector = None;
    if matches!(&verb[..], "--create" | "--create-here") && arguments.len() > 1 {
        match Collector::of(&verb, &arguments[1..]) {
            Collected::First(first) => collector = Some(first),
            Collected::Sent => return 0,
            Collected::Alone => {}
        }
    }
    ask_for_short_waits();
    let Some(window) = Window::create(Options { settings, updates: UPDATES }) else {
        let text = "Furl could not open its window. It needs a desktop with Wayland, and at least one font.";
        eprintln!("{text}");
        _ = std::process::Command::new("kdialog").args(["--title", "Furl", "--error", text]).status();
        return 1;
    };
    window.app().run_command_line(&arguments);
    window.show();
    window.app().look_for_updates();
    if let Some(collector) = collector {
        collect(&window, collector, verb == "--create-here");
    }
    window.run();
    // What is still running has been told to stop. The window is gone already; nobody has to wait for that.
    window.app().close();
    drop(window);
    wait_for_all(Duration::from_secs(60));
    finish_errands(Duration::from_secs(5));
    0
}
