//! What widgets draw with on Linux: the same as the canvas on Windows, down to the pixel where that is possible.
use std::cell::{Cell, RefCell};
use std::ops::Index;
use std::rc::Rc;

use zeno::{Cap, Command, Fill, Join, Stroke, Vector};

use super::device::{Area, Device, Gfx, Ink, Result, Saved};
use super::icons::Icon;
use super::text::{Align, Shaped, TextEngine, TextStyle};
use super::theme::{Color, Theme, Tok};
use crate::base::geom::*;
use crate::base::kinds::Kind;
use crate::ui::anim::Fade;

pub struct Canvas<'a> {
    pub text_engine: &'a TextEngine,
    pub theme: &'a Theme,
    device: Rc<Device>,
    pub scale: f32,
    pub now: f64,
    frame_wanted: Cell<bool>,
}
impl Index<Tok> for Canvas<'_> {
    type Output = Color;
    fn index(&self, t: Tok) -> &Color {
        &self.theme[t]
    }
}
impl Index<Kind> for Canvas<'_> {
    type Output = Color;
    fn index(&self, k: Kind) -> &Color {
        &self.theme[k]
    }
}

fn byte(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u32
}
fn ink(c: Color) -> Ink {
    let color = 255 << 24 | byte(c.r) << 16 | byte(c.g) << 8 | byte(c.b);
    Ink { color, strength: (c.a.clamp(0.0, 1.0) * 256.0).round() as u32 }
}
/// Premultiplied, as pixels are.
fn pixel(c: Color) -> u32 {
    let a = c.a.clamp(0.0, 1.0);
    byte(a) << 24 | byte(c.r * a) << 16 | byte(c.g * a) << 8 | byte(c.b * a)
}
fn at(p: Point) -> Vector {
    Vector::new(p.x, p.y)
}
/// How a quarter of a circle is drawn as a cubic curve.
const ROUND: f32 = 0.552_284_8;

/// What a `Pen` has drawn.
pub struct Shape(Vec<Command>);
/// Draws one figure, from point to point.
pub struct Pen(RefCell<Vec<Command>>, Cell<Point>);
impl Pen {
    fn begin(from: Point) -> Self {
        Self(RefCell::new(vec![Command::MoveTo(at(from))]), Cell::new(from))
    }
    fn add(&self, command: Command, to: Point) -> &Self {
        self.0.borrow_mut().push(command);
        self.1.set(to);
        self
    }
    pub fn line(&self, to: Point) -> &Self {
        self.add(Command::LineTo(at(to)), to)
    }
    /// A cubic one, by way of `a` and `b`.
    pub fn curve(&self, a: Point, b: Point, to: Point) -> &Self {
        self.add(Command::CurveTo(at(a), at(b), at(to)), to)
    }
    /// A quarter of a circle to there, clockwise.
    pub fn corner(&self, to: Point, _radius: f32) -> &Self {
        let from = self.1.get();
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        // Clockwise, with y pointing down: to the right it goes down later than it goes sideways, and so on around.
        let sideways = (dx > 0.0) == (dy > 0.0);
        let (first, second) = if sideways { ((dx, 0.0), (0.0, dy)) } else { ((0.0, dy), (dx, 0.0)) };
        let a = point(from.x + first.0 * ROUND, from.y + first.1 * ROUND);
        let b = point(to.x - second.0 * ROUND, to.y - second.1 * ROUND);
        self.curve(a, b, to)
    }
    pub fn end(self, closed: bool) -> Option<Shape> {
        let mut path = self.0.into_inner();
        if closed {
            path.push(Command::Close);
        }
        Some(Shape(path))
    }
}
/// The outline of a box with round corners, or of a circle.
fn around(r: &Rect, radius: f32) -> Shape {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let pen = Pen::begin(point(r.x + radius, r.y));
    pen.line(point(r.right() - radius, r.y)).corner(point(r.right(), r.y + radius), radius);
    pen.line(point(r.right(), r.bottom() - radius)).corner(point(r.right() - radius, r.bottom()), radius);
    pen.line(point(r.x + radius, r.bottom())).corner(point(r.x, r.bottom() - radius), radius);
    pen.line(point(r.x, r.y + radius)).corner(point(r.x + radius, r.y), radius);
    Shape(pen.end(true).map_or_else(Vec::new, |shape| shape.0))
}

