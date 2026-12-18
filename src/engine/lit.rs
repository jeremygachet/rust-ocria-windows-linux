//! [`Converter`] backed by the LiteParse `lit` command-line tool.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::process::{lit_command, run_cancellable};
use super::{CancelToken, ConversionError, ConversionRequest, Converter};
use crate::format::OutputFormat;

/// Value of `--max-pages`. `lit parse` stops after 1000 pages unless told otherwise, which would
/// silently cut a longer PDF; this is far above the size of any real document.
const MAX_PAGES: &str = "100000";

/// Builds the `lit parse` argument list for `req`.
///
/// The arguments are passed to the process as is: no shell and no string
/// joining, so paths with spaces, accents or parentheses arrive byte for byte.
pub fn build_args(req: &ConversionRequest) -> Vec<OsString> {
    let mut args = vec![
        OsString::from("parse"),
        req.input.clone().into_os_string(),
        OsString::from("--format"),
        OsString::from(req.format.cli_value()),
        OsString::from("-o"),
        req.output.clone().into_os_string(),
        OsString::from("--ocr-backend"),
        OsString::from("ocria-nano"),
        OsString::from("--ocr-language"),
        OsString::from(&req.ocr_language),
        OsString::from("--max-pages"),
        OsString::from(MAX_PAGES),
    ];
    if req.format == OutputFormat::Markdown {
        // The default placeholders (`![](img_p1_1.png)`) link image files that the app never
        // asks `lit` to write, so they would be broken links.
        args.push(OsString::from("--image-mode"));
        args.push(OsString::from("off"));
        // By default lit drops text that looks alike at the top or bottom of several pages from
        // Markdown, without an error: real titles such as "Invoice 1" and "Invoice 2" vanish.
        args.push(OsString::from("--keep-headers-footers"));
    }
    if let Some(pages) = non_empty(req.target_pages.as_deref()) {
        args.push(OsString::from("--target-pages"));
        args.push(OsString::from(pages));
    }
    if let Some(password) = non_empty(req.password.as_deref()) {
        // One argument: lit's parser reads `--password -secret` as an unknown option `-s...`,
        // while `--password=-secret` always carries the value.
        args.push(OsString::from(format!("--password={password}")));
    }
    args.push(OsString::from("-q"));
    args
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|v| !v.is_empty())
}

/// Runs `lit parse` as a child process group.
#[derive(Clone, Debug)]
pub struct LitConverter {
    program: PathBuf,
}

impl LitConverter {
    /// A converter that runs the `lit` executable at `program`.
    pub fn new(program: PathBuf) -> Self {
        Self { program }
    }
}

impl Converter for LitConverter {
    fn convert(
        &self,
        req: &ConversionRequest,
        cancel: &CancelToken,
    ) -> Result<(), ConversionError> {
        let spawn_error =
            |e: io::Error| ConversionError::Spawn(format!("{}: {e}", self.program.display()));
        let mut command = lit_command(&self.program).map_err(spawn_error)?;
        command.args(build_args(req));
        // The arguments may hold the PDF password: only lit's own stderr is logged.
        let outcome = run_cancellable(command, cancel, |line| log::debug!("lit: {line}"))
            .map_err(spawn_error)?;

        if outcome.cancelled {
            remove_partial_output(&req.output);
            return Err(ConversionError::Cancelled);
        }
        if !outcome.success {
            remove_partial_output(&req.output);
            return Err(ConversionError::Failed {
                code: outcome.code,
                stderr_tail: outcome.stderr_tail.join("\n"),
            });
        }
        if !req.output.exists() {
            return Err(ConversionError::MissingOutput);
        }
        Ok(())
    }
}

