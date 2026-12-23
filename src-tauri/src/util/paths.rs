use crate::util::pinned_dir::{PinnedDir, Refused};
use anyhow::{Context, Result};
use directories::ProjectDirs;
use std::path::{Path, PathBuf};

/// The data folder of the app. Only computes the path; creates nothing.
fn app_data_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "PdfEditor", "PdfEditor")
        .context("could not determine project dirs")?;
    Ok(dirs.data_dir().to_path_buf())
}

pub fn app_data_dir() -> Result<PathBuf> {
    let dir = app_data_path()?;
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    Ok(dir)
}

/// The path of `settings.json`. Creates nothing.
pub fn settings_file() -> Result<PathBuf> {
    Ok(app_data_path()?.join("settings.json"))
}

/// `settings_file` in a data folder that exists.
pub fn settings_path() -> Result<PathBuf> {
    app_data_dir()?;
    settings_file()
}
pub fn db_path() -> Result<PathBuf> {
    Ok(app_data_dir()?.join("app.db"))
}
pub fn logs_dir() -> Result<PathBuf> {
    Ok(app_data_dir()?.join("logs"))
}
pub fn pipeline_presets_dir() -> Result<PathBuf> {
    Ok(app_data_dir()?.join("pipeline-presets"))
}
pub fn projects_dir() -> Result<PathBuf> {
    Ok(app_data_dir()?.join("projects"))
}
/// The folder that holds the OCR language folders
/// (`services/ocr_languages.rs`): the app data folder. Creates nothing.
pub fn ocr_data_dir() -> Result<PathBuf> {
    refuse_in_unit_test("OCR language")?;
    app_data_path()
}

/// Plan 177 A1: intermediate files of the tools (Organize stages, the
/// result before the atomic save). Never a user folder.
pub fn work_dir() -> Result<PathBuf> {
    refuse_in_unit_test("work")?;
    let dir = app_data_dir()?.join("work");
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    Ok(dir)
}

/// Plan 177 A3 P4: the base copies of the timed save (`util::base_copies`).
/// Not in `work_dir`, which is cleared by age.
pub fn base_copies_dir() -> Result<PathBuf> {
    refuse_in_unit_test("base copy")?;
    let dir = app_data_dir()?.join("base-copies");
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    Ok(dir)
}

/// `%LOCALAPPDATA%\PDF Editor\updates`, below `%LOCALAPPDATA%`. Not the
/// program folder, which is `%LOCALAPPDATA%\Programs\PDF Editor`.
const UPDATES_BELOW_LOCAL: [&str; 2] = ["PDF Editor", "updates"];

/// The updates folder below `local`. Only computes the path.
pub fn updates_path_in(local: &Path) -> PathBuf {
    local.join(UPDATES_BELOW_LOCAL.iter().collect::<PathBuf>())
}

/// The updates folder, checked and held open: while this lives, nobody can
/// rename or replace it or a folder above it, so `path` stays the folder
/// that was checked.
#[derive(Debug)]
pub struct UpdatesDir {
    path: PathBuf,
    _pin: PinnedDir,
}