impl<'a> Canvas<'a> {
    pub fn new(gfx: &'a Gfx, text_engine: &'a TextEngine, theme: &'a Theme, scale: f32, now: f64) -> Result<Self> {
        let device = gfx.ensure()?;
        Ok(Self { text_engine, theme, device, scale, now, frame_wanted: Cell::new(false) })
    }
    /// All of it in one colour, whatever was there.
    pub fn clear(&self, c: Color) {
        self.device.state.borrow_mut().clear(pixel(c));
    }

    // ---- animation: anything still moving asks for one more frame

    pub fn request_frame(&self) {
        self.frame_wanted.set(true);
    }
    pub fn frame_wanted(&self) -> bool {
        self.frame_wanted.get()
    }
    pub fn follow(&self, f: &Cell<Fade>) -> f32 {
        let f = f.get();
        if f.moving(self.now) {
            self.request_frame();
        }
        f.at(self.now)
    }

    // ---- snapping

    pub fn snap(&self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }
    pub fn snap_rect(&self, r: &Rect) -> Rect {
        let (l, t) = (self.snap(r.x), self.snap(r.y));
        rect(l, t, self.snap(r.right()) - l, self.snap(r.bottom()) - t)
    }
    pub fn hairline(&self) -> f32 {
        self.scale.floor().max(1.0) / self.scale
    }

    /// In pixels: left, top, right, bottom.
    fn edges(&self, r: &Rect) -> [f32; 4] {
        let (x, y) = self.device.state.borrow().origin;
        let s = self.scale;
        [r.x * s + x, r.y * s + y, r.right() * s + x, r.bottom() * s + y]
    }
    /// If all edges lie between pixels.
    fn whole(&self, r: &Rect) -> Option<Area> {
        let edges = self.edges(r);
        let near = |v: &f32| (v - v.round()).abs() < 1.0 / 64.0;
        let [left, top, right, bottom] = edges.map(|v| v.round() as i32);
        edges.iter().all(near).then_some(Area { left, top, right, bottom })
    }
    /// The pixels next to it.
    fn nearest(&self, r: &Rect) -> Area {
        let [left, top, right, bottom] = self.edges(r).map(|v| v.round() as i32);
        Area { left, top, right, bottom }
    }

    // ---- shapes

