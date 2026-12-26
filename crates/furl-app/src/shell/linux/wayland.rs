//! The side of the compositor: what it says goes into a list of events, what the window wants goes out. Knows nothing of the app, so that
//! nothing of the app ever runs while this is borrowed.
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use smithay_client_toolkit::activation::{ActivationHandler, ActivationState, RequestData};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region, SurfaceData};
use smithay_client_toolkit::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
use smithay_client_toolkit::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
use smithay_client_toolkit::data_device_manager::data_source::{CopyPasteSource, DataSourceHandler, DragSource};
use smithay_client_toolkit::data_device_manager::{DataDeviceManagerState, WritePipe};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers, RepeatInfo};
use smithay_client_toolkit::seat::pointer::{
    BTN_BACK, BTN_EXTRA, BTN_FORWARD, BTN_LEFT, BTN_RIGHT, BTN_SIDE, CursorIcon, PointerEvent, PointerEventKind,
    PointerHandler, ThemeSpec, ThemedPointer,
};
use smithay_client_toolkit::seat::touch::TouchHandler;
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::xdg::window::{Window, WindowConfigure, WindowDecorations, WindowHandler};
use smithay_client_toolkit::shell::xdg::{XdgShell, XdgSurface};
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_data_device::WlDataDevice;
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_source::WlDataSource;
use wayland_client::protocol::wl_keyboard::WlKeyboard;
use wayland_client::protocol::wl_output::{Transform, WlOutput};
use wayland_client::protocol::wl_pointer::{AxisSource, WlPointer};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_shm::Format;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::wl_touch::WlTouch;
use wayland_client::{Connection, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{self, WpFractionalScaleV1};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exported_v2::{self, ZxdgExportedV2};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exporter_v2::ZxdgExporterV2;
pub use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge;

use crate::gfx::device::Image;

/// What the desktop knows this program by; its .desktop file has the same name.
pub const APP_ID: &str = "furl";
const URI_LIST: &str = "text/uri-list";
const TEXTS: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];

