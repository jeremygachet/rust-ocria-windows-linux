#[test]
fn library_exposes_version() {
    assert_eq!(ocria_nano_desktop::VERSION, env!("CARGO_PKG_VERSION"));
}
