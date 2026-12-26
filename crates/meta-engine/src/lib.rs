//! Prism Meta's engine. It knows nothing about windows or commands: `meta-api` drives it.
//!
//! Errors are plain sentences that can be shown to the person as they are.

pub mod files;
pub mod handoff;
pub mod project;

pub type Result<T> = std::result::Result<T, String>;
