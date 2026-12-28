use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

use crate::error::AppResult;
use crate::services::drawn_file::DrawnFile;
use crate::services::pdf_guard::or_password_required;
use crate::sidecars::manager::{SidecarManager, SidecarOutput, SidecarRunSpec};

pub struct MupdfWrapper {
    mgr: SidecarManager,
}

impl MupdfWrapper {
    pub fn new(mgr: SidecarManager) -> Self {
        Self { mgr }
    }

    pub async fn clean_subset_fonts(
        &self,
        input: &Path,
        output: &Path,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let args = vec![
            "clean".into(),
            "-gggg".into(),
            "-S".into(),
            input.display().to_string(),
            output.display().to_string(),
        ];
        self.run(input, args, cancel, Duration::from_secs(60)).await
    }

    /// Render a single PDF page to a PNG at the requested DPI via
    /// `mutool draw -F png -o <out> -r <dpi> <input> <page+1>`.
    ///
    /// Phase 10 Task 58 — the Rust `mupdf` crate is deferred, so thumbnail
    /// rendering routes through the sidecar. `page_index` is 0-based; mutool
    /// page numbers are 1-based, so we add one before formatting.
    pub async fn render_page_to_png(
        &self,
        file: &DrawnFile,
        page_index: u32,
        output: &Path,
        dpi: u32,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let args = vec![
            "draw".into(),
            "-F".into(),
            "png".into(),
            "-o".into(),
            output.display().to_string(),
            "-r".into(),
            dpi.to_string(),
            file.path().display().to_string(),
            (page_index + 1).to_string(),
        ];
        self.run(file.path(), args, cancel, Duration::from_secs(60))
            .await
    }

    /// Convert a PDF to a raster format (`png`, `jpeg`, `tiff`, `pnm`, ...)
    /// via `mutool convert -F <fmt> -O resolution=<dpi>`. Output paths are
    /// what `mutool` writes — for multi-page rasters this is typically
    /// `<stem>1.png`, `<stem>2.png` ... when `-o` is a template with
    /// `%d`; pass the exact pattern in `out_pattern`.
    ///
    /// Phase 9 Task 55 — Convert Export tool routes PNG/JPG/TIFF through
    /// this helper. Single-file TIFF (multi-page) is one call; PNG/JPG
    /// per-page produces one file per PDF page.
    pub async fn convert_to_format(
        &self,
        file: &DrawnFile,
        out_pattern: &Path,
        format: &str,
        dpi: u32,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let args = vec![
            "convert".into(),
            "-F".into(),
            format.into(),
            "-O".into(),
            format!("resolution={dpi}"),
            "-o".into(),
            out_pattern.display().to_string(),
            file.path().display().to_string(),
        ];
        self.run(file.path(), args, cancel, Duration::from_secs(180))
            .await
    }

    /// Draws the annotations and, with no `keep_form`, the form fields into the
    /// pages (`mutool bake`). Links stay. The output has no object that nothing
    /// uses.
    pub async fn bake(
        &self,
        input: &Path,
        output: &Path,
        keep_form: bool,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let mut args: Vec<String> = ["bake", "-O", "garbage,compress"].map(Into::into).into();
        args.extend(keep_form.then(|| "-F".into()));
        args.extend([input, output].map(|path| path.display().to_string()));
        self.run(input, args, cancel, Duration::from_secs(600))
            .await
    }

    /// The text of the pages `pages` (from 1), with the letters that lie
    /// outside their box or outside the page.
    pub async fn text_with_hidden_parts(
        &self,
        input: &Path,
        pages: std::ops::RangeInclusive<u32>,
        cancel: Option<CancellationToken>,
    ) -> AppResult<String> {
        let spec = SidecarRunSpec {
            name: "mutool".into(),
            args: vec![
                "convert".into(),
                "-F".into(),
                "text".into(),
                "-O".into(),
                "clip=no".into(),
                "-o".into(),
                "-".into(),
                input.display().to_string(),
                format!("{}-{}", pages.start(), pages.end()),
            ],
            stdin: None,
            timeout: Some(Duration::from_secs(600)),
            cancellation: cancel,
        };
        let out = self.start(input, spec).await?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub async fn extract_text(&self, input: &Path) -> AppResult<String> {
        let args = vec![
            "convert".into(),
            "-F".into(),
            "text".into(),
            "-O".into(),
            "preserve-images=no".into(),
            "-o".into(),
            "-".into(),
            input.display().to_string(),
        ];
        let spec = SidecarRunSpec {
            name: "mutool".into(),
            args,
            stdin: None,
            timeout: Some(Duration::from_secs(60)),
            cancellation: None,
        };
        let out = self.start(input, spec).await?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    async fn run(
        &self,
        input: &Path,
        args: Vec<String>,
        cancel: Option<CancellationToken>,
        timeout: Duration,
    ) -> AppResult<()> {
        let spec = SidecarRunSpec {
            name: "mutool".into(),
            args,
            stdin: None,
            timeout: Some(timeout),
            cancellation: cancel,
        };
        self.start(input, spec).await.map(|_| ())
    }

    async fn start(&self, input: &Path, spec: SidecarRunSpec) -> AppResult<SidecarOutput> {
        match self.mgr.run(spec).await {
            Ok(output) => Ok(output),
            Err(error) => Err(or_password_required(input, error).await),
        }
    }
}
