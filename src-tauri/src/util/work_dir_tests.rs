//! Plan 177 A1, task 2: the app work folder for intermediate tool files
//! (spec 6.8, Safe save) and fix round 1, finding 2. Each test gets its own
//! temp folder as the work folder; the commands pass `paths::work_dir()` to
//! the same functions.

use super::{
    clear_work_dir_in, delete_work_files_in, open_save_source_in, open_work_file_in,
    work_file_path_in, LeftoverNotice, WorkFolder,
};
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

/// Runs `job` and gives back what it logged.
fn logged(job: impl FnOnce()) -> String {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);
    impl Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    tracing::subscriber::with_default(subscriber, job);
    let bytes = captured.0.lock().unwrap().clone();
    String::from_utf8(bytes).unwrap()
}

const RETRY_LIST: &str = ".retry-delete";

/// Fix round 2, finding 5. Behaviour: the start cleanup never reads the
/// retry list through a file symlink. Input: the list is a symlink to a
/// file outside the work folder that names a young work file. Expected (the
/// brief): the outside file is not read (a name from it would delete the
/// young file) and not changed, the link stays, and the cleanup logs that
/// it skips the list.
#[cfg(windows)]
#[test]
fn a_retry_list_that_is_a_file_symlink_is_never_read() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let young = work.path().join("organize-1.pdf");
    std::fs::write(&young, b"document content").unwrap();
    let outside_list = outside.path().join("list.txt");
    std::fs::write(&outside_list, b"organize-1.pdf\n").unwrap();
    let list = work.path().join(RETRY_LIST);
    if std::os::windows::fs::symlink_file(&outside_list, &list).is_err() {
        eprintln!("SKIPPED: no right to make a file symlink");
        return;
    }

    let mut cleared = Ok(());
    let log = logged(|| cleared = clear_work_dir_in(work.path(), SystemTime::now()));

    assert!(cleared.is_ok(), "the cleanup goes on: {cleared:?}");
    assert!(young.exists(), "a name read through the link is not used");
    assert_eq!(std::fs::read(&outside_list).unwrap(), b"organize-1.pdf\n");
    assert!(list.is_symlink(), "the link stays");
    assert!(log.contains("retry list"), "the skip is logged: {log}");
}

/// Fix round 2, finding 5. Behaviour: the start cleanup never reads the
/// retry list through a hard link. Input: the list is a second name of a
/// file outside the work folder that names a young work file. Expected: as
/// for the symlink; the outside file keeps its bytes and its name.
#[cfg(windows)]
#[test]
fn a_retry_list_that_is_a_hard_link_is_never_read() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let young = work.path().join("organize-1.pdf");
    std::fs::write(&young, b"document content").unwrap();
    let outside_list = outside.path().join("list.txt");
    std::fs::write(&outside_list, b"organize-1.pdf\n").unwrap();
    let list = work.path().join(RETRY_LIST);
    std::fs::hard_link(&outside_list, &list).unwrap();

    let mut cleared = Ok(());
    let log = logged(|| cleared = clear_work_dir_in(work.path(), SystemTime::now()));

    assert!(cleared.is_ok(), "the cleanup goes on: {cleared:?}");
    assert!(young.exists(), "a name read through the link is not used");
    assert_eq!(std::fs::read(&outside_list).unwrap(), b"organize-1.pdf\n");
    assert!(list.exists(), "the link stays");
    assert!(log.contains("retry list"), "the skip is logged: {log}");
}

/// Fix round 2, finding 5. Behaviour: a junction in the place of the retry
/// list is skipped, and the rest of the cleanup still runs. Input: the list
/// name is a junction to a user folder; the work folder also holds a work
/// file of 25 hours. Expected: the cleanup succeeds, the old work file goes,
/// the user's file and the junction stay.
#[cfg(windows)]
#[test]
fn a_retry_list_that_is_a_junction_is_skipped_and_the_cleanup_goes_on() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let old = work.path().join("organize-old.pdf");
    std::fs::write(&old, b"document content").unwrap();
    age_file(&old, now, 25);
    let list = work.path().join(RETRY_LIST);
    if !junction(&list, outside.path()) {
        return;
    }

    let cleared = clear_work_dir_in(work.path(), now);

    assert!(cleared.is_ok(), "the cleanup goes on: {cleared:?}");
    assert!(!old.exists(), "the old work file goes");
    assert_eq!(std::fs::read(&users_file).unwrap(), b"user data");
    assert!(list.exists(), "the junction stays");
    std::fs::remove_dir(&list).unwrap();
}

