//! Prism Meta's engine. It knows nothing about windows or commands: `meta-api` drives it.
//!
//! Errors are plain sentences that can be shown to the person as they are.

pub mod analysis;
pub mod convert;
pub mod docx;
pub mod effect;
pub mod exchange;
pub mod files;
pub mod handoff;
pub mod import;
pub mod linalg;
pub mod model;
pub mod moderators;
pub mod plots;
pub mod project;
pub mod render;
pub mod robust;
pub mod tables;
pub mod text;

pub type Result<T> = std::result::Result<T, String>;
