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
    /// The other fields of `CompressOptions` say what it does.
    Custom,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, specta::Type)]
pub struct CompressOptions {
    pub preset: CompressionPreset,
    /// 1 to 100, as in other programs that write JPEG. For Custom only, as the
    /// next two fields.
    pub quality: u8,
    /// Colour and grey pictures get at most this resolution, 36 to 300 dpi.
    pub dpi: u16,
    /// Makes the pictures, the drawings and the text grey.
    pub grey: bool,
}

impl Default for CompressOptions {
    fn default() -> Self {
        CompressionPreset::default().into()
    }
}

impl From<CompressionPreset> for CompressOptions {
    fn from(preset: CompressionPreset) -> Self {
        Self {
            preset,
            quality: 85,
            dpi: 150,
            grey: false,
        }
    }
}

impl CompressOptions {
    fn pdf_settings(&self) -> &'static str {
        match self.preset {
            CompressionPreset::Recommended | CompressionPreset::Custom => "/ebook",
            CompressionPreset::High | CompressionPreset::Maximum => "/screen",
        }
    }

    /// 62 is the quality that "Recommended" always had: Ghostscript did not
    /// read the number of 1.1.0.
    fn jpeg_quality(&self) -> u8 {
        match self.preset {
            CompressionPreset::Recommended => 62,
            CompressionPreset::High => 60,
            CompressionPreset::Maximum => 40,
            CompressionPreset::Custom => self.quality.clamp(1, 100),
        }
    }

    fn picture_dpi(&self) -> u16 {
        match self.preset {
            CompressionPreset::Recommended => 150,
            CompressionPreset::High => 96,
            CompressionPreset::Maximum => 72,
            CompressionPreset::Custom => self.dpi.clamp(36, 300),
        }
    }

    fn is_custom(&self) -> bool {
        matches!(self.preset, CompressionPreset::Custom)
    }

    /// The switches of the run. With `Custom` each picture follows the numbers
    /// of the user, also a JPEG that Ghostscript would copy as it is.
    fn switches(&self) -> Vec<String> {
        let mut switches = vec![
            format!("-dPDFSETTINGS={}", self.pdf_settings()),
            "-dColorImageDownsampleType=/Bicubic".into(),
            format!("-dColorImageResolution={}", self.picture_dpi()),
            "-dGrayImageDownsampleType=/Bicubic".into(),
            format!("-dGrayImageResolution={}", self.picture_dpi()),
        ];
        let mut add = |more: &[&str]| switches.extend(more.iter().map(|more| more.to_string()));
        // Ghostscript stores many photos with no loss when it chooses by
        // itself, so "High" gave a larger file than "Recommended".
        match self.preset {
            CompressionPreset::Recommended => add(&["-dAutoFilterColorImages=true"]),
            _ => add(&[
                "-dAutoFilterColorImages=false",
                "-dAutoFilterGrayImages=false",
                "-dColorImageFilter=/DCTEncode",
                "-dGrayImageFilter=/DCTEncode",
            ]),
        }
        if self.is_custom() {
            add(&[
                "-dPassThroughJPEGImages=false",
                "-dColorImageDownsampleThreshold=1.0",
                "-dGrayImageDownsampleThreshold=1.0",
            ]);
        }
        if self.is_custom() && self.grey {
            add(&[
                "-sColorConversionStrategy=Gray",
                "-dProcessColorModel=/DeviceGray",
            ]);
        }
        switches
    }

    /// The PostScript that sets the quality of the pictures. `-dJPEGQ` is a
    /// switch of the devices that write pictures, and `pdfwrite` ignores it.
    fn quality_program(&self) -> String {
        let quality = self.jpeg_quality();
        // A good quality keeps the colour of each point.
        let samples = match self.is_custom() && quality >= 80 {
            true => "[1 1 1 1]",
            false => "[2 1 1 2]",
        };
        let factor = quantiser_factor(quality);
        let pictures =
            format!("<< /QFactor {factor} /Blend 1 /HSamples {samples} /VSamples {samples} >>");
        format!(
            "<< /ColorACSImageDict {pictures} /ColorImageDict {pictures} \
             /GrayACSImageDict {pictures} /GrayImageDict {pictures} >> setdistillerparams"
        )
    }
}

/// The scale of the JPEG tables for a quality of 1 to 100, as the IJG library
/// has it: 50 is the table of the standard, 100 the finest one.
fn quantiser_factor(quality: u8) -> f32 {
    let quality = f32::from(quality);
    match quality < 50.0 {
        true => 50.0 / quality,
        false => (200.0 - 2.0 * quality) / 100.0,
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
        options: CompressOptions,
        cancel: Option<CancellationToken>,
    ) -> AppResult<()> {
        let mut args: Vec<String> = [
            "-sDEVICE=pdfwrite",
            "-dCompatibilityLevel=1.7",
            "-dNOPAUSE",
            "-dQUIET",
            "-dBATCH",
        ]
        .map(String::from)
        .to_vec();
        args.extend(options.switches());
        let program = Some(options.quality_program());
        self.run(args, program, input, output, cancel, TIME_LIMIT)
            .await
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
        self.run(args, None, input, output, cancel, TIME_LIMIT)
            .await
    }

    /// Writes `input` again as `output`. A result that lost pages or the
    /// content of a page is an error, and no file is then at `output`. A
    /// cancel and the time limit give their own answers.
    async fn run(
        &self,
        mut args: Vec<String>,
        program: Option<String>,
        input: &Path,
        output: &Path,
        cancel: Option<CancellationToken>,
        timeout: Duration,
    ) -> AppResult<()> {
        // `%d` in the name of the output is the page number; `%%` is a percent
        // sign.
        let output_name = output.display().to_string().replace('%', "%%");
        args.push(format!("-sOutputFile={output_name}"));
        if let Some(program) = program {
            args.extend(["-c".into(), program, "-f".into()]);
        }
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
            .run(args, None, Path::new(input), &output, None, Duration::ZERO)
            .await;

        let late = matches!(&outcome, Err(AppError::Reason(crate::error::Reason::ProgramTimeout { tool })) if tool == "Ghostscript");
        assert!(late, "{outcome:?}");
    }
}
