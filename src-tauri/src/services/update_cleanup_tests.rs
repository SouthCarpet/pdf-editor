//! Plan 177 A2, task 4: the cleanup of old installers. Oracle: controller
//! call 2 of the A2 plan (names, 7 days, links and foreign items stay).
//! `now` is injected; the age of an item is its modification time.
use super::*;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use tempfile::TempDir;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const SETUP: &str = "pdf-editor-setup-1.1.0.exe";
const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

/// A folder with items whose ages count back from `now`.
struct Base {
    tmp: TempDir,
    now: SystemTime,
}

impl Base {
    fn new() -> Self {
        Self {
            tmp: TempDir::new().unwrap(),
            now: SystemTime::now(),
        }
    }

    fn dir(&self) -> &Path {
        self.tmp.path()
    }

    fn set_age(&self, path: &Path, age: Duration) {
        open_for_times(path).set_modified(self.now - age).unwrap();
    }

    /// The file `name` of the given age.
    fn file(&self, name: &str, age: Duration) -> PathBuf {
        let path = self.dir().join(name);
        std::fs::write(&path, "setup").unwrap();
        self.set_age(&path, age);
        path
    }

    /// The folder `pdf-editor-update-<id>` with `files`, all of one age.
    fn download(&self, id: &str, files: &[&str], age: Duration) -> PathBuf {
        let name = format!("pdf-editor-update-{id}");
        let path = self.dir().join(&name);
        std::fs::create_dir(&path).unwrap();
        for file in files {
            self.file(&format!("{name}/{file}"), age);
        }
        self.set_age(&path, age);
        path
    }

    fn cleanup(&self) -> CleanupReport {
        cleanup_old_installers(self.dir(), self.now)
    }
}

/// A handle that may set the times of a file or a folder.
fn open_for_times(path: &Path) -> File {
    std::fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap()
}

/// A directory junction (needs no special right).
fn junction(link: &Path, target: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink /J {}", link.display());
}

fn only_kept(path: &Path, reason: KeepReason) -> CleanupReport {
    CleanupReport {
        removed: vec![],
        kept: vec![(path.to_path_buf(), reason)],
    }
}

#[test]
fn an_old_download_folder_goes_with_every_file_the_app_writes() {
    let base = Base::new();
    let full = base.download(
        "a",
        &[SETUP, "pdf-editor-setup-1.2.0.exe.part", "SHA256SUMS.txt"],
        8 * DAY,
    );
    let empty = base.download("b", &[], 8 * DAY);

    let mut report = base.cleanup();

    report.removed.sort();
    assert_eq!(report.removed, vec![full.clone(), empty.clone()]);
    assert_eq!(report.kept, vec![]);
    assert!(!full.exists() && !empty.exists());
}

#[test]
fn old_loose_setups_and_sums_go_from_the_base_folder() {
    let base = Base::new();
    let setup = base.file(SETUP, 8 * DAY);
    let sums = base.file("SHA256SUMS.txt", 8 * DAY);

    let mut report = base.cleanup();

    report.removed.sort();
    assert_eq!(report.removed, vec![sums.clone(), setup.clone()]);
    assert!(!setup.exists() && !sums.exists());
}

#[test]
fn cleanup_skips_links_and_young_files() {
    let base = Base::new();
    let young_folder = base.download("young", &[SETUP], 6 * DAY);
    let young_file = base.file(SETUP, 6 * DAY);
    let outside = TempDir::new().unwrap();
    let bait = outside.path().join(SETUP);
    std::fs::write(&bait, "foreign").unwrap();
    base.set_age(&bait, 30 * DAY);
    base.set_age(outside.path(), 30 * DAY);
    let link = base.dir().join("pdf-editor-update-x");
    junction(&link, outside.path());

    let mut report = cleanup_old_installers(base.dir(), base.now + 30 * DAY);
    // At that later date only the link stays.
    report.removed.sort();
    assert_eq!(report.removed, vec![young_file.clone(), young_folder]);
    assert_eq!(report.kept, vec![(link.clone(), KeepReason::Link)]);
    assert_eq!(std::fs::read_to_string(&bait).unwrap(), "foreign");
    assert!(link.exists());

    let young_folder = base.download("young", &[SETUP], 6 * DAY);
    let young_file = base.file(SETUP, 6 * DAY);
    let mut report = base.cleanup();
    report.kept.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        report,
        CleanupReport {
            removed: vec![],
            kept: vec![
                (young_file.clone(), KeepReason::Young),
                (link, KeepReason::Link),
                (young_folder.clone(), KeepReason::Young),
            ],
        }
    );
    assert!(young_folder.join(SETUP).exists() && young_file.exists());
}

#[test]
fn a_symlinked_setup_stays_with_its_target() {
    let base = Base::new();
    let outside = TempDir::new().unwrap();
    let target = outside.path().join("target.exe");
    std::fs::write(&target, "foreign").unwrap();
    let link = base.dir().join("pdf-editor-setup-9.9.9.exe");
    if std::os::windows::fs::symlink_file(&target, &link).is_err() {
        eprintln!("SKIPPED: this process cannot create symbolic links");
        return;
    }

    let report = cleanup_old_installers(base.dir(), base.now + 30 * DAY);

    assert_eq!(report, only_kept(&link, KeepReason::Link));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "foreign");
}