/// Places are in logical pixels of the whole surface, with its shadow.
pub enum Event {
    Configure {
        size: (Option<u32>, Option<u32>),
        maximized: bool,
        tiled: bool,
        active: bool,
    },
    CloseWanted,
    /// Now would be a good time for the next frame.
    Frame,
    Scale(f64),
    OtherScreen,
    Pointer {
        at: (f64, f64),
    },
    PointerGone,
    Press {
        button: Button,
        time: u32,
        serial: u32,
    },
    Release {
        button: Button,
    },
    /// Notches of a wheel, or logical pixels.
    Wheel {
        notches: f64,
        exact: Option<f64>,
    },
    Finger {
        at: (f64, f64),
        step: Touch,
        serial: u32,
    },
    Key {
        code: u32,
        symbol: Keysym,
        text: Option<String>,
        repeat: bool,
    },
    KeyUp {
        code: u32,
    },
    Keyboard(bool),
    DragIn {
        at: (f64, f64),
    },
    DragMoved {
        at: (f64, f64),
    },
    DragLeft,
    Dropped,
    /// Somebody wants to have what has been dragged out of the window.
    Wanted {
        what: String,
        to: OwnedFd,
    },
    DragOutDropped,
    DragOutOver,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
    Back,
    Forward,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch {
    Down,
    Moved,
    Up,
    Cancelled,
}

/// For objects whose events are nobody else's business.
pub struct Own;

struct Seat {
    seat: WlSeat,
    keyboard: Option<WlKeyboard>,
    pointer: Option<ThemedPointer>,
    touch: Option<WlTouch>,
    data: Option<DataDevice>,
}

pub struct State {
    pub events: VecDeque<Event>,
    pub mods: Modifiers,
    pub repeat: RepeatInfo,
    /// Of the last thing that somebody did, for all that only people may do.
    pub serial: u32,
    /// How another program can name this window.
    pub exported: Option<String>,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pool: SlotPool,
    activation: Option<ActivationState>,
    data: Option<DataDeviceManagerState>,
    exporter: Option<ZxdgExporterV2>,
    window: Window,
    viewport: Option<WpViewport>,
    fractional: Option<WpFractionalScaleV1>,
    people: Vec<Seat>,
    /// Where the last input came from.
    last: usize,
    finger: Option<i32>,
    copied: Option<(CopyPasteSource, Arc<str>)>,
    dragged: Option<(DragSource, WlSurface)>,
    offer: Option<DragOffer>,
}

pub struct Wayland {
    pub state: State,
    queue: EventQueue<State>,
    connection: Connection,
}

fn none<T, E>(result: Result<T, E>) -> Option<T> {
    result.ok()
}

impl Wayland {
    /// A window that nobody sees yet. None without a Wayland compositor.
    pub fn open(title: &str) -> Option<Self> {
        let connection = Connection::connect_to_env().ok()?;
        let (globals, queue) = registry_queue_init::<State>(&connection).ok()?;
        let handle = queue.handle();
        let compositor = CompositorState::bind(&globals, &handle).ok()?;
        let shell = XdgShell::bind(&globals, &handle).ok()?;
        let shm = Shm::bind(&globals, &handle).ok()?;
        let surface = compositor.create_surface(&handle);
        let scales: Option<WpFractionalScaleManagerV1> = none(globals.bind(&handle, 1..=1, Own));
        let views: Option<WpViewporter> = none(globals.bind(&handle, 1..=1, Own));
        // One is of no use without the other.
        let views = views.map(|v| v.get_viewport(&surface, &handle, Own));
        let fractional = scales.filter(|_| views.is_some()).map(|s| s.get_fractional_scale(&surface, &handle, Own));
        // The title bar is our own.
        let window = shell.create_window(surface, WindowDecorations::RequestClient, &handle);
        window.set_app_id(APP_ID);
        window.set_title(title);
        let state = State {
            events: VecDeque::new(),
            mods: Modifiers::default(),
            repeat: RepeatInfo::Disable,
            serial: 0,
            exported: None,
            registry: RegistryState::new(&globals),
            seats: SeatState::new(&globals, &handle),
            outputs: OutputState::new(&globals, &handle),
            pool: SlotPool::new(4 << 20, &shm).ok()?,
            compositor,
            shm,
            activation: none(ActivationState::bind(&globals, &handle)),
            data: none(DataDeviceManagerState::bind(&globals, &handle)),
            exporter: none(globals.bind(&handle, 1..=1, Own)),
            window,
            viewport: views,
            fractional,
            people: Vec::new(),
            last: 0,
            finger: None,
            copied: None,
            dragged: None,
            offer: None,
        };
        let mut wayland = Self { state, queue, connection };
        // Seats, monitors, and what they can do.
        wayland.queue.roundtrip(&mut wayland.state).ok()?;
        wayland.queue.roundtrip(&mut wayland.state).ok()?;
        Some(wayland)
    }

    // ---- the loop

    /// Waits for the compositor or for `other`, no longer than that. False when there is no compositor any more.
    pub fn wait(&mut self, other: &impl AsRawFd, most: Option<Duration>) -> bool {
        if self.queue.dispatch_pending(&mut self.state).is_err() {
            return false;
        }
        let Some(guard) = self.queue.prepare_read() else {
            return true; // there is something in the queue already
        };
        let full = matches!(&self.connection.flush(), Err(wayland_client::backend::WaylandError::Io(e))
            if e.kind() == std::io::ErrorKind::WouldBlock);
        let ms = if self.state.events.is_empty() {
            most.map_or(-1, |t| t.as_micros().div_ceil(1000).min(1 << 30) as i32)
        } else {
            0
        };
        let way = libc::POLLIN | if full { libc::POLLOUT } else { 0 };
        let mut both = [
            libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: way, revents: 0 },
            libc::pollfd { fd: other.as_raw_fd(), events: libc::POLLIN, revents: 0 },
        ];
        let ready = unsafe { libc::poll(both.as_mut_ptr(), 2, ms) };
        if ready > 0 && both[0].revents & (libc::POLLIN | libc::POLLERR | libc::POLLHUP) != 0 {
            if let Err(e) = guard.read() {
                let again = matches!(&e, wayland_client::backend::WaylandError::Io(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock);
                if !again {
                    return false;
                }
            }
        } else {
            drop(guard);
        }
        self.queue.dispatch_pending(&mut self.state).is_ok()
    }
    pub fn flush(&self) {
        _ = self.connection.flush();
    }
    fn handle(&self) -> QueueHandle<State> {
        self.queue.handle()
    }

    // ---- the window

