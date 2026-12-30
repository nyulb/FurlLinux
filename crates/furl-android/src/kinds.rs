//! What a file is, as the app for the PC sees it. Words come from the app's own resources here.
macro_rules! t {
    ($text:literal) => {
        $text
    };
    ($text:literal, $($value:expr),+) => {
        format!($text, $($value),+)
    };
}
mod words {
    pub fn of(text: &'static str) -> &'static str {
        text
    }
}
#[allow(dead_code)]
#[path = "../../furl-app/src/base/kinds.rs"]
mod known;
pub use known::kind_of;
