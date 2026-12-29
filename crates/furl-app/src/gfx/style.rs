//! The small type ramp, and how a line of text is set.
use super::text::{TextEngine, UNLIMITED};

/// The numbers are sizes, the second ones those of the compact look.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    /// 56 or 46, light: the percentage of a running job.
    Huge,
    /// 28 or 23, semibold: view titles.
    Title,
    /// 18 or 16, semibold
    Heading,
    /// 14 or 13
    Body,
    BodyStrong,
    /// 13 or 12: list rows and buttons.
    Row,
    RowStrong,
    /// 12 or 11
    Caption,
    CaptionStrong,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Align {
    Start,
    Centre,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextStyle {
    pub kind: Type,
    pub align: Align,
    pub wrap: bool,
    /// Digits of equal width, for numbers that change or line up.
    pub tabular: bool,
    /// Cut off without an ellipsis (text fields).
    pub clip: bool,
}
impl From<Type> for TextStyle {
    fn from(kind: Type) -> Self {
        Self { kind, align: Align::Start, wrap: false, tabular: false, clip: false }
    }
}
impl Type {
    pub const COUNT: usize = Type::CaptionStrong as usize + 1;
    pub fn aligned(self, align: Align) -> TextStyle {
        TextStyle { align, ..self.into() }
    }
    pub fn centre(self) -> TextStyle {
        self.aligned(Align::Centre)
    }
    pub fn end(self) -> TextStyle {
        self.aligned(Align::End)
    }
    pub fn wrapped(self) -> TextStyle {
        TextStyle { wrap: true, ..self.into() }
    }
    pub fn tabular(self) -> TextStyle {
        TextStyle { tabular: true, ..self.into() }
    }
    pub fn clipped(self) -> TextStyle {
        TextStyle { clip: true, ..self.into() }
    }
}
impl TextStyle {
    pub fn tabular(self) -> TextStyle {
        TextStyle { tabular: true, ..self }
    }
    pub fn wrapped(self) -> TextStyle {
        TextStyle { wrap: true, ..self }
    }
}

impl TextEngine {
    /// Shortens the middle so that the start and the end (the file name) both stay readable.
    pub fn fit_middle(&self, text: &str, kind: Type, width: f32) -> String {
        let shaped = self.shape(text, kind.clipped(), UNLIMITED);
        let wide = text.encode_utf16().collect::<Vec<u16>>();
        let clusters = Some(()).filter(|()| shaped.width > width && wide.len() >= 5).and_then(|()| shaped.clusters());
        let Some(clusters) = clusters else { return text.into() };
        let room = width - self.measure("\u{2026}", kind.clipped()).w;
        // The end matters more than the start: it holds the file name and extension.
        let tail_room = room * 0.6;
        let (mut used, mut tail, mut tail_chars) = (0.0, clusters.len(), 0);
        while tail > 0 && used + clusters[tail - 1].1 <= tail_room {
            tail -= 1;
            used += clusters[tail].1;
            tail_chars += clusters[tail].0;
        }
        let (mut head, mut head_chars) = (0, 0);
        while head < tail && used + clusters[head].1 <= room {
            used += clusters[head].1;
            head_chars += clusters[head].0;
            head += 1;
        }
        let part = |s: &[u16]| String::from_utf16_lossy(s);
        part(&wide[..head_chars]) + "\u{2026}" + &part(&wide[wide.len() - tail_chars..])
    }
}
