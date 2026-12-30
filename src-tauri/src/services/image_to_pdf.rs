//! Pictures into a PDF, one page for each picture, and one for each page of a
//! TIFF (plan 177 A6, controller
//! call 28). The Convert page and the step "Convert (to PDF)" call it.
use crate::error::reason::{name_of, unreadable_file};
use crate::error::{AppError, Reason};
use crate::services::tiff_pages::TiffPages;
use anyhow::Result;
use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Rgb, RgbImage};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};

const POINTS_PER_MM: f32 = 72.0 / 25.4;
/// The longest side of a page that Adobe programs open, in points.
const LONGEST_SIDE: f32 = 14_400.0;
/// The sides of a page of the user, in millimetres.
const OWN_SIDE_MM: std::ops::RangeInclusive<f32> = 10.0..=5080.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PageSize {
    /// One point for each pixel of the picture.
    #[default]
    Picture,
    A4,
    Letter,
    Legal,
    /// `width_mm` and `height_mm` say how large.
    Own,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Each page lies when its picture is wider than high.
    #[default]
    Auto,
    Portrait,
    Landscape,
}

/// The page around a picture.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, specta::Type)]
pub struct ImportPage {
    pub size: PageSize,
    pub width_mm: f32,
    pub height_mm: f32,
    /// For each size but `Picture`.
    pub orientation: Orientation,
    /// On each of the four sides.
    pub margin_mm: f32,
}

impl Default for ImportPage {
    fn default() -> Self {
        Self {
            size: PageSize::Picture,
            width_mm: 210.0,
            height_mm: 297.0,
            orientation: Orientation::Auto,
            margin_mm: 0.0,
        }
    }
}

/// Where a picture stands on its page, in points.
#[derive(Debug, PartialEq)]
struct Place {
    page: (f32, f32),
    picture: (f32, f32),
}

impl ImportPage {
    /// Refuses a page or margins that leave no space for a picture.
    pub fn check(&self) -> Result<(), Reason> {
        let is_side = |side: f32| OWN_SIDE_MM.contains(&side);
        if self.size == PageSize::Own && !(is_side(self.width_mm) && is_side(self.height_mm)) {
            return Err(Reason::ImportPageSize);
        }
        let shortest = self.sheet().map_or(LONGEST_SIDE, |(a, b)| a.min(b));
        let space = shortest - 2.0 * self.margin();
        // Less than a millimetre is no space. A margin below zero cuts.
        if self.margin_mm >= 0.0 && space >= POINTS_PER_MM {
            return Ok(());
        }
        Err(Reason::ImportMargins)
    }

    fn margin(&self) -> f32 {
        self.margin_mm * POINTS_PER_MM
    }

    /// The two sides in points, or `None` for the size of the picture.
    fn sheet(&self) -> Option<(f32, f32)> {
        let mm = |a: f32, b: f32| Some((a * POINTS_PER_MM, b * POINTS_PER_MM));
        match self.size {
            PageSize::Picture => None,
            PageSize::A4 => mm(210.0, 297.0),
            PageSize::Letter => Some((612.0, 792.0)),
            PageSize::Legal => Some((612.0, 1008.0)),
            PageSize::Own => mm(self.width_mm, self.height_mm),
        }
    }

    /// The picture keeps its proportions and is as large as the space inside
    /// the margins allows.
    fn place(&self, width: f32, height: f32) -> Place {
        let margins = 2.0 * self.margin();
        let Some((a, b)) = self.sheet() else {
            let longest = width.max(height);
            let scale = ((LONGEST_SIDE - margins) / longest).min(1.0);
            let picture = (width * scale, height * scale);
            let page = (picture.0 + margins, picture.1 + margins);
            return Place { page, picture };
        };
        let lies = match self.orientation {
            Orientation::Auto => width > height,
            Orientation::Portrait => false,
            Orientation::Landscape => true,
        };
        let page = match lies {
            true => (a.max(b), a.min(b)),
            false => (a.min(b), a.max(b)),
        };
        let scale = ((page.0 - margins) / width).min((page.1 - margins) / height);
        let picture = (width * scale, height * scale);
        Place { page, picture }
    }
}

/// `step` gets the number of the files that are read, and an error of it stops
/// the import. It gets the same number again after each page of a TIFF.
pub fn images_to_pdf(
    images: &[PathBuf],
    output: &Path,
    page: &ImportPage,
    step: impl Fn(usize) -> Result<()>,
) -> Result<()> {
    if images.is_empty() {
        anyhow::bail!(Reason::NoFile);
    }
    page.check()?;

    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let mut kids = Vec::new();
    for (done, path) in images.iter().enumerate() {
        let mut add = |picture: DynamicImage| -> Result<()> {
            let id = add_page(&mut doc, pages_id, &on_white(picture), page)?;
            kids.push(Object::Reference(id));
            Ok(())
        };
        match TiffPages::open(path).map_err(|error| not_read(path, None, &error))? {
            Some(mut tiff) => {
                for place in 0..tiff.count() {
                    // One page at a time is in memory.
                    let number = (tiff.count() > 1).then_some(place + 1);
                    let picture = tiff.read(place);
                    add(picture.map_err(|error| not_read(path, number, &error))?)?;
                    step(done)?;
                }
            }
            None => add(read_upright(path).map_err(|error| unreadable_file(path, error))?)?,
        }
        step(done + 1)?;
    }

    let count = kids.len() as i64;
    let tree = dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count };
    doc.objects.insert(pages_id, Object::Dictionary(tree));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    crate::util::atomic_write::save_pdf(&mut doc, output)?;
    Ok(())
}

/// The error for a TIFF, or for its page `page` (from 1). A lock or a refused
/// access keeps its own text.
fn not_read(path: &Path, page: Option<usize>, error: &anyhow::Error) -> AppError {
    let cause = AppError::io_cause(error.as_ref());
    let (file, detail) = (name_of(path), error.to_string());
    if let Some(cause) = cause {
        return cause;
    }
    match page {
        Some(page) => Reason::PicturePageUnreadable { file, page, detail }.into(),
        None => Reason::FileUnreadable { file, detail }.into(),
    }
}

/// A phone writes a photo as its sensor lies and notes the turn beside it.
fn read_upright(path: &Path) -> ImageResult<DynamicImage> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    let turn = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turn);
    Ok(picture)
}

/// A JPEG has no transparency, and a page is white.
fn on_white(picture: DynamicImage) -> RgbImage {
    if !picture.color().has_alpha() {
        return picture.into_rgb8();
    }
    let picture = picture.into_rgba8();
    RgbImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [red, green, blue, alpha] = picture.get_pixel(x, y).0.map(u32::from);
        let mixed = |colour: u32| ((colour * alpha + 255 * (255 - alpha)) / 255) as u8;
        Rgb([mixed(red), mixed(green), mixed(blue)])
    })
}

fn add_page(
    doc: &mut Document,
    tree: ObjectId,
    picture: &RgbImage,
    page: &ImportPage,
) -> Result<ObjectId> {
    let (width, height) = picture.dimensions();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut jpeg), 85)
        .encode_image(picture)?;
    let picture = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(width),
            "Height" => i64::from(height),
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        },
        jpeg,
    ));

    let Place {
        page: (page_w, page_h),
        picture: (w, h),
    } = page.place(width as f32, height as f32);
    let (x, y) = ((page_w - w) / 2.0, (page_h - h) / 2.0);
    let content = format!("q\n{w} 0 0 {h} {x} {y} cm\n/Im0 Do\nQ\n");
    let content = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    Ok(doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => tree,
        "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => picture } },
        "Contents" => content,
    }))
}
