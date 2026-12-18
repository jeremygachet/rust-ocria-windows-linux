//! OCRia-nano desktop: convert PDFs to Markdown, text or JSON locally with LiteParse.

#![forbid(unsafe_code)]

pub mod i18n;

/// Crate version, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