    pub fn fill(&self, r: Rect, c: Color, radius: f32) {
        self.fill_exact(self.snap_rect(&r), c, radius);
    }
    /// Not snapped: for things in motion.
    pub fn fill_exact(&self, r: Rect, c: Color, radius: f32) {
        if r.is_empty() || c.a <= 0.0 {
            return;
        }
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        match self.whole(&r) {
            Some(area) if radius <= 0.0 => self.device.state.borrow_mut().fill(&area, ink(c)),
            Some(area) => self.with_corners(&area, radius * self.scale, 0.0, c),
            None => self.path(&around(&r, radius), c),
        }
    }
    /// A box on whole pixels, or only its outline with a `line` so wide.
    fn with_corners(&self, area: &Area, radius: f32, line: f32, c: Color) {
        let corner = self.device.corner(radius, line);
        let (mut state, ink, size) = (self.device.state.borrow_mut(), ink(c), corner.size as i32);
        let Area { left, top, right, bottom } = *area;
        if size * 2 > right - left || size * 2 > bottom - top {
            // The corners share pixels in the middle.
            drop(state);
            let r = self.back(area);
            let radius = radius / self.scale;
            return if line > 0.0 {
                let line = line / self.scale;
                self.outline(&r.inset(line / 2.0), radius - line / 2.0, line, c)
            } else {
                self.path(&around(&r, radius), c)
            };
        }
        let last = corner.size - 1;
        for (mirrored, x) in [(false, left), (true, right - size)] {
            for (upside_down, y) in [(false, top), (true, bottom - size)] {
                let place = Area { left: x, top: y, right: x + size, bottom: y + size };
                let column = |i: usize| if mirrored { last - i } else { i };
                let line = |i: usize| if upside_down { last - i } else { i };
                state.blend_by(&place, ink, &corner.mask, corner.size, column, line);
            }
        }
        let between = |left, top, right, bottom| Area { left, top, right, bottom };
        if line > 0.0 {
            let w = line.round() as i32;
            state.fill(&between(left + size, top, right - size, top + w), ink);
            state.fill(&between(left + size, bottom - w, right - size, bottom), ink);
            state.fill(&between(left, top + size, left + w, bottom - size), ink);
            state.fill(&between(right - w, top + size, right, bottom - size), ink);
        } else {
            state.fill(&between(left + size, top, right - size, top + size), ink);
            state.fill(&between(left, top + size, right, bottom - size), ink);
            state.fill(&between(left + size, bottom - size, right - size, bottom), ink);
        }
    }
    /// From pixels to DIPs.
    fn back(&self, a: &Area) -> Rect {
        let (x, y) = self.device.state.borrow().origin;
        let of = |v: i32, origin: f32| (v as f32 - origin) / self.scale;
        rect(of(a.left, x), of(a.top, y), a.width() as f32 / self.scale, a.height() as f32 / self.scale)
    }
    /// `r` is the middle of the line.
    fn outline(&self, r: &Rect, radius: f32, width: f32, c: Color) {
        let join = if radius > 0.0 { Join::Round } else { Join::Miter };
        let mut stroke = Stroke::new(width);
        stroke.join(join).cap(Cap::Butt);
        self.device.path(&around(r, radius).0, stroke, self.scale, ink(c));
    }
    /// Inside `r`, one hairline wide.
    pub fn stroke(&self, r: Rect, c: Color, radius: f32) {
        self.stroke_wide(r, c, radius, 0.0);
    }
    pub fn stroke_wide(&self, r: Rect, c: Color, radius: f32, width: f32) {
        if r.is_empty() || c.a <= 0.0 {
            return;
        }
        let w = if width > 0.0 { (width * self.scale).round().max(1.0) / self.scale } else { self.hairline() };
        let s = self.snap_rect(&r);
        let radius = radius.min(s.w / 2.0).min(s.h / 2.0).max(0.0);
        match self.whole(&s) {
            Some(area) => self.with_corners(&area, radius * self.scale, (w * self.scale).round(), c),
            None => self.outline(&s.inset(w / 2.0), (radius - w / 2.0).max(0.0), w, c),
        }
    }
    /// A dashed outline, for places where something can be put.
    pub fn dashes(&self, r: Rect, c: Color, radius: f32, width: f32) {
        let s = self.snap_rect(&r).inset(0.5);
        let dashes = [5.0 * width, 4.0 * width];
        let mut stroke = Stroke::new(width);
        stroke.join(Join::Round).cap(Cap::Butt).dash(&dashes, 0.0);
        self.device.path(&around(&s, radius).0, stroke, self.scale, ink(c));
    }
    pub fn hline(&self, x0: f32, x1: f32, y: f32, c: Color) {
        let left = self.snap(x0);
        self.fill_exact(rect(left, self.snap(y), self.snap(x1) - left, self.hairline()), c, 0.0);
    }
    pub fn vline(&self, x: f32, y0: f32, y1: f32, c: Color) {
        let top = self.snap(y0);
        self.fill_exact(rect(self.snap(x), top, self.hairline(), self.snap(y1) - top), c, 0.0);
    }
    pub fn circle(&self, centre: Point, radius: f32, c: Color) {
        let r = rect(centre.x - radius, centre.y - radius, 2.0 * radius, 2.0 * radius);
        self.path(&around(&r, radius), c);
    }
    pub fn ring(&self, centre: Point, radius: f32, c: Color, width: f32) {
        let radius = radius - width / 2.0;
        self.outline(&rect(centre.x - radius, centre.y - radius, 2.0 * radius, 2.0 * radius), radius, width, c);
    }
    /// Starts a figure here, to be filled or only to be followed.
    pub fn pen(&self, from: Point, _filled: bool) -> Pen {
        Pen::begin(from)
    }
    pub fn path(&self, g: &Shape, c: Color) {
        if c.a > 0.0 {
            self.device.path(&g.0, Fill::NonZero, self.scale, ink(c));
        }
    }
    pub fn path_stroke(&self, g: &Shape, c: Color, width: f32, round_start: bool, round_end: bool) {
        let cap = |round| if round { Cap::Round } else { Cap::Butt };
        let mut stroke = Stroke::new(width);
        stroke.join(Join::Round).caps(cap(round_start), cap(round_end));
        if c.a > 0.0 {
            self.device.path(&g.0, stroke, self.scale, ink(c));
        }
    }
    /// The soft shadow under things that float.
    pub fn shadow(&self, r: Rect, radius: f32, blur: f32, dy: f32, opacity: f32) {
        let box_ = self.nearest(&r.moved(0.0, dy));
        if box_.is_empty() || opacity <= 0.0 {
            return;
        }
        let shadow = self.device.shadow(box_.width(), box_.height(), radius * self.scale, blur / 2.0 * self.scale);
        let reach = shadow.reach as i32;
        let area = Area {
            left: box_.left - reach,
            top: box_.top - reach,
            right: box_.right + reach,
            bottom: box_.bottom + reach,
        };
        // The middle is as often there as it takes.
        let place = |i: usize, there: usize, wanted: usize| {
            let half = there / 2;
            if i < half { i } else { half.max((i + there).saturating_sub(wanted)) }
        };
        let (wide, high) = (area.width(), area.height());
        let column = |x: usize| place(x, shadow.width, wide);
        let line = |y: usize| place(y, shadow.height, high);
        let mut state = self.device.state.borrow_mut();
        state.blend_by(&area, ink(Color::black(opacity)), &shadow.mask, shadow.width, column, line);
    }
    /// Keyboard focus ring just outside `r`.
    pub fn focus_ring(&self, r: Rect, radius: f32, opacity: f32) {
        self.stroke_wide(r.inset(-3.0), self[Tok::Focus].alpha(opacity), radius + 3.0, 2.0);
    }

