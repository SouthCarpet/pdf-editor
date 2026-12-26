//! A picture file of the user that becomes a picture signature or a stamp
//! (plan 177 A5, controller calls 9 and 20).
//!
//! The file is input that nobody checked. Its type comes from its content,
//! its size is limited before the read, and the pixels and the memory are
//! limited before the decode, because a small file can claim a huge picture.
//!
//! `without_white` is the only place with the rule of the white background.
//! The preview runs it on a small copy, the import on the whole picture.
use crate::error::{AppError, AppResult, PictureProblem};
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgba, RgbaImage};
use serde::Serialize;
use std::io::Cursor;
use std::path::Path;

/// 40 MB, as the UI says it.
pub const MAX_FILE_BYTES: u64 = 40_000_000;
pub const MAX_PIXELS: u64 = 100_000_000;
/// What a decoder may take: enough for 100 million pixels of 4 bytes.
const MAX_DECODER_BYTES: u64 = 512 * 1024 * 1024;
/// The long side of a stored picture.
pub const STORED_SIDE: u32 = 1600;
/// The long side of the small copy for the preview.
const PREVIEW_SIDE: u32 = 480;

pub const MIN_TOLERANCE: u8 = 5;
pub const MAX_TOLERANCE: u8 = 80;
/// The share of the border that must be near white at `MAX_TOLERANCE`.
const WHITE_BORDER_PERCENT: usize = 60;

const WHITE: Rgba<u8> = Rgba([255, 255, 255, 0]);

/// Can the app take the background out?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PictureBackground {
    White,
    /// The border shows nothing: the picture has no background any more.
    Transparent,
    /// A photo, or a background of another colour.
    Other,
}

/// The first look at a picture file.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct PictureFile {
    /// The file name without its ending.
    pub name: String,
    /// The small copy as PNG. `without_white_preview` takes it back.
    pub preview: Vec<u8>,
    pub background: PictureBackground,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct PicturePreview {
    pub png: Vec<u8>,
    /// Nothing of the picture is left to see.
    pub empty: bool,
}

pub fn open_picture(path: &Path) -> AppResult<PictureFile> {
    let picture = read_picture(path)?;
    let stem = path.file_stem().unwrap_or_default();
    Ok(PictureFile {
        name: stem.to_string_lossy().into_owned(),
        background: background_of(&picture),
        preview: png_of(&fitted(picture, PREVIEW_SIDE))?,
    })
}

/// The small copy of `open_picture` without its white background.
pub fn without_white_preview(preview: &[u8], tolerance: u8) -> AppResult<PicturePreview> {
    let mut picture = decode(preview)?;
    without_white(&mut picture, tolerance);
    Ok(PicturePreview {
        png: png_of(&picture)?,
        empty: is_empty(&picture),
    })
}

/// The PNG for the library. `tolerance` takes the white background out.
pub fn stored_picture(path: &Path, tolerance: Option<u8>) -> AppResult<Vec<u8>> {
    let mut picture = read_picture(path)?;
    if let Some(tolerance) = tolerance {
        without_white(&mut picture, tolerance);
    }
    if is_empty(&picture) {
        return Err(PictureProblem::Empty.into());
    }
    png_of(&picture)
}

/// The size of a PNG that the app itself drew. It must fit into `side` and
/// show something.
pub fn check_drawn_png(png: &[u8], side: u32) -> AppResult<(u32, u32)> {
    if !matches!(image::guess_format(png), Ok(ImageFormat::Png)) {
        return Err(PictureProblem::Format.into());
    }
    let picture = decode(png)?;
    if picture.width() > side || picture.height() > side {
        return Err(PictureProblem::TooLarge.into());
    }
    if is_empty(&picture) {
        return Err(PictureProblem::Empty.into());
    }
    Ok(picture.dimensions())
}

/// The picture of the file, upright and not larger than `STORED_SIDE`.
fn read_picture(path: &Path) -> AppResult<RgbaImage> {
    if std::fs::metadata(path)?.len() > MAX_FILE_BYTES {
        return Err(PictureProblem::TooLarge.into());
    }
    decode(&std::fs::read(path)?).map(|picture| fitted(picture, STORED_SIDE))
}

fn decode(bytes: &[u8]) -> AppResult<RgbaImage> {
    let format = match image::guess_format(bytes) {
        Ok(
            format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp | ImageFormat::WebP),
        ) => format,
        _ => return Err(PictureProblem::Format.into()),
    };
    decode_as(bytes, format).map_err(|error| picture_problem(&error).into())
}

