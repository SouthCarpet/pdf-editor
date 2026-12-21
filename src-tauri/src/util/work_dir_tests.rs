//! Plan 177 A1, task 2: the app work folder for intermediate tool files
//! (spec 6.8, Safe save) and fix round 1, finding 2. Each test gets its own
//! temp folder as the work folder; the commands pass `paths::work_dir()` to
//! the same functions.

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

// ---- Plan 177 A1 fix round 1, finding 2: path forms and redirected roots ----

/// Sets the modified time of `path` to `hours` before `now`.
fn age_file(path: &Path, now: SystemTime, hours: u64) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(now - Duration::from_secs(hours * 3600))
        .unwrap();
}

/// A work folder below the current folder, so a relative spelling of a
/// path inside it exists.
fn work_below_cwd() -> (tempfile::TempDir, std::path::PathBuf) {
    let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
    let work = parent.path().join("work");
    std::fs::create_dir(&work).unwrap();
    (parent, work)
}

#[test]
fn delete_work_files_refuses_relative_names_that_do_not_exist() {
    let (_parent, work) = work_below_cwd();
    let cwd = std::env::current_dir().unwrap();
    let relative = work.strip_prefix(&cwd).unwrap().join("absent.pdf");

    for path in [text(&relative), "absent.pdf".to_string()] {
        let outcome = delete_work_files_in(&work, std::slice::from_ref(&path));
        assert!(
            matches!(outcome, Err(AppError::InvalidArgument { .. })),
            "{path}: {outcome:?}"
        );
    }
}

#[test]
fn delete_work_files_refuses_dot_components_that_stay_inside() {
    let (_parent, work) = work_below_cwd();
    let dot_dot = work.join("..").join("work").join("absent.pdf");
    let dot = work.join(".").join("absent.pdf");

    for path in [text(&dot_dot), text(&dot)] {
        let outcome = delete_work_files_in(&work, std::slice::from_ref(&path));
        assert!(
            matches!(outcome, Err(AppError::InvalidArgument { .. })),
            "{path}: {outcome:?}"
        );
    }
}

#[test]
fn delete_work_files_refuses_dot_dot_to_an_existing_work_file() {
    let (_parent, work) = work_below_cwd();
    let stage = work.join("organize-1.pdf");
    std::fs::write(&stage, b"stage").unwrap();
    let dot_dot = work.join("..").join("work").join("organize-1.pdf");

    let outcome = delete_work_files_in(&work, &[text(&dot_dot)]);

    assert!(
        matches!(outcome, Err(AppError::InvalidArgument { .. })),
        "{outcome:?}"
    );
    assert!(stage.exists(), "a refused path deletes nothing");
}

#[cfg(windows)]
#[test]
fn delete_work_files_refuses_a_file_symlink_in_the_work_folder() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let link = work.path().join("organize-1.pdf");
    if std::os::windows::fs::symlink_file(&users_file, &link).is_err() {
        eprintln!("SKIPPED: no right to make a file symlink");
        return;
    }

    let outcome = delete_work_files_in(work.path(), &[text(&link)]);

    assert!(
        matches!(outcome, Err(AppError::InvalidArgument { .. })),
        "{outcome:?}"
    );
    assert!(link.is_symlink(), "the link stays");
    assert_eq!(std::fs::read(&users_file).unwrap(), b"user data");
}

/// The work folder itself is a junction to a user folder: nothing in the
/// user folder may be deleted, by a request or by the start cleanup.
#[cfg(windows)]
#[test]
fn a_junction_as_the_work_folder_is_refused() {
    let parent = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    age_file(&users_file, now, 25);
    let work = parent.path().join("work");
    if !junction(&work, outside.path()) {
        return;
    }

    let requested = delete_work_files_in(&work, &[text(&work.join("contract.pdf"))]);
    let cleared = clear_work_dir_in(&work, now);

    assert!(requested.is_err(), "request: {requested:?}");
    assert!(cleared.is_err(), "start cleanup: {cleared:?}");
    assert_eq!(std::fs::read(&users_file).unwrap(), b"user data");
    std::fs::remove_dir(&work).unwrap();
}

/// A junction inside the work folder: the start cleanup neither follows it
/// nor deletes the user's files behind it.
#[cfg(windows)]
#[test]
fn clear_work_dir_does_not_follow_a_junction_inside() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    age_file(&users_file, now, 25);
    let link = work.path().join("stages");
    if !junction(&link, outside.path()) {
        return;
    }

    clear_work_dir_in(work.path(), now).unwrap();

    assert_eq!(std::fs::read(&users_file).unwrap(), b"user data");
    std::fs::remove_dir(&link).unwrap();
}

