//! The app without a window: same views, same drawing code, its own clock. Screenshots are taken here.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::pretend_updates::PretendUpdates;
use super::say;
use crate::base::geom::*;
use crate::base::paths::native;
use crate::base::words::Language;
use crate::core::app::App;
use crate::core::settings::{Settings, ThemeChoice};
use crate::core::worker::Inbox;
use crate::gfx::canvas::Canvas;
use crate::gfx::device::{Gfx, Image, draw_offscreen, render_offscreen};
use crate::gfx::text::TextEngine;
use crate::gfx::theme::{Color, SystemColors, Tok, high_contrast};
use crate::shell::explorer::{self, ExplorerWish, RegistryStore};
use crate::shell::selection::Selection;
use crate::ui::host::{AskExplorer, DragOut, Host, Load, Post, TaskbarState};
use crate::ui::widget::*;

type Work = Box<dyn FnOnce() + Send>;
pub struct StageHost {
    pub time: Cell<f64>,
    pub wake: Cell<f64>,
    pub dirty: Cell<bool>,
    pub closed: Cell<bool>,
    /// This window, and the ones that are not there.
    pub busy: Cell<bool>,
    pub others: Cell<bool>,
    pub in_background: Cell<bool>,
    pub asked_for_folder: Cell<u32>,
    pub title: RefCell<String>,
    pub taskbar: Cell<TaskbarState>,
    /// The last one that was opened.
    pub page: RefCell<String>,
    /// The Explorer switches only work with one.
    pub registry: RefCell<Option<Box<dyn RegistryStore>>>,
    pub shared_registry: Cell<bool>,
    /// What Explorer says when it is asked for that.
    pub selected: RefCell<Option<Selection>>,
    /// Whether somebody chooses something in the dialogs for files, and has something in the clipboard.
    pub picks: Cell<bool>,
    /// What is chosen when it is about a single file, from the folder where the dialog begins.
    pub pick: RefCell<String>,
    /// The last file that Windows was to open.
    pub opened: RefCell<PathBuf>,
    /// The share of 32 processors that the program is said to use, since when, and how much that was until then.
    pub busy_share: Cell<f64>,
    worked: Cell<(f64, f64)>,
    /// The compact look has been switched on or off.
    rescaled: Cell<bool>,
    /// What goes on in the window while Windows runs a loop of its own: for such a dialog, or (true) while something is
    /// being dragged.
    pub meanwhile: RefCell<Option<Rc<dyn Fn(bool)>>>,
    posted: Arc<Mutex<Vec<Work>>>,
}
impl Default for StageHost {
    fn default() -> Self {
        Self {
            time: Cell::new(100.0),
            wake: Cell::new(f64::INFINITY),
            dirty: Cell::new(true),
            closed: Cell::default(),
            busy: Cell::default(),
            others: Cell::default(),
            in_background: Cell::default(),
            asked_for_folder: Cell::default(),
            title: RefCell::default(),
            taskbar: Cell::default(),
            page: RefCell::default(),
            registry: RefCell::default(),
            shared_registry: Cell::default(),
            selected: RefCell::default(),
            picks: Cell::default(),
            pick: RefCell::default(),
            opened: RefCell::default(),
            busy_share: Cell::new(0.87),
            worked: Cell::new((100.0, 0.0)),
            rescaled: Cell::default(),
            meanwhile: RefCell::default(),
            posted: Arc::default(),
        }
    }
}
impl StageHost {
    /// From now on so many seconds of all processors, whatever has gone by before.
    pub fn has_worked(&self, seconds: f64) {
        self.worked.set((self.time.get(), seconds * 32.0));
    }
    pub fn run_posted(&self) -> bool {
        let batch = std::mem::take(&mut *self.posted.lock().unwrap());
        let some = !batch.is_empty();
        batch.into_iter().for_each(|f| f());
        some
    }
    fn go_on(&self, dragging: bool) {
        let meanwhile = self.meanwhile.borrow().clone();
        if let Some(f) = meanwhile {
            f(dragging);
        }
    }
    fn picked(&self, names: &[&str]) -> Vec<PathBuf> {
        self.go_on(false);
        if self.picks.get() { names.iter().map(PathBuf::from).collect() } else { Vec::new() }
    }
}
/// Where the program would be.
pub fn pretended_program() -> &'static Path {
    Path::new(native!("C:\\Furl\\FurlApp.exe"))
}
impl Host for StageHost {
    fn now(&self) -> f64 {
        self.time.get()
    }
    fn invalidate(&self) {
        self.dirty.set(true);
    }
    fn wake_at(&self, at: f64) {
        self.wake.set(at);
    }
    fn post(&self) -> Post {
        let posted = self.posted.clone();
        Arc::new(move |work| posted.lock().unwrap().push(work))
    }
    fn load(&self) -> Load {
        // what has gone by at the present share
        let (since, worked) = self.worked.get();
        let worked = worked + (self.time.get() - since) * 32.0 * self.busy_share.get();
        self.worked.set((self.time.get(), worked));
        // always the same in pictures: more and more, up to 1.2 GB
        let memory = ((0.4 + worked / 400.0).min(1.2) * f64::from(1 << 30)) as u64;
        Load { worked, processors: 32, memory, memory_total: 32 << 30 }
    }
    fn scale_changed(&self) {
        self.rescaled.set(true);
    }
    fn close_window(&self) {
        self.closed.set(true);
    }
    fn run_in_background(&self, on: bool) {
        self.in_background.set(on);
    }
    fn pick_folder(&self, _: &str, _: &Path) -> Option<PathBuf> {
        self.go_on(false);
        self.asked_for_folder.set(self.asked_for_folder.get() + 1);
        Some(native!("D:\\Backups").into())
    }
    fn pick_file(&self, _: &str, start: &Path) -> Option<PathBuf> {
        self.go_on(false);
        self.picks.get().then(|| start.join(&*self.pick.borrow()))
    }
    fn open_file(&self, file: &Path) -> bool {
        *self.opened.borrow_mut() = file.into();
        true
    }
    fn pick_files(&self) -> Vec<PathBuf> {
        self.picked(&[native!("S:\\x\\Größe.txt"), native!("S:\\x\\b.zip")])
    }
    fn pick_folders(&self) -> Vec<PathBuf> {
        self.picked(&[native!("S:\\x\\Harbour")])
    }
    fn pick_archive(&self) -> Option<PathBuf> {
        self.picked(&[native!("D:\\Backups\\Harbour.zip")]).pop()
    }
    fn clipboard(&self) -> String {
        if self.picks.get() { "ä😀b\r\nc\u{202e}d e\u{301}".into() } else { String::new() }
    }
    fn run_until(&self, done: &dyn Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(8);
        while !done() && Instant::now() < end {
            self.run_posted();
            self.go_on(true);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn drag_out(&self, drag: DragOut) {
        self.go_on(true);
        if self.picks.get() {
            _ = (drag.extract)();
        }
    }
    /// Whatever has been typed, on the disk nothing happens but where it does no harm.
    fn make_folder(&self, folder: &Path) -> std::io::Result<()> {
        if folder.starts_with(std::env::temp_dir()) {
            return std::fs::create_dir_all(folder);
        }
        Err(std::io::ErrorKind::PermissionDenied.into())
    }
    fn open_page(&self, page: &str) {
        *self.page.borrow_mut() = page.into();
    }
    fn set_title(&self, title: &str) {
        *self.title.borrow_mut() = title.into();
    }
    fn taskbar(&self, state: TaskbarState, _: f64) {
        self.taskbar.set(state);
    }
    fn set_busy(&self, on: bool) {
        self.busy.set(on);
    }
    fn others_busy(&self) -> bool {
        self.others.get()
    }
    fn selection(&self) -> AskExplorer {
        let selected = self.selected.borrow().clone();
        Box::new(move || selected)
    }
    fn explorer(&self) -> ExplorerWish {
        self.registry.borrow().as_ref().map_or_else(Default::default, |r| explorer::state(&**r, pretended_program()))
    }
    fn set_explorer(&self, wish: ExplorerWish) -> bool {
        let mut registry = self.registry.borrow_mut();
        registry.as_mut().is_some_and(|r| explorer::apply(&mut **r, wish, pretended_program()))
    }
    fn explorer_is_shared(&self) -> bool {
        self.shared_registry.get()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Setup {
    pub dark: bool,
    /// One of Windows' own contrast themes.
    pub contrast: bool,
    pub compact: bool,
    pub language: Language,
    /// Of the monitor.
    pub scale: f32,
    /// In units of the layout.
    pub size: Size,
    pub software: bool,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            dark: true,
            contrast: false,
            compact: false,
            language: Language::English,
            scale: 1.0,
            size: size(1080.0, 720.0),
            software: false,
        }
    }
}
pub struct Stage {
    pub host: Rc<StageHost>,
    pub gfx: Gfx,
    pub text: Rc<TextEngine>,
    pub app: Rc<App>,
    pub updates: Rc<PretendUpdates>,
    setup: Cell<Setup>,
    _news: Inbox<()>,
}
impl Stage {
    pub fn new(setup: Setup) -> Option<Self> {
        let (gfx, text) = (Gfx::new(setup.software).ok()?, Rc::new(TextEngine::new().ok()?));
        gfx.ensure().ok()?;
        let host = Rc::new(StageHost::default());
        let weak: Weak<dyn Host> = Rc::downgrade(&host) as _;
        let theme = if setup.dark { ThemeChoice::Dark } else { ThemeChoice::Light };
        let settings = Settings { theme, compact: setup.compact, language: Some(setup.language), ..Default::default() };
        let app = App::new(&weak, text.clone(), settings, None);
        let changed = when(&Rc::downgrade(&app), App::updates_changed);
        let news = Inbox::new(move |()| changed());
        let told = news.sender(&*host);
        let updates = PretendUpdates::new(Box::new(move || told.send(())), false);
        app.set_updates(Some(updates.clone()));
        app.apply_theme();
        if setup.contrast {
            let [window, text, highlight, on_highlight, face, gray] =
                [0x000000, 0xFFFFFF, 0xD6B4FD, 0x2B2B2B, 0x000000, 0xA6A6A6].map(Color::hex);
            app.use_theme(high_contrast(&SystemColors { window, text, highlight, on_highlight, face, gray }));
        }
        app.ui.resize(setup.size, app.scale_on(setup.scale));
        Some(Self { host, gfx, text, app, updates, setup: Cell::new(setup), _news: news })
    }
    pub fn resize(&self, size: Size) {
        self.setup.set(Setup { size, ..self.setup.get() });
        self.app.ui.resize(size, self.scale());
    }
    pub fn size(&self) -> Size {
        self.setup.get().size
    }
    pub fn scale(&self) -> f32 {
        self.app.scale_on(self.setup.get().scale)
    }
    /// As the real window does it: it stays as large as it is, and the small one fits itself around its contents.
    fn rescale(&self) {
        let (now, by) = (self.size(), self.app.ui.scale() / self.scale());
        self.resize(if self.app.is_small() { self.app.small_size() } else { size(now.w * by, now.h * by) });
    }

    /// A frame that nobody looks at.
    pub fn draw(&self) {
        let (w, h, dpi) = self.pixels();
        _ = draw_offscreen(&self.gfx, w, h, dpi, || self.paint());
    }
    pub fn render(&self) -> Option<Image> {
        let (w, h, dpi) = self.pixels();
        render_offscreen(&self.gfx, w, h, dpi, || self.paint()).ok()
    }
    fn pixels(&self) -> (u32, u32, f32) {
        let (size, scale) = (self.size(), self.scale());
        ((size.w * scale).round() as u32, (size.h * scale).round() as u32, 96.0 * scale)
    }
    fn paint(&self) {
        self.host.dirty.set(false);
        let (theme, scale) = (self.app.theme(), self.scale());
        let Ok(c) = Canvas::new(&self.gfx, &self.text, &theme, scale, self.host.time.get()) else { return };
        c.clear(c[Tok::Bg]);
        self.app.ui.paint(&c);
        if c.frame_wanted() {
            self.host.dirty.set(true);
        }
    }

    // ---- Time. Frames are drawn on the way, so animations take the steps they would take on screen.

    pub fn advance(&self, seconds: f64) {
        let (host, step) = (&self.host, if seconds > 0.35 { 1.0 / 20.0 } else { 1.0 / 60.0 });
        let end = host.time.get() + seconds;
        loop {
            host.run_posted();
            if host.rescaled.take() {
                self.rescale();
            }
            if host.wake.get() <= host.time.get() {
                host.wake.set(f64::INFINITY);
                self.app.ui.on_wake();
            }
            if host.dirty.get() {
                self.draw();
            }
            host.time.set(end.min(host.time.get() + step));
            if host.time.get() >= end {
                return;
            }
        }
    }
    /// Real time, for worker threads.
    pub fn wait_for(&self, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() && start.elapsed() < Duration::from_secs(30) {
            if !self.host.run_posted() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    // ---- doing things

    /// Complains when it is not there.
    pub fn find(&self, tag: &str) -> Option<Rc<dyn Widget>> {
        self.app.ui.layout_now();
        let found = self.app.ui.find(tag);
        if found.is_none() {
            say(&format!("no widget is called {tag}"));
        }
        found
    }
    pub fn rect_of(&self, tag: &str) -> Rect {
        self.find(tag).map_or_else(Rect::default, |w| w.rect())
    }
    pub fn hover_at(&self, at: Point) {
        self.app.ui.mouse_move(&MouseEvent { at, ..Default::default() });
    }
    pub fn hover(&self, tag: &str) {
        self.hover_at(self.rect_of(tag).centre());
    }
    /// And hold.
    pub fn press_at(&self, at: Point) {
        self.hover_at(at);
        self.app.ui.mouse_down(&MouseEvent { at, ..Default::default() });
    }
    pub fn press(&self, tag: &str) {
        self.press_at(self.rect_of(tag).centre());
    }
    pub fn click(&self, tag: &str) {
        if let Some(w) = self.find(tag) {
            self.click_at(w.rect().centre());
        }
    }
    pub fn click_at(&self, at: Point) {
        self.click_with(at, 1, Mods::default());
    }
    pub fn click_with(&self, at: Point, clicks: u32, mods: Mods) {
        self.hover_at(at);
        for i in 1..=clicks {
            let e = MouseEvent { at, mods, clicks: i, right: false };
            self.app.ui.mouse_down(&e);
            self.app.ui.mouse_up(&e);
        }
    }
    pub fn right_click_at(&self, at: Point) {
        self.hover_at(at);
        let e = MouseEvent { at, right: true, ..Default::default() };
        self.app.ui.mouse_down(&e);
        self.app.ui.mouse_up(&e);
    }
    /// As if tabbed to.
    pub fn focus(&self, tag: &str) {
        if let Some(w) = self.find(tag) {
            self.app.ui.focus(Some(&w), true);
        }
    }
    pub fn key(&self, vk: u16) -> bool {
        self.app.ui.key_down(&KeyEvent::plain(vk))
    }
    pub fn key_with(&self, vk: u16, mods: Mods) -> bool {
        self.app.ui.key_down(&KeyEvent::with(vk, mods))
    }
    pub fn type_in(&self, text: &str) {
        text.chars().for_each(|c| self.app.ui.character(c));
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        self.app.close();
    }
}
