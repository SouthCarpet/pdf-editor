use crate::error::Reason;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::services::pages::page_total;
use crate::services::pdf_guard::refuse_locked;
use crate::sidecars::manager::{SidecarManager, SidecarRunSpec};
use crate::util::install_detect::LIBREOFFICE_DOWNLOAD_URL;

const SOFFICE_RELATIVE: &str = "resources/libreoffice/App/libreoffice/program/soffice.exe";

/// The error Office conversion returns when LibreOffice is not found.
pub fn libreoffice_missing() -> AppError {
    AppError::LibreofficeMissing {
        detail: LIBREOFFICE_DOWNLOAD_URL.to_owned(),
    }
}

#[cfg(windows)]
fn installed_soffice() -> Option<PathBuf> {
    crate::util::install_detect::find_libreoffice(
        &crate::util::install_detect::WindowsRegistry,
        Path::is_file,
    )
}

#[cfg(not(windows))]
fn installed_soffice() -> Option<PathBuf> {
    None
}

pub struct SofficeWrapper {
    mgr: SidecarManager,
}

impl SofficeWrapper {
    pub fn new(mgr: SidecarManager) -> Self {
        Self { mgr }
    }

    /// True when Office conversion finds a LibreOffice.
    pub fn is_installed() -> bool {
        Self::resolve().is_some()
    }

    /// A portable tree next to the app (developer builds), then the
    /// LibreOffice install the registry lists (`install_detect`, the same
    /// rule the setup uses). `None` when neither exists.
    fn resolve() -> Option<PathBuf> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        let workspace = std::env::var("CARGO_MANIFEST_DIR").ok().map(PathBuf::from);
        exe_dir
            .into_iter()
            .chain(workspace)
            .map(|dir| dir.join(SOFFICE_RELATIVE))
            .find(|path| path.is_file())
            .or_else(installed_soffice)
    }

    pub async fn convert_to_pdf(
        &self,
        input: &Path,
        out_dir: &Path,
        cancel: Option<CancellationToken>,
    ) -> AppResult<PathBuf> {
        self.convert(input, out_dir, "pdf", cancel).await
    }

    pub async fn convert(
        &self,
        input: &Path,
        out_dir: &Path,
        target_format: &str,
        cancel: Option<CancellationToken>,
    ) -> AppResult<PathBuf> {
        // LibreOffice asks for a password in a window that nobody sees.
        refuse_locked(input).await?;
        // It also draws the pages of a damaged PDF that it can read, and leaves
        // out the others without a word.
        let extension = input.extension();
        if extension.is_some_and(|name| name.eq_ignore_ascii_case("pdf")) {
            page_total(input).await?;
        }
        let bin = Self::resolve().ok_or_else(libreoffice_missing)?;
        let user_profile = out_dir.join(".lo-profile");
        std::fs::create_dir_all(&user_profile).ok();

        let spec = SidecarRunSpec {
            name: "soffice".into(),
            args: arguments(input, out_dir, target_format, &user_profile),
            stdin: None,
            timeout: Some(Duration::from_secs(180)),
            cancellation: cancel,
        };
        self.mgr.run_program(&bin, spec).await?;

        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
        // A target is an extension, or an extension with the name of a filter
        // after a colon.
        let extension = target_format.split(':').next().unwrap_or(target_format);
        let candidate = out_dir.join(format!("{stem}.{extension}"));
        if !candidate.exists() {
            return Err(Reason::OfficeNoResult.into());
        }
        Ok(candidate)
    }
}

fn arguments(
    input: &Path,
    out_dir: &Path,
    target_format: &str,
    user_profile: &Path,
) -> Vec<String> {
    let profile = user_profile.to_string_lossy().replace('\\', "/");
    let mut args = vec![
        "--headless".into(),
        "--norestore".into(),
        "--nologo".into(),
        "--nofirststartwizard".into(),
    ];
    args.extend(reader_of(input, target_format).map(String::from));
    args.extend([
        "--convert-to".into(),
        target_format.into(),
        "--outdir".into(),
        out_dir.display().to_string(),
        input.display().to_string(),
        format!("-env:UserInstallation=file:///{profile}"),
    ]);
    args
}

/// How LibreOffice reads the input. By itself it opens a PDF as a drawing and
/// an HTML file as a web page, and those two have no text formats to write.
fn reader_of(input: &Path, target_format: &str) -> Option<&'static str> {
    let extension = input.extension().and_then(|extension| extension.to_str());
    match (extension?.to_ascii_lowercase().as_str(), target_format) {
        (_, "pdf") => None,
        ("pdf", _) => Some("--infilter=writer_pdf_import"),
        ("html", _) => Some("--infilter=HTML (StarWriter)"),
        _ => None,
    }
}
