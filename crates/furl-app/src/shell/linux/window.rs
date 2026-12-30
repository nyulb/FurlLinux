//! The one real window: custom frame, input, frames on demand, and everything `Host` promises.
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use smithay_client_toolkit::seat::keyboard::{Keysym, RepeatInfo};
use smithay_client_toolkit::seat::pointer::CursorIcon;

use super::explorer::ExplorerWish;
use super::selection::Selection;
use super::wayland::{self, Button, Clipboard, Event, ResizeEdge, Shown, Touch, Wayland, give, read_all, uri_of};
use super::{desktop, platform};
use crate::base::geom::*;
use crate::core::app::App;
use crate::core::settings::{Settings, ThemeChoice};
use crate::core::worker::Inbox;
use crate::gfx::canvas::Canvas;
use crate::gfx::density;
use crate::gfx::device::{Gfx, Image, render_offscreen};
use crate::gfx::text::{TextEngine, Type};
use crate::gfx::theme::{Color, Tok};
use crate::ui::anim::enable_motion;
use crate::ui::controls::{DRAG_LABEL_HEIGHT, DRAG_LABEL_ROOM, draw_drag_label};
use crate::ui::host::{AskExplorer, Command, DragOut, Host, Load, Post, TaskbarState};
use crate::ui::widget::{Cursor, KeyEvent, Mods, MouseEvent, Role, WheelEvent, key, when};
use crate::update::Updates;
use crate::update::updates::Changed;
use crate::views::title_bar::CaptionPart;

/// In units of the layout, like everything that the app says.
const LEAST: Size = Size { w: 760.0, h: 520.0 };
const DEFAULT: Size = Size { w: 1080.0, h: 720.0 };
/// Along the top edge, and along all others where there is no shadow around the window.
const RESIZE_BAND: f32 = 6.0;
/// Outside of the window.
const OUTER_BAND: u32 = 10;
/// Space for the shadow. With this one, all usual scales make whole pixels of it.
const MARGIN: u32 = 32;
/// Like those of Windows 11.
const CORNER: u32 = 8;
const DOUBLE_CLICK: u32 = 450;
/// How long the window waits for what is to be seen in it.
const CONTENTS_PATIENCE: Duration = Duration::from_millis(60);

/// Makes what looks for new versions of Furl.
pub type MakeUpdates = fn(Changed) -> Rc<dyn Updates>;
#[derive(Clone, Default)]
pub struct Options {
    pub settings: Option<PathBuf>,
    /// Without it nobody looks for new versions.
    pub updates: Option<MakeUpdates>,
}

/// The system wants the program to end, because somebody logs out or switches the PC off. A job must not leave behind what it has begun, so this is the
/// same as closing the window, but without a question.
static ENDING: AtomicBool = AtomicBool::new(false);
/// What wakes the window up then.
static BELL: AtomicI32 = AtomicI32::new(-1);
extern "C" fn end_soon(_: libc::c_int) {
    ENDING.store(true, Ordering::SeqCst);
    let one = 1u64;
    unsafe {
        // whoever was interrupted may be about to look at it
        let errno = *libc::__errno_location();
        libc::write(BELL.load(Ordering::SeqCst), (&raw const one).cast(), 8);
        *libc::__errno_location() = errno;
    }
}

type Work = Box<dyn FnOnce() + Send>;
/// Where other threads leave what they want to have done here.
struct Mailbox {
    /// Can be read when there is something.
    bell: OwnedFd,
    work: Mutex<VecDeque<Work>>,
}
impl Mailbox {
    fn new() -> Option<Self> {
        let bell = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        (bell >= 0).then(|| Self { bell: unsafe { OwnedFd::from_raw_fd(bell) }, work: Mutex::default() })
    }
    fn queue(&self) -> std::sync::MutexGuard<'_, VecDeque<Work>> {
        self.work.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn post(&self, work: Work) {
        self.queue().push_back(work);
        let one = 1u64;
        _ = unsafe { libc::write(self.bell.as_raw_fd(), (&raw const one).cast(), 8) };
    }
    /// Until there is something.
    fn wait(&self, most: Duration) {
        let mut bell = libc::pollfd { fd: self.bell.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut bell, 1, most.as_millis() as i32) };
    }
    fn take(&self) -> VecDeque<Work> {
        let mut count = 0u64;
        _ = unsafe { libc::read(self.bell.as_raw_fd(), (&raw mut count).cast(), 8) };
        std::mem::take(&mut *self.queue())
    }
}

/// What the last clicks were, to tell double clicks.
#[derive(Clone, Copy, Default)]
struct Clicks {
    count: u32,
    time: u32,
    at: Point,
}
#[derive(Clone, Copy, Default, PartialEq)]
struct Place {
    /// Of the window without its shadow, in logical pixels.
    size: (u32, u32),
    maximized: bool,
    tiled: bool,
    active: bool,
}
impl Place {
    fn floats(&self) -> bool {
        !self.maximized && !self.tiled
    }
    fn margin(&self) -> u32 {
        if self.floats() { MARGIN } else { 0 }
    }
}
#[derive(Clone)]
struct Pressed {
    code: u32,
    vk: u16,
    text: Option<String>,
    /// When it comes once more.
    next: f64,
    every: f64,
}
/// What somebody holds over the window.
#[derive(Default)]
struct Incoming {
    number: u32,
    at: Point,
    files: Option<Vec<PathBuf>>,
    dropped: bool,
}
/// What is being dragged out of it.
#[derive(Default)]
struct Outgoing {
    drag: Option<DragOut>,
    /// Service and object for KDE's file manager.
    dolphin: Option<(String, String)>,
    dropped: bool,
    /// The list, when it has been made.
    files: Option<Vec<PathBuf>>,
    over: bool,
    /// Until when somebody may still say where the files should go.
    patience: f64,
}