impl UpdatesDir {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Plan 177 A2: the folder of the update downloads, created when missing.
/// A link at it or at `%LOCALAPPDATA%\PDF Editor` is refused.
pub fn updates_dir() -> Result<UpdatesDir> {
    updates_dir_in(&real_local_app_data()?)
}

/// `updates_dir` without the creation: `None` when no update ever ran.
pub fn existing_updates_dir() -> Result<Option<UpdatesDir>> {
    match open_updates(&real_local_app_data()?, false) {
        Err(refused) if refused.is_missing() => Ok(None),
        opened => Ok(Some(opened.map_err(std::io::Error::from)?)),
    }
}

/// `updates_dir` below the given `%LOCALAPPDATA%`.
pub fn updates_dir_in(local: &Path) -> Result<UpdatesDir> {
    let opened = open_updates(local, true).map_err(std::io::Error::from);
    opened.with_context(|| format!("open {}", updates_path_in(local).display()))
}

fn open_updates(local: &Path, create: bool) -> Result<UpdatesDir, Refused> {
    let mut pin = PinnedDir::shared_base(local)?;
    for name in UPDATES_BELOW_LOCAL {
        pin = match pin.shared_child(name.as_ref()) {
            Err(refused) if create && refused.is_missing() => pin.create_dir(name.as_ref())?,
            opened => opened?,
        };
    }
    Ok(UpdatesDir {
        path: updates_path_in(local),
        _pin: pin,
    })
}

/// `%LOCALAPPDATA%`; a unit test gives its own folder to `updates_dir_in`.
fn real_local_app_data() -> Result<PathBuf> {
    refuse_in_unit_test("updates")?;
    let base = directories::BaseDirs::new().context("could not determine the user folders")?;
    Ok(base.data_local_dir().to_path_buf())
}

/// A unit test never uses the work folder, the base copy folder or the
/// updates folder of the installed app. It gives its own folder (`AppState::with_work_root`, the
/// `_in` functions of `util::work_dir`, or `updates_dir_in`).
fn refuse_in_unit_test(folder: &str) -> Result<()> {
    if cfg!(test) {
        anyhow::bail!("a unit test must use its own {folder} folder");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_dir_is_created_below_local_app_data_and_found_again() {
        let local = tempfile::TempDir::new().unwrap();
        let expected = local.path().join(r"PDF Editor\updates");

        for _ in 0..2 {
            let updates = updates_dir_in(local.path()).unwrap();
            assert_eq!(updates.path(), expected);
            assert!(expected.is_dir());
        }
    }

    /// A link at either level is refused and nothing is made behind it.
    #[test]
    fn updates_dir_refuses_a_link_at_both_levels() {
        for linked in ["PDF Editor", r"PDF Editor\updates"] {
            let local = tempfile::TempDir::new().unwrap();
            let outside = tempfile::TempDir::new().unwrap();
            let link = local.path().join(linked);
            std::fs::create_dir_all(link.parent().unwrap()).unwrap();
            let made = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(outside.path())
                .output()
                .unwrap();
            assert!(made.status.success(), "mklink /J {linked}");

            assert!(updates_dir_in(local.path()).is_err(), "{linked}");
            assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
        }
    }

    /// The path cannot change while the app holds the folder, so a check of
    /// it stays true until the download has its own pin.
    #[test]
    fn updates_dir_cannot_be_renamed_while_it_is_held() {
        let local = tempfile::TempDir::new().unwrap();
        let updates = updates_dir_in(local.path()).unwrap();
        let app = local.path().join("PDF Editor");

        assert!(std::fs::rename(&app, local.path().join("moved")).is_err());
        assert!(std::fs::rename(updates.path(), app.join("moved")).is_err());

        drop(updates);
        assert!(std::fs::rename(&app, local.path().join("moved")).is_ok());
    }

    /// Oracle: the error text of the refusal.
    #[test]
    fn the_real_updates_folder_is_refused_in_a_unit_test() {
        let refused = updates_dir().err().map(|e| e.to_string());

        assert_eq!(
            refused.as_deref(),
            Some("a unit test must use its own updates folder")
        );
    }

    /// The setup of 1.2.0 writes `start_language` to this exact path
    /// (plan 177 A2, task 5). Oracle: `docs/install-contract.md`, "User data".
    #[cfg(windows)]
    #[test]
    fn settings_path_is_roaming_pdfeditor_data() {
        let roaming = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap());

        assert_eq!(
            settings_file().unwrap(),
            roaming.join(r"PdfEditor\PdfEditor\data\settings.json")
        );
    }

    /// Behaviour: a unit test cannot reach the work folder of the installed
    /// app, so a tool test that forgets its own work folder fails.
    /// Oracle: the error text of the refusal.
    #[test]
    fn the_work_folder_of_the_installed_app_is_refused_in_a_unit_test() {
        let refused = work_dir().unwrap_err();

        assert_eq!(
            refused.to_string(),
            "a unit test must use its own work folder"
        );
    }
}
