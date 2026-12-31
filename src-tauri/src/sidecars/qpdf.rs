use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use crate::error::AppResult;
use crate::services::pdf_guard::{copy_without_tail, or_password_required};
use crate::sidecars::manager::{SidecarManager, SidecarRunSpec};

/// What `QpdfWrapper::rewrite` changes in the structure of a file.
#[derive(Debug, Clone, Copy)]
pub struct RewriteParts {
    pub object_streams: bool,
    /// Takes the fonts and the pictures that a page names and does not use.
    pub remove_unused: bool,
}

/// The file that qpdf reads: the input, or a copy with no bytes after its end.
/// With a long tail qpdf repairs the file, warns and ends with an error.
struct Source {
    path: PathBuf,
    is_copy: bool,
}

impl Source {
    /// A copy stands beside `output`, in the work folder of the run.
    async fn of(input: &Path, output: &Path) -> AppResult<Self> {
        let copy = output.with_extension("source.pdf");
        let is_copy = copy_without_tail(input, &copy).await?;
        let path = if is_copy { copy } else { input.to_path_buf() };
        Ok(Self { path, is_copy })
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if self.is_copy {
            // The work folder goes after the run, also with this file.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub struct QpdfWrapper {
    mgr: SidecarManager,
}

impl QpdfWrapper {
    pub fn new(mgr: SidecarManager) -> Self {
        Self { mgr }
    }

    pub async fn decrypt(
        &self,
        input: &Path,
        output: &Path,
        password: Option<&str>,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let mut args = vec!["--decrypt".into()];
        if let Some(p) = password {
            args.push(format!("--password={p}"));
        }
        let source = Source::of(input, output).await?;
        args.push(source.path.display().to_string());
        args.push(output.display().to_string());
        self.run(args, cancel).await
    }

    pub async fn linearize(
        &self,
        input: &Path,
        output: &Path,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let source = Source::of(input, output).await?;
        let args = vec![
            "--linearize".into(),
            source.path.display().to_string(),
            output.display().to_string(),
        ];
        self.run_open(input, args, cancel).await
    }

    pub async fn rewrite(
        &self,
        input: &Path,
        output: &Path,
        parts: RewriteParts,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let mut args = Vec::new();
        if parts.object_streams {
            args.push("--object-streams=generate".to_string());
        }
        if parts.remove_unused {
            args.push("--remove-unreferenced-resources=yes".to_string());
        }
        let source = Source::of(input, output).await?;
        args.push(source.path.display().to_string());
        if parts.remove_unused {
            // qpdf looks at the resources only of pages that it takes over.
            args.extend(["--pages", ".", "1-z", "--"].map(String::from));
        }
        args.push(output.display().to_string());
        self.run_open(input, args, cancel).await
    }

    /// A run for a file that opens with no password.
    async fn run_open(
        &self,
        input: &Path,
        args: Vec<String>,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        match self.run(args, cancel).await {
            Ok(()) => Ok(()),
            Err(error) => Err(or_password_required(input, error).await),
        }
    }

    async fn run(&self, args: Vec<String>, cancel: Option<CancellationToken>) -> AppResult<()> {
        let spec = SidecarRunSpec {
            name: "qpdf".into(),
            args,
            stdin: None,
            timeout: Some(Duration::from_secs(120)),
            cancellation: cancel,
        };
        self.mgr.run(spec).await.map(|_| ())
    }
}
