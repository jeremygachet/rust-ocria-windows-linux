//! Intake of dropped or picked paths: keep PDFs, drop duplicates, enforce the batch limit.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Why a path was not accepted.
#[derive(Debug, PartialEq, Eq)]
pub enum Rejection {
    /// Not a regular `.pdf` file (other extension, no extension, or a folder).
    NotPdf(PathBuf),
    /// Already waiting or running, or repeated within the same batch.
    Duplicate(PathBuf),
    /// Would exceed the "max files at once" limit.
    OverLimit(PathBuf),
}

/// Outcome of one intake call.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct IntakeResult {
    /// Canonical paths of accepted PDFs, in input order.
    pub accepted: Vec<PathBuf>,
    /// Paths that were refused, with the reason.
    pub rejected: Vec<Rejection>,
}

impl IntakeResult {
    /// Number of rejections per reason: `(not_pdf, duplicates, over_limit)`.
    pub fn counts(&self) -> (usize, usize, usize) {
        self.rejected
            .iter()
            .fold(
                (0, 0, 0),
                |(not_pdf, duplicate, over_limit), rejection| match rejection {
                    Rejection::NotPdf(_) => (not_pdf + 1, duplicate, over_limit),
                    Rejection::Duplicate(_) => (not_pdf, duplicate + 1, over_limit),
                    Rejection::OverLimit(_) => (not_pdf, duplicate, over_limit + 1),
                },
            )
    }
}

/// Filters `paths` into accepted PDFs and rejections.
///
/// `active` holds the canonical paths of jobs already waiting or running; `max_files` is the
/// limit on waiting plus running jobs.
pub fn intake(paths: &[PathBuf], active: &[PathBuf], max_files: usize) -> IntakeResult {
    let capacity = max_files.saturating_sub(active.len());
    let mut seen: HashSet<PathBuf> = active.iter().map(|path| canonical(path)).collect();
    let mut result = IntakeResult::default();

    for path in paths {
        if !is_pdf(path) {
            result.rejected.push(Rejection::NotPdf(path.clone()));
            continue;
        }
        let resolved = canonical(path);
        if seen.contains(&resolved) {
            result.rejected.push(Rejection::Duplicate(path.clone()));
        } else if result.accepted.len() >= capacity {
            result.rejected.push(Rejection::OverLimit(path.clone()));
        } else {
            seen.insert(resolved.clone());
            result.accepted.push(resolved);
        }
    }
    result
}

