//! LibreOffice in Settings > Components (`services/libreoffice_install.rs`).
use crate::error::{AppError, AppResult};
use crate::services::libreoffice_install::{
    install_with, run_hidden, winget_path, LibreOfficeInstall,
};
use crate::sidecars::soffice::SofficeWrapper;

/// True when Office conversion finds a LibreOffice.
#[tauri::command]
#[specta::specta]
pub async fn libreoffice_installed() -> AppResult<bool> {
    tokio::task::spawn_blocking(SofficeWrapper::is_installed)
        .await
        .map_err(AppError::join)
}

/// Installs LibreOffice with winget. Only after a click on **Install**; ends
/// when winget ends.
#[tauri::command]
#[specta::specta]
pub async fn install_libreoffice() -> AppResult<LibreOfficeInstall> {
    tokio::task::spawn_blocking(|| {
        install_with(winget_path(), run_hidden, SofficeWrapper::is_installed)
    })
    .await
    .map_err(AppError::join)
}
