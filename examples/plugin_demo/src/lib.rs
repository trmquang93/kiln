//! Plugin demo app for the device hosts: see `app`. `rustcanvas::host!` generates the Swift / Kotlin surface.
mod app;

pub use app::{Action, Notes};

rustcanvas::host!(Notes);
