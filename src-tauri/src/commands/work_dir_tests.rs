//! Plan 177 A1, task 2: the app work folder for intermediate tool files
//! (spec 6.8, Safe save). Each test gets its own temp folder as the work
//! folder; the commands pass `paths::work_dir()` to the same functions.

use super::{clear_work_dir_in, delete_work_files_in, work_file_path_in};
use crate::error::AppError;
use std::path::Path;
use std::time::{Duration, SystemTime};

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn work_file_path_rejects_bad_label() {
    let work = tempfile::tempdir().unwrap();
    let too_long = "a".repeat(33);
    let labels = [
        "",
        "Organize",
        "stage/1",
        "..",
        "stage.pdf",
        "two words",
        "č",
        too_long.as_str(),
    ];
    for label in labels {
        let outcome = work_file_path_in(work.path(), label);
        assert!(
            matches!(outcome, Err(AppError::InvalidArgument { .. })),
            "label {label:?} gave {outcome:?}"
        );
    }
}

#[test]
fn work_file_path_gives_a_new_pdf_name_in_the_work_folder() {
    let work = tempfile::tempdir().unwrap();
    let longest = "a".repeat(32);

    let first = work_file_path_in(work.path(), "organize_stage-1").unwrap();
    let second = work_file_path_in(work.path(), "organize_stage-1").unwrap();
    let long = work_file_path_in(work.path(), &longest).unwrap();

    assert_ne!(first, second);
    assert_eq!(first.parent(), Some(work.path()));
    assert_eq!(long.parent(), Some(work.path()));
    let name = first.file_name().unwrap().to_str().unwrap();
    let uuid = name
        .strip_prefix("organize_stage-1-")
        .and_then(|rest| rest.strip_suffix(".pdf"))
        .unwrap_or_else(|| panic!("{name} is not organize_stage-1-<uuid>.pdf"));
    let groups: Vec<usize> = uuid.split('-').map(str::len).collect();
    assert_eq!(groups, vec![8, 4, 4, 4, 12], "uuid layout of {uuid}");
    assert!(
        uuid.chars().all(|c| c == '-' || c.is_ascii_hexdigit()),
        "hex in {uuid}"
    );
}

#[test]
fn delete_work_files_deletes_work_files_and_skips_missing_ones() {
    let work = tempfile::tempdir().unwrap();
    let stage = work.path().join("organize-1.pdf");
    let never_written = work.path().join("organize-2.pdf");
    std::fs::write(&stage, b"stage").unwrap();

    delete_work_files_in(work.path(), &[text(&stage), text(&never_written)]).unwrap();

    assert!(!stage.exists());
    assert_eq!(std::fs::read_dir(work.path()).unwrap().count(), 0);
}

#[test]
fn delete_work_files_refuses_path_outside_work_dir() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let stage = work.path().join("organize-1.pdf");
    let users_file = outside.path().join("contract.pdf");
    let dotted = work
        .path()
        .join("..")
        .join(outside.path().file_name().unwrap())
        .join("contract.pdf");
    std::fs::write(&stage, b"stage").unwrap();
    std::fs::write(&users_file, b"user data").unwrap();

    let direct = delete_work_files_in(work.path(), &[text(&stage), text(&users_file)]);
    let through_dots = delete_work_files_in(work.path(), &[text(&dotted)]);

    assert!(
        matches!(direct, Err(AppError::InvalidArgument { .. })),
        "{direct:?}"
    );
    assert!(
        matches!(through_dots, Err(AppError::InvalidArgument { .. })),
        "{through_dots:?}"
    );
    assert_eq!(std::fs::read(&users_file).unwrap(), b"user data");
    assert!(stage.exists(), "a refused list deletes nothing");
}

#[test]
fn delete_work_files_refuses_a_relative_path() {
    let work = tempfile::tempdir().unwrap();

    let outcome = delete_work_files_in(work.path(), &["organize-1.pdf".to_string()]);

    assert!(
        matches!(outcome, Err(AppError::InvalidArgument { .. })),
        "{outcome:?}"
    );
}

/// A directory junction made with `mklink /J` (needs no special right).
/// `false` with a message when Windows refuses, so the caller can skip.
#[cfg(windows)]
fn junction(link: &Path, target: &Path) -> bool {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|out| out.status.success());
    if !made {
        eprintln!("SKIPPED: mklink /J {} failed", link.display());
    }
    made
}

/// A junction inside the work folder points to a user folder. A path
/// through it names a user file, so it is refused and the file stays.
#[cfg(windows)]
#[test]
fn delete_work_files_does_not_follow_link() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let link = work.path().join("stages");
    if !junction(&link, outside.path()) {
        return;
    }

    let outcome = delete_work_files_in(work.path(), &[text(&link.join("contract.pdf"))]);
    let the_link_itself = delete_work_files_in(work.path(), &[text(&link)]);

    assert!(
        matches!(outcome, Err(AppError::InvalidArgument { .. })),
        "{outcome:?}"
    );
    assert!(
        matches!(the_link_itself, Err(AppError::InvalidArgument { .. })),
        "{the_link_itself:?}"
    );
    assert_eq!(std::fs::read(&users_file).unwrap(), b"user data");
    std::fs::remove_dir(&link).unwrap();
}

#[test]
fn clear_work_dir_keeps_young_files() {
    let work = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let old = work.path().join("organize-old.pdf");
    let young = work.path().join("organize-young.pdf");
    std::fs::write(&old, b"old").unwrap();
    std::fs::write(&young, b"young").unwrap();
    let age = |path: &Path, hours: u64| {
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(now - Duration::from_secs(hours * 3600))
            .unwrap();
    };
    age(&old, 25);
    age(&young, 23);

    clear_work_dir_in(work.path(), now).unwrap();

    assert!(!old.exists(), "a file older than 24 hours is deleted");
    assert!(young.exists(), "a file younger than 24 hours stays");
}
