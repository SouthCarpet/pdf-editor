//! A picture of the user as an image object of a PDF: a stamp on one place
//! (`annotations`) and a watermark (`stamp_pages`).
use crate::error::PictureProblem;
use anyhow::{Context, Result};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::io::ErrorKind;
use std::path::Path;
use thiserror::Error;

/// The picture of a stamp on `page` (from 1) is gone or damaged, so a save
/// stops and names the stamp.
#[derive(Debug, Error)]
#[error("the picture {file} of the stamp on page {page} is lost")]
pub struct StampPictureLost {
    pub page: u32,
    pub file: String,
}

/// `embed_picture` for a stamp that waits for the save.
pub(crate) fn embed_stamp_picture(doc: &mut Document, path: &Path, page: u32) -> Result<ObjectId> {
    embed_picture(doc, path).map_err(|error| {
        if !error.is::<PictureProblem>() {
            return error;
        }
        let file = path.file_name().unwrap_or(path.as_os_str());
        let file = file.to_string_lossy().into_owned();
        StampPictureLost { page, file }.into()
    })
}

/// Adds the picture at `path` as a `/Subtype /Image` object. A JPEG goes in
/// as it is, with DCTDecode. Any other picture becomes RGB with its alpha as
/// a soft mask, so a transparent signature stays transparent.
pub(crate) fn embed_picture(doc: &mut Document, path: &Path) -> Result<ObjectId> {
    let bytes = match std::fs::read(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(PictureProblem::Missing.into())
        }
        read => read.with_context(|| format!("read stamp image {}", path.display()))?,
    };
    let picture = image::load_from_memory(&bytes).map_err(|_| PictureProblem::Damaged)?;
    let (width, height) = (i64::from(picture.width()), i64::from(picture.height()));
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let mut jpeg = image_stream(width, height, "DeviceRGB", bytes);
        jpeg.dict.set("Filter", "DCTDecode");
        return Ok(doc.add_object(jpeg));
    }
    let picture = picture.into_rgba8();
    let rgb = picture
        .pixels()
        .flat_map(|pixel| [pixel.0[0], pixel.0[1], pixel.0[2]]);
    let mut image = image_stream(width, height, "DeviceRGB", rgb.collect());
    let alpha = picture.pixels().map(|pixel| pixel.0[3]).collect();
    let mask = doc.add_object(image_stream(width, height, "DeviceGray", alpha));
    image.dict.set("SMask", mask);
    Ok(doc.add_object(image))
}

fn image_stream(width: i64, height: i64, color_space: &str, bytes: Vec<u8>) -> Stream {
    let dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => width,
        "Height" => height,
        "ColorSpace" => Object::Name(color_space.as_bytes().to_vec()),
        "BitsPerComponent" => 8i64,
    };
    Stream::new(dict, bytes)
}