/// A tool's work subfolder (the LibreOffice output folder, a split) that a
/// crash left behind goes at the next start when it is older than 24 hours.
#[cfg(windows)]
#[test]
fn clear_work_dir_removes_a_stale_work_subfolder_and_keeps_a_young_one() {
    let work = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let old = work.path().join("export-old");
    let young = work.path().join("export-young");
    for folder in [&old, &young] {
        std::fs::create_dir_all(folder.join(".lo-profile")).unwrap();
        std::fs::write(folder.join("page.png"), b"page").unwrap();
    }
    let set_folder_age = |folder: &Path, hours: u64| {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let handle = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(folder)
            .unwrap();
        handle
            .set_modified(now - Duration::from_secs(hours * 3600))
            .unwrap();
    };
    set_folder_age(&old, 25);
    set_folder_age(&young, 23);

    clear_work_dir_in(work.path(), now).unwrap();

    assert!(!old.exists(), "a stale work subfolder is removed");
    assert!(
        young.join("page.png").exists(),
        "a young work subfolder stays"
    );
}

/// The pins of the cleanup allow the tools' own writes: two pins at once,
/// and an atomic save (temp file, then a rename into the work folder) while
/// they are open.
#[test]
fn an_atomic_save_into_the_work_folder_works_while_two_pins_are_open() {
    let work = tempfile::tempdir().unwrap();
    let first = super::pin_work_folder(work.path()).unwrap();
    let second = super::pin_work_folder(work.path()).unwrap();
    let file = work.path().join("edit-1.pdf");

    crate::util::atomic_write::write_replace(&file, b"work bytes").unwrap();

    assert_eq!(std::fs::read(&file).unwrap(), b"work bytes");
    drop((first, second));
}

/// Opens `path` with no sharing, as a program that holds a file open.
#[cfg(windows)]
fn hold_open(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap()
}

/// Fix round 1, finding 5: a work file that a delete cannot remove is
/// reported, and the next app start deletes it, also when it is young.
#[cfg(windows)]
#[test]
fn a_work_file_that_a_delete_cannot_remove_goes_at_the_next_start() {
    let work = tempfile::tempdir().unwrap();
    let stage = work.path().join("organize-1.pdf");
    let other = work.path().join("organize-2.pdf");
    std::fs::write(&stage, b"document content").unwrap();
    std::fs::write(&other, b"document content").unwrap();
    let held = hold_open(&stage);

    let outcome = delete_work_files_in(work.path(), &[text(&stage), text(&other)]);

    assert!(
        matches!(outcome, Err(AppError::IoError { .. })),
        "a file that stays is reported: {outcome:?}"
    );
    assert!(!other.exists(), "the other files of the list go");
    drop(held);
    clear_work_dir_in(work.path(), SystemTime::now()).unwrap();
    assert!(
        !stage.exists(),
        "the next start deletes the file that stayed"
    );
    assert_eq!(
        std::fs::read_dir(work.path()).unwrap().count(),
        0,
        "the retry list goes when it is empty"
    );
}

/// Fix round 1, finding 5: a tool subfolder that its drop cannot remove goes
/// at the next app start, also when it is young.
#[cfg(windows)]
#[test]
fn a_work_folder_that_its_drop_cannot_remove_goes_at_the_next_start() {
    let work = tempfile::tempdir().unwrap();
    let folder = super::WorkFolder::new_in(work.path(), "export").unwrap();
    let path = folder.path().to_path_buf();
    let page = folder.file("page.png");
    std::fs::write(&page, b"document content").unwrap();
    let held = hold_open(&page);

    drop(folder);

    assert!(page.exists(), "the held file stays for now");
    drop(held);
    clear_work_dir_in(work.path(), SystemTime::now()).unwrap();
    assert!(!path.exists(), "the next start removes the subfolder");
}

/// A name in the retry list that is no longer a plain entry of the work
/// folder (a link put there later) is not followed.
#[cfg(windows)]
#[test]
fn the_retry_list_never_follows_a_link() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let kept = outside.path().join("keep.pdf");
    std::fs::write(&kept, b"user").unwrap();
    let stage = work.path().join("organize-1.pdf");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);
    let _ = delete_work_files_in(work.path(), &[text(&stage)]);
    drop(held);
    std::fs::remove_file(&stage).unwrap();
    if !junction(&stage, outside.path()) {
        eprintln!("skip: no junction on this host");
        return;
    }

    let _ = clear_work_dir_in(work.path(), SystemTime::now());

    assert_eq!(std::fs::read(&kept).unwrap(), b"user");
}