    pub fn window(&self) -> &Window {
        &self.state.window
    }
    /// Frames per second of the monitor with the window.
    pub fn refresh_rate(&self) -> u32 {
        let surface = self.state.window.wl_surface();
        let data = surface.data::<SurfaceData<()>>();
        let rates = data.into_iter().flat_map(|d| d.outputs()).filter_map(|output| {
            let info = self.state.outputs.info(&output)?;
            Some(info.modes.iter().find(|m| m.current)?.refresh_rate as u32 / 1000)
        });
        rates.max().filter(|&rate| rate >= 30).unwrap_or(60)
    }
    /// Has `paint` fill the next picture and shows it. An event says when the one after that is welcome.
    pub fn show(&mut self, picture: &Shown, paint: impl FnOnce(&mut [u8])) -> bool {
        let Shown { pixels: (wide, high), logical, inner, corner, band, scale } = *picture;
        let handle = self.handle();
        let state = &mut self.state;
        let stride = wide as i32 * 4;
        let Ok((buffer, canvas)) = state.pool.create_buffer(wide as i32, high as i32, stride, Format::Argb8888) else {
            return false;
        };
        paint(canvas);
        let surface = state.window.wl_surface();
        if let Some(view) = &state.viewport {
            view.set_destination(logical.0 as i32, logical.1 as i32);
        } else {
            surface.set_buffer_scale(scale.max(1.0) as i32);
        }
        let (w, h, inner) = (logical.0 as i32 - 2 * inner as i32, logical.1 as i32 - 2 * inner as i32, inner as i32);
        state.window.xdg_surface().set_window_geometry(inner, inner, w, h);
        // What lies behind the middle need not be drawn, and nobody can click on the shadow.
        if let (Ok(solid), Ok(input)) = (Region::new(&state.compositor), Region::new(&state.compositor)) {
            let (corner, band) = (corner as i32, band.min(inner as u32) as i32);
            solid.add(inner + corner, inner, w - 2 * corner, h);
            solid.add(inner, inner + corner, w, h - 2 * corner);
            surface.set_opaque_region(Some(solid.wl_region()));
            input.add(inner - band, inner - band, w + 2 * band, h + 2 * band);
            surface.set_input_region(Some(input.wl_region()));
        }
        surface.damage_buffer(0, 0, wide as i32, high as i32);
        surface.frame(&handle, FrameCallbackData(surface.clone()));
        let attached = buffer.attach_to(surface).is_ok();
        surface.commit();
        attached
    }
    /// Shakes the entry in the taskbar until somebody looks.
    pub fn ask_for_attention(&self) {
        if let Some(activation) = &self.state.activation {
            let surface = Some(self.state.window.wl_surface().clone());
            let request = RequestData { app_id: Some(APP_ID.into()), seat_and_serial: None, surface, udata: () };
            activation.request_token::<State, ()>(&self.handle(), request);
        }
    }
    /// With what another program has given us, comes to the front.
    pub fn come_forward(&self, token: String) {
        if let Some(activation) = &self.state.activation {
            activation.activate::<State>(self.state.window.wl_surface(), token);
        }
    }
    /// From then on `State::exported` has a name for dialogs of others.
    pub fn export(&self) {
        if let Some(exporter) = &self.state.exporter {
            exporter.export_toplevel(self.state.window.wl_surface(), &self.handle(), Own);
        }
    }

    // ---- what only goes together with something that somebody has just done

    fn person(&self) -> Option<&Seat> {
        self.state.people.get(self.state.last).or(self.state.people.first())
    }
    pub fn drag_window(&self, serial: u32) {
        if let Some(person) = self.person() {
            self.state.window.move_(&person.seat, serial);
        }
    }
    pub fn drag_edge(&self, serial: u32, edge: ResizeEdge) {
        if let Some(person) = self.person() {
            self.state.window.resize(&person.seat, serial, edge);
        }
    }
    /// `at`: from the corner of the window itself.
    pub fn window_menu(&self, serial: u32, at: (i32, i32)) {
        if let Some(person) = self.person() {
            self.state.window.show_window_menu(&person.seat, serial, at);
        }
    }
    pub fn cursor(&self, icon: CursorIcon) {
        for pointer in self.state.people.iter().filter_map(|p| p.pointer.as_ref()) {
            _ = pointer.set_cursor(&self.connection, icon);
        }
    }