/// Fix round 2, finding 5. Behaviour: a held work file is not noted through
/// a linked retry list. Input: the list is a second name of an outside file
/// with the bytes "x"; a work file is held open, so its delete fails.
/// Expected: the delete reports the held file, and the outside file still
/// has the bytes "x" and two names (the list was not replaced).
#[cfg(windows)]
#[test]
fn a_held_work_file_is_not_noted_through_a_linked_retry_list() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let outside_list = outside.path().join("list.txt");
    std::fs::write(&outside_list, b"x\n").unwrap();
    let list = work.path().join(RETRY_LIST);
    std::fs::hard_link(&outside_list, &list).unwrap();
    let stage = work.path().join("organize-1.pdf");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);

    let outcome = delete_work_files_in(work.path(), &[text(&stage)]);
    drop(held);

    assert!(
        matches!(outcome, Err(AppError::IoError { .. })),
        "{outcome:?}"
    );
    assert_eq!(std::fs::read(&outside_list).unwrap(), b"x\n");
    assert_eq!(
        std::fs::read(&list).unwrap(),
        b"x\n",
        "the list is still the link"
    );
}

/// A name in the retry list that is no longer a plain entry of the work
/// folder (a link put there later) is not followed.
#[cfg(windows)]
#[test]
fn a_retry_list_entry_that_became_a_link_is_not_followed() {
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

// ---- Fix round 2, finding 5: the app's own reads of work files ----

/// Behaviour: a save reads a plain work file. Input: a work file with the
/// bytes "work bytes". Expected: the handle gives those bytes.
#[test]
fn a_plain_work_file_opens_for_a_save() {
    use std::io::Read;
    let work = tempfile::tempdir().unwrap();
    let staged = work.path().join("annotations-1.pdf");
    std::fs::write(&staged, b"work bytes").unwrap();

    let mut opened = open_work_file_in(work.path(), &text(&staged)).unwrap();

    let mut bytes = Vec::new();
    opened.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"work bytes");
}

/// Behaviour: a save never copies a work file through a hard link. Input:
/// the work file name is a second name of a file outside the work folder.
/// Expected (the brief of fix round 2): the open is refused, so the outside
/// bytes cannot reach a target.
#[cfg(windows)]
#[test]
fn a_work_file_that_is_a_hard_link_is_not_opened_for_a_save() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let staged = work.path().join("annotations-1.pdf");
    std::fs::hard_link(&users_file, &staged).unwrap();

    let opened = open_work_file_in(work.path(), &text(&staged));

    assert!(
        matches!(opened, Err(AppError::InvalidArgument { .. })),
        "{opened:?}"
    );
}

/// Behaviour: a save never copies a work file through a file symlink.
/// Input: the work file name is a symlink to a file outside the work
/// folder. Expected: the open is refused.
#[cfg(windows)]
#[test]
fn a_work_file_that_is_a_file_symlink_is_not_opened_for_a_save() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let staged = work.path().join("annotations-1.pdf");
    if std::os::windows::fs::symlink_file(&users_file, &staged).is_err() {
        eprintln!("SKIPPED: no right to make a file symlink");
        return;
    }

    let opened = open_work_file_in(work.path(), &text(&staged));

    assert!(
        matches!(opened, Err(AppError::InvalidArgument { .. })),
        "{opened:?}"
    );
}

/// Behaviour: only a path in the work folder is a work file. Input: a file
/// in another folder. Expected: `open_work_file_in` refuses it, and
/// `open_save_source_in` opens it as a file that the user chose.
#[test]
fn a_file_outside_the_work_folder_is_no_work_file_but_can_be_a_save_source() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();

    let as_work_file = open_work_file_in(work.path(), &text(&users_file));
    let as_source = open_save_source_in(work.path(), &text(&users_file));

    assert!(
        matches!(as_work_file, Err(AppError::InvalidArgument { .. })),
        "{as_work_file:?}"
    );
    assert!(as_source.is_ok(), "{as_source:?}");
}

