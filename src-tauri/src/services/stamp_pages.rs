//! Draws one picture into the content of pages (plan 177 A5, controller
//! calls 7 and 19): the watermark of the Stamp and watermark panel, and the
//! Stamp step of the Pipeline.
//!
//! The app did not make these pages, so three things are not taken on trust:
//! - The old content can end in any graphics state. It is wrapped in as many
//!   `q` and `Q` as it needs, and the picture starts from the first state.
//! - Pages can share their `/Contents` and their `/Resources`, or inherit
//!   them. Each page gets its own copy, so no change reaches another page.
//! - A name can be in use. The picture gets a name that is free on the page.
use crate::error::Reason;
use crate::error::{AppError, AppResult};
use crate::services::ocr_geometry::{inherited_page_value, page_geometry, OcrPageGeometry};
use crate::services::page_content::state_balance;
use crate::services::pdf_guard::load_guarded;
use crate::services::picture_object::embed_picture;
use crate::services::whole_result::page_ids;
use crate::util::atomic_write::save_pdf;
use anyhow::Result;
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

/// The space between the picture and the edge of the page, as a share of the
/// shorter side of the page.
const MARGIN: f32 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PageSpot {
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl PageSpot {
    /// 0 is the left or the bottom edge, 1 the right or the top edge.
    fn shares(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (0.0, 1.0),
            Self::Top => (0.5, 1.0),
            Self::TopRight => (1.0, 1.0),
            Self::Left => (0.0, 0.5),
            Self::Middle => (0.5, 0.5),
            Self::Right => (1.0, 0.5),
            Self::BottomLeft => (0.0, 0.0),
            Self::Bottom => (0.5, 0.0),
            Self::BottomRight => (1.0, 0.0),
        }
    }
}

/// Where the picture lies on the page as the user sees it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, specta::Type)]
pub struct StampPlace {
    pub spot: PageSpot,
    /// The width of the picture as a share of the page width, above 0 and up
    /// to 1. A picture that would leave the page gets smaller.
    pub width: f32,
    /// Degrees against the clock.
    pub angle: f32,
}

/// Draws the PNG at `picture` over `pages` (from 1) of `input`, or over every
/// page for `None`.
pub fn stamp_pages(
    input: &Path,
    output: &Path,
    picture: &Path,
    place: &StampPlace,
    pages: Option<&[u32]>,
    opacity: f32,
) -> AppResult<()> {
    place.check(opacity)?;
    let mut doc = load_guarded(input).map_err(AppError::pdf_load)?;
    split_repeated_pages(&mut doc);
    let targets = target_pages(&doc, pages)?;
    let image = embed_picture(&mut doc, picture)?;
    draw_on_pages(&mut doc, &targets, image, place, opacity)?;
    doc.compress();
    Ok(save_pdf(&mut doc, output)?)
}

impl StampPlace {
    /// Refuses a number that no control of the app gives.
    pub(crate) fn check(&self, opacity: f32) -> AppResult<()> {
        let is_good = self.width > 0.0
            && self.width <= 1.0
            && self.angle.is_finite()
            && (0.0..=1.0).contains(&opacity);
        is_good
            .then_some(())
            .ok_or_else(|| AppError::InvalidArgument {
                detail: format!("{} {} {opacity}", self.width, self.angle),
            })
    }
}

/// The pages with these numbers. A number that the file does not have is an
/// error, so the user never gets a file with fewer watermarks than asked.
fn target_pages(doc: &Document, numbers: Option<&[u32]>) -> AppResult<HashSet<ObjectId>> {
    let pages = page_ids(doc)?;
    let Some(numbers) = numbers else {
        return Ok(pages.into_iter().collect());
    };
    if numbers.is_empty() {
        return Err(Reason::NoPages.into());
    }
    let find = |page: &u32| {
        let place = (*page as usize).checked_sub(1);
        let id = place.and_then(|place| pages.get(place)).copied();
        id.ok_or(Reason::PageMissing { page: *page })
    };
    Ok(numbers.iter().map(find).collect::<Result<_, _>>()?)
}

/// A page tree can name one page object two times. Each place after the first
/// gets a copy of the object, so that one of the pages can change alone.
fn split_repeated_pages(doc: &mut Document) {
    let root = doc.catalog().and_then(|catalog| catalog.get(b"Pages"));
    let mut nodes: Vec<ObjectId> = root.and_then(Object::as_reference).into_iter().collect();
    let mut seen: HashSet<ObjectId> = nodes.iter().copied().collect();
    while let Some(node) = nodes.pop() {
        let Some(mut kids) = kids_of(doc, node) else {
            continue;
        };
        for kid in &mut kids {
            let Ok(id) = kid.as_reference() else { continue };
            if seen.insert(id) {
                nodes.push(id);
            } else if let Ok(page) = doc.get_dictionary(id).cloned() {
                *kid = Object::Reference(doc.add_object(page));
            }
        }
        if let Ok(node) = doc.get_dictionary_mut(node) {
            node.set("Kids", kids);
        }
    }
}

/// The children of a node of the page tree. A page has none.
fn kids_of(doc: &Document, node: ObjectId) -> Option<Vec<Object>> {
    let kids = doc.get_dictionary(node).ok()?.get(b"Kids").ok()?;
    let (_, kids) = doc.dereference(kids).ok()?;
    kids.as_array().ok().cloned()
}

