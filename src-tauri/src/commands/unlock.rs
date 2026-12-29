// Phase 9 Task 54 — Unlock tool.
//
// Two-step UX: `detect_pdf_encryption` returns `true` when the input PDF is
// encrypted (`/Encrypt` dict present) without requiring the password; the
// React layer then prompts the user for a password and calls
// `unlock_pdf_cmd`, which delegates to `QpdfWrapper::decrypt`.
//
// Detection is tricky: `lopdf::Document::load` may fail outright for some
// encrypted PDFs (PasswordIncorrect etc.). We treat any load failure that
// surfaces a password-related token as "encrypted, no password yet" rather
// than propagating it as a corruption error, so the UI can drive straight
// to the password prompt.
//
// Delta D: in-process AES-256 routing (V=5, PDF 2.0) is a Phase 12+
// optimisation. v0 here funnels everything through qpdf which handles
// V<=4. AES-256 input will surface a SidecarFailed today.
// TODO: route V=5 to in-process AES-256.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::State;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct UnlockArgs {
    pub input: String,
    pub output: String,
    pub password: Option<String>,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnlockResult {
    Ok { output_paths: Vec<String> },
    PasswordRequired,
}

#[tauri::command]
#[specta::specta]
pub async fn detect_pdf_encryption(_state: State<'_, AppState>, input: String) -> AppResult<bool> {
    let p = PathBuf::from(input);
    tokio::task::spawn_blocking(move || -> AppResult<bool> {
        match crate::services::pdf_guard::load_even_locked(&p) {
            // Same union as LopdfReader::is_encrypted, for the same reason:
            // lopdf 0.44 reports a permission-locked file (empty user
            // password) as unencrypted because it already decrypted it.
            // See services/pdf_reader.rs and tests/encryption_detection_test.rs.
            Ok(doc) => Ok(doc.is_encrypted() || doc.was_encrypted()),
            Err(e) => {
                // lopdf can fail to load encrypted PDFs without the password.
                // Treat any password-mentioning error as "encrypted, password
                // required" so the UI knows to prompt rather than reporting a
                // generic corruption error.
                let msg = e.to_string().to_lowercase();
                if msg.contains("password") || msg.contains("encrypt") {
                    Ok(true)
                } else {
                    Err(AppError::pdf_load(e))
                }
            }
        }
    })
    .await
    .map_err(AppError::join)?
}

#[tauri::command]
#[specta::specta]
pub async fn unlock_pdf_cmd(
    state: State<'_, AppState>,
    args: UnlockArgs,
) -> AppResult<UnlockResult> {
    unlock_pdf(&state, args).await
}

/// The body of `unlock_pdf_cmd`, callable without Tauri (tests).
pub(crate) async fn unlock_pdf(state: &AppState, args: UnlockArgs) -> AppResult<UnlockResult> {
    let input = PathBuf::from(&args.input);
    let output = PathBuf::from(&args.output);
    // Plan 177 A1 fix round 1: qpdf writes into the work folder (it writes
    // its output also when it then exits with warnings); only a good result
    // replaces the user's file, atomically.
    let job = state.begin_job(&args.job_id);
    let folder = state.work_folder("unlock")?;
    let staged = folder.file("unlocked.pdf");
    let (password, cancel) = (args.password.as_deref(), Some(job.cancel.clone()));
    let result = state.qpdf.decrypt(&input, &staged, password, cancel).await;
    let outcome = match result {
        Ok(()) => folder
            .commit_results(&[(staged, output)], &job.cancel)
            .map(|()| UnlockResult::Ok {
                output_paths: vec![args.output.clone()],
            }),
        Err(error) => Err(password_error(error, password)),
    };
    folder.finish_with(outcome)
}

/// The error of qpdf when it opened no file with `password`. qpdf also says
/// "invalid password" when it got none; the user then has not typed one yet.
pub(crate) fn password_error(error: AppError, password: Option<&str>) -> AppError {
    let AppError::SidecarFailed { stderr_tail, .. } = &error else {
        return error;
    };
    let said = stderr_tail.to_lowercase();
    let is_typed = password.is_some_and(|typed| !typed.is_empty());
    if said.contains("invalid password") && is_typed {
        AppError::PasswordInvalid
    } else if said.contains("password") {
        AppError::PasswordRequired
    } else {
        error
    }
}