    // ---- text and icons

    /// Draws vertically centred in `r` and returns the width used.
    pub fn text(&self, r: Rect, s: &str, style: impl Into<TextStyle>, c: Color) -> f32 {
        let style = style.into();
        if s.is_empty() || r.w <= 0.0 {
            return 0.0;
        }
        let shaped = self.text_engine.shape(s, style, r.w);
        // The line box has more room above the capitals than below the baseline, which makes text in a control look low; lift
        // it by a fraction of a pixel per size and let the baseline land on a whole pixel.
        let lift = self.text_engine.line_height(style.kind) * 0.03;
        let top = r.y + (r.h - shaped.height) / 2.0 - lift;
        let _clip = style.clip.then(|| self.clip(r));
        self.draw_text(&r, top, &shaped, style, c)
    }
    pub fn text_top(&self, r: Rect, s: &str, style: impl Into<TextStyle>, c: Color) -> f32 {
        if s.is_empty() || r.w <= 0.0 {
            return 0.0;
        }
        let style = style.into();
        let shaped = self.text_engine.shape(s, style, r.w);
        self.draw_text(&r, r.y, &shaped, style, c)
    }
    fn draw_text(&self, r: &Rect, top: f32, shaped: &Shaped, style: TextStyle, c: Color) -> f32 {
        let baseline = self.snap(top + shaped.baseline);
        let left = if style.align == Align::Start { self.snap(r.x) } else { r.x };
        let mut state = self.device.state.borrow_mut();
        let from = (left * self.scale + state.origin.0, baseline * self.scale + state.origin.1);
        self.text_engine.draw(shaped, from, self.scale, c, ink(c), &mut state);
        shaped.width
    }
    pub fn icon(&self, r: Rect, icon: Icon, c: Color) {
        self.icon_sized(r, icon, c, 16.0);
    }
    pub fn icon_sized(&self, r: Rect, icon: Icon, c: Color, size: f32) {
        let size = size * self.text_engine.icon_room();
        let (x, y) = (self.snap(r.x + (r.w - size) / 2.0), self.snap(r.y + (r.h - size) / 2.0));
        let mut state = self.device.state.borrow_mut();
        let from = (x * self.scale + state.origin.0, y * self.scale + state.origin.1);
        self.text_engine.draw_icon(icon, from, size * self.scale, c, ink(c), &mut state);
    }
    /// See `TextEngine::room`.
    pub fn room(&self) -> f32 {
        self.text_engine.room()
    }
    pub fn measure(&self, s: &str, style: impl Into<TextStyle>) -> Size {
        self.text_engine.measure(s, style)
    }
    pub fn measure_in(&self, s: &str, style: impl Into<TextStyle>, max_width: f32) -> Size {
        self.text_engine.measure_in(s, style, max_width)
    }