pub struct Window {
    me: Weak<Window>,
    options: Options,
    wayland: RefCell<Wayland>,
    gfx: Gfx,
    text: Rc<TextEngine>,
    app: OnceCell<Rc<App>>,
    started: Instant,
    /// Pixels for one of the logical pixels that the compositor counts in.
    scale: Cell<f64>,
    refresh_rate: Cell<u32>,
    place: Cell<Place>,
    /// What it goes back to when it is not maximised any more.
    normal: Cell<(u32, u32)>,
    /// Of a small window.
    fixed: Cell<Option<(u32, u32)>>,
    /// The compositor has said how large it should be.
    configured: Cell<bool>,
    dirty: Cell<bool>,
    /// The last frame has not been shown yet.
    waiting: Cell<bool>,
    not_before: Cell<f64>,
    picture: RefCell<Image>,
    painting: Cell<bool>,
    closed: Cell<bool>,
    fit_wanted: Cell<bool>,
    /// The compact look has been switched on or off.
    rescale_wanted: Cell<bool>,
    // the mouse, a finger, the keyboard
    pointer: Cell<Point>,
    cursor: Cell<Option<CursorIcon>>,
    pressed: Cell<bool>,
    clicks: Cell<Clicks>,
    caption: Cell<Option<(u32, Point)>>,
    finger: Cell<Option<(Point, Point, bool)>>,
    has_keyboard: Cell<bool>,
    held: RefCell<Option<Pressed>>,
    /// A picker is open, and has to be dealt with first.
    elsewhere: Cell<bool>,
    wake: Cell<Option<f64>>,
    mailbox: Arc<Mailbox>,
    incoming: RefCell<Option<Incoming>>,
    incoming_files: OnceCell<Inbox<(u32, Vec<PathBuf>)>>,
    outgoing: RefCell<Option<Outgoing>>,
    looks: OnceCell<Inbox<platform::Look>>,
    /// What has been chosen in other windows.
    choices: OnceCell<Inbox<(ThemeChoice, bool)>>,
    news: OnceCell<Inbox<()>>,
    busy: RefCell<Option<(PathBuf, File)>>,
    /// With what others have started us, to come to the front.
    token: RefCell<Option<String>>,
    progress: Cell<Option<(TaskbarState, i32)>>,
    /// A job is at work.
    goes_on: Cell<bool>,
    /// What frames have cost lately, in seconds.
    usual_frame: Cell<f64>,
    files_arrived: Cell<u32>,
}