#[test]
fn a_junction_inside_an_old_download_folder_keeps_the_folder() {
    let base = Base::new();
    let outside = TempDir::new().unwrap();
    std::fs::write(outside.path().join(SETUP), "foreign").unwrap();
    let folder = base.download("a", &[SETUP], 8 * DAY);
    junction(&folder.join("pdf-editor-setup-2.0.0.exe"), outside.path());
    base.set_age(&folder, 8 * DAY);

    let report = base.cleanup();

    assert_eq!(report, only_kept(&folder, KeepReason::Link));
    assert!(folder.join(SETUP).exists());
    assert!(outside.path().join(SETUP).exists());
}

#[test]
fn a_foreign_file_keeps_the_whole_download_folder() {
    let base = Base::new();
    let folder = base.download("a", &[SETUP, "notes.txt"], 8 * DAY);

    let report = base.cleanup();

    assert_eq!(report, only_kept(&folder, KeepReason::ForeignFile));
    assert!(folder.join(SETUP).exists() && folder.join("notes.txt").exists());
}

#[test]
fn a_subfolder_keeps_the_whole_download_folder() {
    let base = Base::new();
    let folder = base.download("a", &[SETUP], 8 * DAY);
    std::fs::create_dir(folder.join("more")).unwrap();
    base.set_age(&folder, 8 * DAY);

    let report = base.cleanup();

    assert_eq!(report, only_kept(&folder, KeepReason::Subfolder));
    assert!(folder.join(SETUP).exists());
}

#[test]
fn one_young_file_keeps_an_old_download_folder() {
    let base = Base::new();
    let folder = base.download("a", &[SETUP, "SHA256SUMS.txt"], 8 * DAY);
    base.set_age(&folder.join("SHA256SUMS.txt"), 6 * DAY);

    let report = base.cleanup();

    assert_eq!(report, only_kept(&folder, KeepReason::Young));
    assert!(folder.join(SETUP).exists());
}

/// Boundary: "older than 7 days" leaves out exactly 7 days.
#[test]
fn an_item_of_exactly_seven_days_stays_and_a_second_more_goes() {
    let base = Base::new();
    let folder = base.download("exact", &[SETUP], 7 * DAY);
    let loose = base.file(SETUP, 7 * DAY + Duration::from_secs(1));

    let report = base.cleanup();

    assert_eq!(report.removed, vec![loose]);
    assert_eq!(report.kept, vec![(folder, KeepReason::Young)]);
}

#[test]
fn other_names_in_the_base_folder_are_not_touched() {
    let base = Base::new();
    let files = [
        "notes.txt",
        "other-setup-1.0.0.exe",
        "pdf-editor-setup-1.1.0.zip",
        "pdf-editor-setup-1.1.0.exe.part",
    ]
    .map(|name| base.file(name, 30 * DAY));
    let folder = base.dir().join("other-folder");
    std::fs::create_dir(&folder).unwrap();
    base.set_age(&folder, 30 * DAY);

    let report = base.cleanup();

    assert_eq!(report, CleanupReport::default());
    assert!(files.iter().all(|file| file.exists()) && folder.exists());
}

/// Version 1.1.0 downloaded to `%TEMP%`. There a loose file, also a
/// `SHA256SUMS.txt`, can belong to another program: only the folders go.
#[test]
fn cleanup_removes_old_1_1_0_temp_folders() {
    let base = Base::new();
    let old = base.download("old", &[SETUP], 8 * DAY);
    let young = base.download("young", &[SETUP], 6 * DAY);
    let foreign = base.download("zoo", &["report.docx"], 8 * DAY);
    let sums = base.file("SHA256SUMS.txt", 30 * DAY);
    let setup = base.file(SETUP, 30 * DAY);

    let mut report = cleanup_old_download_folders(base.dir(), base.now);

    report.kept.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(report.removed, vec![old.clone()]);
    assert_eq!(
        report.kept,
        vec![
            (young, KeepReason::Young),
            (foreign, KeepReason::ForeignFile)
        ]
    );
    assert!(!old.exists() && sums.exists() && setup.exists());
}

#[test]
fn a_missing_base_folder_is_nothing_to_clean() {
    let base = Base::new();

    let report = cleanup_old_installers(&base.dir().join("updates"), base.now);

    assert_eq!(report, CleanupReport::default());
    assert!(!base.dir().join("updates").exists());
}

#[test]
fn a_base_folder_that_is_a_link_is_refused() {
    let base = Base::new();
    let outside = Base::new();
    let folder = outside.download("a", &[SETUP], 30 * DAY);
    let link = base.dir().join("updates");
    junction(&link, outside.dir());

    let report = cleanup_old_installers(&link, base.now);

    assert_eq!(report, only_kept(&link, KeepReason::Link));
    assert!(folder.join(SETUP).exists());
}

/// Between the listing and the deletion a new file takes the old name. The
/// age is read again on the handle that deletes, so the new file stays.
#[test]
fn a_file_that_became_young_after_the_listing_stays() {
    let base = Base::new();
    let setup = base.file(SETUP, 8 * DAY);
    let replaced = setup.clone();
    let _hook = crate::util::test_hook::set(move |point, _path| {
        if point == crate::util::test_hook::CLEANUP_LISTED {
            std::fs::write(&replaced, "new").unwrap();
        }
    });

    let report = base.cleanup();

    assert_eq!(report, only_kept(&setup, KeepReason::Young));
    assert_eq!(std::fs::read_to_string(&setup).unwrap(), "new");
}
