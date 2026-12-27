//! A look that mixes its colours with the page from inside a transparency
//! group, as many programs write a highlight (ISO 32000-1, 11.4.7 and
//! 11.6.6). In an annotation every reader shows the page through it. As a part
//! of the page pdf.js draws the group alone, finds nothing below it, and the
//! highlight covers its text. The blend mode must then stand outside the group.
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

const NORMAL: &[u8] = b"Normal";

/// With these modes it makes no difference if the parts of a look mix with the
/// page one by one or first with each other. With the other modes a look with
/// two parts on one place gets other colours.
const MIX_IN_ANY_ORDER: [&[u8]; 3] = [b"Multiply", b"Screen", b"Exclusion"];

/// A form in a form is the last one that may set a blend mode.
const LAST_DEPTH: usize = 1;
/// A damaged file can hold a form that draws itself.
const MAX_DEPTH: usize = 8;

/// The blend mode that belongs around `drawing`. `None` when the look has no
/// such group, or when the mode around it would change a colour.
pub(super) fn mode_around(doc: &Document, drawing: ObjectId) -> Option<Vec<u8>> {
    let look = doc.get_object(drawing).ok()?.as_stream().ok()?;
    let start = Place {
        mode: NORMAL,
        is_in_group: is_group(doc, look)?,
        depth: 0,
    };
    let mut paints = Vec::new();
    read(doc, look, start, &mut paints)?;
    let mode = paints.first()?.mode;
    let has_one_mode = paints.iter().all(|paint| paint.mode == mode);
    let has_group = paints.iter().any(|paint| paint.is_in_group);
    let keeps_colours = paints.len() == 1 || MIX_IN_ANY_ORDER.contains(&mode);
    (mode != NORMAL && has_one_mode && has_group && keeps_colours).then(|| mode.to_vec())
}

/// Where a form is painted, or a part of it.
#[derive(Clone, Copy)]
struct Place<'a> {
    mode: &'a [u8],
    is_in_group: bool,
    depth: usize,
}

/// True for a form with a transparency group. `None` for a group that does not
/// see the page, or whose parts do not see each other: these stay as they are.
fn is_group(doc: &Document, form: &Stream) -> Option<bool> {
    let Ok(group) = doc.get_dict_in_dict(&form.dict, b"Group") else {
        return Some(false);
    };
    let is_set = |key: &[u8]| {
        let flag = group.get_deref(key, doc).and_then(Object::as_bool);
        flag.unwrap_or(false)
    };
    (!is_set(b"I") && !is_set(b"K")).then_some(true)
}

/// Adds each part that `form` paints. `None` when the code cannot say how the
/// form mixes with the page.
fn read<'a>(
    doc: &'a Document,
    form: &'a Stream,
    start: Place<'a>,
    paints: &mut Vec<Place<'a>>,
) -> Option<()> {
    let content = Content::decode(&form.get_plain_content().ok()?).ok()?;
    let resources = doc.get_dict_in_dict(&form.dict, b"Resources").ok();
    let mut now = start;
    let mut kept = Vec::new();
    for operation in &content.operations {
        match operation.operator.as_str() {
            "q" => kept.push(now),
            "Q" => now = kept.pop()?,
            "gs" => {
                let state = resource(doc, resources?, b"ExtGState", operation)?;
                now.mode = mode_of(doc, state.as_dict().ok()?, now)?;
            }
            "Do" => {
                let drawing = resource(doc, resources?, b"XObject", operation)?;
                read_drawing(doc, drawing.as_stream().ok()?, now, paints)?;
            }
            operator => paints.extend((0..parts(operator)).map(|_| now)),
        }
    }
    Some(())
}

/// How many parts one operator paints: a line over its own area is two.
fn parts(operator: &str) -> usize {
    match operator {
        "B" | "B*" | "b" | "b*" => 2,
        "f" | "F" | "f*" | "S" | "s" | "sh" | "BI" | "Tj" | "TJ" | "'" | "\"" => 1,
        _ => 0,
    }
}

fn read_drawing<'a>(
    doc: &'a Document,
    drawing: &'a Stream,
    now: Place<'a>,
    paints: &mut Vec<Place<'a>>,
) -> Option<()> {
    if drawing
        .dict
        .get_deref(b"Subtype", doc)
        .ok()?
        .as_name()
        .ok()?
        == b"Image"
    {
        paints.push(now);
        return Some(());
    }
    if now.depth == MAX_DEPTH {
        return None;
    }
    let is_group = is_group(doc, drawing)?;
    let inside = Place {
        is_in_group: now.is_in_group || is_group,
        depth: now.depth + 1,
        ..now
    };
    if !is_group || now.mode == NORMAL {
        return read(doc, drawing, inside, paints);
    }
    // The group mixes with the page as one part. In it the mode is Normal
    // again (11.6.6), and a second mode in it would count too.
    let start = Place {
        mode: NORMAL,
        ..inside
    };
    let mut in_group = Vec::new();
    read(doc, drawing, start, &mut in_group)?;
    paints.push(now);
    in_group
        .iter()
        .all(|paint| paint.mode == NORMAL)
        .then_some(())
}

/// The entry of `resources` that the operation names.
fn resource<'a>(
    doc: &'a Document,
    resources: &'a Dictionary,
    kind: &[u8],
    operation: &Operation,
) -> Option<&'a Object> {
    let name = operation.operands.first()?.as_name().ok()?;
    let entries = doc.get_dict_in_dict(resources, kind).ok()?;
    entries.get_deref(name, doc).ok()
}

/// The blend mode after `state`. `None` with a soft mask, and for a mode that
/// a deeper form sets.
fn mode_of<'a>(doc: &'a Document, state: &'a Dictionary, now: Place<'a>) -> Option<&'a [u8]> {
    let mask = state.get_deref(b"SMask", doc).ok();
    if mask.is_some_and(|mask| mask.as_name().ok() != Some(b"None")) {
        return None;
    }
    let Ok(mode) = state.get_deref(b"BM", doc) else {
        return Some(now.mode);
    };
    // A list names the mode that the reader shall take first.
    let first = mode.as_array().ok().and_then(|modes| modes.first());
    let mode = match first.unwrap_or(mode).as_name().ok()? {
        b"Compatible" => NORMAL,
        mode => mode,
    };
    (mode == NORMAL || now.depth <= LAST_DEPTH).then_some(mode)
}

#[cfg(test)]
#[path = "blend_tests.rs"]
mod tests;