impl Window {
    /// Still hidden: give the app something to show first. None without a compositor.
    pub fn create(options: Options) -> Option<Rc<Self>> {
        let (gfx, text) = (Gfx::new(false).ok()?, Rc::new(TextEngine::new().ok()?));
        let wayland = Wayland::open("Furl")?;
        let mailbox = Arc::new(Mailbox::new()?);
        let window = Rc::new_cyclic(|me| Self {
            me: me.clone(),
            options,
            wayland: RefCell::new(wayland),
            gfx,
            text,
            app: OnceCell::new(),
            started: Instant::now(),
            scale: Cell::new(1.0),
            refresh_rate: Cell::new(60),
            place: Cell::default(),
            normal: Cell::new((DEFAULT.w as u32, DEFAULT.h as u32)),
            fixed: Cell::default(),
            configured: Cell::default(),
            dirty: Cell::new(true),
            waiting: Cell::default(),
            not_before: Cell::default(),
            picture: RefCell::default(),
            painting: Cell::default(),
            closed: Cell::default(),
            fit_wanted: Cell::default(),
            rescale_wanted: Cell::default(),
            pointer: Cell::default(),
            cursor: Cell::default(),
            pressed: Cell::default(),
            clicks: Cell::default(),
            caption: Cell::default(),
            finger: Cell::default(),
            has_keyboard: Cell::default(),
            held: RefCell::default(),
            elsewhere: Cell::default(),
            wake: Cell::default(),
            mailbox,
            incoming: RefCell::default(),
            incoming_files: OnceCell::new(),
            outgoing: RefCell::default(),
            looks: OnceCell::new(),
            choices: OnceCell::new(),
            news: OnceCell::new(),
            busy: RefCell::default(),
            token: RefCell::default(),
            progress: Cell::default(),
            goes_on: Cell::default(),
            usual_frame: Cell::default(),
            files_arrived: Cell::default(),
        });
        window.prepare();
        Some(window)
    }
    fn prepare(&self) {
        let o = &self.options;
        let host: Weak<dyn Host> = self.me.clone();
        // It should not appear in the wrong colours, nor wait for ever for the right ones.
        let (tell, look) = std::sync::mpsc::channel();
        platform::later(move || _ = tell.send(platform::Look::read()));
        let settings = Settings::load(o.settings.as_deref());
        desktop::renew(&platform::own_path());
        let app = App::new(&host, self.text.clone(), settings, o.settings.clone());
        _ = self.app.set(app.clone());
        self.use_look(look.recv_timeout(Duration::from_millis(700)).ok().flatten().unwrap_or_default());
        let looks = Inbox::new(self.told(|w, look| w.use_look(look)));
        let to = looks.sender(self);
        platform::Look::watch(move |look| to.send(look));
        _ = self.looks.set(looks);
        let choices = Inbox::new(self.told(|w, (theme, compact)| w.app().use_look(theme, compact)));
        let to = choices.sender(self);
        platform::hear_look(self.family(), move |look| to.send(look));
        _ = self.choices.set(choices);
        if let Some(make) = o.updates {
            let inbox = Inbox::new(self.told(|w, ()| w.app().updates_changed()));
            let news = inbox.sender(self);
            _ = self.news.set(inbox);
            app.set_updates(Some(make(Box::new(move || news.send(())))));
        }
        let files = Inbox::new(self.told(|w, (number, files)| w.files_known(number, files)));
        _ = self.incoming_files.set(files);
        app.ui.on_structure.set(when(&self.me, |w: &Self| {
            w.fit_wanted.set(w.fixed.get().is_some());
        }));
        // pickers of the desktop want to know whose they are
        self.wayland.borrow().export();
    }
    fn told<T: 'static>(&self, f: impl Fn(&Self, T) + 'static) -> impl Fn(T) + 'static {
        let me = self.me.clone();
        move |value| {
            if let Some(window) = me.upgrade() {
                f(&window, value);
            }
        }
    }
    fn use_look(&self, look: platform::Look) {
        enable_motion(look.motion);
        self.app().system_theme(look.dark, look.contrast);
        self.invalidate();
    }

    pub fn app(&self) -> &Rc<App> {
        self.app.get().expect("the app is there as long as the window")
    }
    /// Files from other instances.
    pub fn files_arrived(&self) -> u32 {
        self.files_arrived.get()
    }
    /// False if they need a window of their own.
    pub fn take_files(&self, files: Vec<PathBuf>) -> bool {
        let taken = !self.closed.get() && self.app().add_paths_late(files);
        if taken {
            self.files_arrived.set(self.files_arrived.get() + 1);
        }
        taken
    }

    // ---- the loop

    pub fn run(&self) {
        BELL.store(self.mailbox.bell.as_raw_fd(), Ordering::SeqCst);
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
            unsafe { libc::signal(signal, end_soon as extern "C" fn(libc::c_int) as libc::sighandler_t) };
        }
        self.run_until(&|| false);
    }
    /// Handles what is there. Waits for more only if that was nothing at all.
    fn turn(&self, wait: bool) {
        let mut idle = true;
        // Only what is there now: work posted by this work comes with the next turn.
        for work in self.mailbox.take() {
            idle = false;
            self.safely(work);
        }
        if ENDING.load(Ordering::SeqCst) && !self.closed.get() {
            return self.close_window();
        }
        let now = self.now();
        if self.wake.get().is_some_and(|at| at <= now) {
            idle = false;
            self.wake.set(None);
            self.safely(|| self.app().ui.on_wake());
        }
        let again = self.held.borrow_mut().as_mut().filter(|k| k.next <= now).map(|k| {
            k.next = (k.next + k.every).max(now);
            k.clone()
        });
        if let Some(k) = again {
            idle = false;
            self.safely(|| self.key(k.vk, k.text.as_deref(), true));
        }
        for _ in 0..200 {
            let event = {
                let events = &mut self.wayland.borrow_mut().state.events;
                // Only the last of several places of the mouse matters.
                while matches!(
                    (events.front(), events.get(1)),
                    (Some(Event::Pointer { .. }), Some(Event::Pointer { .. }))
                ) {
                    events.pop_front();
                }
                events.pop_front()
            };
            let Some(event) = event else { break };
            idle = false;
            self.safely(|| self.event(event));
            if self.closed.get() {
                return;
            }
        }
        if self.rescale_wanted.take() {
            self.safely(|| self.rescale());
        }
        if self.fit_wanted.take() {
            self.fit();
        }
        if self.dirty.get() && self.configured.get() && !self.waiting.get() && self.not_before.get() <= self.now() {
            idle = false;
            self.render();
        }
        let next = self.held.borrow().as_ref().map(|k| k.next);
        let patience = self.outgoing.borrow().as_ref().filter(|o| o.over).map(|o| o.patience);
        let draw = (self.dirty.get() && self.configured.get() && !self.waiting.get()).then(|| self.not_before.get());
        let first = [self.wake.get(), next, patience, draw].into_iter().flatten().fold(f64::INFINITY, f64::min);
        let most = if !wait || !idle {
            Some(Duration::ZERO)
        } else {
            first.is_finite().then(|| Duration::from_secs_f64((first - self.now()).clamp(0.0, 1e6)))
        };
        if !self.wayland.borrow_mut().wait(&self.mailbox.bell, most) {
            // The desktop is gone. Whatever still runs is told to stop by those who have called us.
            self.save_place();
            self.closed.set(true);
        }
    }
    /// Something went wrong in the middle of it: drop this event rather than the program.
    fn safely(&self, f: impl FnOnce()) {
        _ = catch_unwind(AssertUnwindSafe(f));
    }

    // ---- place on screen

    /// Pixels for one unit of the layout.
    fn layout_scale(&self) -> f32 {
        self.app().scale_on(self.scale.get() as f32)
    }
    /// Logical pixels for one unit of the layout: 1, or less in the compact look.
    fn unit(&self) -> f32 {
        self.layout_scale() / self.scale.get() as f32
    }
    /// Logical pixels for something in the layout.
    fn whole(&self, s: Size) -> (u32, u32) {
        // a bit less, or what is exact becomes one more
        let px = |v: f32| (v * self.unit() - 0.01).ceil().max(1.0) as u32;
        (px(s.w), px(s.h))
    }
    /// A width is there for words.
    fn roomy(&self, s: Size) -> Size {
        size(s.w * if self.text.room() > 1.0 { density::NARROWEST } else { 1.0 }, s.h)
    }
    /// The window stays as large as it is, unless the new look needs more. The small one fits itself around its contents.
    fn rescale(&self) {
        if self.fixed.get().is_some() {
            self.fit();
        } else {
            let (least, place) = (self.whole(self.roomy(LEAST)), self.place.get());
            self.wayland.borrow().window().set_min_size(Some(least));
            if place.floats() {
                let size = (place.size.0.max(least.0), place.size.1.max(least.1));
                self.normal.set(size);
                self.place.set(Place { size, ..place });
            }
        }
        self.take_size();
    }
    /// As large as it was last time.
    pub fn show(&self) {
        self.wait_for_contents();
        let app = self.app();
        let saved = app.settings.borrow().window;
        let wayland = self.wayland.borrow();
        let window = wayland.window();
        let size = if app.is_small() {
            let size = self.whole(app.small_size());
            self.fixed.set(Some(size));
            window.set_max_size(Some(size));
            window.set_min_size(Some(size));
            size
        } else {
            let least = self.whole(self.roomy(LEAST));
            window.set_min_size(Some(least));
            if saved.maximized {
                window.set_maximized();
            }
            if saved.w > 0 {
                (least.0.max(saved.w as u32), least.1.max(saved.h as u32))
            } else {
                self.whole(self.roomy(DEFAULT))
            }
        };
        self.normal.set(size);
        self.place.set(Place { size, active: true, ..Place::default() });
        *self.token.borrow_mut() = std::env::var("XDG_ACTIVATION_TOKEN").ok().filter(|t| !t.is_empty());
        // The compositor answers with a size, and then there is the first frame.
        smithay_client_toolkit::shell::WaylandSurface::commit(window);
        drop(wayland);
        self.take_size();
    }
    /// An archive that is being opened is nearly always there within moments. Then the first picture has it already, instead of nothing.
    fn wait_for_contents(&self) {
        let end = Instant::now() + CONTENTS_PATIENCE;
        while self.app().is_opening() && Instant::now() < end {
            self.mailbox.take().into_iter().for_each(|work| self.safely(work));
            if self.app().is_opening() {
                self.mailbox.wait(end.saturating_duration_since(Instant::now()));
            }
        }
    }
    /// Makes a small window as large as it has to be.
    fn fit(&self) {
        let size = self.whole(self.app().small_size());
        if self.fixed.get().is_none_or(|now| now == size) {
            return;
        }
        self.fixed.set(Some(size));
        let wayland = self.wayland.borrow();
        wayland.window().set_max_size(Some(size));
        wayland.window().set_min_size(Some(size));
        drop(wayland);
        self.place.set(Place { size, ..self.place.get() });
        self.take_size();
    }
    fn save_place(&self) {
        let (app, place) = (self.app(), self.place.get());
        if self.fixed.get().is_none() && self.configured.get() {
            let mut settings = app.settings.borrow_mut();
            let (w, h) = self.normal.get();
            (settings.window.w, settings.window.h) = (w as i32, h as i32);
            settings.window.maximized = place.maximized;
        }
        app.flush_settings();
    }
    /// Of the whole picture, of the window in it, and how far that is from the edges. All in real pixels.
    fn pixels(&self) -> ((u32, u32), (u32, u32), u32) {
        let (place, scale) = (self.place.get(), self.scale.get());
        let px = |v: u32| (f64::from(v) * scale).round() as u32;
        let (margin, m) = (px(place.margin()), 2 * place.margin());
        let all = (px(place.size.0 + m).max(1), px(place.size.1 + m).max(1));
        (all, (all.0.saturating_sub(2 * margin).max(1), all.1.saturating_sub(2 * margin).max(1)), margin)
    }
    fn take_size(&self) {
        let (_, (w, h), _) = self.pixels();
        let scale = self.layout_scale();
        self.app().ui.resize(size(w as f32 / scale, h as f32 / scale), scale);
        self.invalidate();
    }
    fn configure(&self, (w, h): (Option<u32>, Option<u32>), maximized: bool, tiled: bool, active: bool) {
        let (before, app) = (self.place.get(), self.app());
        let least =
            |v: Option<u32>, least: f32| v.map(|v| if self.fixed.get().is_some() { v } else { v.max(least as u32) });
        let own = self.fixed.get().unwrap_or(self.normal.get());
        let size = match (self.fixed.get(), least(w, LEAST.w.min(w.map_or(0.0, |v| v as f32))), least(h, 0.0)) {
            (Some(size), ..) => size,
            (None, w, h) => (w.unwrap_or(own.0), h.unwrap_or(own.1)),
        };
        let place = Place { size, maximized, tiled, active };
        if place.floats() && self.fixed.get().is_none() {
            self.normal.set(size);
        }
        self.place.set(place);
        app.title_bar().set_maximized(maximized);
        if !self.configured.replace(true) || place != before {
            self.take_size();
        }
    }

    // ---- frames

    fn render(&self) {
        if self.painting.get() {
            return;
        }
        /// Also after a mistake somewhere in a widget: or nothing would ever be drawn again.
        struct Painted<'a>(&'a Cell<bool>);
        impl Drop for Painted<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        self.dirty.set(false);
        self.painting.set(true);
        let painted = Painted(&self.painting);
        self.safely(|| self.draw());
        drop(painted);
    }
    fn draw(&self) {
        let (app, scale, place) = (self.app(), self.scale.get(), self.place.get());
        let ((wide, high), (w, h), margin) = self.pixels();
        let (started, theme) = (self.now(), app.theme());
        let mut picture = self.picture.take();
        if (picture.width, picture.height) != (w, h) {
            picture = Image { width: w, height: h, pixels: vec![0; w as usize * h as usize] };
        }
        let mut wanted = false;
        let drawn = self.gfx.draw_on(picture, || {
            if let Ok(canvas) = Canvas::new(&self.gfx, &self.text, &theme, self.layout_scale(), started) {
                canvas.clear(canvas[Tok::Bg]);
                app.ui.paint(&canvas);
                wanted = canvas.frame_wanted();
            }
        });
        let Ok(picture) = drawn else { return };
        let corner = if place.floats() { CORNER } else { 0 };
        let shown = Shown {
            pixels: (wide, high),
            logical: (place.size.0 + 2 * place.margin(), place.size.1 + 2 * place.margin()),
            inner: place.margin(),
            corner,
            band: if self.fixed.get().is_some() { 0 } else { OUTER_BAND },
            scale,
        };
        let edge = if theme.dark { Color::hex(0x4A5058) } else { Color::hex(0xB4B0A8) };
        let frame = Frame {
            wide: wide as usize,
            high: high as usize,
            margin: margin as usize,
            corner: f64::from(corner) * scale,
            scale,
            strength: if place.active { 0.42 } else { 0.24 },
            edge,
        };
        let shown = self.wayland.borrow_mut().show(&shown, |to| frame.fill(&picture, to.as_chunks_mut::<4>().0));
        self.picture.replace(picture);
        self.waiting.set(shown);
        let usual = self.usual_frame.get();
        self.usual_frame.set(usual + (self.now() - started - usual) * 0.1);
        // While a job runs the cores are wanted elsewhere. If frames would take more than a tenth of one, half the rate of a fast monitor is
        // smooth enough.
        let fast = f64::from(self.refresh_rate.get());
        let spares = app.working() && fast >= 110.0 && self.usual_frame.get() * fast > 0.1;
        self.not_before.set(if spares { started + 1.5 / fast } else { 0.0 });
        if wanted {
            self.invalidate();
        }
        if let Some(token) = self.token.take() {
            self.wayland.borrow().come_forward(token);
        }
    }

    // ---- what happens

    /// In units of the layout, from the corner of the window itself.
    fn inside(&self, at: (f64, f64)) -> Point {
        let margin = f64::from(self.place.get().margin());
        let unit = self.unit();
        point((at.0 - margin) as f32 / unit, (at.1 - margin) as f32 / unit)
    }
    fn mods(&self) -> Mods {
        let mods = self.wayland.borrow().state.mods;
        Mods { ctrl: mods.ctrl, shift: mods.shift, alt: mods.alt }
    }
    fn event(&self, event: Event) {
        let app = self.app();
        let ui = &app.ui;
        match event {
            Event::Configure { size, maximized, tiled, active } => self.configure(size, maximized, tiled, active),
            Event::CloseWanted => {
                if app.may_close() {
                    self.close_window();
                }
            }
            Event::Frame => self.waiting.set(false),
            Event::Scale(scale) => {
                if scale > 0.0 && scale != self.scale.replace(scale) {
                    self.take_size();
                }
            }
            Event::OtherScreen => self.refresh_rate.set(self.wayland.borrow().refresh_rate()),
            Event::Keyboard(on) => {
                self.has_keyboard.set(on);
                self.held.take();
                ui.window_active(on);
            }
            Event::DragIn { at } => self.drag_in(self.inside(at)),
            Event::DragMoved { at } => {
                let at = self.inside(at);
                let known = self.incoming.borrow_mut().as_mut().is_some_and(|i| {
                    i.at = at;
                    i.files.is_some()
                });
                if known {
                    app.drag_move(at);
                }
            }
            Event::DragLeft => {
                if self.incoming.borrow_mut().take_if(|i| !i.dropped).is_some() {
                    app.drag_leave();
                }
            }
            Event::Dropped => {
                let known = self.incoming.borrow_mut().as_mut().map(|i| {
                    i.dropped = true;
                    i.files.is_some()
                });
                match known {
                    Some(true) => self.take_drop(),
                    Some(false) => {} // the list is still on its way
                    None => self.wayland.borrow_mut().end_drop(false),
                }
            }
            Event::Wanted { what, to } => self.wanted(&what, to),
            Event::DragOutDropped => {
                if let Some(out) = &mut *self.outgoing.borrow_mut() {
                    out.dropped = true;
                }
            }
            Event::DragOutOver => {
                if let Some(out) = &mut *self.outgoing.borrow_mut() {
                    out.over = true;
                    out.patience = self.now() + 2.0;
                }
            }
            // Everything else is input, for which there is somebody else as long as a picker is open.
            _ if self.elsewhere.get() => {}
            Event::Pointer { at } => self.moved(self.inside(at)),
            Event::PointerGone => {
                self.cursor.set(None);
                self.pressed.set(false);
                self.caption.set(None);
                ui.mouse_leave();
            }
            Event::Press { button, time, serial } => self.press(button, time, serial),
            Event::Release { button } => {
                self.caption.set(None);
                let e = MouseEvent { at: self.pointer.get(), mods: self.mods(), ..Default::default() };
                match button {
                    Button::Left => {
                        self.pressed.set(false);
                        ui.mouse_up(&e);
                    }
                    Button::Right => ui.mouse_up(&MouseEvent { right: true, ..e }),
                    Button::Forward => app.go_forward(),
                    Button::Back => {
                        if !ui.modal()
                            && let Some(view) = app.view()
                            && !view.shortcut(&KeyEvent::with(key::LEFT, Mods::ALT))
                        {
                            app.go_back();
                        }
                    }
                }
                self.choose_cursor();
            }
            Event::Wheel { notches, exact } => {
                // three lines, as nearly everywhere
                let dy = exact.map_or(notches as f32 * 96.0, |dy| dy as f32 / self.unit());
                ui.wheel(&WheelEvent { at: self.pointer.get(), dy, precise: exact.is_some() });
            }
            Event::Finger { at, step, serial } => self.touched(self.inside(at), step, serial),
            Event::Key { code, symbol, text, repeat } => {
                let vk = vk_of(symbol, code);
                let every = match self.wayland.borrow().state.repeat {
                    RepeatInfo::Repeat { rate, delay } => {
                        Some((f64::from(delay) / 1000.0, 1.0 / f64::from(rate.get())))
                    }
                    RepeatInfo::Disable => None,
                };
                let repeats = every.filter(|_| vk != 0 || text.is_some());
                *self.held.borrow_mut() = repeats.map(|(delay, every)| Pressed {
                    code,
                    vk,
                    text: text.clone(),
                    next: self.now() + delay,
                    every,
                });
                self.key(vk, text.as_deref(), repeat);
            }
            Event::KeyUp { code } => _ = self.held.borrow_mut().take_if(|k| k.code == code),
        }
    }
    fn key(&self, vk: u16, text: Option<&str>, repeat: bool) {
        let (ui, mods) = (&self.app().ui, self.mods());
        let typing = ui.focused().is_some_and(|w| w.role() == Role::Edit);
        let used = vk != 0 && ui.key_down(&KeyEvent { vk, mods, repeat });
        // If the key did something already, the character it also produces must not end up in a text field that has just received
        // the focus.
        if (used && !typing) || mods.ctrl || mods.alt || self.wayland.borrow().state.mods.logo {
            return;
        }
        text.unwrap_or("").chars().filter(|c| !c.is_control()).for_each(|c| ui.character(c));
    }

    // ---- the frame: our own title bar, everything else is up to the compositor

    fn edge_at(&self, p: Point) -> Option<ResizeEdge> {
        let place = self.place.get();
        if self.fixed.get().is_some() || place.maximized {
            return None;
        }
        let unit = self.unit();
        let (w, h) = (place.size.0 as f32 / unit, place.size.1 as f32 / unit);
        let side = if place.floats() { 0.0 } else { RESIZE_BAND };
        let (mut left, mut right) = (p.x < side, p.x >= w - side);
        let (mut top, mut bottom) = (p.y < RESIZE_BAND, p.y >= h - side);
        if !(left || right || top || bottom) {
            return None;
        }
        // corners are larger than that
        const NEAR: f32 = 12.0;
        if top || bottom {
            (left, right) = (p.x < NEAR, p.x > w - NEAR);
        }
        if left || right {
            (top, bottom) = (p.y < NEAR, p.y > h - NEAR);
        }
        Some(match (left, right, top, bottom) {
            (true, _, true, _) => ResizeEdge::TopLeft,
            (_, true, true, _) => ResizeEdge::TopRight,
            (true, _, _, true) => ResizeEdge::BottomLeft,
            (_, true, _, true) => ResizeEdge::BottomRight,
            (true, ..) => ResizeEdge::Left,
            (_, true, ..) => ResizeEdge::Right,
            (_, _, true, _) => ResizeEdge::Top,
            _ => ResizeEdge::Bottom,
        })
    }
    fn part_at(&self, p: Point) -> CaptionPart {
        self.app().title_bar().part_at(p)
    }
    fn moved(&self, p: Point) {
        self.pointer.set(p);
        if let Some((serial, from)) = self.caption.get() {
            if (p.x - from.x).hypot(p.y - from.y) > 4.0 {
                self.caption.set(None);
                self.wayland.borrow().drag_window(serial);
            }
            return;
        }
        let ui = &self.app().ui;
        if !self.pressed.get() && self.edge_at(p).is_some() {
            ui.mouse_leave();
        } else {
            ui.mouse_move(&MouseEvent { at: p, mods: self.mods(), ..Default::default() });
        }
        self.choose_cursor();
    }
    fn press(&self, button: Button, time: u32, serial: u32) {
        let (ui, p) = (&self.app().ui, self.pointer.get());
        let e = MouseEvent { at: p, mods: self.mods(), ..Default::default() };
        let part = self.part_at(p);
        let on_caption = matches!(part, CaptionPart::Caption | CaptionPart::Icon);
        let menu = || {
            ui.close_menus();
            let unit = self.unit();
            let at = ((p.x * unit) as i32, (p.y * unit) as i32);
            self.wayland.borrow().window_menu(serial, at);
        };
        match button {
            Button::Left => {
                if let Some(edge) = self.edge_at(p) {
                    return self.wayland.borrow().drag_edge(serial, edge);
                }
                let before = self.clicks.get();
                let near = (p.x - before.at.x).abs() <= 4.0 && (p.y - before.at.y).abs() <= 4.0;
                let again = near && time.wrapping_sub(before.time) <= DOUBLE_CLICK;
                let count = if again { before.count + 1 } else { 1 };
                self.clicks.set(Clicks { count, time, at: p });
                if part == CaptionPart::Icon {
                    menu();
                } else if on_caption {
                    ui.close_menus();
                    if count % 2 == 0 {
                        self.window_command(Command::MaximizeOrRestore);
                    } else {
                        self.caption.set(Some((serial, p)));
                    }
                } else {
                    self.pressed.set(true);
                    ui.mouse_down(&MouseEvent { clicks: count, ..e });
                }
            }
            Button::Right if on_caption => menu(),
            Button::Right => ui.mouse_down(&MouseEvent { right: true, ..e }),
            Button::Back | Button::Forward => {}
        }
        self.choose_cursor();
    }
    /// A finger scrolls, and clicks if it does not move.
    fn touched(&self, p: Point, step: Touch, serial: u32) {
        const STILL: f32 = 8.0;
        let ui = &self.app().ui;
        match (step, self.finger.get()) {
            (Touch::Down, _) => {
                self.finger.set(Some((p, p, false)));
                self.caption.set((self.part_at(p) == CaptionPart::Caption).then_some((serial, p)));
            }
            (Touch::Moved, Some((start, last, scrolls))) => {
                let scrolls = scrolls || (p.x - start.x).hypot(p.y - start.y) > STILL;
                if let Some((serial, _)) = self.caption.get().filter(|_| scrolls) {
                    self.caption.set(None);
                    self.finger.set(None);
                    return self.wayland.borrow().drag_window(serial);
                }
                if scrolls {
                    ui.wheel(&WheelEvent { at: start, dy: last.y - p.y, precise: true });
                }
                self.finger.set(Some((start, if scrolls { p } else { last }, scrolls)));
            }
            (Touch::Up, Some((start, _, false))) => {
                self.finger.set(None);
                self.caption.set(None);
                let e = MouseEvent { at: start, mods: self.mods(), ..Default::default() };
                ui.mouse_move(&e);
                ui.mouse_down(&e);
                ui.mouse_up(&e);
                ui.mouse_leave();
            }
            _ => {
                self.finger.set(None);
                self.caption.set(None);
            }
        }
    }
    fn choose_cursor(&self) {
        let edge = if self.pressed.get() { None } else { self.edge_at(self.pointer.get()) };
        let icon = match (edge, self.app().ui.cursor()) {
            (Some(ResizeEdge::Left | ResizeEdge::Right), _) => CursorIcon::EwResize,
            (Some(ResizeEdge::Top | ResizeEdge::Bottom), _) => CursorIcon::NsResize,
            (Some(ResizeEdge::TopLeft | ResizeEdge::BottomRight), _) => CursorIcon::NwseResize,
            (Some(_), _) => CursorIcon::NeswResize,
            (_, Cursor::Hand) => CursorIcon::Pointer,
            (_, Cursor::Text) => CursorIcon::Text,
            (_, Cursor::SizeWe) => CursorIcon::EwResize,
            (_, Cursor::Arrow) => CursorIcon::Default,
        };
        if self.cursor.replace(Some(icon)) != Some(icon) {
            self.wayland.borrow().cursor(icon);
        }
    }

    // ---- drag and drop

    fn drag_in(&self, at: Point) {
        thread_local!(static NUMBER: Cell<u32> = const { Cell::new(0) });
        if self.outgoing.borrow().is_some() || self.elsewhere.get() {
            return self.wayland.borrow().take_drag(false);
        }
        let Some(pipe) = self.wayland.borrow().dragged_files() else {
            return self.wayland.borrow().take_drag(false);
        };
        NUMBER.set(NUMBER.get() + 1);
        let number = NUMBER.get();
        *self.incoming.borrow_mut() = Some(Incoming { number, at, ..Incoming::default() });
        let Some(to) = self.incoming_files.get().map(|inbox| inbox.sender(self)) else { return };
        platform::later(move || {
            let list = read_all(pipe, Duration::from_secs(5)).unwrap_or_default();
            to.send((number, wayland::files_of(&list)));
        });
    }
    fn files_known(&self, number: u32, files: Vec<PathBuf>) {
        let app = self.app();
        let Some((at, dropped)) =
            self.incoming.borrow().as_ref().filter(|i| i.number == number).map(|i| (i.at, i.dropped))
        else {
            return;
        };
        let taken = !files.is_empty() && app.drag_over(files.clone());
        self.wayland.borrow().take_drag(taken);
        if !taken {
            self.incoming.take();
            if dropped {
                self.wayland.borrow_mut().end_drop(false);
            }
            return;
        }
        if let Some(i) = &mut *self.incoming.borrow_mut() {
            i.files = Some(files);
        }
        app.drag_move(at);
        if dropped {
            self.take_drop();
        }
    }
    fn take_drop(&self) {
        let files = self.incoming.take().and_then(|i| i.files).unwrap_or_default();
        self.wayland.borrow_mut().end_drop(true);
        // The source waits until it is told; do the work after that.
        let (app, me) = (self.app(), Rc::downgrade(self.app()));
        app.ui.after(0.0, app.drop_timer(), move || {
            if let Some(app) = me.upgrade() {
                app.drop_files(files);
            }
        });
    }
    /// Another program asks for what has been dragged to it.
    fn wanted(&self, what: &str, to: OwnedFd) {
        let (dropped, dolphin) = match &*self.outgoing.borrow() {
            Some(out) => (out.dropped, out.dolphin.clone()),
            None => return,
        };
        match what {
            platform::for_dolphin::SERVICE => give(to, dolphin.map_or(Vec::new(), |d| d.0.into())),
            platform::for_dolphin::PATH => give(to, dolphin.map_or(Vec::new(), |d| d.1.into())),
            // Some look at the list while the mouse is still on its way. There are no files before it is certain that anybody wants them.
            _ if !dropped => {}
            _ => {
                let files = self.make_files();
                let list: String = files.iter().map(|f| uri_of(f) + "\r\n").collect();
                give(to, list.into());
            }
        }
    }
    /// Extracts what is dragged, once.
    fn make_files(&self) -> Vec<PathBuf> {
        let drag = match &mut *self.outgoing.borrow_mut() {
            Some(Outgoing { files: Some(files), .. }) => return files.clone(),
            Some(out) => out.drag.take(),
            None => None,
        };
        let files = drag.map_or(Vec::new(), |drag| {
            let folder = (drag.extract)();
            let there = |folder: PathBuf| drag.names.iter().map(|n| folder.join(n)).collect::<Vec<_>>();
            let mut files = folder.map_or(Vec::new(), there);
            files.retain(|f| f.symlink_metadata().is_ok());
            files
        });
        if let Some(out) = &mut *self.outgoing.borrow_mut() {
            out.files = Some(files.clone());
        }
        files
    }
    fn bring_to(&self, folder: PathBuf) {
        let files = self.make_files();
        let failed = self.ask(move |_| files.iter().filter(|f| platform::move_into(f, &folder).is_err()).count());
        if failed != 0 {
            let text = crate::base::format::plural(failed as u64, "item", "items");
            self.app().ui.toast(t!("{} could not be put there", text), crate::gfx::icons::Icon::Warning);
        }
        if let Some(out) = &mut *self.outgoing.borrow_mut() {
            out.patience = 0.0;
        }
    }

    /// Something that takes time and has nothing to do with the window, which goes on being painted.
    fn ask<T: Default + Send + 'static>(&self, f: impl FnOnce(Option<&str>) -> T + Send + 'static) -> T {
        let answer = Arc::new(Mutex::new(None));
        let (to, post) = (answer.clone(), self.post());
        let parent = self.wayland.borrow().state.exported.clone();
        std::thread::spawn(move || {
            let value = f(parent.as_deref());
            *to.lock().unwrap_or_else(|e| e.into_inner()) = Some(value);
            post(Box::new(|| {}));
        });
        let before = self.elsewhere.replace(true);
        self.held.take();
        self.run_until(&|| Arc::strong_count(&answer) == 1 || answer.lock().is_ok_and(|a| a.is_some()));
        self.elsewhere.set(before);
        // the button that has opened it was never seen going up
        self.app().ui.mouse_capture_lost();
        self.pressed.set(false);
        let answer = answer.lock().unwrap_or_else(|e| e.into_inner()).take();
        answer.unwrap_or_default()
    }
}

