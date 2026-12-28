//! Ghostscript goes on after an error in a PDF and then ends with success. So
//! `run` compares each result with its input (`services::whole_result`), and
//! no caller gets a result that lost pages.
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use crate::error::{on_blocking_thread, AppError, AppResult};
use crate::services::whole_result::{check_whole, count_pages};
use crate::sidecars::manager::{or_cancelled, SidecarManager, SidecarOutput, SidecarRunSpec};

const TIME_LIMIT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, serde::Serialize, Default, serde::Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CompressionPreset {
    #[default]
    Recommended,
    High,
    Maximum,
}

impl CompressionPreset {
    fn pdf_settings(&self) -> &'static str {
        match self {
            Self::Recommended => "/ebook",
            Self::High => "/screen",
            Self::Maximum => "/screen",
        }
    }
    fn jpeg_quality(&self) -> u8 {
        match self {
            Self::Recommended => 85,
            Self::High => 60,
            Self::Maximum => 40,
        }
    }
    fn dpi(&self) -> u16 {
        match self {
            Self::Recommended => 150,
            Self::High => 96,
            Self::Maximum => 72,
        }
    }
}

pub struct GhostscriptWrapper {
    mgr: SidecarManager,
}

impl GhostscriptWrapper {
    pub fn new(mgr: SidecarManager) -> Self {
        Self { mgr }
    }

    pub async fn compress(
        &self,
        input: &Path,
        output: &Path,
        preset: CompressionPreset,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let args = vec![
            "-sDEVICE=pdfwrite".into(),
            "-dCompatibilityLevel=1.7".into(),
            format!("-dPDFSETTINGS={}", preset.pdf_settings()),
            "-dNOPAUSE".into(),
            "-dQUIET".into(),
            "-dBATCH".into(),
            "-dColorImageDownsampleType=/Bicubic".into(),
            format!("-dColorImageResolution={}", preset.dpi()),
            "-dGrayImageDownsampleType=/Bicubic".into(),
            format!("-dGrayImageResolution={}", preset.dpi()),
            "-dAutoFilterColorImages=true".into(),
            format!("-dJPEGQ={}", preset.jpeg_quality()),
        ];
        self.run(args, input, output, cancel, TIME_LIMIT).await
    }

    pub async fn convert_to_pdfa(
        &self,
        input: &Path,
        output: &Path,
        version: u8,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        // 1 = 1b, 2 = 2b, 3 = 3b. Policy 2: a page with something that PDF/A
        // does not take stops the run, and no wrong file is made.
        let args = vec![
            format!("-dPDFA={version}"),
            "-dPDFACompatibilityPolicy=2".into(),
            "-sProcessColorModel=DeviceRGB".into(),
            "-sDEVICE=pdfwrite".into(),
            "-dNOPAUSE".into(),
            "-dQUIET".into(),
            "-dBATCH".into(),
        ];
        self.run(args, input, output, cancel, TIME_LIMIT).await
    }

    /// Writes `input` again as `output`. A result that lost pages or the
    /// content of a page is an error, and no file is then at `output`. A
    /// cancel and the time limit give their own answers.
    async fn run(
        &self,
        mut args: Vec<String>,
        input: &Path,
        output: &Path,
        cancel: Option<CancellationToken>,
        timeout: Duration,
    ) -> AppResult<()> {
        // `%d` in the name of the output is the page number; `%%` is a percent
        // sign.
        let output_name = output.display().to_string().replace('%', "%%");
        args.push(format!("-sOutputFile={output_name}"));
        args.push(input.display().to_string());
        let spec = SidecarRunSpec {
            name: "gswin64c".into(),
            args,
            stdin: None,
            timeout: Some(timeout),
            cancellation: cancel.clone(),
        };
        let written = or_cancelled(cancel, "ghostscript", self.write(spec, input, output)).await;
        if written.is_err() {
            let _ = std::fs::remove_file(output);
        }
        written
    }

    async fn write(&self, spec: SidecarRunSpec, input: &Path, output: &Path) -> AppResult<()> {
        let source = input.to_path_buf();
        let pages = on_blocking_thread(move || count_pages(&source)).await?;
        let run = self.mgr.run(spec).await?;
        if says_error(&run) {
            return Err(AppError::PagesUnreadable);
        }
        let (source, result) = (input.to_path_buf(), output.to_path_buf());
        on_blocking_thread(move || check_whole(&source, pages, &result)).await
    }
}

/// With `-dQUIET`, Ghostscript prints a line with this start only when it left
/// out a page or stopped inside one. A small fault that it repaired has no
/// such line, and many good files have one.
fn says_error(run: &SidecarOutput) -> bool {
    const LOSS: &str = "**** Error:";
    let printed = [&run.stdout, &run.stderr].map(|text| String::from_utf8_lossy(text));
    let mut lines = printed.iter().flat_map(|text| text.lines());
    let loss = lines.find(|line| line.trim_start().starts_with(LOSS));
    if let Some(line) = loss {
        tracing::warn!("ghostscript lost content: {}", line.trim());
    }
    loss.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Oracle: the brief of plan 177 A6 D1, "a time limit still gives its own
    /// answer". A limit of zero ends before the process does.
    #[tokio::test]
    #[cfg_attr(
        not(feature = "sidecar-tests"),
        ignore = "needs the real Ghostscript; --features sidecar-tests"
    )]
    async fn the_time_limit_gives_its_own_answer() {
        let folder = tempfile::tempdir().unwrap();
        let output = folder.path().join("late.pdf");
        let input = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pdfs/large.pdf");
        let gs = GhostscriptWrapper::new(SidecarManager::new(1));
        let args = vec!["-sDEVICE=pdfwrite".into(), "-dBATCH".into()];

        let outcome = gs
            .run(args, Path::new(input), &output, None, Duration::ZERO)
            .await;

        let late = matches!(&outcome, Err(AppError::Reason(crate::error::Reason::ProgramTimeout { tool })) if tool == "Ghostscript");
        assert!(late, "{outcome:?}");
    }
}
