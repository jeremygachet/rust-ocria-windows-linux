//! Output format selection shared by the settings, the engine and the queue.
//!
//! User-facing labels are not defined here: they are `i18n` messages.

use serde::{Deserialize, Serialize};

/// Output format of a conversion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// Markdown (`.md`), the default.
    #[default]
    Markdown,
    /// Plain text (`.txt`).
    Text,
    /// JSON (`.json`).
    Json,
}

impl OutputFormat {
    /// Every format, in dropdown order.
    pub const ALL: [OutputFormat; 3] = [
        OutputFormat::Markdown,
        OutputFormat::Text,
        OutputFormat::Json,
    ];

    /// Value of the `lit parse --format` argument.
    pub fn cli_value(self) -> &'static str {
        match self {
            OutputFormat::Markdown => "markdown",
            OutputFormat::Text => "text",
            OutputFormat::Json => "json",
        }
    }

    /// File extension of the output file, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            OutputFormat::Markdown => "md",
            OutputFormat::Text => "txt",
            OutputFormat::Json => "json",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_is_default() {
        assert_eq!(OutputFormat::default(), OutputFormat::Markdown);
    }

    #[test]
    fn cli_values() {
        assert_eq!(
            OutputFormat::ALL.map(|f| f.cli_value()),
            ["markdown", "text", "json"]
        );
    }

    #[test]
    fn extensions() {
        assert_eq!(
            OutputFormat::ALL.map(|f| f.extension()),
            ["md", "txt", "json"]
        );
    }

    #[test]
    fn serde_spellings_round_trip_for_every_format() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct W {
            f: OutputFormat,
        }
        let spellings = ["markdown", "text", "json"];
        for (format, spelling) in OutputFormat::ALL.into_iter().zip(spellings) {
            let text = toml::to_string(&W { f: format }).unwrap();
            assert_eq!(text.trim(), format!(r#"f = "{spelling}""#));
            assert_eq!(toml::from_str::<W>(&text).unwrap().f, format);
        }
    }
}