/// What is around the picture of the window.
struct Frame {
    wide: usize,
    high: usize,
    margin: usize,
    corner: f64,
    scale: f64,
    strength: f32,
    edge: Color,
}
impl Frame {
    fn fill(&self, picture: &Image, to: &mut [[u8; 4]]) {
        let (w, h, m) = (picture.width as usize, picture.height as usize, self.margin);
        let copy = |to: &mut [[u8; 4]], from: &[u32]| to.iter_mut().zip(from).for_each(|(to, p)| *to = p.to_ne_bytes());
        if m == 0 {
            return copy(to, &picture.pixels);
        }
        let (across, down) = (self.shade(self.wide, w, 0.0), self.shade(self.high, h, 5.0));
        let shadow = |x: usize, y: usize| ((across[x] * down[y] * self.strength * 255.0 + 0.5) as u32) << 24;
        for (y, row) in to.chunks_exact_mut(self.wide).take(self.high).enumerate() {
            let inside = (m..m + h).contains(&y);
            let (left, right) = if inside { (m, m + w) } else { (self.wide, self.wide) };
            for x in (0..left).chain(right..self.wide) {
                row[x] = shadow(x, y).to_ne_bytes();
            }
            if inside {
                copy(&mut row[m..m + w], &picture.pixels[(y - m) * w..(y - m + 1) * w]);
            }
        }
        // A line around it, and round corners: only there is something to be mixed.
        let line = self.scale.round().max(1.0);
        let near = (self.corner + 1.0).ceil().max(line) as usize;
        let edge = [self.edge.b, self.edge.g, self.edge.r].map(|v| v * 255.0);
        let mut mix = |x: usize, y: usize| {
            let far = |at: usize, size: usize| (at as f64 + 0.5).min(size as f64 - at as f64 - 0.5);
            let (dx, dy) = (far(x, w), far(y, h));
            // how far this is inside of the edge
            let depth = if dx < self.corner && dy < self.corner {
                self.corner - (self.corner - dx).hypot(self.corner - dy)
            } else {
                dx.min(dy)
            };
            let there = (depth + 0.5).clamp(0.0, 1.0) as f32;
            let own = (depth - line + 0.5).clamp(0.0, 1.0) as f32;
            let place = &mut to[(y + m) * self.wide + x + m];
            let (pixel, below) = (picture.pixels[y * w + x].to_ne_bytes(), shadow(x + m, y + m) >> 24);
            for i in 0..3 {
                place[i] = (f32::from(pixel[i]) * own + edge[i] * (there - own) + 0.5) as u8;
            }
            place[3] = (255.0 * there + below as f32 * (1.0 - there) + 0.5) as u8;
        };
        let near = near.min(w / 2).min(h / 2);
        let thin = (line as usize).min(near);
        for y in 0..h {
            let reach = if y < near || y >= h - near { near } else { thin };
            (0..reach).chain(w - reach..w).for_each(|x| mix(x, y));
        }
        for y in (0..thin).chain(h - thin..h) {
            (near..w - near).for_each(|x| mix(x, y));
        }
    }
    /// How dark the shadow is along one side: a bell curve over an edge, twice.
    fn shade(&self, all: usize, size: usize, lower: f64) -> Vec<f32> {
        let soft = 9.0 * self.scale;
        let from = self.margin as f64 + lower * self.scale;
        // nearly the integral of a bell curve
        let step = |x: f64| 1.0 / (1.0 + (-1.7 * x / soft).exp());
        // nothing is left at the edge of the surface, or there would be a line
        let edge = |i: f64| (i.min(all as f64 - i) / (6.0 * self.scale)).clamp(0.0, 1.0);
        let at = |i: usize| i as f64 + 0.5;
        (0..all).map(|i| ((step(at(i) - from) - step(at(i) - from - size as f64)) * edge(at(i))) as f32).collect()
    }
}

