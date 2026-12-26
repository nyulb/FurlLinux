//! There is no installer for Linux that could be downloaded: whoever has built Furl brings it up to date in the same way.

/// Tells the window that the state is another one.
pub type Changed = Box<dyn Fn() + Send + Sync>;
