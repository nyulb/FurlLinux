//! The compact look: everything is smaller, so that more fits into a window.
//!
//! The views count in units of the layout and know nothing about it: in the compact look a window has fewer pixels for each
//! of them. Text that people read keeps its size, only titles get smaller, and icons shrink by less than the layout. So text
//! needs more of the layout, and whatever keeps a fixed width free for it multiplies that by `TextEngine::room`.

/// The size of the layout, compared with the normal look.
const LAYOUT: f32 = 25.0 / 32.0;
/// What becomes of text and icons that are 14 and 16 high in the normal look. All others are in `text.rs`.
const BODY: f32 = 14.0;
const ICON: f32 = 14.0;

/// How much more of the layout text needs, and how much larger icons are in it.
pub const ROOM: f32 = BODY / 14.0 / LAYOUT;
/// How much wider than in the normal look the narrowest window has to be, in the layout: words need `ROOM`, and what lies
/// between them less. The self-test `labels` finds out whether it is enough.
pub const NARROWEST: f32 = 0.93 / LAYOUT;
pub const ICONS: f32 = ICON / 16.0 / LAYOUT;

/// Pixels for one unit of the layout, on a monitor with `monitor` of them in the normal look: 1.5 at 150%.
pub fn scale(monitor: f32, compact: bool) -> f32 {
    if !compact {
        return monitor;
    }
    // Rows in lists have 32 units. They are whole pixels, or some of them would be higher than others.
    (monitor * LAYOUT * 32.0).round() / 32.0
}
/// How large something is in the layout that looks as large as `size` in the normal look.
pub const fn seen_as(size: f32) -> f32 {
    size / LAYOUT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_whole_pixels() {
        for percent in [100u16, 110, 125, 150, 175, 200, 225, 250, 300, 350] {
            let monitor = f32::from(percent) / 100.0;
            assert_eq!(scale(monitor, false), monitor);
            let row = scale(monitor, true) * 32.0;
            assert!(row.fract() == 0.0 && (0.76..0.81).contains(&(row / 32.0 / monitor)), "{percent}%: {row}");
        }
    }
}