    // ---- clipboard

    /// Reading takes as long as the other program does.
    pub fn clipboard(&self) -> Clipboard {
        if let Some((_, text)) = &self.state.copied {
            return Clipboard::Own(text.clone());
        }
        let offer = self.person().and_then(|p| p.data.as_ref()?.data().selection_offer());
        let pipe = offer.and_then(|offer| {
            let kind = offer.with_mime_types(|all| TEXTS.iter().find(|&&t| all.iter().any(|a| a == t)).copied())?;
            offer.receive(kind.into()).ok()
        });
        self.flush();
        pipe.map_or(Clipboard::Empty, |pipe| Clipboard::Others(OwnedFd::from(pipe)))
    }
    pub fn set_clipboard(&mut self, text: &str) {
        let handle = self.handle();
        let Some(source) = self.state.data.as_ref().map(|d| d.create_copy_paste_source(&handle, TEXTS.to_vec())) else {
            return;
        };
        if let Some(device) = self.person().and_then(|p| p.data.as_ref()) {
            source.set_selection(device, self.state.serial);
            self.state.copied = Some((source, text.into()));
        }
    }

    // ---- drag and drop

    /// What is over the window. The rest of what it says comes through a pipe.
    pub fn dragged_files(&self) -> Option<OwnedFd> {
        let offer = self.state.offer.as_ref()?;
        let known = offer.with_mime_types(|all| all.iter().any(|a| a == URI_LIST));
        let pipe = known.then(|| offer.receive(URI_LIST.into()).ok())??;
        self.flush();
        Some(pipe.into())
    }
    pub fn take_drag(&self, yes: bool) {
        if let Some(offer) = &self.state.offer {
            offer.accept_mime_type(offer.serial, yes.then(|| URI_LIST.into()));
            let action = if yes { DndAction::Copy } else { DndAction::empty() };
            offer.set_actions(action, action);
        }
    }
    pub fn end_drop(&mut self, taken: bool) {
        if let Some(offer) = self.state.offer.take() {
            if taken {
                offer.finish();
            }
            offer.destroy();
        }
    }
    /// Begins to drag something out. `picture` comes with its scale and with the place in it where the mouse is, in logical pixels.
    pub fn drag_out(&mut self, kinds: Vec<String>, picture: Option<(&Image, f64, (i32, i32))>) -> bool {
        let handle = self.handle();
        let Some(data) = &self.state.data else { return false };
        let source = data.create_drag_and_drop_source(&handle, kinds, DndAction::Copy);
        let icon = self.state.compositor.create_surface(&handle);
        let Some(device) = self.person().and_then(|p| p.data.as_ref()) else { return false };
        source.start_drag(device, self.state.window.wl_surface(), Some(&icon), self.state.serial);
        if let Some((image, scale, at)) = picture {
            let (w, h) = (image.width as i32, image.height as i32);
            if let Ok((buffer, canvas)) = self.state.pool.create_buffer(w, h, w * 4, Format::Argb8888) {
                let to = canvas.as_chunks_mut::<4>().0;
                to.iter_mut().zip(&image.pixels).for_each(|(to, p)| *to = p.to_ne_bytes());
                icon.set_buffer_scale(scale.max(1.0) as i32);
                icon.offset(-at.0, -at.1);
                icon.damage_buffer(0, 0, w, h);
                _ = buffer.attach_to(&icon);
                icon.commit();
            }
        }
        self.state.dragged = Some((source, icon));
        self.flush();
        true
    }
}
pub enum Clipboard {
    Empty,
    Own(Arc<str>),
    Others(OwnedFd),
}

/// All that somebody writes into a pipe, but nobody waits for ever, nor for more than anybody would paste.
pub fn read_all(pipe: OwnedFd, most: Duration) -> Option<Vec<u8>> {
    const LIMIT: usize = 64 << 20;
    let (start, mut file, mut all) = (Instant::now(), File::from(pipe), Vec::new());
    let mut buffer = vec![0; 64 << 10];
    loop {
        let left = most.checked_sub(start.elapsed())?.as_millis() as i32;
        let mut wait = libc::pollfd { fd: file.as_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut wait, 1, left) } <= 0 {
            return None;
        }
        match file.read(&mut buffer) {
            Ok(0) => return Some(all),
            Ok(n) if all.len() + n <= LIMIT => all.extend_from_slice(&buffer[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => return None,
        }
    }
}

/// "file:///home/me/a%20b.txt", one in a line, comments with #.
pub fn files_of(list: &[u8]) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let file = |line: &[u8]| {
        let line = line.trim_ascii();
        // the name of the computer may stand before the path
        let rest = line.strip_prefix(b"file://").map(|r| &r[r.iter().position(|&c| c == b'/').unwrap_or(r.len())..])?;
        let (mut path, mut i) = (Vec::new(), 0);
        while i < rest.len() {
            let hex = |c: &u8| (*c as char).to_digit(16).map(|d| d as u8);
            let code = (rest[i] == b'%').then(|| Some(hex(rest.get(i + 1)?)? << 4 | hex(rest.get(i + 2)?)?)).flatten();
            path.push(code.unwrap_or(rest[i]));
            i += if code.is_some() { 3 } else { 1 };
        }
        (!path.is_empty() && !path.contains(&0)).then(|| PathBuf::from(std::ffi::OsString::from_vec(path)))
    };
    list.split(|&c| c == b'\n').filter_map(file).collect()
}
pub fn uri_of(path: &std::path::Path) -> String {
    use std::fmt::Write;
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &c in path.as_os_str().as_bytes() {
        if c.is_ascii_alphanumeric() || b"/-_.~!$&'()*+,;=:@".contains(&c) {
            uri.push(c as char);
        } else {
            _ = write!(uri, "%{c:02X}");
        }
    }
    uri
}

/// What a buffer means.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown {
    pub pixels: (u32, u32),
    /// Of the surface.
    pub logical: (u32, u32),
    /// How far the window itself is from the edges of the surface.
    pub inner: u32,
    /// Of the window, logical.
    pub corner: u32,
    /// How far outside of the window it can still be taken hold of.
    pub band: u32,
    pub scale: f64,
}