/// A PDF is a non-directory whose extension is `pdf`, ignoring ASCII case.
fn is_pdf(path: &Path) -> bool {
    !path.is_dir()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// Canonical form of `path`, or the path itself when it cannot be resolved.
fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn touch(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, b"%PDF-1.4").expect("write test file");
        path
    }

    fn canon(path: &Path) -> PathBuf {
        fs::canonicalize(path).expect("canonicalize test file")
    }

    /// `dir/sub/../name`: the same file as `dir/name`, spelled differently.
    fn through_sub(dir: &Path, name: &str) -> PathBuf {
        fs::create_dir_all(dir.join("sub")).expect("create sub");
        dir.join("sub").join("..").join(name)
    }

    #[test]
    fn keeps_pdfs_any_case_rejects_others() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "B.PDF");
        let c = touch(dir.path(), "c.txt");
        let folder = dir.path().join("d.pdf");
        fs::create_dir(&folder).expect("create folder");
        let noext = touch(dir.path(), "noext");

        let result = intake(
            &[
                a.clone(),
                b.clone(),
                c.clone(),
                folder.clone(),
                noext.clone(),
            ],
            &[],
            10,
        );

        assert_eq!(result.accepted, vec![canon(&a), canon(&b)]);
        assert_eq!(
            result.rejected,
            vec![
                Rejection::NotPdf(c),
                Rejection::NotPdf(folder),
                Rejection::NotPdf(noext),
            ]
        );
    }

    #[test]
    fn rejects_duplicates_of_active_and_within_batch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "b.pdf");

        let result = intake(&[a.clone(), b.clone(), b.clone()], &[canon(&a)], 10);

        assert_eq!(result.accepted, vec![canon(&b)]);
        assert_eq!(
            result.rejected,
            vec![Rejection::Duplicate(a), Rejection::Duplicate(b)]
        );
    }

    #[test]
    fn duplicates_are_detected_through_different_spellings() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let spelled_differently = through_sub(dir.path(), "a.pdf");

        let result = intake(&[a.clone(), spelled_differently.clone()], &[], 10);

        assert_eq!(result.accepted, vec![canon(&a)]);
        assert_eq!(
            result.rejected,
            vec![Rejection::Duplicate(spelled_differently)]
        );
    }

    #[test]
    fn accepted_paths_are_the_canonical_ones() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let spelled_differently = through_sub(dir.path(), "a.pdf");

        let result = intake(&[spelled_differently], &[], 10);

        assert_eq!(result.accepted, vec![canon(&a)]);
        assert!(result.rejected.is_empty());
    }

    #[test]
    fn active_entries_are_canonicalized_before_comparison() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let active_spelled_differently = through_sub(dir.path(), "a.pdf");

        let result = intake(std::slice::from_ref(&a), &[active_spelled_differently], 10);

        assert!(result.accepted.is_empty());
        assert_eq!(result.rejected, vec![Rejection::Duplicate(a)]);
    }

    #[test]
    fn paths_that_cannot_be_resolved_are_compared_as_given() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing_a = dir.path().join("missing-a.pdf");
        let missing_b = dir.path().join("missing-b.pdf");

        let result = intake(
            &[missing_a.clone(), missing_b.clone(), missing_a.clone()],
            &[],
            10,
        );

        // Two distinct unresolvable files must not collapse into one entry.
        assert_eq!(result.accepted, vec![missing_a.clone(), missing_b]);
        assert_eq!(result.rejected, vec![Rejection::Duplicate(missing_a)]);
    }

    #[test]
    fn duplicates_are_reported_before_the_limit() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "b.pdf");

        // The queue is full with `a`: `a` again is a duplicate, only `b` is over the limit.
        let full = intake(&[a.clone(), b.clone()], &[canon(&a)], 1);
        assert!(full.accepted.is_empty());
        assert_eq!(
            full.rejected,
            vec![
                Rejection::Duplicate(a.clone()),
                Rejection::OverLimit(b.clone())
            ]
        );

        // The batch fills the queue itself: repeating its first file is still a duplicate.
        let filled = intake(&[a.clone(), a.clone(), b.clone()], &[], 1);
        assert_eq!(filled.accepted, vec![canon(&a)]);
        assert_eq!(
            filled.rejected,
            vec![Rejection::Duplicate(a), Rejection::OverLimit(b)]
        );
    }

    #[test]
    fn limit_counts_active_jobs_and_keeps_order() {
        let dir = tempfile::tempdir().expect("tempdir");
        let active = touch(dir.path(), "active.pdf");
        let p1 = touch(dir.path(), "p1.pdf");
        let p2 = touch(dir.path(), "p2.pdf");
        let p3 = touch(dir.path(), "p3.pdf");
        let p4 = touch(dir.path(), "p4.pdf");

        let result = intake(
            &[p1.clone(), p2.clone(), p3.clone(), p4.clone()],
            &[canon(&active)],
            3,
        );

        assert_eq!(result.accepted, vec![canon(&p1), canon(&p2)]);
        assert_eq!(
            result.rejected,
            vec![Rejection::OverLimit(p3), Rejection::OverLimit(p4)]
        );
    }

    #[test]
    fn full_queue_accepts_nothing_without_underflow() {
        let dir = tempfile::tempdir().expect("tempdir");
        let a = touch(dir.path(), "a.pdf");
        let b = touch(dir.path(), "b.pdf");

        let result = intake(
            std::slice::from_ref(&b),
            &[canon(&a), PathBuf::from("x.pdf")],
            1,
        );

        assert!(result.accepted.is_empty());
        assert_eq!(result.rejected, vec![Rejection::OverLimit(b)]);
    }

    #[test]
    fn counts_by_reason() {
        let result = IntakeResult {
            accepted: vec![PathBuf::from("ok.pdf")],
            rejected: vec![
                Rejection::NotPdf(PathBuf::from("a.txt")),
                Rejection::Duplicate(PathBuf::from("b.pdf")),
                Rejection::OverLimit(PathBuf::from("c.pdf")),
                Rejection::OverLimit(PathBuf::from("d.pdf")),
            ],
        };
        assert_eq!(result.counts(), (1, 1, 2));
    }
}
