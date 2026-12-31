//! Text on Linux: shaped by cosmic-text, drawn from its pictures of the letters. The lines have the size they have on Windows, where
//! everything was laid out with Segoe UI, whatever font there is.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use cosmic_text::fontdb::{Database, ID, Source};
use cosmic_text::{
    Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FeatureTag, FontFeatures, FontSystem, LayoutGlyph, Metrics,
    Shaping, SwashCache, SwashContent, Weight, Wrap,
};

use super::density;
use super::device::{Area, Ink, Result, State};
use super::icons::Icon;
pub use super::style::{Align, TextStyle, Type};
use super::theme::Color;
use crate::base::geom::{Size, size};
use crate::base::words::{self, Language};

/// Those that look like the original come first.
const FAMILIES: [&str; 8] =
    ["Segoe UI Variable Text", "Segoe UI", "Selawik", "Noto Sans", "Open Sans", "Inter", "Cantarell", "DejaVu Sans"];
/// Of small letters, as a part of the size, in Segoe UI. Other fonts are made to look as large, and are about as wide then.
const X_HEIGHT: f32 = 0.5;
/// Of a line in Segoe UI, as a part of the size.
const LINE_HEIGHT: f32 = 1.33;
const BASELINE: f32 = 1.079;

/// Weight, size, and size in the compact look.
const RAMP: [(Weight, f32, f32); Type::COUNT] = [
    (Weight::LIGHT, 56.0, 46.0),
    (Weight::SEMIBOLD, 28.0, 24.0),
    (Weight::SEMIBOLD, 18.0, 17.0),
    (Weight::NORMAL, 14.0, 14.0),
    (Weight::SEMIBOLD, 14.0, 14.0),
    (Weight::NORMAL, 13.0, 13.0),
    (Weight::SEMIBOLD, 13.0, 13.0),
    (Weight::NORMAL, 12.0, 12.0),
    (Weight::SEMIBOLD, 12.0, 12.0),
];

/// Letters that belong together.
#[derive(Clone, Copy)]
struct Cluster {
    /// In UTF-16 units.
    start: usize,
    length: usize,
    x: f32,
    width: f32,
    leftwards: bool,
}
impl Cluster {
    fn begin(&self) -> f32 {
        if self.leftwards { self.x + self.width } else { self.x }
    }
    fn end(&self) -> f32 {
        if self.leftwards { self.x } else { self.x + self.width }
    }
}

pub struct Shaped {
    /// With the top of their line.
    glyphs: Vec<(LayoutGlyph, f32)>,
    /// In the order of the text.
    clusters: Vec<Cluster>,
    pub width: f32,
    pub height: f32,
    pub baseline: f32,
    /// How much thicker its strokes get, as a part of the size.
    heavier: f32,
    text: String,
    used: Cell<u64>,
}
impl Shaped {
    /// Where the character at this place (in UTF-16 units) begins.
    pub fn x_of(&self, index: usize) -> f32 {
        let of = self.clusters.iter().find(|c| index < c.start + c.length);
        of.map(Cluster::begin).or_else(|| self.clusters.last().map(Cluster::end)).unwrap_or(0.0)
    }
    /// The gap between two characters that is next to `x`, in UTF-16 units.
    pub fn hit(&self, x: f32) -> usize {
        let far = |c: &Cluster| (c.x - x).max(x - c.x - c.width).max(0.0);
        let nearest = self.clusters.iter().filter(|c| c.width > 0.0).min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.map_or(0, |c| {
            let behind = (x > c.x + c.width / 2.0) != c.leftwards;
            c.start + if behind { c.length } else { 0 }
        })
    }
    /// What belongs together: how many UTF-16 units and how wide. None if that is not known.
    pub fn clusters(&self) -> Option<Vec<(usize, f32)>> {
        Some(self.clusters.iter().map(|c| (c.length, c.width)).collect())
    }
    /// Left edge and width of all that these UTF-16 units cover.
    pub fn stretches(&self, at: usize, length: usize) -> Vec<(f32, f32)> {
        let mut found: Vec<(f32, f32)> = Vec::new();
        for c in self.clusters.iter().filter(|c| c.start < at + length && at < c.start + c.length) {
            match found.last_mut() {
                Some((x, width)) if (*x + *width - c.x).abs() < 0.01 => *width += c.width,
                Some((x, width)) if (c.x + c.width - *x).abs() < 0.01 => (*x, *width) = (c.x, *width + c.width),
                _ => found.push((c.x, c.width)),
            }
        }
        found
    }
}