fn draw_on_pages(
    doc: &mut Document,
    pages: &HashSet<ObjectId>,
    image: ObjectId,
    place: &StampPlace,
    opacity: f32,
) -> Result<()> {
    let aspect = aspect_of(doc, image)?;
    let look = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => opacity,
        "CA" => opacity,
    });
    for page in pages {
        let names = add_resources(doc, *page, image, look)?;
        let geometry = page_geometry(doc, *page)?;
        let drawing = drawing(geometry, aspect, place, &names);
        append_content(doc, *page, drawing)?;
    }
    if doc.version.as_str() < "1.4" {
        // The first version with transparency.
        doc.version = "1.4".into();
    }
    Ok(())
}

fn aspect_of(doc: &Document, image: ObjectId) -> Result<f32> {
    let dict = &doc.get_object(image)?.as_stream()?.dict;
    let side = |key: &[u8]| dict.get(key).and_then(Object::as_float);
    Ok(side(b"Width")? / side(b"Height")?)
}

/// The operators that draw the picture, in the space of the page.
fn drawing(
    geometry: OcrPageGeometry,
    aspect: f32,
    place: &StampPlace,
    names: &ResourceNames,
) -> Vec<u8> {
    let [a, b, c, d, e, f] = picture_matrix(geometry.display_dimensions(), aspect, place);
    let ResourceNames { image, look } = names;
    let drawing =
        format!("/{look} gs\n{a:.4} {b:.4} {c:.4} {d:.4} {e:.4} {f:.4} cm\n/{image} Do\n");
    geometry.wrap_display_content(drawing.into_bytes())
}

/// Maps the unit square of an image to its place on a page of `size`, which
/// is the page as the user sees it: turned, and cut to the crop box.
fn picture_matrix(
    (page_width, page_height): (f32, f32),
    aspect: f32,
    place: &StampPlace,
) -> [f32; 6] {
    let (sin, cos) = place.angle.to_radians().sin_cos();
    let margin = MARGIN * page_width.min(page_height);
    let (free_width, free_height) = (page_width - 2.0 * margin, page_height - 2.0 * margin);

    let wanted = place.width * page_width;
    let box_of = |width: f32| {
        let height = width / aspect;
        (
            width * cos.abs() + height * sin.abs(),
            width * sin.abs() + height * cos.abs(),
        )
    };
    let (box_width, box_height) = box_of(wanted);
    let fit = (free_width / box_width)
        .min(free_height / box_height)
        .min(1.0);
    let (width, height) = (wanted * fit, wanted * fit / aspect);
    let (box_width, box_height) = (box_width * fit, box_height * fit);

    let (share_x, share_y) = place.spot.shares();
    let center_x = margin + box_width / 2.0 + share_x * (free_width - box_width);
    let center_y = margin + box_height / 2.0 + share_y * (free_height - box_height);
    let [a, b, c, d] = [width * cos, width * sin, -height * sin, height * cos];
    [
        a,
        b,
        c,
        d,
        center_x - (a + c) / 2.0,
        center_y - (b + d) / 2.0,
    ]
}

struct ResourceNames {
    image: String,
    look: String,
}

/// Gives the page its own `/Resources` with the picture and its look. The
/// dictionary of the page before stays as it is: other pages can use it.
fn add_resources(
    doc: &mut Document,
    page: ObjectId,
    image: ObjectId,
    look: ObjectId,
) -> Result<ResourceNames> {
    let mut resources = own_copy(
        doc,
        inherited_page_value(doc, page, b"Resources").ok().flatten(),
    );
    let names = ResourceNames {
        image: add_resource(doc, &mut resources, b"XObject", image),
        look: add_resource(doc, &mut resources, b"ExtGState", look),
    };
    let page = doc.get_dictionary_mut(page)?;
    page.set("Resources", resources);
    Ok(names)
}

fn add_resource(
    doc: &Document,
    resources: &mut Dictionary,
    category: &[u8],
    id: ObjectId,
) -> String {
    let mut entries = own_copy(doc, resources.get(category).ok());
    let name = (1..)
        .map(|number| format!("PdfEditorStamp{number}"))
        .find(|name| !entries.has(name.as_bytes()))
        .expect("a dictionary has an end");
    entries.set(name.as_bytes(), id);
    resources.set(category, entries);
    name
}

/// A dictionary that is missing, or that is something else, counts as empty,
/// as every reader takes it.
fn own_copy(doc: &Document, value: Option<&Object>) -> Dictionary {
    value
        .and_then(|value| doc.dereference(value).ok())
        .and_then(|(_, value)| value.as_dict().ok())
        .cloned()
        .unwrap_or_default()
}

/// Puts `drawing` after the content of the page, and `q` and `Q` around that
/// content. The page gets a new list with the old streams in it, so a page
/// with the same content stays as it was.
fn append_content(doc: &mut Document, page: ObjectId, drawing: Vec<u8>) -> Result<()> {
    let balance = state_balance(&doc.get_page_content(page));
    // One `q` more than the content closes, so its last `Q` cannot take the
    // first state away.
    let before = "q\n".repeat(balance.closes_too_many + 1);
    let mut after = "Q\n".repeat(balance.leaves_open + 1).into_bytes();
    after.extend(drawing);

    let old = doc.get_page_contents(page);
    let mut contents = vec![add_stream(doc, before.into_bytes())];
    contents.extend(old.into_iter().map(Object::Reference));
    contents.push(add_stream(doc, after));
    let page = doc.get_dictionary_mut(page)?;
    page.set("Contents", contents);
    Ok(())
}

fn add_stream(doc: &mut Document, content: Vec<u8>) -> Object {
    Object::Reference(doc.add_object(Stream::new(Dictionary::new(), content)))
}

#[cfg(test)]
#[path = "stamp_pages_tests.rs"]
mod tests;
