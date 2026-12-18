//! OCRia-nano desktop: convert PDFs to Markdown, text or JSON locally with LiteParse.

#![forbid(unsafe_code)]

pub mod intake;
pub mod output_path;

/// Crate version, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