struct Fonts {
    system: FontSystem,
    pictures: SwashCache,
}
pub struct TextEngine {
    fonts: RefCell<Fonts>,
    /// The language of the system, for all that the app itself does not say.
    locale: String,
    family: String,
    /// Many families have nothing between medium and bold.
    has_semibold: bool,
    /// What sizes are multiplied with, see `X_HEIGHT`.
    shrunk: f32,
    /// Font and height of its baseline, as a part of the size.
    icons: Option<(ID, f32)>,
    cache: RefCell<HashMap<u64, Rc<Shaped>>>,
    /// How much of a pixel is coloured for how much of it that is covered, for each colour.
    curves: RefCell<HashMap<u32, Rc<[u8; 256]>>>,
    frame: Cell<u64>,
    compact: Cell<bool>,
    /// What had to end in an ellipsis, for tests.
    #[cfg(feature = "mock")]
    pub cut_off: RefCell<std::collections::BTreeSet<String>>,
}
pub const UNLIMITED: f32 = 1e6;

impl TextEngine {
    pub fn new() -> Result<Self> {
        let mut system = FontSystem::new();
        let there = |name: &str| system.db().faces().any(|face| face.families.iter().any(|(family, _)| family == name));
        let family = FAMILIES.into_iter().find(|name| there(name)).map(String::from).or_else(|| {
            let face = system.db().faces().find(|face| !face.monospaced)?;
            Some(face.families.first()?.0.clone())
        });
        let nothing = || std::io::Error::other("There are no fonts on this computer.");
        let family = family.ok_or_else(nothing)?;
        let plain = system.db().faces().find(|face| {
            face.weight == Weight::NORMAL
                && face.style == cosmic_text::Style::Normal
                && face.families.iter().any(|(name, _)| *name == family)
        });
        let shrunk = plain.map(|face| face.id).and_then(|id| system.get_font(id, Weight::NORMAL)).map_or(1.0, |font| {
            let m = font.as_swash().metrics(&[]);
            let tall = m.x_height / f32::from(m.units_per_em.max(1));
            if tall > 0.2 { (X_HEIGHT / tall).clamp(0.8, 1.15) } else { 1.0 }
        });
        let has_semibold = system
            .db()
            .faces()
            .any(|face| face.weight == Weight::SEMIBOLD && face.families.iter().any(|(name, _)| *name == family));
        // Only what the app itself draws; no text ever takes a letter from there.
        const ICONS: &[u8] = include_bytes!("../../../../../linux/furl-icons.ttf");
        let icons = system.db_mut().load_font_source(Source::Binary(std::sync::Arc::new(ICONS)));
        let icons = icons.first().copied().and_then(|id| {
            let m = system.get_font(id, Weight::NORMAL)?.as_swash().metrics(&[]);
            Some((id, m.ascent / (m.ascent + m.descent)))
        });
        Ok(Self {
            locale: system.locale().into(),
            fonts: RefCell::new(Fonts { system, pictures: SwashCache::new() }),
            family,
            has_semibold,
            shrunk,
            icons,
            cache: RefCell::default(),
            curves: RefCell::default(),
            frame: Cell::new(1),
            compact: Cell::new(false),
            #[cfg(feature = "mock")]
            cut_off: RefCell::default(),
        })
    }
    /// Whatever has been measured before is wrong afterwards.
    pub fn use_compact(&self, on: bool) {
        if self.compact.replace(on) != on {
            self.cache.borrow_mut().clear();
        }
    }
    /// After another language has been chosen. Chinese and Japanese write some characters differently, and the font for them is taken by this.
    pub fn language_changed(&self) {
        let locale = if words::spoken() == Language::English { &self.locale } else { words::spoken().code() };
        let system = &mut self.fonts.borrow_mut().system;
        if system.locale() != locale {
            let nothing = FontSystem::new_with_locale_and_db(String::new(), Database::new());
            let (_, fonts) = std::mem::replace(system, nothing).into_locale_and_db();
            *system = FontSystem::new_with_locale_and_db(locale.into(), fonts);
        }
        self.cache.borrow_mut().clear();
    }
    /// How much more of the layout text needs than in the normal look.
    pub fn room(&self) -> f32 {
        if self.compact.get() { density::ROOM } else { 1.0 }
    }
    /// The same for icons.
    pub fn icon_room(&self) -> f32 {
        if self.compact.get() { density::ICONS } else { 1.0 }
    }
    /// In units of the layout.
    fn size_of(&self, kind: Type) -> f32 {
        let (_, normal, compact) = RAMP[kind as usize];
        if self.compact.get() { density::seen_as(compact) } else { normal }
    }
    pub fn line_height(&self, kind: Type) -> f32 {
        self.size_of(kind) * LINE_HEIGHT
    }

