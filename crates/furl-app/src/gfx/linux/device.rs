//! What takes the place of Direct2D on Linux: pixels in memory, and the few ways in which something gets there. The window hands them
//! to the compositor as they are, so nothing of this asks for a graphics card.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use zeno::{Command, Mask, Scratch, Style, Transform};

pub type Result<T> = std::io::Result<T>;

/// Pixels as premultiplied BGRA, top row first.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

/// Whole pixels, from the left and top edge up to the right and bottom one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl Area {
    pub fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }
    pub fn common(&self, o: &Area) -> Area {
        Area {
            left: self.left.max(o.left),
            top: self.top.max(o.top),
            right: self.right.min(o.right),
            bottom: self.bottom.min(o.bottom),
        }
    }
    pub fn width(&self) -> usize {
        (self.right - self.left).max(0) as usize
    }
    pub fn height(&self) -> usize {
        (self.bottom - self.top).max(0) as usize
    }
}

/// An opaque colour, and how much of it there is, up to 256.
#[derive(Clone, Copy)]
pub struct Ink {
    pub color: u32,
    pub strength: u32,
}
/// So much (up to 256) of `over`, the rest of `under`.
#[inline(always)]
fn mix(under: u32, over: u32, share: u32) -> u32 {
    const PAIRS: u32 = 0x00FF_00FF;
    let (rest, half) = (256 - share, 0x0080_0080);
    let low = ((under & PAIRS) * rest + (over & PAIRS) * share + half) >> 8 & PAIRS;
    let high = ((under >> 8 & PAIRS) * rest + (over >> 8 & PAIRS) * share + half) & !PAIRS;
    high | low
}
/// Of a byte that says how much of a pixel is covered: 255 is all of it.
#[inline(always)]
fn share(covered: u8, strength: u32) -> u32 {
    let covered = u32::from(covered) + u32::from(covered >> 7);
    (covered * strength + 128) >> 8
}

