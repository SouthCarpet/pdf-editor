//! The JPG and TIFF files of an export. mutool draws each page as a PNG; this
//! module writes it with the quality of the user, or puts all pages into one
//! TIFF, because mutool writes each JPG with quality 90 and no TIFF.
use crate::error::{AppError, AppResult};
use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::{DynamicImage, ImageReader};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use tiff::encoder::colortype::{ColorType, Gray8, RGB8};
use tiff::encoder::{Compression, Rational, TiffEncoder};
use tiff::tags::ResolutionUnit;
use tokio_util::sync::CancellationToken;

/// A picture of our own, so a large page is no reason to stop.
fn read(png: &Path) -> AppResult<DynamicImage> {
    let mut reader = ImageReader::open(png)?;
    reader.no_limits();
    reader.decode().map_err(not_written)
}

/// A full disk keeps its own message: the cause goes with the error.
fn not_written(error: impl std::error::Error + Send + Sync + 'static) -> AppError {
    anyhow::Error::new(error).into()
}

/// Writes the picture at `png` as `out` with `quality` 1 to 100. The PNG goes:
/// a long document would need the space twice.
pub fn write_jpeg(png: &Path, out: &Path, quality: u8, dpi: u16) -> AppResult<()> {
    let picture = read(png)?;
    let mut file = BufWriter::new(File::create(out)?);
    let mut encoder = JpegEncoder::new_with_quality(&mut file, quality.clamp(1, 100));
    encoder.set_pixel_density(PixelDensity::dpi(dpi));
    picture.write_with_encoder(encoder).map_err(not_written)?;
    file.flush()?;
    std::fs::remove_file(png)?;
    Ok(())
}

/// Writes the pictures at `pngs` as the pages of one TIFF. LZW loses nothing,
/// and each program that opens a TIFF reads it.
pub fn write_tiff(
    pngs: &[PathBuf],
    out: &Path,
    dpi: u16,
    cancel: &CancellationToken,
) -> AppResult<()> {
    let file = BufWriter::new(File::create(out)?);
    let mut tiff = TiffEncoder::new(file)
        .map_err(not_written)?
        .with_compression(Compression::Lzw);
    for png in pngs {
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        match read(png)? {
            DynamicImage::ImageLuma8(grey) => {
                add_page::<Gray8>(&mut tiff, grey.dimensions(), grey.as_raw(), dpi)
            }
            colour => {
                let colour = colour.into_rgb8();
                add_page::<RGB8>(&mut tiff, colour.dimensions(), colour.as_raw(), dpi)
            }
        }?;
        std::fs::remove_file(png)?;
    }
    Ok(())
}

fn add_page<C: ColorType<Inner = u8>>(
    tiff: &mut TiffEncoder<BufWriter<File>>,
    (width, height): (u32, u32),
    points: &[u8],
    dpi: u16,
) -> AppResult<()> {
    let mut page = tiff.new_image::<C>(width, height).map_err(not_written)?;
    let dots = Rational {
        n: dpi.into(),
        d: 1,
    };
    page.resolution(ResolutionUnit::Inch, dots);
    page.write_data(points).map_err(not_written)
}