fn picture_problem(error: &image::ImageError) -> PictureProblem {
    match error {
        image::ImageError::Limits(_) => PictureProblem::TooLarge,
        _ => PictureProblem::Damaged,
    }
}

fn decode_as(bytes: &[u8], format: ImageFormat) -> image::ImageResult<RgbaImage> {
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(MAX_DECODER_BYTES);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        let error = image::error::LimitErrorKind::DimensionError;
        return Err(image::ImageError::Limits(
            image::error::LimitError::from_kind(error),
        ));
    }
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;
    let orientation = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    Ok(picture.into_rgba8())
}

/// Makes a picture smaller, never larger. The colour of a pixel counts as
/// much as the pixel shows: else the hidden colour of a transparent pixel
/// would come out at the edges.
fn fitted(mut picture: RgbaImage, side: u32) -> RgbaImage {
    if picture.width().max(picture.height()) <= side {
        return picture;
    }
    for Rgba([red, green, blue, alpha]) in picture.pixels_mut() {
        for channel in [red, green, blue] {
            *channel = scaled(*channel, u32::from(*alpha), 255);
        }
    }
    let mut small = DynamicImage::ImageRgba8(picture)
        .resize(side, side, FilterType::Triangle)
        .into_rgba8();
    for Rgba([red, green, blue, alpha]) in small.pixels_mut() {
        for channel in [red, green, blue] {
            *channel = scaled(*channel, 255, u32::from(*alpha).max(1));
        }
    }
    small
}

/// `value * times / by`, rounded and not more than 255.
fn scaled(value: u8, times: u32, by: u32) -> u8 {
    ((u32::from(value) * times + by / 2) / by).min(255) as u8
}

/// The rule of controller call 9. `far` is how far the darkest channel is
/// from white. A pixel with `far` up to the tolerance goes. The next band of
/// the same width is the soft edge: the pixel is a mix of ink and white
/// paper, so it gets a part of its alpha and the white leaves its colour.
/// Every other pixel stays exactly as it is.
pub fn without_white(picture: &mut RgbaImage, tolerance: u8) {
    let tolerance = u32::from(tolerance.clamp(MIN_TOLERANCE, MAX_TOLERANCE));
    for pixel in picture.pixels_mut() {
        let far = far_from_white(pixel);
        if far <= tolerance {
            *pixel = WHITE;
        } else if far < 2 * tolerance {
            let ink = far - tolerance;
            let Rgba([red, green, blue, alpha]) = pixel;
            for channel in [red, green, blue] {
                *channel = 255 - scaled(255 - *channel, tolerance, ink);
            }
            *alpha = scaled(*alpha, ink, tolerance);
        }
    }
}

fn far_from_white(Rgba([red, green, blue, _]): &Rgba<u8>) -> u32 {
    255 - u32::from(*red.min(green).min(blue))
}

fn background_of(picture: &RgbaImage) -> PictureBackground {
    let (width, height) = picture.dimensions();
    let (mut all, mut white, mut clear) = (0, 0, 0);
    for (x, y, pixel) in picture.enumerate_pixels() {
        if x != 0 && y != 0 && x != width - 1 && y != height - 1 {
            continue;
        }
        all += 1;
        if pixel.0[3] < 255 {
            clear += 1;
        } else if far_from_white(pixel) <= u32::from(MAX_TOLERANCE) {
            white += 1;
        }
    }
    let is_most = |count: usize| count * 100 >= all * WHITE_BORDER_PERCENT;
    if is_most(white) {
        PictureBackground::White
    } else if is_most(clear) {
        PictureBackground::Transparent
    } else {
        PictureBackground::Other
    }
}

fn is_empty(picture: &RgbaImage) -> bool {
    picture.pixels().all(|pixel| pixel.0[3] == 0)
}

fn png_of(picture: &RgbaImage) -> AppResult<Vec<u8>> {
    let mut png = Cursor::new(Vec::new());
    let written = picture.write_to(&mut png, ImageFormat::Png);
    written.map_err(|error| AppError::Internal {
        detail: format!("could not encode the picture: {error}"),
    })?;
    Ok(png.into_inner())
}

#[cfg(test)]
#[path = "stamp_picture_tests.rs"]
mod tests;