/// The number that Windows has for a key.
fn vk_of(symbol: Keysym, code: u32) -> u16 {
    let symbol = symbol.raw();
    match symbol {
        0xFF08 => key::BACK,
        0xFF09 | 0xFE20 => key::TAB,
        0xFF0D | 0xFF8D => key::ENTER,
        0xFF1B => key::ESCAPE,
        0x20 => key::SPACE,
        0xFF50 | 0xFF95 => key::HOME,
        0xFF51 | 0xFF96 => key::LEFT,
        0xFF52 | 0xFF97 => key::UP,
        0xFF53 | 0xFF98 => key::RIGHT,
        0xFF54 | 0xFF99 => key::DOWN,
        0xFF55 | 0xFF9A => key::PAGE_UP,
        0xFF56 | 0xFF9B => key::PAGE_DOWN,
        0xFF57 | 0xFF9C => key::END,
        0xFFFF | 0xFF9F => key::DELETE,
        0xFF67 => key::MENU,
        0xFFBE..=0xFFC9 => (symbol - 0xFFBE) as u16 + 0x70,
        0x2C => key::COMMA,
        0x30..=0x39 | 0x41..=0x5A => symbol as u16,
        0x61..=0x7A => symbol as u16 - 0x20,
        0xFFB0..=0xFFB9 => (symbol - 0xFFB0) as u16 + 0x30,
        // With other alphabets shortcuts are where they are on an American keyboard.
        0x100..0xFE00 | 0x0100_0001.. => {
            let row = |from: u32, letters: &[u8]| letters.get(code.checked_sub(from)? as usize).copied();
            let letter = row(16, b"QWERTYUIOP").or(row(30, b"ASDFGHJKL")).or(row(44, b"ZXCVBNM"));
            letter.map_or(0, u16::from)
        }
        _ => 0,
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        BELL.store(-1, Ordering::SeqCst);
        self.set_busy(false);
    }
}

