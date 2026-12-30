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

    /// Writes the pages of `file` as `format` (`mutool convert -F <format> -O
    /// <options>`). A `%d` in the name of `out` is the place of the page in the
    /// file, from 1; a percent sign has no other form, so `out` is a name of
    /// ours and never one of the user.
    pub async fn convert_to_format(
        &self,
        file: &DrawnFile,
        out: &Path,
        format: &str,
        options: &str,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let args = vec![
            "convert".into(),
            "-F".into(),
            format.into(),
            "-O".into(),
            options.into(),
            "-o".into(),
            out.display().to_string(),
            file.path().display().to_string(),
        ];
        self.run(file.path(), args, cancel, Duration::from_secs(600))
            .await
    }

    /// Lays out an ePub on A4 pages.
    pub async fn epub_to_pdf(
        &self,
        book: &Path,
        output: &Path,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let paper = [
            "convert", "-F", "pdf", "-O", "compress", "-W", "595.28", "-H", "841.89",
        ];
        let mut args: Vec<String> = paper.map(Into::into).into();
        args.extend(["-o".into(), output.display().to_string()]);
        args.push(book.display().to_string());
        self.run(book, args, cancel, Duration::from_secs(600)).await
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

    /// The lines of each page with their places, as JSON (`stext.json`). Text
    /// outside its box or outside the page is not in it: nobody sees it.
    pub async fn page_lines(
        &self,
        file: &DrawnFile,
        cancel: CancellationToken,
    ) -> AppResult<String> {
        let path = file.path().display().to_string();
        let args = ["convert", "-F", "stext.json", "-o", "-", &path];
        let spec = SidecarRunSpec {
            name: "mutool".into(),
            args: args.map(String::from).to_vec(),
            stdin: None,
            timeout: Some(Duration::from_secs(600)),
            cancellation: Some(cancel),
        };
        let out = self.start(file.path(), spec).await?;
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
