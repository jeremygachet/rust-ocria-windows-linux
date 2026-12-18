//! Collision-free output file names: `<stem>.<ext>`, then `<stem> (1).<ext>`, ...

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Returns the first free output path in `dir` for `stem` and `ext`.
///
/// The candidates are `<stem>.<ext>`, then `<stem> (1).<ext>`, `<stem> (2).<ext>`, ...
/// `is_taken` decides whether a candidate is already used (on disk or reserved by another
/// job). Names are built with `OsString`, so non-UTF-8 stems survive untouched.
pub fn next_free_path(
    dir: &Path,
    stem: &OsStr,
    ext: &str,
    is_taken: impl Fn(&Path) -> bool,
) -> PathBuf {
    let candidate = |suffix: Option<usize>| {
        let mut name = OsString::from(stem);
        if let Some(n) = suffix {
            name.push(format!(" ({n})"));
        }
        name.push(".");
        name.push(ext);
        dir.join(name)
    };

    let plain = candidate(None);
    if !is_taken(&plain) {
        return plain;
    }
    let mut n = 1;
    loop {
        let numbered = candidate(Some(n));
        if !is_taken(&numbered) {
            return numbered;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn taken_set(paths: &[PathBuf]) -> impl Fn(&Path) -> bool + use<> {
        let set: HashSet<PathBuf> = paths.iter().cloned().collect();
        move |candidate| set.contains(candidate)
    }

    #[test]
    fn first_free_name_is_plain() {
        let dir = Path::new("out");
        assert_eq!(
            next_free_path(dir, OsStr::new("report"), "md", |_| false),
            dir.join("report.md")
        );
    }

    #[test]
    fn numbered_suffix_when_taken() {
        let dir = Path::new("out");
        let taken = taken_set(&[dir.join("report.md"), dir.join("report (1).md")]);
        assert_eq!(
            next_free_path(dir, OsStr::new("report"), "md", taken),
            dir.join("report (2).md")
        );
    }

    #[test]
    fn keeps_unicode_and_parentheses() {
        let dir = Path::new("out");
        let stem = OsStr::new("Relevé été 2026 (copie)");
        assert_eq!(
            next_free_path(dir, stem, "md", |_| false),
            dir.join("Relevé été 2026 (copie).md")
        );
        let taken = taken_set(&[dir.join("Relevé été 2026 (copie).md")]);
        assert_eq!(
            next_free_path(dir, stem, "md", taken),
            dir.join("Relevé été 2026 (copie) (1).md")
        );
    }

    #[test]
    fn extension_only_changes_the_suffix() {
        let dir = Path::new("out");
        let taken = taken_set(&[dir.join("a.json")]);
        assert_eq!(
            next_free_path(dir, OsStr::new("a"), "json", &taken),
            dir.join("a (1).json")
        );
        assert_eq!(
            next_free_path(dir, OsStr::new("a"), "txt", taken),
            dir.join("a.txt")
        );
    }

    #[cfg(unix)]
    #[test]
    fn keeps_non_utf8_stems_byte_for_byte() {
        use std::os::unix::ffi::OsStrExt;
        let dir = Path::new("out");
        let stem = OsStr::from_bytes(b"bad\xFFname");
        let first = next_free_path(dir, stem, "md", |_| false);
        assert_eq!(
            first.file_name().map(OsStrExt::as_bytes),
            Some(&b"bad\xFFname.md"[..])
        );
        let taken = taken_set(std::slice::from_ref(&first));
        let second = next_free_path(dir, stem, "md", taken);
        assert_eq!(
            second.file_name().map(OsStrExt::as_bytes),
            Some(&b"bad\xFFname (1).md"[..])
        );
    }
}