#[derive(Default)]
pub struct State {
    pub image: Image,
    /// Nothing is drawn outside.
    pub clip: Area,
    /// Where the origin lies, in pixels.
    pub origin: (f32, f32),
}
impl State {
    fn all(&self) -> Area {
        Area { left: 0, top: 0, right: self.image.width as i32, bottom: self.image.height as i32 }
    }
    /// The part of a row between these two columns, which lie in the picture.
    fn row(&mut self, y: i32, left: i32, right: i32) -> &mut [u32] {
        let start = y as usize * self.image.width as usize;
        &mut self.image.pixels[start + left as usize..start + right as usize]
    }
    pub fn clear(&mut self, pixel: u32) {
        let a = self.clip;
        for y in a.top..a.bottom {
            self.row(y, a.left, a.right).fill(pixel);
        }
    }
    pub fn fill(&mut self, area: &Area, ink: Ink) {
        let a = area.common(&self.clip);
        if a.is_empty() {
            return;
        }
        for y in a.top..a.bottom {
            let row = self.row(y, a.left, a.right);
            if ink.strength >= 256 {
                row.fill(ink.color);
            } else {
                row.iter_mut().for_each(|p| *p = mix(*p, ink.color, ink.strength));
            }
        }
    }
    /// `mask` has one byte for each pixel of `area`, `wide` of them in a row.
    pub fn blend(&mut self, area: &Area, mask: &[u8], wide: usize, ink: Ink) {
        let a = area.common(&self.clip);
        if a.is_empty() {
            return;
        }
        let skipped = (a.left - area.left) as usize;
        for y in a.top..a.bottom {
            let from = (y - area.top) as usize * wide + skipped;
            let covered = &mask[from..from + a.width()];
            for (p, &c) in self.row(y, a.left, a.right).iter_mut().zip(covered) {
                *p = mix(*p, ink.color, share(c, ink.strength));
            }
        }
    }
    /// The same for a mask that another one is looked up in: both functions say where.
    pub fn blend_by(
        &mut self, area: &Area, ink: Ink, mask: &[u8], wide: usize, column: impl Fn(usize) -> usize,
        line: impl Fn(usize) -> usize,
    ) {
        let a = area.common(&self.clip);
        if a.is_empty() {
            return;
        }
        for y in a.top..a.bottom {
            let covered = &mask[line((y - area.top) as usize) * wide..][..wide];
            for (x, p) in (a.left..a.right).zip(self.row(y, a.left, a.right)) {
                *p = mix(*p, ink.color, share(covered[column((x - area.left) as usize)], ink.strength));
            }
        }
    }
    /// A small picture, premultiplied like this one.
    pub fn stamp(&mut self, area: &Area, pixels: &[u32], strength: u32) {
        let a = area.common(&self.clip);
        if a.is_empty() {
            return;
        }
        let (wide, skipped) = (area.width(), (a.left - area.left) as usize);
        for y in a.top..a.bottom {
            let from = (y - area.top) as usize * wide + skipped;
            let stamp = &pixels[from..from + a.width()];
            for (p, &over) in self.row(y, a.left, a.right).iter_mut().zip(stamp) {
                let over = mix(0, over, strength);
                let alpha = over >> 24;
                *p = mix(*p, 0, alpha + (alpha >> 7)).wrapping_add(over);
            }
        }
    }
    pub fn copy(&mut self, area: &Area) -> Saved {
        let area = area.common(&self.clip);
        let mut pixels = Vec::new();
        if !area.is_empty() {
            pixels.reserve(area.width() * area.height());
            for y in area.top..area.bottom {
                pixels.extend_from_slice(self.row(y, area.left, area.right));
            }
        }
        Saved { area, pixels }
    }
    /// Brings back what was there before: all but this much of what has been drawn over it.
    pub fn fade(&mut self, before: &Saved, strength: u32) {
        let a = before.area;
        for (y, before) in (a.top..a.bottom).zip(before.pixels.chunks(a.width().max(1))) {
            for (p, &old) in self.row(y, a.left, a.right).iter_mut().zip(before) {
                *p = mix(old, *p, strength);
            }
        }
    }
    /// The same, with a mask of what is to stay: `kept(x, y)` counts from the corner of `whole`.
    pub fn restore(&mut self, before: &Saved, whole: &Area, kept: impl Fn(usize, usize) -> u8) {
        let a = before.area;
        for (y, before) in (a.top..a.bottom).zip(before.pixels.chunks(a.width().max(1))) {
            for ((x, p), &old) in (a.left..a.right).zip(self.row(y, a.left, a.right)).zip(before) {
                let kept = kept((x - whole.left) as usize, (y - whole.top) as usize);
                *p = mix(old, *p, share(kept, 256));
            }
        }
    }
}
/// What something is about to be drawn over.
pub struct Saved {
    area: Area,
    pixels: Vec<u32>,
}

/// One round corner, top left, with a side of `size` pixels.
pub struct Corner {
    pub size: usize,
    pub mask: Vec<u8>,
}
/// A blurred box, no larger than it has to be: what is missing in the middle is like its neighbours.
pub struct Shadow {
    pub width: usize,
    pub height: usize,
    /// How far it reaches over the edges of the box.
    pub reach: usize,
    pub mask: Vec<u8>,
}

