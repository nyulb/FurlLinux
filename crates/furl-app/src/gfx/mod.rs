//! Drawing: Direct2D and DirectWrite, or what takes their place on Linux, colours, the roll.
pub mod app_icon;
#[cfg_attr(target_os = "linux", path = "linux/canvas.rs")]
pub mod canvas;
pub mod density;
#[cfg_attr(target_os = "linux", path = "linux/device.rs")]
pub mod device;
pub mod icons;
pub mod image;
pub mod roll;
pub mod style;
#[cfg_attr(target_os = "linux", path = "linux/text.rs")]
pub mod text;
pub mod theme;
