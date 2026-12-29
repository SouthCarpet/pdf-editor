use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use crate::error::AppResult;
use crate::services::pdf_guard::or_password_required;
use crate::sidecars::manager::{SidecarManager, SidecarRunSpec};

/// What `QpdfWrapper::rewrite` changes in the structure of a file.
#[derive(Debug, Clone, Copy)]
pub struct RewriteParts {
    pub object_streams: bool,
    /// Takes the fonts and the pictures that a page names and does not use.
    pub remove_unused: bool,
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
        args.push(input.display().to_string());
        args.push(output.display().to_string());
        self.run(args, cancel).await
    }

    pub async fn linearize(
        &self,
        input: &Path,
        output: &Path,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let args = vec![
            "--linearize".into(),
            input.display().to_string(),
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
        args.push(input.display().to_string());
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