impl Window {
    /// Windows with the same settings look the same. Copies with a file of their own keep to themselves.
    fn family(&self) -> String {
        let own = || format!("process {}", std::process::id());
        self.options.settings.as_ref().map_or_else(own, |file| file.to_string_lossy().into_owned())
    }
}

fn busy_folder() -> Option<PathBuf> {
    Some(crate::start::runtime_folder()?.join("busy"))
}

impl Host for Window {
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }
    fn invalidate(&self) {
        self.dirty.set(true);
    }
    fn wake_at(&self, at: f64) {
        self.wake.set(Some(at).filter(|at| at.is_finite()));
    }
    fn post(&self) -> Post {
        let mailbox = self.mailbox.clone();
        Arc::new(move |work| mailbox.post(work))
    }

    fn clipboard(&self) -> String {
        // borrowed no longer than that: the other program may be this one
        let held = self.wayland.borrow().clipboard();
        match held {
            Clipboard::Empty => String::new(),
            Clipboard::Own(text) => text.to_string(),
            Clipboard::Others(pipe) => {
                let text = read_all(pipe, Duration::from_secs(2)).unwrap_or_default();
                String::from_utf8_lossy(&text).into_owned()
            }
        }
    }
    fn set_clipboard(&self, text: &str) {
        self.wayland.borrow_mut().set_clipboard(text);
    }

    fn set_title(&self, title: &str) {
        self.wayland.borrow().window().set_title(title);
    }
    fn theme_changed(&self, _dark: bool) {
        self.invalidate();
    }
    fn scale_changed(&self) {
        // Not at once: somebody is in the middle of a click, and the size of the window may change.
        self.rescale_wanted.set(true);
    }
    fn tell_look(&self, theme: ThemeChoice, compact: bool) {
        platform::tell_look(self.family(), theme, compact);
    }
    fn load(&self) -> Load {
        platform::load()
    }
    fn run_in_background(&self, on: bool) {
        platform::run_in_background(on);
    }
    fn window_command(&self, command: Command) {
        match command {
            Command::Close => self.wayland.borrow_mut().state.events.push_back(Event::CloseWanted),
            Command::Minimize => self.wayland.borrow().window().set_minimized(),
            Command::MaximizeOrRestore if self.fixed.get().is_some() => {}
            Command::MaximizeOrRestore if self.place.get().maximized => {
                self.wayland.borrow().window().unset_maximized()
            }
            Command::MaximizeOrRestore => self.wayland.borrow().window().set_maximized(),
        }
    }
    fn close_window(&self) {
        if !self.closed.get() {
            self.taskbar(TaskbarState::None, 0.0);
            self.save_place();
            self.closed.set(true);
        }
    }
    fn attention(&self) {
        if !self.in_foreground() {
            self.wayland.borrow().ask_for_attention();
        }
    }
    fn in_foreground(&self) -> bool {
        self.has_keyboard.get() || self.elsewhere.get()
    }
    fn taskbar(&self, state: TaskbarState, value: f64) {
        // not while it is paused or waits for an answer
        let goes_on = matches!(state, TaskbarState::Busy | TaskbarState::Normal);
        if self.goes_on.replace(goes_on) != goes_on {
            platform::stay_awake(goes_on);
        }
        let news = Some((state, (value * 200.0) as i32));
        let before = self.progress.replace(news);
        if before != news && (before.is_some() || state != TaskbarState::None) {
            platform::progress(state, value);
        }
    }

    fn pick_files(&self) -> Vec<PathBuf> {
        self.ask(|parent| platform::Picker::files().run(parent))
    }
    fn pick_folders(&self) -> Vec<PathBuf> {
        self.ask(|parent| platform::Picker::folders().run(parent))
    }
    fn pick_file(&self, title: &str, start: &Path) -> Option<PathBuf> {
        let picker = platform::Picker::file(title, start);
        self.ask(move |parent| picker.run(parent)).pop()
    }
    fn pick_folder(&self, title: &str, start: &Path) -> Option<PathBuf> {
        let picker = platform::Picker::folder(title, start);
        self.ask(move |parent| picker.run(parent)).pop()
    }
    fn pick_archive(&self) -> Option<PathBuf> {
        self.ask(|parent| platform::Picker::archive().run(parent)).pop()
    }

    fn make_folder(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)
    }
    fn reveal(&self, path: &Path) {
        let path = path.to_path_buf();
        platform::later(move || platform::reveal(&path));
    }
    fn open_file(&self, path: &Path) -> bool {
        let path = path.to_path_buf();
        path.exists() && self.ask(move |_| platform::open(path.as_os_str()))
    }
    fn open_page(&self, page: &str) {
        let page = page.to_string();
        if page.starts_with("https://") {
            platform::later(move || _ = platform::open(page.as_ref()));
        }
    }
    /// A file that is locked, which it is not any more when the program is gone, whatever ends it.
    fn set_busy(&self, on: bool) {
        if !on {
            if let Some((path, _)) = self.busy.take() {
                _ = std::fs::remove_file(path);
            }
        } else if self.busy.borrow().is_none()
            && let Some(folder) = busy_folder()
        {
            _ = std::fs::create_dir_all(&folder);
            let path = folder.join(std::process::id().to_string());
            let file = File::create(&path).ok().filter(|file| file.try_lock().is_ok());
            *self.busy.borrow_mut() = file.map(|file| (path, file));
        }
    }
    fn others_busy(&self) -> bool {
        let own = self.busy.borrow().as_ref().map(|b| b.0.clone());
        let all = busy_folder().and_then(|folder| folder.read_dir().ok()).into_iter().flatten().flatten();
        let mut all = all.map(|entry| entry.path()).filter(|path| Some(path) != own.as_ref());
        all.any(|path| File::open(path).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))))
    }
    fn drag_out(&self, drag: DragOut) {
        // A small label under the pointer: what is being dragged.
        let text = match &drag.names[..] {
            [name] => name.rsplit('/').next().unwrap_or(name).to_string(),
            names => t!("{} items", names.len()),
        };
        let wide = self.text.measure(&text, Type::RowStrong).w.min(260.0) + DRAG_LABEL_ROOM;
        // Pictures under the mouse only know whole scales.
        let whole = self.scale.get().ceil() as f32;
        let scale = self.app().scale_on(whole);
        let px = |v: f32| ((v * scale).ceil() as u32).next_multiple_of(whole as u32);
        let theme = self.app().theme();
        let picture = render_offscreen(&self.gfx, px(wide), px(DRAG_LABEL_HEIGHT), 96.0 * scale, || {
            if let Ok(c) = Canvas::new(&self.gfx, &self.text, &theme, scale, self.now()) {
                c.clear(Color::default());
                draw_drag_label(&c, rect(0.0, 0.0, wide, DRAG_LABEL_HEIGHT), &text);
            }
        });
        let folders = Inbox::new(self.told(|w, folder| w.bring_to(folder)));
        let to = folders.sender(self);
        let dolphin = platform::for_dolphin::offer(move |folder| to.send(folder));
        let mut kinds = vec!["text/uri-list".to_string()];
        if dolphin.is_some() {
            kinds.extend([platform::for_dolphin::SERVICE.into(), platform::for_dolphin::PATH.into()]);
        }
        *self.outgoing.borrow_mut() = Some(Outgoing { drag: Some(drag), dolphin, ..Outgoing::default() });
        let picture = picture.ok();
        let shown = picture.as_ref().map(|image| (image, f64::from(whole), (14, 18)));
        if self.wayland.borrow_mut().drag_out(kinds, shown) {
            self.run_until(&|| {
                self.outgoing.borrow().as_ref().is_none_or(|out| {
                    let brought = out.files.is_some() || !out.dropped || out.dolphin.is_none();
                    out.over && (brought || self.now() >= out.patience)
                })
            });
        }
        self.outgoing.take();
        platform::for_dolphin::take_back();
        self.pressed.set(false);
        self.app().ui.mouse_capture_lost();
    }
    fn run_until(&self, done: &dyn Fn() -> bool) {
        while !self.closed.get() && !done() {
            self.turn(true);
        }
    }

    /// The menu entries of Furl take all files at once, and KDE keeps to that. With others only several files say so by themselves.
    fn selection(&self) -> AskExplorer {
        let given = std::env::args_os().skip_while(|a| a != "--create-here").skip(1).map(PathBuf::from);
        let all: Vec<PathBuf> = given.map(|p| std::path::absolute(&p).unwrap_or(p)).collect();
        let is_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|name| name.split(':').any(|part| part == "KDE"));
        let known = all.len() > 1 || is_kde;
        Box::new(move || known.then_some(Selection(all)))
    }
    fn explorer(&self) -> ExplorerWish {
        desktop::state()
    }
    fn set_explorer(&self, wish: ExplorerWish) -> bool {
        self.ask(move |_| desktop::apply(wish, &platform::own_path()))
    }
}