/// Behaviour: nobody can put a link in the place of a stage folder while
/// its run is open. Input: a stage folder of a run that has not ended.
/// Expected: a rename of the folder is refused; after `finish` the name is
/// free.
#[cfg(windows)]
#[test]
fn a_stage_folder_cannot_be_renamed_while_its_run_is_open() {
    let work = tempfile::tempdir().unwrap();
    let folder = WorkFolder::new_in(work.path(), "optimize").unwrap();
    let path = folder.path().to_path_buf();

    let renamed = std::fs::rename(&path, work.path().join("moved"));

    assert!(renamed.is_err(), "the pin holds the folder: {renamed:?}");
    folder.finish().unwrap();
    assert!(!path.exists());
}

/// Behaviour: `commit` never copies a staged file through a hard link.
/// Input: the staged name is a second name of a file outside the stage
/// folder. Expected: the commit is refused and the target is not created.
#[cfg(windows)]
#[test]
fn commit_refuses_a_staged_file_that_is_a_hard_link() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let target = outside.path().join("result.pdf");
    let folder = WorkFolder::new_in(work.path(), "compress").unwrap();
    let staged = folder.file("compressed.pdf");
    std::fs::hard_link(&users_file, &staged).unwrap();

    let committed = folder.commit(&staged, &target);

    assert!(
        matches!(committed, Err(AppError::InvalidArgument { .. })),
        "{committed:?}"
    );
    assert!(!target.exists(), "nothing reaches the target");
}

/// Behaviour: `commit` takes only a file of its own stage folder. Input: a
/// plain file in another folder. Expected: the commit is refused and the
/// target is not created.
#[test]
fn commit_refuses_a_file_outside_the_stage_folder() {
    let work = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let users_file = outside.path().join("contract.pdf");
    std::fs::write(&users_file, b"user data").unwrap();
    let target = outside.path().join("result.pdf");
    let folder = WorkFolder::new_in(work.path(), "compress").unwrap();

    let committed = folder.commit(&users_file, &target);

    assert!(
        matches!(committed, Err(AppError::InvalidArgument { .. })),
        "{committed:?}"
    );
    assert!(!target.exists(), "nothing reaches the target");
}

/// Behaviour: a stage folder is never made through a linked work folder.
/// Input: the work folder is a junction to a user folder. Expected: no
/// stage folder is made, and the user folder stays empty.
#[cfg(windows)]
#[test]
fn a_stage_folder_in_a_linked_work_folder_is_refused() {
    let parent = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let work = parent.path().join("work");
    if !junction(&work, outside.path()) {
        return;
    }

    let folder = WorkFolder::new_in(&work, "optimize");

    assert!(folder.is_err(), "{folder:?}");
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    std::fs::remove_dir(&work).unwrap();
}

// ---- Fix round 2, finding 4: the finish step of a stage folder ----

/// A notice that counts how many times it ran.
fn counting_notice() -> (
    LeftoverNotice,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let count = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    let notice: LeftoverNotice = std::sync::Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    (notice, count)
}

fn notes(count: &std::sync::atomic::AtomicUsize) -> usize {
    count.load(std::sync::atomic::Ordering::SeqCst)
}

/// Behaviour: a stage folder that cannot be removed keeps the outcome of
/// its run, and the user is told. Input: another program holds a file in
/// the folder; the run saved. Expected (the brief of fix round 2): the
/// saved outcome comes back, the note runs once, and the start after the
/// hold ends removes the folder.
#[cfg(windows)]
#[test]
fn a_held_file_in_a_stage_folder_keeps_the_saved_outcome_and_gives_the_note() {
    let work = tempfile::tempdir().unwrap();
    let (notice, count) = counting_notice();
    let folder = WorkFolder::new_in(work.path(), "optimize")
        .unwrap()
        .with_notice(notice);
    let path = folder.path().to_path_buf();
    let stage = folder.file("flat.pdf");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);

    let outcome = folder.finish_with(Ok("saved"));

    assert_eq!(outcome.unwrap(), "saved");
    assert_eq!(notes(&count), 1, "the user gets the note once");
    assert!(stage.exists(), "the held file stays for now");
    drop(held);
    clear_work_dir_in(work.path(), SystemTime::now()).unwrap();
    assert!(
        !path.exists(),
        "the start after the hold removes the folder"
    );
}

