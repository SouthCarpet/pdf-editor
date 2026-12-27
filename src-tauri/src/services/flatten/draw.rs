//! Reads what mutool drew: for each item one `q <matrix> cm /Annot<number>
//! Do Q` in a content stream of its own behind the content of the page. The
//! number is the object number of the annotation.
use crate::services::annotations::page_resources_copy;
use lopdf::{Document, Object, ObjectId};
use std::collections::HashMap;

pub type Matrix = [f32; 6];

/// The items of the page by object number, each with its place.
pub fn drawn_items(doc: &Document, page: ObjectId) -> HashMap<u32, Matrix> {
    let content = last_content(doc, page).unwrap_or_default();
    let content = String::from_utf8_lossy(&content);
    let tokens: Vec<&str> = content.split_ascii_whitespace().collect();
    let drawn = tokens.windows(9).filter_map(|part| match part {
        [numbers @ .., "cm", name, "Do"] => Some((item_number(name)?, matrix(numbers)?)),
        _ => None,
    });
    let resources = page_resources_copy(doc, page).unwrap_or_default();
    let has_drawing = |number: &u32| {
        let drawings = doc.get_dict_in_dict(&resources, b"XObject");
        let drawing = drawings.and_then(|drawings| drawings.get(item_name(*number).as_bytes()));
        let drawing = drawing.and_then(|drawing| doc.dereference(drawing));
        drawing.is_ok_and(|(_, drawing)| drawing.as_stream().is_ok())
    };
    drawn.filter(|(number, _)| has_drawing(number)).collect()
}

/// The object number in `/Annot<number>`.
fn item_number(name: &str) -> Option<u32> {
    name.strip_prefix("/Annot")?.parse().ok()
}

/// The name of the XObject of an item, without the slash.
pub fn item_name(number: u32) -> String {
    format!("Annot{number}")
}

fn matrix(numbers: &[&str]) -> Option<Matrix> {
    let numbers: Vec<f32> = numbers.iter().filter_map(|n| n.parse().ok()).collect();
    numbers.try_into().ok()
}

fn last_content(doc: &Document, page: ObjectId) -> Option<Vec<u8>> {
    let last = *doc.get_page_contents(page).last()?;
    let stream = doc.get_object(last).and_then(Object::as_stream).ok()?;
    stream.get_plain_content().ok()
}

/// `a`, then `b`.
pub fn then(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// The way back, or `None` for a matrix that makes everything flat.
pub fn inverse(m: Matrix) -> Option<Matrix> {
    let size = m[0] * m[3] - m[1] * m[2];
    if size.abs() < 1e-9 {
        return None;
    }
    let [a, b, c, d] = [m[3] / size, -m[1] / size, -m[2] / size, m[0] / size];
    Some([a, b, c, d, -(m[4] * a + m[5] * c), -(m[4] * b + m[5] * d)])
}

/// A turn against the clock around `centre`, in steps of 90 degrees.
pub fn turn(degrees: i64, centre: [f32; 2]) -> Matrix {
    let (cos, sin) = match degrees.rem_euclid(360) {
        90 => (0.0, 1.0),
        180 => (-1.0, 0.0),
        270 => (0.0, -1.0),
        _ => (1.0, 0.0),
    };
    let [x, y] = centre;
    let to_origin = [1.0, 0.0, 0.0, 1.0, -x, -y];
    then(to_origin, [cos, sin, -sin, cos, x, y])
}

/// The box around `rect` after `matrix`.
pub fn moved_box(rect: [f32; 4], matrix: Matrix) -> [f32; 4] {
    let [x0, y0, x1, y1] = rect;
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]]
        .map(|[x, y]| then([1.0, 0.0, 0.0, 1.0, x, y], matrix));
    let xs = corners.map(|corner| corner[4]);
    let ys = corners.map(|corner| corner[5]);
    let least = |values: [f32; 4]| values.into_iter().fold(f32::INFINITY, f32::min);
    let most = |values: [f32; 4]| values.into_iter().fold(f32::NEG_INFINITY, f32::max);
    [least(xs), least(ys), most(xs), most(ys)]
}
