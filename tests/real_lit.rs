//! Optional end-to-end test against a real LiteParse `lit` with the OCRia-nano
//! model installed. It is ignored by default: run it on a machine that has both
//! with `cargo test --test real_lit -- --include-ignored`.

use std::fs;
use std::path::Path;

use ocria_nano_desktop::engine::lit::LitConverter;
use ocria_nano_desktop::engine::setup::{LitStatus, ModelStatus, detect_engine};
use ocria_nano_desktop::engine::{CancelToken, ConversionRequest, Converter};
use ocria_nano_desktop::format::OutputFormat;

#[test]
#[ignore = "needs LiteParse `lit` and the OCRia-nano model installed"]
fn converts_the_sample_pdf_with_real_lit() {
    let program = match detect_engine(None) {
        (LitStatus::Found { program, .. }, ModelStatus::Installed { .. }) => program,
        (LitStatus::NotFound, _) => {
            eprintln!("skipped: `lit` was not found");
            return;
        }
        (LitStatus::NotLiteParse(path), _) => {
            eprintln!("skipped: {} is not LiteParse", path.display());
            return;
        }
        (LitStatus::Found { .. }, model) => {
            eprintln!("skipped: the OCRia-nano model is not ready ({model:?})");
            return;
        }
    };

    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("sample.md");
    let request = ConversionRequest {
        input,
        output: output.clone(),
        format: OutputFormat::Markdown,
        ocr_language: "eng".into(),
        target_pages: None,
        password: None,
    };

    LitConverter::new(program)
        .convert(&request, &CancelToken::new())
        .expect("real lit converts the sample PDF");

    let markdown = fs::read_to_string(&output).expect("read the Markdown output");
    assert!(markdown.contains("Hello"), "output was: {markdown}");
}
