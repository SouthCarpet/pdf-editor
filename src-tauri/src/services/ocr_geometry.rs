use crate::error::reason::pdf_part;
use anyhow::{anyhow, Context, Result};
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OcrPageGeometry {
    pub origin_x: f32,
    pub origin_y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: i32,
}

impl OcrPageGeometry {
    pub fn display_dimensions(self) -> (f32, f32) {
        match self.rotation {
            90 | 270 => (self.height, self.width),
            _ => (self.width, self.height),
        }
    }

    /// Matrix mapping the rotation-corrected raster/display coordinate system
    /// back into the page's unrotated user space.
    pub fn display_to_page_matrix(self) -> [f32; 6] {
        match self.rotation {
            0 => [1.0, 0.0, 0.0, 1.0, self.origin_x, self.origin_y],
            90 => [
                0.0,
                1.0,
                -1.0,
                0.0,
                self.origin_x + self.width,
                self.origin_y,
            ],
            180 => [
                -1.0,
                0.0,
                0.0,
                -1.0,
                self.origin_x + self.width,
                self.origin_y + self.height,
            ],
            270 => [
                0.0,
                -1.0,
                1.0,
                0.0,
                self.origin_x,
                self.origin_y + self.height,
            ],
            _ => unreachable!("rotation is normalized by page_geometry"),
        }
    }

    /// Maps a display-space rectangle expressed as x, y, width and height
    /// back into the page's unrotated user space.
    pub(crate) fn display_rect_to_page(self, rect: [f32; 4]) -> [f32; 4] {
        let [x, y, width, height] = rect;
        let matrix = self.display_to_page_matrix();
        let points = [
            transform_point(matrix, x, y),
            transform_point(matrix, x + width, y),
            transform_point(matrix, x, y + height),
            transform_point(matrix, x + width, y + height),
        ];
        let min_x = points
            .iter()
            .map(|point| point.0)
            .fold(f32::INFINITY, f32::min);
        let min_y = points
            .iter()
            .map(|point| point.1)
            .fold(f32::INFINITY, f32::min);
        let max_x = points
            .iter()
            .map(|point| point.0)
            .fold(f32::NEG_INFINITY, f32::max);
        let max_y = points
            .iter()
            .map(|point| point.1)
            .fold(f32::NEG_INFINITY, f32::max);
        [min_x, min_y, max_x - min_x, max_y - min_y]
    }

    pub fn wrap_display_content(self, content: Vec<u8>) -> Vec<u8> {
        let [a, b, c, d, e, f] = self.display_to_page_matrix();
        let mut wrapped = format!("q\n{a} {b} {c} {d} {e} {f} cm\n").into_bytes();
        wrapped.extend(content);
        wrapped.extend_from_slice(b"Q\n");
        wrapped
    }
}

fn transform_point(matrix: [f32; 6], x: f32, y: f32) -> (f32, f32) {
    let [a, b, c, d, e, f] = matrix;
    (a * x + c * y + e, b * x + d * y + f)
}

/// The part of the page that a reader shows: the crop box inside the media
/// box, as the raster of mutool and the viewer have it (ISO 32000-1, 14.11.2).
/// A crop box that is damaged or outside the page counts as none.
fn visible_box(doc: &Document, page_id: ObjectId) -> Result<[f32; 4]> {
    let media = inherited_page_value(doc, page_id, b"MediaBox")?
        .context(pdf_part("page MediaBox is missing"))?;
    let media = corners(doc, media).context(pdf_part("page MediaBox is invalid"))?;
    let crop = inherited_page_value(doc, page_id, b"CropBox")
        .ok()
        .flatten()
        .and_then(|value| corners(doc, value))
        .map(|crop| {
            [
                crop[0].max(media[0]),
                crop[1].max(media[1]),
                crop[2].min(media[2]),
                crop[3].min(media[3]),
            ]
        });
    Ok(crop.filter(has_area).unwrap_or(media))
}

fn has_area([x0, y0, x1, y1]: &[f32; 4]) -> bool {
    x1 > x0 && y1 > y0
}

