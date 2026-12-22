//! About, update-check and update-install commands (plan 119).
//!
//! The release check runs only through `check_for_update`, which reads the
//! effective consent itself: on until the user turns it off, and off when the
//! settings file cannot be used. The frontend asks the user at the first
//! start and sends no automatic check (at app start, when About opens) before
//! the answer; the manual button works at once. Every path meets the same
//! gate here.
//! `download_update` reads the same consent before it sends anything, and
//! `install_update` starts only the setup that `download_update` verified.
use crate::error::{AppError, AppResult};
use crate::persistence::settings::{self, UpdatePrefs};
use crate::services::release_check::{self, UpdateCheck};
use crate::services::update_cleanup::{self, CleanupReport, KeepReason};
use crate::services::update_install::{self, UpdateInstall, UpdateInstallStatus, VerifiedSetup};
use crate::util::paths::{existing_updates_dir, settings_path, updates_dir};
use serde::Serialize;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

/// The setup the last `download_update` verified. `install_update` starts
/// only this file, never a path from the frontend.
static VERIFIED_SETUP: Mutex<Option<VerifiedSetup>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct BuildInfo {
    /// Release version of this build (`X.Y.Z`).
    pub version: String,
    /// Git commit the build was made from, or `unknown`.
    pub commit: String,
    /// The build had uncommitted changes.
    pub dirty: bool,
}

fn internal(error: impl std::fmt::Display) -> AppError {
    AppError::Internal {
        detail: error.to_string(),
    }
}

#[tauri::command]
#[specta::specta]
pub fn build_info() -> BuildInfo {
    BuildInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        commit: option_env!("PDF_EDITOR_BUILD_COMMIT")
            .unwrap_or("unknown")
            .to_owned(),
        dirty: option_env!("PDF_EDITOR_BUILD_DIRTY") == Some("true"),
    }
}

/// A failed write as the UI shows it, with its cause when there is one.
fn not_stored(error: anyhow::Error) -> AppError {
    AppError::io_cause(error.as_ref()).unwrap_or_else(|| AppError::IoError {
        detail: format!("{error:#}"),
    })
}

/// The effective consent, whether the user has answered, and the two stored
/// choices of the update notice.
#[tauri::command]
#[specta::specta]
pub async fn get_update_prefs() -> AppResult<UpdatePrefs> {
    let path = settings_path().map_err(internal)?;
    Ok(settings::update_prefs(&path).await)
}

#[tauri::command]
#[specta::specta]
pub async fn set_update_check_enabled(enabled: bool) -> AppResult<()> {
    let path = settings_path().map_err(internal)?;
    settings::set_update_check_enabled(&path, enabled)
        .await
        .map_err(not_stored)
}

/// "Skip this version" of the update notice; `None` skips nothing.
#[tauri::command]
#[specta::specta]
pub async fn set_skipped_version(version: Option<String>) -> AppResult<()> {
    let path = settings_path().map_err(internal)?;
    settings::set_skipped_version(&path, version)
        .await
        .map_err(not_stored)
}

/// "Don't show again" of the update notice, and its undo in Settings.
#[tauri::command]
#[specta::specta]
pub async fn set_update_notice_hidden(hidden: bool) -> AppResult<()> {
    let path = settings_path().map_err(internal)?;
    settings::set_update_notice_hidden(&path, hidden)
        .await
        .map_err(not_stored)
}

#[tauri::command]
#[specta::specta]
pub async fn check_for_update() -> UpdateCheck {
    check_for_update_with(settings_path().ok(), release_check::send_request).await
}

/// The body of `check_for_update`: reads the effective consent from
/// `settings` (no path counts as off) and only then lets `send` run.
pub async fn check_for_update_with<F, Fut>(settings: Option<PathBuf>, send: F) -> UpdateCheck
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<(u16, Vec<u8>), String>>,
{
    let consent = effective_consent(settings).await;
    release_check::check_with(consent, env!("CARGO_PKG_VERSION"), send).await
}

/// No settings path counts as off.
async fn effective_consent(settings: Option<PathBuf>) -> bool {
    match settings {
        Some(path) => settings::update_check_enabled(&path).await,
        None => false,
    }
}

/// Downloads and verifies the setup of release `tag` (the tag the check
/// showed) to a new folder `pdf-editor-update-<random>` in the updates
/// folder (`paths::updates_dir`). Only after a click on **Update**; the
/// frontend asks about unsaved work first. The stored setup keeps both
/// folders pinned until it is replaced or the app exits.
#[tauri::command]
#[specta::specta]
pub async fn download_update(tag: String) -> UpdateInstall {
    let consent = effective_consent(settings_path().ok()).await;
    let updates = match updates_dir() {
        Ok(updates) => updates,
        Err(error) => return UpdateInstall::failed(no_updates_dir(error)),
    };
    let result = update_install::download_update_with(
        consent,
        &tag,
        updates.path(),
        release_check::send_request,
        &release_check::HttpDownload,
        std::convert::identity::<std::fs::File>,
    )
    .await;
    match result {
        Ok(setup) => {
            let reply = UpdateInstall::ready(&setup);
            *VERIFIED_SETUP.lock().unwrap_or_else(|e| e.into_inner()) = Some(setup);
            reply
        }
        Err(failure) => UpdateInstall::failed(failure),
    }
}

/// Without the updates folder there is no place for the download.
fn no_updates_dir(error: anyhow::Error) -> update_install::Failure {
    update_install::Failure {
        status: UpdateInstallStatus::DiskError,
        detail: format!("{error:#}"),
    }
}

/// At app start, in the background: removes the setups that earlier updates
/// left (`services/update_cleanup.rs`). Problems only go to the log.
pub fn clear_old_installers() {
    let now = SystemTime::now();
    log_kept(update_cleanup::cleanup_old_download_folders(
        &std::env::temp_dir(),
        now,
    ));
    match existing_updates_dir() {
        Ok(Some(updates)) => {
            log_kept(update_cleanup::cleanup_old_installers(updates.path(), now));
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(target: "update", "could not open the updates folder: {error:#}");
        }
    }
}

/// A young download is normal and is not logged.
fn log_kept(report: CleanupReport) {
    for (path, reason) in report.kept {
        if reason != KeepReason::Young {
            tracing::warn!(target: "update", "kept {}: {reason:?}", path.display());
        }
    }
}

/// Hashes the verified setup again, starts it with
/// `update_install::UPDATE_SETUP_ARGS` (it asks nothing) and exits the app so
/// the setup can replace its files. The frontend has asked about unsaved work
/// before this call.
#[tauri::command]
#[specta::specta]
pub fn install_update(app: tauri::AppHandle) -> UpdateInstall {
    let verified = VERIFIED_SETUP
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(setup) = verified else {
        return UpdateInstall::failed(update_install::Failure {
            status: UpdateInstallStatus::NoSetup,
            detail: "download the update first".into(),
        });
    };
    match update_install::start_verified(&setup, &update_install::run_setup) {
        Ok(()) => {
            app.exit(0);
            UpdateInstall::started(&setup)
        }
        Err(failure) => UpdateInstall::failed(failure),
    }
}