    // ---- scoped state

    #[must_use]
    pub fn clip(&self, r: Rect) -> Scope {
        let area = self.nearest(&self.snap_rect(&r));
        let mut state = self.device.state.borrow_mut();
        let before = state.clip;
        state.clip = before.common(&area);
        drop(state);
        self.scope(What::Clip(before))
    }
    /// What comes now is drawn over what is there, and most of it taken back in the end. That gives the same pixels as a picture of its
    /// own that is laid over the rest.
    #[must_use]
    pub fn layer(&self, opacity: f32, bounds: Rect) -> Scope {
        if opacity >= 0.999 {
            return self.scope(What::Nothing);
        }
        let area = self.nearest(&bounds);
        let mut state = self.device.state.borrow_mut();
        let clip = state.clip;
        state.clip = clip.common(&area);
        let before = state.copy(&area);
        drop(state);
        self.scope(What::Layer { clip, before, strength: (opacity.max(0.0) * 256.0).round() as u32 })
    }
    /// Everything outside of `r` with its round corners is cut off, with smooth edges.
    #[must_use]
    pub fn within(&self, r: Rect, radius: f32) -> Scope {
        let whole = self.nearest(&r);
        let radius = (radius * self.scale).min(whole.width() as f32 / 2.0).min(whole.height() as f32 / 2.0);
        let size = radius.max(0.0).ceil() as i32;
        let mut state = self.device.state.borrow_mut();
        let clip = state.clip;
        state.clip = clip.common(&whole);
        // Only the corners differ.
        let before = if 2 * size > whole.right - whole.left || 2 * size > whole.bottom - whole.top {
            vec![state.copy(&whole)]
        } else {
            let (right, bottom) = (whole.right - size, whole.bottom - size);
            let corners =
                [(whole.left, whole.top), (right, whole.top), (whole.left, bottom), (right, bottom)].into_iter();
            corners.map(|(left, top)| state.copy(&Area { left, top, right: left + size, bottom: top + size })).collect()
        };
        drop(state);
        self.scope(What::Within { clip, whole, radius: radius.max(0.0), before })
    }
    /// All that follows lies so much further to the right and further down.
    #[must_use]
    pub fn moved(&self, dx: f32, dy: f32) -> Scope {
        let mut state = self.device.state.borrow_mut();
        let before = state.origin;
        state.origin = (before.0 + dx * self.scale, before.1 + dy * self.scale);
        drop(state);
        self.scope(What::Moved(before))
    }
    fn scope(&self, what: What) -> Scope {
        Scope { device: self.device.clone(), what }
    }
}

enum What {
    Nothing,
    Clip(Area),
    Layer { clip: Area, before: Saved, strength: u32 },
    Within { clip: Area, whole: Area, radius: f32, before: Vec<Saved> },
    Moved((f32, f32)),
}
/// Takes a clip, a layer or a shift back at its end.
pub struct Scope {
    device: Rc<Device>,
    what: What,
}
impl Drop for Scope {
    fn drop(&mut self) {
        // while the code unwinds somebody may still be drawing
        let Ok(mut state) = self.device.state.try_borrow_mut() else { return };
        match &self.what {
            What::Nothing => {}
            What::Clip(before) => state.clip = *before,
            What::Layer { clip, before, strength } => {
                state.fade(before, *strength);
                state.clip = *clip;
            }
            What::Within { clip, whole, radius, before } => {
                let corner = self.device.corner(*radius, 0.0);
                let (wide, high, size) = (whole.width(), whole.height(), corner.size);
                let kept = |x: usize, y: usize| {
                    let (x, y) = (x.min(wide - 1 - x), y.min(high - 1 - y));
                    if x < size && y < size { corner.mask[y * size + x] } else { 255 }
                };
                before.iter().for_each(|before| state.restore(before, whole, kept));
                state.clip = *clip;
            }
            What::Moved(before) => state.origin = *before,
        }
    }
}