// ---- what the compositor says

impl CompositorHandler for State {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, scale: i32) {
        if self.fractional.is_none() && surface == self.window.wl_surface() {
            self.events.push_back(Event::Scale(scale.into()));
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        if surface == self.window.wl_surface() {
            self.events.push_back(Event::Frame);
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {
        self.events.push_back(Event::OtherScreen);
    }
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: &WlOutput) {
        self.events.push_back(Event::OtherScreen);
    }
}
impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {
        self.events.push_back(Event::OtherScreen);
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}
impl WindowHandler for State {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.events.push_back(Event::CloseWanted);
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, now: WindowConfigure, _: u32) {
        self.events.push_back(Event::Configure {
            size: (now.new_size.0.map(|v| v.get()), now.new_size.1.map(|v| v.get())),
            maximized: now.is_maximized() || now.is_fullscreen(),
            tiled: now.is_tiled(),
            active: now.is_activated(),
        });
    }
}
impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl ActivationHandler for State {
    type RequestUdata = ();
    fn new_token(&mut self, token: String, _: &RequestData<()>) {
        if let Some(activation) = &self.activation {
            activation.activate::<Self>(self.window.wl_surface(), token);
        }
    }
}
impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_registry!(State);
delegate_dispatch2!(State);

macro_rules! silent {
    ($($kind:ty),*) => {
        $(impl Dispatch2<$kind, State> for Own {
            fn event(
                &self, _: &mut State, _: &$kind, _: <$kind as Proxy>::Event, _: &Connection, _: &QueueHandle<State>,
            ) {
            }
        })*
    };
}
silent!(WpFractionalScaleManagerV1, WpViewporter, WpViewport, ZxdgExporterV2);
impl Dispatch2<WpFractionalScaleV1, State> for Own {
    fn event(
        &self, state: &mut State, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &Connection,
        _: &QueueHandle<State>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.events.push_back(Event::Scale(f64::from(scale) / 120.0));
        }
    }
}
impl Dispatch2<ZxdgExportedV2, State> for Own {
    fn event(
        &self, state: &mut State, _: &ZxdgExportedV2, event: zxdg_exported_v2::Event, _: &Connection,
        _: &QueueHandle<State>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = event {
            state.exported = Some(handle);
        }
    }
}

// ---- people