    pub fn shape(&self, text: &str, style: impl Into<TextStyle>, max_width: f32) -> Rc<Shaped> {
        let style = style.into();
        let max_width = ((max_width * 4.0).round() / 4.0).clamp(0.0, UNLIMITED);
        // Most texts fit. Then it does not matter how much room there is, and nothing is shaped anew when a window or a column gets another width.
        if style.align == Align::Start && !style.wrap && !style.clip && max_width < UNLIMITED {
            let natural = self.shape(text, TextStyle { clip: true, ..style }, UNLIMITED);
            if natural.width <= max_width {
                return natural;
            }
        }
        let mut key = DefaultHasher::new();
        (text, style, max_width.to_bits()).hash(&mut key);
        let key = key.finish();
        if let Some(shaped) = self.cache.borrow().get(&key).filter(|s| s.text == text) {
            shaped.used.set(self.frame.get());
            return shaped.clone();
        }
        let mut shaped = self.shape_anew(text, style, max_width);
        if !style.clip && !style.wrap && shaped.width > max_width + 0.01 {
            shaped = self.shorten(text, style, max_width, &shaped);
            #[cfg(feature = "mock")]
            self.cut_off.borrow_mut().insert(text.into());
        }
        if style.align != Align::Start && max_width < UNLIMITED {
            align(&mut shaped, style.align, max_width);
        }
        shaped.text = text.into();
        shaped.used.set(self.frame.get());
        let shaped = Rc::new(shaped);
        self.cache.borrow_mut().insert(key, shaped.clone());
        shaped
    }
    /// As much from the beginning as there is room for, and three dots.
    fn shorten(&self, text: &str, style: TextStyle, max_width: f32, whole: &Shaped) -> Shaped {
        let room = max_width - self.shape_anew("\u{2026}", style, UNLIMITED).width;
        let (mut used, mut units) = (0.0, 0);
        for c in &whole.clusters {
            used += c.width;
            if used > room {
                break;
            }
            units = c.start + c.length;
        }
        let mut left = units;
        let kept = text.chars().take_while(|c| {
            let fits = left >= c.len_utf16();
            left = left.saturating_sub(c.len_utf16());
            fits
        });
        let short: String = kept.chain(['\u{2026}']).collect();
        self.shape_anew(&short, style, UNLIMITED)
    }
    fn shape_anew(&self, text: &str, style: TextStyle, max_width: f32) -> Shaped {
        let (mut weight, normal, _) = RAMP[style.kind as usize];
        let size = self.size_of(style.kind);
        // Large letters of others are heavier than those of Segoe UI and Selawik anyway, small ones get what is missing.
        let mut heavier = 0.0;
        if weight == Weight::SEMIBOLD && (!self.has_semibold || normal >= 18.0 && !self.family.starts_with("Se")) {
            weight = Weight::MEDIUM;
            heavier = if normal < 18.0 { 0.024 } else { 0.02 };
        }
        let line_height = self.line_height(style.kind);
        let mut attrs = Attrs::new().family(Family::Name(&self.family)).weight(weight);
        if style.tabular {
            let mut features = FontFeatures::new();
            features.enable(FeatureTag::new(b"tnum"));
            attrs = attrs.font_features(features);
        }
        let system = &mut self.fonts.borrow_mut().system;
        let mut buffer = Buffer::new(system, Metrics::new(size * self.shrunk, line_height));
        buffer.set_wrap(if style.wrap { Wrap::WordOrGlyph } else { Wrap::None });
        buffer.set_size(style.wrap.then_some(max_width), None);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);

