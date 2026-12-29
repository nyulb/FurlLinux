//! Windows 10 and 11.
pub mod crypto;
mod disk;
mod letters;
mod library;
mod memory;
mod priority;
mod processors;
mod threads;

pub use disk::*;
pub use letters::*;
pub use library::*;
pub use memory::*;
pub use priority::*;
pub use processors::*;
pub use threads::*;
