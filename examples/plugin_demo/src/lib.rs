//! Plugin demo app for the device hosts: see `app`. `kiln::host!` generates the Swift / Kotlin surface.
mod app;

pub use app::{Action, Notes};

kiln::host!(Notes);