#[derive(Default)]
pub struct Device {
    pub state: RefCell<State>,
    scratch: RefCell<(Scratch, Vec<u8>)>,
    corners: RefCell<HashMap<(u32, u32), Rc<Corner>>>,
    shadows: RefCell<HashMap<(usize, usize, u32, u32), Rc<Shadow>>>,
}
impl Device {
    /// Fills or strokes a path given in DIPs.
    pub fn path<'a>(&self, path: &'a [Command], style: impl Into<Style<'a>>, scale: f32, ink: Ink) {
        let mut state = self.state.borrow_mut();
        let (scratch, mask) = &mut *self.scratch.borrow_mut();
        let (style, (x, y)) = (style.into(), state.origin);
        let transform = Some(Transform::new(scale, 0.0, 0.0, scale, x, y));
        let bounds = scratch.bounds(path, style, transform);
        let area = Area {
            left: bounds.min.x.floor() as i32,
            top: bounds.min.y.floor() as i32,
            right: bounds.max.x.ceil() as i32,
            bottom: bounds.max.y.ceil() as i32,
        };
        let area = area.common(&state.clip);
        if area.is_empty() {
            return;
        }
        mask.clear();
        mask.resize(area.width() * area.height(), 0);
        Mask::with_scratch(path, scratch)
            .style(style)
            .transform(transform)
            .size(area.width() as u32, area.height() as u32)
            .offset((-area.left as f32, -area.top as f32))
            .render_into(mask, None);
        state.blend(&area, mask, area.width(), ink);
    }
    /// Of a box with this radius in pixels; with `line` only its outline, so many pixels wide.
    pub fn corner(&self, radius: f32, line: f32) -> Rc<Corner> {
        let key = (radius.to_bits(), line.to_bits());
        if let Some(corner) = self.corners.borrow().get(&key) {
            return corner.clone();
        }
        let size = radius.max(line).ceil() as usize;
        let mask = (0..size * size).map(|i| {
            // 16 x 16 places in each pixel
            const STEPS: usize = 16;
            let inside = |radius: f32, from: f32, x: f32, y: f32| {
                let (dx, dy) = (from + radius - x, from + radius - y);
                let straight = x >= from && y >= from && (dx <= 0.0 || dy <= 0.0);
                straight || (dx > 0.0 && dy > 0.0 && dx * dx + dy * dy <= radius * radius)
            };
            let covered = (0..STEPS * STEPS).filter(|p| {
                let place = |at: usize, step: usize| at as f32 + (step as f32 + 0.5) / STEPS as f32;
                let (x, y) = (place(i % size, p % STEPS), place(i / size, p / STEPS));
                inside(radius, 0.0, x, y) && !(line > 0.0 && inside((radius - line).max(0.0), line, x, y))
            });
            (covered.count() * 255 / (STEPS * STEPS)) as u8
        });
        let corner = Rc::new(Corner { size, mask: mask.collect() });
        let mut corners = self.corners.borrow_mut();
        if corners.len() > 500 {
            corners.clear();
        }
        corners.insert(key, corner.clone());
        corner
    }
    /// Of a box of this size, everything in pixels.
    pub fn shadow(&self, width: usize, height: usize, radius: f32, deviation: f32) -> Rc<Shadow> {
        let reach = (deviation * 3.0).ceil() as usize;
        // as large as the parts that differ from each other
        let most = 2 * (reach + radius.ceil() as usize) + 1;
        let (width, height) = (width.min(most), height.min(most));
        let key = (width, height, radius.to_bits(), deviation.to_bits());
        if let Some(shadow) = self.shadows.borrow().get(&key) {
            return shadow.clone();
        }
        let shadow = Rc::new(make_shadow(width, height, radius, deviation, reach));
        let mut shadows = self.shadows.borrow_mut();
        if shadows.len() > 60 {
            shadows.clear();
        }
        shadows.insert(key, shadow.clone());
        shadow
    }
}
fn make_shadow(width: usize, height: usize, radius: f32, deviation: f32, reach: usize) -> Shadow {
    let (wide, high) = (width + 2 * reach, height + 2 * reach);
    let radius = radius.min(width as f32 / 2.0).min(height as f32 / 2.0);
    let mut plain = vec![0.0f32; wide * high];
    for y in 0..height {
        for x in 0..width {
            // how far into a corner the middle of the pixel is
            let into =
                |at: usize, size: usize| (radius - (at as f32 + 0.5).min(size as f32 - at as f32 - 0.5)).max(0.0);
            let (dx, dy) = (into(x, width), into(y, height));
            plain[(y + reach) * wide + x + reach] = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
        }
    }
    let bell: Vec<f32> = (0..=2 * reach)
        .map(|i| {
            let far = (i as f32 - reach as f32) / deviation.max(0.01);
            (-far * far / 2.0).exp()
        })
        .collect();
    let sum: f32 = bell.iter().sum();
    // Across, and turned around while at it: twice brings it back.
    let blur = |from: &[f32], wide: usize, high: usize| {
        let mut to = vec![0.0f32; wide * high];
        let mut row = vec![0.0f32; wide + 2 * reach];
        for y in 0..high {
            row[reach..reach + wide].copy_from_slice(&from[y * wide..(y + 1) * wide]);
            for x in 0..wide {
                let total: f32 = row[x..].iter().zip(&bell).map(|(a, b)| a * b).sum();
                to[x * high + y] = total / sum;
            }
        }
        to
    };
    let blurred = blur(&blur(&plain, wide, high), high, wide);
    let mask = blurred.iter().map(|v| (v * 255.0).round() as u8).collect();
    Shadow { width: wide, height: high, reach, mask }
}

