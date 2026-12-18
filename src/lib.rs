//! OCRia-nano desktop: convert PDFs to Markdown, text or JSON locally with LiteParse.

#![forbid(unsafe_code)]

pub mod app_state;
pub mod engine;
pub mod format;
pub mod i18n;
pub mod intake;
pub mod output_path;
pub mod queue;
pub mod settings;
pub mod signals;
pub mod theme;
pub mod tour;
pub mod ui;

/// Crate version, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