impl State {
    fn by(&mut self, serial: u32, is: impl Fn(&Seat) -> bool) {
        self.serial = serial;
        self.last = self.people.iter().position(is).unwrap_or(self.last);
    }
}
impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, handle: &QueueHandle<Self>, seat: WlSeat, can: Capability) {
        let at = self.people.iter().position(|p| p.seat == seat).unwrap_or_else(|| {
            let data = self.data.as_ref().map(|d| d.get_data_device(handle, &seat));
            self.people.push(Seat { seat: seat.clone(), keyboard: None, pointer: None, touch: None, data });
            self.people.len() - 1
        });
        let person = &mut self.people[at];
        match can {
            Capability::Keyboard if person.keyboard.is_none() => {
                person.keyboard = self.seats.get_keyboard(handle, &seat, None).ok();
            }
            Capability::Pointer if person.pointer.is_none() => {
                let (shm, own) = (self.shm.wl_shm(), self.compositor.create_surface(handle));
                let made = self.seats.get_pointer_with_theme::<_, ()>(handle, &seat, shm, own, ThemeSpec::System);
                person.pointer = made.ok();
            }
            Capability::Touch if person.touch.is_none() => person.touch = self.seats.get_touch(handle, &seat).ok(),
            _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: WlSeat, can: Capability) {
        let Some(person) = self.people.iter_mut().find(|p| p.seat == seat) else { return };
        match can {
            Capability::Keyboard => {
                if let Some(keyboard) = person.keyboard.take() {
                    keyboard.release();
                    self.events.push_back(Event::Keyboard(false));
                }
            }
            Capability::Pointer => {
                if person.pointer.take().is_some() {
                    self.events.push_back(Event::PointerGone);
                }
            }
            Capability::Touch => person.touch.take().into_iter().for_each(|touch| touch.release()),
            _ => {}
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: WlSeat) {
        self.people.retain(|p| p.seat != seat);
        self.last = 0;
    }
}
impl KeyboardHandler for State {
    fn enter(
        &mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32, _: &[u32],
        _: &[Keysym],
    ) {
        self.events.push_back(Event::Keyboard(true));
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: &WlSurface, _: u32) {
        self.events.push_back(Event::Keyboard(false));
    }
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, from: &WlKeyboard, serial: u32, key: KeyEvent) {
        self.by(serial, |p| p.keyboard.as_ref() == Some(from));
        self.events.push_back(Event::Key { code: key.raw_code, symbol: key.keysym, text: key.utf8, repeat: false });
    }
    /// From compositors that do it themselves. For all others the window does. The toolkit leaves out the text.
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, key: KeyEvent) {
        let text = key.utf8.or_else(|| key.keysym.key_char().map(String::from));
        self.events.push_back(Event::Key { code: key.raw_code, symbol: key.keysym, text, repeat: true });
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, key: KeyEvent) {
        self.events.push_back(Event::KeyUp { code: key.raw_code });
    }
    fn update_modifiers(
        &mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, _: u32, mods: Modifiers, _: RawModifiers,
        _: u32,
    ) {
        self.mods = mods;
    }
    fn update_repeat_info(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlKeyboard, info: RepeatInfo) {
        self.repeat = info;
    }
}
impl PointerHandler for State {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, from: &WlPointer, events: &[PointerEvent]) {
        let own = self.window.wl_surface().clone();
        for event in events.iter().filter(|e| e.surface == own) {
            let at = event.position;
            let button = |b: u32| match b {
                BTN_LEFT => Some(Button::Left),
                BTN_RIGHT => Some(Button::Right),
                BTN_SIDE | BTN_BACK => Some(Button::Back),
                BTN_EXTRA | BTN_FORWARD => Some(Button::Forward),
                _ => None,
            };
            let is_it = |p: &Seat| p.pointer.as_ref().is_some_and(|p| p.pointer() == from);
            let new = match &event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => Some(Event::Pointer { at }),
                PointerEventKind::Leave { .. } => Some(Event::PointerGone),
                PointerEventKind::Press { time, button: b, serial } => {
                    self.by(*serial, is_it);
                    button(*b).map(|button| Event::Press { button, time: *time, serial: *serial })
                }
                PointerEventKind::Release { button: b, .. } => button(*b).map(|button| Event::Release { button }),
                PointerEventKind::Axis { vertical: v, source, .. } => {
                    let notches = if v.value120 != 0 { f64::from(v.value120) / 120.0 } else { f64::from(v.discrete) };
                    let wheel = notches != 0.0 || matches!(source, Some(AxisSource::Wheel));
                    let exact = (!wheel).then_some(v.absolute);
                    (wheel && notches != 0.0 || v.absolute != 0.0).then_some(Event::Wheel { notches, exact })
                }
            };
            self.events.extend(new);
        }
    }
}
/// The first finger is what counts.
impl TouchHandler for State {
    fn down(
        &mut self, _: &Connection, _: &QueueHandle<Self>, from: &WlTouch, serial: u32, _: u32, surface: WlSurface,
        id: i32, at: (f64, f64),
    ) {
        if self.finger.is_none() && &surface == self.window.wl_surface() {
            self.finger = Some(id);
            self.by(serial, |p| p.touch.as_ref() == Some(from));
            self.events.push_back(Event::Finger { at, step: Touch::Down, serial });
        }
    }
    fn up(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, serial: u32, _: u32, id: i32) {
        if self.finger == Some(id) {
            self.finger = None;
            self.events.push_back(Event::Finger { at: (0.0, 0.0), step: Touch::Up, serial });
        }
    }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: u32, id: i32, at: (f64, f64)) {
        if self.finger == Some(id) {
            self.events.push_back(Event::Finger { at, step: Touch::Moved, serial: 0 });
        }
    }
    fn shape(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64, _: f64) {}
    fn orientation(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64) {}
    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch) {
        if self.finger.take().is_some() {
            self.events.push_back(Event::Finger { at: (0.0, 0.0), step: Touch::Cancelled, serial: 0 });
        }
    }
}