        // How many UTF-16 units lie in front of each byte. Lines count their bytes anew.
        let mut units = Vec::with_capacity(text.len() + 1);
        let mut before = 0;
        for c in text.chars() {
            units.extend(std::iter::repeat_n(before, c.len_utf8()));
            before += c.len_utf16();
        }
        units.push(before);
        let mut starts = Vec::new();
        let mut at = 0;
        for line in buffer.lines.iter() {
            starts.push(at);
            at += line.text().len() + line.ending().as_str().len();
        }

        let (mut glyphs, mut clusters) = (Vec::new(), Vec::<Cluster>::new());
        let (mut width, mut lines) = (0.0f32, 0);
        for run in buffer.layout_runs() {
            lines += 1;
            let unit = |byte: usize| units[(starts[run.line_i] + byte).min(text.len())];
            for g in run.glyphs {
                width = width.max(g.x + g.w);
                let (start, end) = (unit(g.start), unit(g.end));
                match clusters.last_mut() {
                    Some(c) if c.start == start => {
                        let right = (c.x + c.width).max(g.x + g.w);
                        c.x = c.x.min(g.x);
                        c.width = right - c.x;
                    }
                    _ => clusters.push(Cluster {
                        start,
                        length: end - start,
                        x: g.x,
                        width: g.w,
                        leftwards: g.level.is_rtl(),
                    }),
                }
                glyphs.push((g.clone(), run.line_top));
            }
        }
        clusters.sort_by_key(|c| c.start);
        Shaped {
            glyphs,
            clusters: without_gaps(clusters, before),
            width,
            height: lines.max(1) as f32 * line_height,
            baseline: size * BASELINE,
            heavier,
            text: String::new(),
            used: Cell::new(0),
        }
    }
    pub fn measure_in(&self, text: &str, style: impl Into<TextStyle>, max_width: f32) -> Size {
        let s = self.shape(text, style, max_width);
        size(s.width.ceil(), s.height.ceil())
    }
    pub fn measure(&self, text: &str, style: impl Into<TextStyle>) -> Size {
        self.measure_in(text, style, UNLIMITED)
    }

    /// `at`: where the first baseline begins, in pixels.
    pub(super) fn draw(&self, text: &Shaped, at: (f32, f32), scale: f32, c: Color, ink: Ink, state: &mut State) {
        let curve = self.curve(c);
        let fonts = &mut *self.fonts.borrow_mut();
        for (g, top) in &text.glyphs {
            let place = (
                at.0 + (g.x + g.font_size * g.x_offset) * scale,
                at.1 + (top + g.y - g.font_size * g.y_offset) * scale,
            );
            let (key, x, y) =
                CacheKey::new(g.font_id, g.glyph_id, g.font_size * scale, place, g.font_weight, g.cache_key_flags);
            fonts.stamp(key, x, y, text.heavier * g.font_size * scale, &curve, ink, state);
        }
    }
    /// Whether there is more to see than an empty box.
    #[cfg(feature = "dev")]
    pub fn has_icon(&self, icon: Icon) -> bool {
        let Some((id, _)) = self.icons.filter(|_| icon.is_some()) else { return true };
        let font = self.fonts.borrow_mut().system.get_font(id, Weight::NORMAL);
        font.is_none_or(|font| font.as_swash().charmap().map(u32::from(icon.0)) != 0)
    }
    /// `at`: the top left corner of its box, in pixels, like `size`.
    pub(super) fn draw_icon(&self, icon: Icon, at: (f32, f32), size: f32, c: Color, ink: Ink, state: &mut State) {
        let Some((id, ascent)) = self.icons.filter(|_| icon.is_some()) else { return };
        let curve = self.curve(c);
        let fonts = &mut *self.fonts.borrow_mut();
        let Some(font) = fonts.system.get_font(id, Weight::NORMAL) else { return };
        let glyph = font.as_swash().charmap().map(u32::from(icon.0));
        let place = (at.0, at.1 + size * ascent);
        let (key, x, y) = CacheKey::new(id, glyph, size, place, Weight::NORMAL, CacheKeyFlags::empty());
        fonts.stamp(key, x, y, 0.0, &curve, ink, state);
    }
    /// What DirectWrite does by default to text without ClearType: more contrast, and a correction because colours are mixed as if they
    /// were amounts of light.
    fn curve(&self, c: Color) -> Rc<[u8; 256]> {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
        let key = byte(c.r) << 16 | byte(c.g) << 8 | byte(c.b);
        let mut curves = self.curves.borrow_mut();
        if curves.len() > 1000 {
            curves.clear();
        }
        curves.entry(key).or_insert_with(|| Rc::new(curve_for(c))).clone()
    }

    /// Drops lines that have not been used for a while.
    pub fn end_frame(&self) {
        let frame = self.frame.get() + 1;
        self.frame.set(frame);
        let mut cache = self.cache.borrow_mut();
        // Scrolling a list touches a lot of text once; keep a few seconds' worth and sweep rarely.
        if cache.len() > 3000 {
            cache.retain(|_, s| s.used.get() + 120 >= frame);
        }
        if cache.len() > 12000 {
            cache.clear();
        }
        let pictures = &mut self.fonts.borrow_mut().pictures.image_cache;
        if pictures.len() > 20000 {
            pictures.clear();
        }
    }
}
/// Characters without a picture of their own belong to somebody as well, or counting would go wrong.
fn without_gaps(clusters: Vec<Cluster>, units: usize) -> Vec<Cluster> {
    let mut all = Vec::with_capacity(clusters.len());
    let mut at = 0;
    let mut x = 0.0;
    for c in clusters {
        if c.start > at {
            all.push(Cluster { start: at, length: c.start - at, x, width: 0.0, leftwards: false });
        }
        // Two of them may share letters; the first one has them then.
        let length = (c.start + c.length).saturating_sub(at.max(c.start));
        if length > 0 {
            all.push(Cluster { start: at.max(c.start), length, ..c });
        }
        at = at.max(c.start + c.length);
        x = c.end();
    }
    if units > at {
        all.push(Cluster { start: at, length: units - at, x, width: 0.0, leftwards: false });
    }
    all
}
fn align(shaped: &mut Shaped, align: Align, max_width: f32) {
    let mut from = 0;
    while from < shaped.glyphs.len() {
        let top = shaped.glyphs[from].1;
        let line = shaped.glyphs[from..].iter_mut().take_while(|g| g.1 == top);
        let line: Vec<_> = line.map(|g| &mut g.0).collect();
        // blanks at the end of a line do not count
        let right = line.iter().map(|g| g.x + g.w).fold(0.0, f32::max);
        let left = max_width - right;
        let shift = if align == Align::Centre { left / 2.0 } else { left };
        from += line.len();
        line.into_iter().for_each(|g| g.x += shift);
        if from == shaped.glyphs.len() {
            shaped.clusters.iter_mut().for_each(|c| c.x += shift);
        }
    }
}
fn curve_for(c: Color) -> [u8; 256] {
    // for a gamma of 1.8
    const G: [f32; 4] = [0.1469 / 4.0, -0.8911 / 4.0, 1.4644 / 4.0, -0.3234 / 4.0];
    const CONTRAST: f32 = 1.0;
    let part = |v: f32| v.clamp(0.0, 1.0);
    // light text on something dark needs less of it
    let k = CONTRAST * part((c.r * 0.30 + c.g * 0.59 + c.b * 0.11) * -4.0 + 3.0);
    let light = c.r * 0.25 + c.g * 0.5 + c.b * 0.25;
    std::array::from_fn(|i| {
        let a = i as f32 / 255.0;
        let a = a * (k + 1.0) / (a * k + 1.0);
        let more = a * (1.0 - a) * ((G[0] * light + G[1]) * a + (G[2] * light + G[3]));
        (part(a + more) * 255.0).round() as u8
    })
}
/// Every row of the mask together with itself, `by` pixels further right; it gets one pixel wider for each that begins.
fn thicken(mask: &[u8], wide: usize, by: f32) -> (Vec<u8>, usize) {
    let (mut mask, mut wide, mut left) = (mask.to_vec(), wide, by);
    while left > 0.01 && wide > 0 {
        let part = (left.min(1.0) * 256.0) as i32;
        let mut out = Vec::with_capacity(mask.len() + mask.len() / wide);
        for row in mask.chunks_exact(wide) {
            let mut before = 0;
            for &here in row.iter().chain([&0]) {
                let here = i32::from(here);
                out.push((here + ((before - here).max(0) * part >> 8)) as u8);
                before = here;
            }
        }
        (mask, wide, left) = (out, wide + 1, left - 1.0);
    }
    (mask, wide)
}
impl Fonts {
    #[allow(clippy::too_many_arguments)]
    fn stamp(&mut self, key: CacheKey, x: i32, y: i32, heavier: f32, curve: &[u8; 256], ink: Ink, state: &mut State) {
        let Some(picture) = self.pictures.get_image(&mut self.system, key) else { return };
        let (left, top) = (x + picture.placement.left, y - picture.placement.top);
        let (wide, high) = (picture.placement.width as i32, picture.placement.height as i32);
        let mut area = Area { left, top, right: left + wide, bottom: top + high };
        if area.common(&state.clip).is_empty() {
            return;
        }
        match picture.content {
            SwashContent::Mask => {
                let (mut covered, wide) = thicken(&picture.data, wide as usize, heavier);
                area.right = left + wide as i32;
                covered.iter_mut().for_each(|a| *a = curve[usize::from(*a)]);
                state.blend(&area, &covered, wide, ink);
            }
            // straight RGBA
            SwashContent::Color | SwashContent::SubpixelMask => {
                let premultiplied = |&[r, g, b, a]: &[u8; 4]| {
                    let part = |v: u8| (u32::from(v) * u32::from(a) + 127) / 255;
                    u32::from(a) << 24 | part(r) << 16 | part(g) << 8 | part(b)
                };
                let pixels: Vec<u32> = picture.data.as_chunks().0.iter().map(premultiplied).collect();
                state.stamp(&area, &pixels, ink.strength);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_in_text() {
        let engine = TextEngine::new().unwrap();
        let shaped = engine.shape("a\u{1F600}bc", Type::Body, UNLIMITED);
        let clusters = shaped.clusters().unwrap();
        assert_eq!(clusters.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2, 1, 1]);
        assert!((clusters.iter().map(|c| c.1).sum::<f32>() - shaped.width).abs() < 0.1);
        for i in [0, 1, 3, 4, 5] {
            assert_eq!(shaped.hit(shaped.x_of(i) + 0.1), i, "{i}");
        }
        assert_eq!((shaped.hit(-50.0), shaped.hit(1e5)), (0, 5));
        let [(x, wide)] = shaped.stretches(3, 2)[..] else { panic!("one stretch") };
        assert!((x - shaped.x_of(3)).abs() < 0.01 && (x + wide - shaped.x_of(5)).abs() < 0.01);
        let empty = engine.shape("", Type::Body, UNLIMITED);
        assert_eq!((empty.x_of(0), empty.hit(5.0), empty.width), (0.0, 0, 0.0));
        assert!(empty.height > 18.0);
    }

    #[test]
    fn compact_and_back() {
        let engine = TextEngine::new().unwrap();
        let (wide, high) = (engine.measure("Furl here", Type::Body).w, engine.line_height(Type::Body));
        engine.use_compact(true);
        assert!(engine.room() > 1.0 && engine.icon_room() > 1.0);
        let more = engine.shape("Furl here", Type::Body, UNLIMITED).width / wide;
        assert!((more - engine.room()).abs() < 0.05, "{more}: what was measured before does not count");
        assert!((engine.line_height(Type::Body) / high - engine.room()).abs() < 0.001);
        engine.use_compact(false);
        assert_eq!((engine.measure("Furl here", Type::Body).w, engine.room()), (wide, 1.0));
    }

    #[test]
    fn too_long_or_wrapped() {
        let engine = TextEngine::new().unwrap();
        let text = "A sentence that is a good deal longer than the room for it";
        let whole = engine.measure(text, Type::Body);
        let short = engine.shape(text, Type::Body, 100.0);
        assert!(short.width <= 100.0 && short.width > 80.0, "{}", short.width);
        let clipped = engine.shape(text, Type::Body.clipped(), 100.0);
        assert_eq!(clipped.width.ceil(), whole.w);
        let wrapped = engine.shape(text, Type::Body.wrapped(), 100.0);
        assert!(wrapped.width <= 101.0 && wrapped.height > 3.0 * whole.h);
        let end = engine.shape("12", Type::Body.end(), 100.0);
        assert!((end.x_of(2) - 100.0).abs() < 0.1);
    }
}