/// The two corners of a rectangle, the lower left one first. A file can give
/// any two opposite corners (ISO 32000-1, 7.9.5).
fn corners(doc: &Document, value: &Object) -> Option<[f32; 4]> {
    let numbers = value
        .as_array()
        .ok()?
        .iter()
        .map(|item| doc.dereference(item).ok()?.1.as_float().ok())
        .collect::<Option<Vec<f32>>>()?;
    let [x0, y0, x1, y1] = numbers.try_into().ok()?;
    Some([x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
}

pub(crate) fn page_geometry(doc: &Document, page_id: ObjectId) -> Result<OcrPageGeometry> {
    let page_box = visible_box(doc, page_id)?;
    if !has_area(&page_box) {
        return Err(pdf_part("page MediaBox has no area").into());
    }
    let [origin_x, origin_y, x1, y1] = page_box;
    let (width, height) = (x1 - origin_x, y1 - origin_y);

    let rotation = match inherited_page_value(doc, page_id, b"Rotate")? {
        Some(value) => i32::try_from(
            value
                .as_i64()
                .map_err(|_| pdf_part("page Rotate is not an integer"))?,
        )
        .map_err(|_| pdf_part("page Rotate is outside the supported range"))?
        .rem_euclid(360),
        None => 0,
    };
    if rotation % 90 != 0 {
        return Err(pdf_part("page Rotate must be a multiple of 90 degrees").into());
    }

    Ok(OcrPageGeometry {
        origin_x,
        origin_y,
        width,
        height,
        rotation,
    })
}

/// Opens a graphics-state guard in front of everything the page already
/// draws, and returns the bytes the appended overlay must start with.
///
/// A page's /Contents array is concatenated into ONE content stream
/// (ISO 32000-1, 7.8.2), so whatever graphics state an earlier stream leaves
/// behind is still in force when a later one starts. Scanned pages routinely
/// paint their image with a bare `<w> 0 0 <h> 0 0 cm /Im0 Do` and no `q`/`Q`
/// around it, which leaves a page-sized scale on the CTM. An overlay appended
/// after that inherits the scale: the invisible OCR text was drawn ~900x too
/// large and hundreds of page widths to the right, so it rendered nowhere and
/// no extractor could see it.
///
/// There is no operator that sets the CTM absolutely, so the fix is the one
/// every PDF stamping tool uses: push the state before the page's own content
/// and pop it again where the overlay begins. The closing `Q` is returned
/// rather than documented, so an overlay cannot open the guard and forget to
/// close it.
pub(crate) fn open_page_state_guard(
    doc: &mut Document,
    page_id: ObjectId,
) -> Result<&'static [u8]> {
    let guard_id = doc.add_object(Object::Stream(lopdf::Stream::new(
        lopdf::dictionary! { "AnimusOcrStateGuard" => true },
        b"q\n".to_vec(),
    )));
    let page = doc.get_object_mut(page_id)?.as_dict_mut()?;
    let mut contents: Vec<Object> = match page.get(b"Contents").cloned() {
        Ok(Object::Array(items)) => items,
        Ok(existing) => vec![existing],
        Err(_) => Vec::new(),
    };
    contents.insert(0, Object::Reference(guard_id));
    page.set("Contents", contents);
    Ok(b"Q\n")
}

/// Adds a font resource without replacing any page resource or existing font
/// binding. Indirect/inherited resource dictionaries are cloned inline so all
/// original entries survive normalization.
pub(crate) fn add_page_font_resource(
    doc: &mut Document,
    page_id: ObjectId,
    name: &[u8],
    font_id: ObjectId,
) -> Result<()> {
    let resources_object = inherited_page_value(doc, page_id, b"Resources")?.context(pdf_part(
        "page Resources are missing; refusing to synthesize an empty dictionary",
    ))?;
    let mut resources = resources_object
        .as_dict()
        .map_err(|_| pdf_part("page Resources cannot be resolved to a dictionary"))?
        .clone();

    let mut fonts = match resources.get(b"Font") {
        Ok(object) => doc
            .dereference(object)
            .context(pdf_part("page Font resources cannot be resolved"))?
            .1
            .as_dict()
            .map_err(|_| pdf_part("page Font resources are not a dictionary"))?
            .clone(),
        Err(_) => Dictionary::new(),
    };
    if fonts.get(name).is_ok() {
        return Err(anyhow!(
            "page font resource /{} already exists; refusing to replace an unowned resource",
            String::from_utf8_lossy(name)
        ));
    }
    fonts.set(name, Object::Reference(font_id));
    resources.set("Font", Object::Dictionary(fonts));
    doc.get_object_mut(page_id)?
        .as_dict_mut()?
        .set("Resources", Object::Dictionary(resources));
    Ok(())
}

pub(crate) fn inherited_page_value<'a>(
    doc: &'a Document,
    page_id: ObjectId,
    key: &[u8],
) -> Result<Option<&'a Object>> {
    let mut current_id = page_id;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(current_id) {
            return Err(pdf_part("page tree contains a reference cycle").into());
        }
        let node = doc.get_object(current_id)?.as_dict()?;
        if let Ok(value) = node.get(key) {
            return doc
                .dereference(value)
                .map(|(_, resolved)| Some(resolved))
                .context(pdf_part("inherited page value"));
        }
        let Ok(parent_id) = node.get(b"Parent").and_then(Object::as_reference) else {
            return Ok(None);
        };
        current_id = parent_id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    #[test]
    fn synthetic_rotated_origin_fixture_swaps_axes_and_maps_back_to_page_space() {
        let mut doc = Document::with_version("1.7");
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![10.into(), 20.into(), 210.into(), 120.into()],
            "Rotate" => 90,
        });

        let geometry = page_geometry(&doc, page_id).unwrap();

        assert_eq!(geometry.display_dimensions(), (100.0, 200.0));
        assert_eq!(
            geometry.display_to_page_matrix(),
            [0.0, 1.0, -1.0, 0.0, 210.0, 20.0]
        );
        assert_eq!(
            geometry.display_rect_to_page([10.0, 30.0, 20.0, 40.0]),
            [140.0, 30.0, 40.0, 20.0]
        );
    }

    fn box_of(boxes: [Option<[i64; 4]>; 2]) -> [f32; 4] {
        let mut doc = Document::with_version("1.7");
        let mut page = dictionary! { "Type" => "Page" };
        for (key, corners) in ["MediaBox", "CropBox"].into_iter().zip(boxes) {
            if let Some(corners) = corners {
                page.set(key, corners.map(Object::from).to_vec());
            }
        }
        let page_id = doc.add_object(page);
        let found = page_geometry(&doc, page_id).unwrap();
        [found.origin_x, found.origin_y, found.width, found.height]
    }

    /// ISO 32000-1, 14.11.2 and 7.9.5: a reader shows the crop box inside the
    /// media box, and the raster that OCR reads has that size.
    #[test]
    fn page_geometry_is_the_part_of_the_page_that_a_reader_shows() {
        let media = Some([0, 0, 600, 800]);
        let cases = [
            ("no crop box", None, [0.0, 0.0, 600.0, 800.0]),
            (
                "a crop box",
                Some([50, 300, 550, 700]),
                [50.0, 300.0, 500.0, 400.0],
            ),
            (
                "other corners",
                Some([550, 700, 50, 300]),
                [50.0, 300.0, 500.0, 400.0],
            ),
            (
                "over the edge",
                Some([-9, -9, 300, 900]),
                [0.0, 0.0, 300.0, 800.0],
            ),
            (
                "outside the page",
                Some([700, 0, 900, 90]),
                [0.0, 0.0, 600.0, 800.0],
            ),
            ("no area", Some([50, 50, 50, 90]), [0.0, 0.0, 600.0, 800.0]),
        ];
        for (name, crop, expected) in cases {
            assert_eq!(box_of([media, crop]), expected, "{name}");
        }
    }

    /// The unrotated page with a shifted MediaBox origin is the case that
    /// actually ships, and until now it was only covered through
    /// `display_rect_to_page`, which production does not call. This asserts
    /// the path that does run: the emitted `cm` prologue must translate by
    /// the origin, so content authored in display space lands in the right
    /// place on a page whose lower left corner is not at 0 0.
    #[test]
    fn unrotated_page_origin_is_applied_through_the_emitted_prologue() {
        let mut doc = Document::with_version("1.7");
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![10.into(), 20.into(), 210.into(), 120.into()],
        });

        let geometry = page_geometry(&doc, page_id).unwrap();

        assert_eq!(geometry.display_dimensions(), (200.0, 100.0));
        assert_eq!(
            geometry.display_to_page_matrix(),
            [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
            "an unrotated page must map through a pure translation by its origin"
        );

        let wrapped = geometry.wrap_display_content(b"BT ET\n".to_vec());
        let text = String::from_utf8(wrapped).unwrap();
        assert!(
            text.starts_with("q\n1 0 0 1 10 20 cm\n"),
            "prologue must carry the origin, got: {text}"
        );
        assert!(text.ends_with("Q\n"), "prologue must be balanced");
        assert!(text.contains("BT ET"), "original content must survive");
    }

    #[test]
    fn indirect_resources_are_normalized_without_losing_existing_entries() {
        let mut doc = Document::with_version("1.7");
        let old_font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let new_font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Courier",
        });
        let image_id = doc.add_object(dictionary! { "Type" => "XObject", "Subtype" => "Image" });
        let fonts_id =
            doc.add_object(dictionary! { "ScannerFont" => Object::Reference(old_font_id) });
        let resources_id = doc.add_object(dictionary! {
            "Font" => Object::Reference(fonts_id),
            "XObject" => dictionary! { "ScannedPage" => Object::Reference(image_id) },
        });
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Resources" => Object::Reference(resources_id),
        });

        add_page_font_resource(&mut doc, page_id, b"AnimusOcrF", new_font_id).unwrap();

        let resources = doc
            .get_object(page_id)
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Resources")
            .unwrap()
            .as_dict()
            .unwrap();
        assert_eq!(
            resources
                .get(b"XObject")
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"ScannedPage")
                .unwrap()
                .as_reference()
                .unwrap(),
            image_id
        );
        let fonts = resources.get(b"Font").unwrap().as_dict().unwrap();
        assert_eq!(
            fonts.get(b"ScannerFont").unwrap().as_reference().unwrap(),
            old_font_id
        );
        assert_eq!(
            fonts.get(b"AnimusOcrF").unwrap().as_reference().unwrap(),
            new_font_id
        );
    }

    #[test]
    fn unresolved_resources_fail_without_replacing_the_reference() {
        let mut doc = Document::with_version("1.7");
        let missing_id = (999, 0);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Resources" => Object::Reference(missing_id),
        });
        let font_id = doc.add_object(dictionary! { "Type" => "Font" });

        let error = add_page_font_resource(&mut doc, page_id, b"AnimusOcrF", font_id).unwrap_err();

        let error = crate::error::AppError::from(error);
        assert_eq!(error.key(), "pdf_structure");
        assert_eq!(
            doc.get_object(page_id)
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"Resources")
                .unwrap()
                .as_reference()
                .unwrap(),
            missing_id
        );
    }
}