// ---- clipboard, drag and drop

impl DataDeviceHandler for State {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, from: &WlDataDevice, x: f64, y: f64, _: &WlSurface) {
        let device = self.people.iter().filter_map(|p| p.data.as_ref()).find(|d| d.inner() == from);
        self.offer = device.and_then(|d| d.data().drag_offer());
        self.events.push_back(Event::DragIn { at: (x, y) });
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        self.offer.take_if(|offer| !offer.dropped);
        self.events.push_back(Event::DragLeft);
    }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        self.events.push_back(Event::DragMoved { at: (x, y) });
    }
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, from: &WlDataDevice) {
        // it says of itself whether it has been dropped
        let device = self.people.iter().filter_map(|p| p.data.as_ref()).find(|d| d.inner() == from);
        self.offer = device.and_then(|d| d.data().drag_offer()).or(self.offer.take());
        self.events.push_back(Event::Dropped);
    }
}
impl DataOfferHandler for State {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}
impl State {
    fn is_dragged(&self, source: &WlDataSource) -> bool {
        self.dragged.as_ref().is_some_and(|(s, _)| s.inner() == source)
    }
}
impl DataSourceHandler for State {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    fn send_request(
        &mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, what: String, to: WritePipe,
    ) {
        let to = OwnedFd::from(to);
        if self.is_dragged(source) {
            self.events.push_back(Event::Wanted { what, to });
        } else if let Some((_, text)) = self.copied.as_ref().filter(|(s, _)| s.inner() == source) {
            give(to, text.as_bytes().into());
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.is_dragged(source) {
            self.dragged = None;
            self.events.push_back(Event::DragOutOver);
        } else if self.copied.as_ref().is_some_and(|(s, _)| s.inner() == source) {
            self.copied = None;
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {
        self.events.push_back(Event::DragOutDropped);
    }
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.is_dragged(source) {
            self.dragged = None;
            self.events.push_back(Event::DragOutOver);
        }
    }
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}
/// Whoever reads this may take its time.
pub fn give(to: OwnedFd, what: Vec<u8>) {
    std::thread::spawn(move || _ = File::from(to).write_all(&what));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_of_files() {
        let list =
            b"# comment\r\nfile:///home/me/a%20b%C5%91.txt\r\nfile://pc/x/100%\r\nhttps://furl.example/\r\nfile://\r\n";
        assert_eq!(files_of(list), [PathBuf::from("/home/me/a b\u{151}.txt"), PathBuf::from("/x/100%")]);
        let odd = std::path::Path::new("/tmp/50% off #1?.\u{151}");
        assert_eq!(files_of(uri_of(odd).as_bytes()), [odd]);
    }
}