/// Deletes the output of a conversion that did not complete.
fn remove_partial_output(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("could not delete partial output {}: {e}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(
        input: &str,
        output: &str,
        format: OutputFormat,
        target_pages: Option<&str>,
        password: Option<&str>,
    ) -> ConversionRequest {
        ConversionRequest {
            input: input.into(),
            output: output.into(),
            format,
            ocr_language: "eng".into(),
            target_pages: target_pages.map(str::to_owned),
            password: password.map(str::to_owned),
        }
    }

    fn os<const N: usize>(items: [&str; N]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn minimal_args() {
        let r = req("in.pdf", "out.md", OutputFormat::Markdown, None, None);
        assert_eq!(
            build_args(&r),
            os([
                "parse",
                "in.pdf",
                "--format",
                "markdown",
                "-o",
                "out.md",
                "--ocr-backend",
                "ocria-nano",
                "--ocr-language",
                "eng",
                "--max-pages",
                "100000",
                "--image-mode",
                "off",
                "--keep-headers-footers",
                "-q"
            ])
        );
    }

    #[test]
    fn optional_args_in_order() {
        let r = req(
            "in.pdf",
            "out.json",
            OutputFormat::Json,
            Some("1-5,10"),
            Some("p@ss word"),
        );
        assert_eq!(
            build_args(&r)[9..],
            os([
                "eng",
                "--max-pages",
                "100000",
                "--target-pages",
                "1-5,10",
                "--password=p@ss word",
                "-q"
            ])[..]
        );
    }

    #[test]
    fn every_format_lifts_the_page_limit_of_lit() {
        // `lit parse` stops after 1000 pages by default: a longer PDF would end up truncated.
        for format in OutputFormat::ALL {
            let args = build_args(&req("in.pdf", "out", format, None, None));
            let position = args.iter().position(|a| a == "--max-pages");
            assert_eq!(
                position.and_then(|i| args.get(i + 1)),
                Some(&OsString::from("100000")),
                "{format:?}: {args:?}"
            );
        }
    }

    #[test]
    fn only_markdown_turns_the_image_placeholders_off() {
        // Markdown would link `![](img_p1_1.png)` files that are never written; the other formats
        // have no such links, so they do not get the flag.
        let image_mode = OsString::from("--image-mode");
        let markdown = build_args(&req("in.pdf", "out.md", OutputFormat::Markdown, None, None));
        let at = markdown.iter().position(|a| *a == image_mode);
        assert_eq!(
            at.and_then(|i| markdown.get(i + 1)),
            Some(&OsString::from("off"))
        );
        for format in [OutputFormat::Text, OutputFormat::Json] {
            let args = build_args(&req("in.pdf", "out", format, None, None));
            assert!(!args.contains(&image_mode), "{format:?}: {args:?}");
        }
    }

    #[test]
    fn only_markdown_keeps_the_headers_and_footers() {
        // Without the flag, lit drops look-alike titles ("Invoice 1", "Invoice 2") from Markdown as
        // running headers; text and JSON keep them anyway.
        let keep = OsString::from("--keep-headers-footers");
        for format in OutputFormat::ALL {
            let args = build_args(&req("in.pdf", "out", format, None, None));
            assert_eq!(
                args.contains(&keep),
                format == OutputFormat::Markdown,
                "{format:?}: {args:?}"
            );
        }
    }

    #[test]
    fn password_is_one_argument_so_a_leading_dash_is_not_an_option() {
        // clap rejects `--password -x y` ("unexpected argument '-x'"); `--password=-x y` parses.
        let r = req(
            "in.pdf",
            "out.md",
            OutputFormat::Markdown,
            None,
            Some("-x y"),
        );
        let args = build_args(&r);
        assert!(args.contains(&OsString::from("--password=-x y")));
        assert!(!args.contains(&OsString::from("--password")));
    }

    #[test]
    fn empty_optionals_are_omitted() {
        let minimal = req("in.pdf", "out.txt", OutputFormat::Text, None, None);
        let empty = req("in.pdf", "out.txt", OutputFormat::Text, Some(""), Some(""));
        assert_eq!(build_args(&empty), build_args(&minimal));
    }

    #[test]
    fn cancel_token_is_shared() {
        let a = CancelToken::new();
        let b = a.clone();
        b.cancel();
        assert!(a.is_cancelled());
    }
}
