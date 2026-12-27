//! "Sign with certificate" (plan 177 A5 part C): the list of the certificates
//! of the user, and one signature as the last write of a new file.
//!
//! The front end names a certificate by its hash and gets no handle. Windows
//! or the card asks for the PIN in a window of its own, which belongs to the
//! window of the app. The work runs on a blocking thread, so the app stays
//! alive while Windows waits.
use crate::app_state::AppState;
use crate::commands::flatten::refuse_open_files;
use crate::error::{on_blocking_thread, AppError, AppResult};
use crate::services::flatten::{is_protected, FlattenProblem};
use crate::services::pades::{
    sign_pades_bb, CertificateDate, CertificateInfo, Certificates, OlderSignatures, OwnerWindow,
    PadesError, Signing,
};
use crate::services::signature_check::is_kept;
use crate::util::atomic_write::SaveError;
use crate::util::work_dir::open_save_source_in;
use chrono::Utc;
use serde::Deserialize;
use std::io::Read;
use std::path::Path;
use tauri::{State, WebviewWindow};

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct SignCopyArgs {
    /// The bytes to sign: a work file, or the file of the tab when nothing is
    /// pending.
    pub input: String,
    /// The file that the tab works on. It says if the document is protected,
    /// because a work file has lost that.
    pub source: String,
    pub target: String,
    /// Files that the target must not be, next to the two above.
    pub keep: Vec<String>,
    /// SHA-256 of the certificate, from the list.
    pub certificate: String,
    /// The user agreed to a certificate that is out of date.
    pub out_of_date_is_fine: bool,
    /// The user agreed that the pending edits break an older signature.
    pub older_may_break: bool,
    pub job_id: String,
}

/// The certificates that Windows links to a private key. No key opens.
#[tauri::command]
#[specta::specta]
pub async fn list_certificates_cmd() -> AppResult<Vec<CertificateInfo>> {
    on_blocking_thread(|| Ok(Certificates::of_user()?.list(Utc::now()))).await
}

/// Writes the signed copy to a new file. `cancel_job(job_id)` cannot close the
/// window of Windows, but no file appears after it.
#[tauri::command]
#[specta::specta]
pub async fn sign_copy_cmd(
    window: WebviewWindow,
    state: State<'_, AppState>,
    args: SignCopyArgs,
) -> AppResult<()> {
    let work = state.work_root()?;
    let owner = window.hwnd().map_err(|error| AppError::Internal {
        detail: error.to_string(),
    })?;
    let owner = Some(OwnerWindow(owner.0 as isize));
    let job_id = args.job_id.clone();
    let token = state.cancellation.register(&job_id);
    let result = on_blocking_thread(move || {
        let certificates = Certificates::of_user()?;
        sign_copy(&work, &args, &certificates, owner, &|| token.is_cancelled())
    })
    .await;
    state.cancellation.forget(&job_id);
    result
}

/// Everything that can be refused is refused before the key opens, so the
/// user enters no PIN for nothing.
pub(crate) fn sign_copy(
    work: &Path,
    args: &SignCopyArgs,
    certificates: &Certificates,
    owner: Option<OwnerWindow>,
    is_cancelled: &dyn Fn() -> bool,
) -> AppResult<()> {
    let target = Path::new(&args.target);
    check_target(target, args)?;
    if is_protected(Path::new(&args.source))? {
        return Err(FlattenProblem::Protected.into());
    }
    let certificate = certificates.signing_certificate(&args.certificate, owner)?;
    if certificate.date(Utc::now()) != CertificateDate::Valid && !args.out_of_date_is_fine {
        return Err(PadesError::OutOfDate.into());
    }
    let mut document = Vec::new();
    open_save_source_in(work, &args.input)?.read_to_end(&mut document)?;
    let older = if args.older_may_break {
        OlderSignatures::MayBeBroken
    } else {
        OlderSignatures::StayRight
    };
    let signing = Signing {
        certificate: &certificate,
        older,
        is_cancelled,
    };
    Ok(sign_pades_bb(document, target, &signing)?)
}

fn check_target(target: &Path, args: &SignCopyArgs) -> AppResult<()> {
    refuse_open_files(target, &args.keep)?;
    refuse_open_files(target, [&args.input, &args.source])?;
    if is_kept(target, false)? {
        return Err(SaveError::Signed.into());
    }
    Ok(())
}

#[cfg(test)]
#[path = "certificates_tests.rs"]
mod tests;