pub struct Gfx {
    device: Rc<Device>,
}
impl Gfx {
    /// There is only one way to draw here, so it does not matter what is asked for.
    pub fn new(_software: bool) -> Result<Self> {
        Ok(Self { device: Rc::default() })
    }
    pub fn ensure(&self) -> Result<Rc<Device>> {
        Ok(self.device.clone())
    }
    /// Has `paint` draw over these pixels, which come back when it is done.
    pub fn draw_on(&self, image: Image, paint: impl FnOnce()) -> Result<Image> {
        let device = self.ensure()?;
        let mut state = State { image, ..Default::default() };
        state.clip = state.all();
        // there may be another picture that somebody is drawing right now
        let before = device.state.replace(state);
        /// Also after a mistake somewhere in a widget.
        struct Back(Rc<Device>, Option<State>);
        impl Drop for Back {
            fn drop(&mut self) {
                if let Some(before) = self.1.take() {
                    self.0.state.replace(before);
                }
            }
        }
        let mut back = Back(device.clone(), Some(before));
        paint();
        let before = back.1.take().unwrap_or_default();
        Ok(device.state.replace(before).image)
    }
}

/// Draws with `paint` into an offscreen bitmap.
pub fn draw_offscreen(gfx: &Gfx, width: u32, height: u32, _dpi: f32, paint: impl FnOnce()) -> Result<Image> {
    gfx.draw_on(Image { width, height, pixels: vec![0; width as usize * height as usize] }, paint)
}
/// The same; on Windows it takes a step more to have the pixels.
pub fn render_offscreen(gfx: &Gfx, width: u32, height: u32, dpi: f32, paint: impl FnOnce()) -> Result<Image> {
    draw_offscreen(gfx, width, height, dpi, paint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing() {
        for under in [0, 0xFFFF_FFFF, 0xFF12_3456, 0x8040_2010] {
            for over in [0xFF00_0000, 0xFFFF_FFFF, 0xFF98_7654] {
                assert_eq!((mix(under, over, 0), mix(under, over, 256)), (under, over));
                assert_eq!(mix(over, over, 77), over);
            }
        }
        assert_eq!((share(0, 256), share(255, 256), share(255, 128)), (0, 256, 128));
        assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 128), 0xFF80_8080);
    }

    /// Outside of the clip nothing changes, wherever something is drawn.
    #[test]
    fn clipping() {
        let gfx = Gfx::new(true).unwrap();
        let device = gfx.ensure().unwrap();
        let drawn = render_offscreen(&gfx, 20, 10, 96.0, || {
            let mut state = device.state.borrow_mut();
            state.clip = Area { left: 5, top: 2, right: 15, bottom: 8 };
            let far = Area { left: -50, top: -50, right: 70, bottom: 60 };
            state.fill(&far, Ink { color: 0xFFFF_FFFF, strength: 256 });
            state.blend(&far, &vec![255; 120 * 110], 120, Ink { color: 0xFF00_00FF, strength: 256 });
        });
        let blue = |x: usize, y: usize| (5..15).contains(&x) && (2..8).contains(&y);
        for (i, &p) in drawn.unwrap().pixels.iter().enumerate() {
            assert_eq!(p, if blue(i % 20, i / 20) { 0xFF00_00FF } else { 0 }, "{i}");
        }
    }

    #[test]
    fn shadows_fade_out() {
        let shadow = Device::default().shadow(400, 300, 10.0, 8.0);
        assert!(shadow.width < 400 && shadow.mask[0] == 0);
        let middle = shadow.mask[shadow.height / 2 * shadow.width + shadow.width / 2];
        assert!(middle >= 253, "{middle}");
        let edge = shadow.mask[shadow.height / 2 * shadow.width + shadow.reach];
        assert!((120..145).contains(&edge), "{edge}");
    }
}