/// Behaviour: a stage folder that stays does not replace the error of a
/// failed run. Input: a held file in the folder; the run was cancelled.
/// Expected: the outcome is still `cancelled`, and the note runs once.
#[cfg(windows)]
#[test]
fn a_stage_folder_that_stays_keeps_the_error_of_a_failed_run() {
    let work = tempfile::tempdir().unwrap();
    let (notice, count) = counting_notice();
    let folder = WorkFolder::new_in(work.path(), "optimize")
        .unwrap()
        .with_notice(notice);
    let stage = folder.file("flat.pdf");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);

    let outcome = folder.finish_with::<()>(Err(AppError::Cancelled));
    drop(held);

    assert!(matches!(outcome, Err(AppError::Cancelled)), "{outcome:?}");
    assert_eq!(notes(&count), 1);
}

/// Behaviour: `finish` gives the cleanup result. Input: one run with a held
/// file, one run with none. Expected: the first reports an I/O error and
/// the folder stays; the second succeeds, removes the folder and gives no
/// note.
#[cfg(windows)]
#[test]
fn finish_reports_whether_the_stage_folder_stays() {
    let work = tempfile::tempdir().unwrap();
    let (notice, count) = counting_notice();
    let clean = WorkFolder::new_in(work.path(), "split")
        .unwrap()
        .with_notice(notice.clone());
    let clean_path = clean.path().to_path_buf();
    std::fs::write(clean.file("part.pdf"), b"document content").unwrap();

    let cleaned = clean.finish();

    assert!(cleaned.is_ok(), "{cleaned:?}");
    assert!(!clean_path.exists());
    assert_eq!(notes(&count), 0, "a clean finish gives no note");

    let stuck = WorkFolder::new_in(work.path(), "split")
        .unwrap()
        .with_notice(notice);
    let stuck_path = stuck.path().to_path_buf();
    let stage = stuck.file("part.pdf");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);

    let left = stuck.finish();
    drop(held);

    assert!(matches!(left, Err(AppError::IoError { .. })), "{left:?}");
    assert!(stuck_path.exists());
    assert_eq!(notes(&count), 1);
}

/// Behaviour: a run that ends with no `finish` (an early return) still
/// cleans up, and still tells the user when the folder stays. Input: a held
/// file in the folder; the folder is dropped. Expected: the note runs once.
#[cfg(windows)]
#[test]
fn a_dropped_stage_folder_with_a_held_file_gives_the_note() {
    let work = tempfile::tempdir().unwrap();
    let (notice, count) = counting_notice();
    let folder = WorkFolder::new_in(work.path(), "export")
        .unwrap()
        .with_notice(notice);
    let stage = folder.file("page.png");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);

    drop(folder);
    drop(held);

    assert_eq!(notes(&count), 1);
}

/// Behaviour: a start removes a noted stage folder only when nothing holds
/// its files. Input: the hold is still there at the first start, and gone
/// at the second. Expected: the first start reports the folder and keeps
/// it; the second removes it.
#[cfg(windows)]
#[test]
fn a_start_keeps_a_noted_stage_folder_while_its_file_is_held() {
    let work = tempfile::tempdir().unwrap();
    let folder = WorkFolder::new_in(work.path(), "export").unwrap();
    let path = folder.path().to_path_buf();
    let stage = folder.file("page.png");
    std::fs::write(&stage, b"document content").unwrap();
    let held = hold_open(&stage);
    let _left = folder.finish();

    let first_start = clear_work_dir_in(work.path(), SystemTime::now());

    assert!(
        first_start.is_err(),
        "the folder is reported: {first_start:?}"
    );
    assert!(stage.exists(), "a held file stays");
    drop(held);
    clear_work_dir_in(work.path(), SystemTime::now()).unwrap();
    assert!(!path.exists(), "the second start removes the folder");
}

/// Behaviour: `keep` leaves a result that the user still reads, with no
/// note; the start cleanup removes it by its age. Input: a kept folder.
/// Expected: it stays at a start now, and goes at a start 25 hours later.
#[test]
fn a_kept_stage_folder_stays_until_it_is_old() {
    let work = tempfile::tempdir().unwrap();
    let (notice, count) = counting_notice();
    let folder = WorkFolder::new_in(work.path(), "compare")
        .unwrap()
        .with_notice(notice);
    std::fs::write(folder.file("diff.png"), b"document content").unwrap();
    let now = SystemTime::now();

    let path = folder.keep();

    clear_work_dir_in(work.path(), now).unwrap();
    assert!(path.join("diff.png").exists(), "a young result stays");
    assert_eq!(notes(&count), 0, "a kept result gives no note");
    clear_work_dir_in(work.path(), now + Duration::from_secs(25 * 3600)).unwrap();
    assert!(!path.exists(), "an old result goes");
}
