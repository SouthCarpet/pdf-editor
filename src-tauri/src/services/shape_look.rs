//! Plan 177 A4 part W: how a highlight, note, rectangle, ellipse, line or ink
//! drawing looks in the saved file. Without an appearance stream each viewer
//! draws these kinds in its own way, and the page of this app shows no dash,
//! no line end and no note icon.
//!
//! `src/components/workspace/pendingShapePaint.ts` has the same rules for the
//! page layer. `tests/fixtures/shape-cases.json` is the table that both must
//! match, and both read the icons from `src/lib/noteIcons.json`.
//!
//! The stream is in the coordinates of the page and its `/BBox` is the
//! `/Rect`, so a viewer has nothing to move or scale. Only the box of a note
//! starts at 0, 0: MuPDF keeps a note upright on a turned page, and it turns
//! the stream around that point. With another box the note is off the page.
use anyhow::Result;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Dictionary, Object, Stream};
use serde::Deserialize;

use super::annotations::{Annotation, BorderStyle, LineEnd, NoteIcon};

type Point = [f32; 2];
type Rect = [f32; 4];
type Rgb = [f32; 3];

const NOTE_SIZE_PT: f32 = 20.0;
const NOTE_OUTLINE_PT: f32 = 1.0;
const BLACK: Rgb = [0.0; 3];
const DASHED: [f32; 2] = [3.0, 3.0];
/// The arms of an arrow leave the line at 30 degrees.
const ARROW_COS: f32 = 0.866_025_4;
/// From the middle of a quarter circle to its Bézier handles, for radius 1.
const CIRCLE_HANDLE: f32 = 0.552_284_8;

#[derive(Clone, Copy)]
enum Segment {
    Move(Point),
    Line(Point),
    Curve(Point, Point, Point),
    Close,
}
use Segment::{Close, Curve, Line, Move};

struct Pen {
    width: f32,
    /// On and off, in points. Empty for a solid line.
    dash: Vec<f32>,
    round: bool,
}

impl Pen {
    fn solid(width: f32) -> Self {
        Self {
            width,
            dash: Vec::new(),
            round: false,
        }
    }

    /// The pen of a border or a line with `length` points around it.
    fn of(style: BorderStyle, width: f32, length: f32) -> Self {
        let dash = match style {
            BorderStyle::Solid => Vec::new(),
            BorderStyle::Dashed => DASHED.to_vec(),
            BorderStyle::Dotted => vec![0.0, dot_step(width, length)],
        };
        Self {
            width,
            dash,
            round: matches!(style, BorderStyle::Dotted),
        }
    }
}

/// A dot is a dash with no length and round ends, so it is as big as the pen.
/// Between two dots is the space of about one dot: the dots come out even, and
/// the last one is not on the first one.
fn dot_step(width: f32, length: f32) -> f32 {
    let step = 2.0 * width;
    if length >= step {
        length / (length / step).round()
    } else {
        step
    }
}

/// One paint step: a fill, or a stroke when there is a pen.
struct Part {
    path: Vec<Segment>,
    color: Rgb,
    pen: Option<Pen>,
    opacity: f32,
    multiply: bool,
}

pub(super) struct ShapeLook {
    /// All the paint, half of the pen included.
    pub rect: Rect,
    /// From `rect` to the rectangle that the user set, on each side.
    pub inset: Option<f32>,
    /// The `/BBox`, in the coordinates of the parts.
    bbox: Rect,
    parts: Vec<Part>,
}

impl ShapeLook {
    fn on_page(rect: Rect, parts: Vec<Part>) -> Self {
        Self {
            rect,
            inset: None,
            bbox: rect,
            parts,
        }
    }
}

/// The `/D` of the border in the dictionary of the item, for a program that
/// draws its own look. It uses flat ends, so its dots are squares.
pub(super) fn plain_dash(style: BorderStyle, width: f32) -> Vec<f32> {
    match style {
        BorderStyle::Solid => Vec::new(),
        BorderStyle::Dashed => DASHED.to_vec(),
        BorderStyle::Dotted => vec![line_pen(width); 2],
    }
}

pub(super) fn is_shape(ann: &Annotation) -> bool {
    !matches!(
        ann,
        Annotation::FreeText { .. } | Annotation::Stamp { .. } | Annotation::FormField { .. }
    )
}

/// `None` for a shape that paints nothing, or that has a coordinate that is
/// not a number.
pub(super) fn shape_look(ann: &Annotation) -> Option<ShapeLook> {
    let look = match ann {
        Annotation::Highlight {
            quads,
            color,
            opacity,
            ..
        } => highlight(quads, *color, *opacity)?,
        Annotation::Note {
            x, y, icon, color, ..
        } => note([*x, *y], *icon, *color)?,
        Annotation::Square { rect, .. } | Annotation::Circle { rect, .. } => bordered(ann, rect)?,
        Annotation::Line { .. } => line(ann)?,
        Annotation::Ink {
            lines,
            color,
            width,
            opacity,
            ..
        } => ink(lines, *color, *width, *opacity)?,
        Annotation::FreeText { .. } | Annotation::Stamp { .. } | Annotation::FormField { .. } => {
            return None
        }
    };
    let [x0, y0, x1, y1] = look.rect;
    let shows = look.rect.iter().all(|side| side.is_finite()) && x1 > x0 && y1 > y0;
    shows.then_some(look)
}

/// The box around the points. `None` without a point, or when a coordinate is
/// not a finite number.
fn bounds(points: impl IntoIterator<Item = Point>) -> Option<Rect> {
    let mut found = None;
    for [x, y] in points {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        found = join(found, [x, y, x, y]);
    }
    found
}

fn join(first: Option<Rect>, [x0, y0, x1, y1]: Rect) -> Option<Rect> {
    let [a0, b0, a1, b1] = first.unwrap_or([x0, y0, x1, y1]);
    Some([a0.min(x0), b0.min(y0), a1.max(x1), b1.max(y1)])
}

fn grow([x0, y0, x1, y1]: Rect, by: f32) -> Rect {
    [x0 - by, y0 - by, x1 + by, y1 + by]
}

fn corners([x0, y0, x1, y1]: Rect) -> [Point; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

fn polygon(points: &[Point]) -> Vec<Segment> {
    let mut path = open_path(points);
    path.push(Close);
    path
}

fn open_path(points: &[Point]) -> Vec<Segment> {
    let step = |(index, point): (usize, &Point)| match index {
        0 => Move(*point),
        _ => Line(*point),
    };
    points.iter().enumerate().map(step).collect()
}

fn ellipse([x0, y0, x1, y1]: Rect) -> Vec<Segment> {
    let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let (mx, my) = (x0 + rx, y0 + ry);
    let (hx, hy) = (rx * CIRCLE_HANDLE, ry * CIRCLE_HANDLE);
    vec![
        Move([x1, my]),
        Curve([x1, my + hy], [mx + hx, y1], [mx, y1]),
        Curve([mx - hx, y1], [x0, my + hy], [x0, my]),
        Curve([x0, my - hy], [mx - hx, y0], [mx, y0]),
        Curve([mx + hx, y0], [x1, my - hy], [x1, my]),
        Close,
    ]
}

/// The way around an ellipse, by the second formula of Ramanujan.
fn around_ellipse([x0, y0, x1, y1]: Rect) -> f32 {
    let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let sum = rx + ry;
    if sum <= 0.0 {
        return 0.0;
    }
    let flat = 3.0 * ((rx - ry) / sum).powi(2);
    std::f32::consts::PI * sum * (1.0 + flat / (10.0 + (4.0 - flat).sqrt()))
}

fn fill(path: Vec<Segment>, color: Rgb) -> Part {
    Part {
        path,
        color,
        pen: None,
        opacity: 1.0,
        multiply: false,
    }
}

fn stroke(path: Vec<Segment>, color: Rgb, pen: Pen) -> Part {
    Part {
        pen: Some(pen),
        ..fill(path, color)
    }
}

/// A line of width 0 is still a line, so it gets a pen of 1.
fn line_pen(width: f32) -> f32 {
    if width > 0.0 {
        width
    } else {
        1.0
    }
}

/// One path for all quads, so the colour is not darker where two overlap.
fn highlight(quads: &[[f32; 8]], color: Rgb, opacity: f32) -> Option<ShapeLook> {
    let mut path = Vec::new();
    let mut rect = None;
    for [x1, y1, x2, y2, x3, y3, x4, y4] in quads {
        let quad = bounds([[*x1, *y1], [*x2, *y2], [*x3, *y3], [*x4, *y4]])?;
        path.extend(polygon(&corners(quad)));
        rect = join(rect, quad);
    }
    let part = Part {
        opacity,
        multiply: true,
        ..fill(path, color)
    };
    Some(ShapeLook::on_page(rect?, vec![part]))
}

/// The fill and the border are two steps: the fill can be transparent, the
/// border is not. The middle of the border is on the rectangle of the user.
fn bordered(ann: &Annotation, rect: &Rect) -> Option<ShapeLook> {
    let (Annotation::Square {
        border_color,
        border_width,
        border_style,
        fill_color,
        ..
    }
    | Annotation::Circle {
        border_color,
        border_width,
        border_style,
        fill_color,
        ..
    }) = ann
    else {
        return None;
    };
    let [x0, y0, x1, y1] = *rect;
    let rect = bounds([[x0, y0], [x1, y1]])?;
    let outline = || match ann {
        Annotation::Circle { .. } => ellipse(rect),
        _ => polygon(&corners(rect)),
    };
    let mut parts = Vec::new();
    if let Some([red, green, blue, opacity]) = *fill_color {
        parts.push(Part {
            opacity,
            ..fill(outline(), [red, green, blue])
        });
    }
    if *border_width > 0.0 {
        let around = match ann {
            Annotation::Circle { .. } => around_ellipse(rect),
            _ => 2.0 * (rect[2] - rect[0] + rect[3] - rect[1]),
        };
        let pen = Pen::of(*border_style, *border_width, around);
        parts.push(stroke(outline(), *border_color, pen));
    }
    if parts.is_empty() {
        return None;
    }
    let inset = border_width.max(0.0) / 2.0;
    Some(ShapeLook {
        inset: Some(inset),
        ..ShapeLook::on_page(grow(rect, inset), parts)
    })
}

fn line(ann: &Annotation) -> Option<ShapeLook> {
    let Annotation::Line {
        from,
        to,
        color,
        width,
        style,
        arrow_start,
        arrow_end,
        ..
    } = ann
    else {
        return None;
    };
    let pen = line_pen(*width);
    let mut rect = Some(grow(bounds([*from, *to])?, pen / 2.0));
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = dx.hypot(dy);
    // A line with no length points to the right.
    let along = if length > 0.0 {
        [dx / length, dy / length]
    } else {
        [1.0, 0.0]
    };
    let start = line_end(*arrow_start, *from, along.map(|part| -part), pen);
    let end = line_end(*arrow_end, *to, along, pen);

    let mut parts = Vec::new();
    let (first, last) = (start.covers, length - end.covers);
    if last > first {
        let at = |distance: f32| [from[0] + along[0] * distance, from[1] + along[1] * distance];
        let path = open_path(&[at(first), at(last)]);
        parts.push(stroke(path, *color, Pen::of(*style, pen, last - first)));
    }
    for (path, is_open) in [start.head, end.head].into_iter().flatten() {
        let half = if is_open { pen / 2.0 } else { 0.0 };
        rect = join(rect, grow(bounds(ends_of(&path))?, half));
        parts.push(if is_open {
            stroke(path, *color, Pen::solid(pen))
        } else {
            fill(path, *color)
        });
    }
    if parts.is_empty() {
        return None;
    }
    Some(ShapeLook::on_page(rect?, parts))
}

fn ends_of(path: &[Segment]) -> Vec<Point> {
    path.iter()
        .filter_map(|segment| match segment {
            Move(end) | Line(end) | Curve(_, _, end) => Some(*end),
            Close => None,
        })
        .collect()
}

struct EndLook {
    /// The path, and whether it is a stroke. The others are filled.
    head: Option<(Vec<Segment>, bool)>,
    /// How far from its end the line stops, so that it does not come out of
    /// the tip of an arrow.
    covers: f32,
}

/// The end of a line at `tip`. `along` points out of the line, with length 1.
fn line_end(end: LineEnd, tip: Point, along: Point, pen: f32) -> EndLook {
    let arm = (4.0 * pen).max(6.0);
    let half = (2.0 * pen).max(3.0);
    // `forward` points along the line and `left` to its left side.
    let at = |forward: f32, left: f32| {
        [
            tip[0] + along[0] * forward - along[1] * left,
            tip[1] + along[1] * forward + along[0] * left,
        ]
    };
    let back = arm * ARROW_COS;
    let (path, covers) = match end {
        LineEnd::None => {
            return EndLook {
                head: None,
                covers: 0.0,
            }
        }
        // The tip of a pen that turns at this angle is one pen further on.
        LineEnd::OpenArrow => {
            let arms = [
                at(-pen - back, arm / 2.0),
                at(-pen, 0.0),
                at(-pen - back, -arm / 2.0),
            ];
            (open_path(&arms), pen)
        }
        LineEnd::ClosedArrow => {
            let sides = [tip, at(-back, arm / 2.0), at(-back, -arm / 2.0)];
            (polygon(&sides), back / 2.0)
        }
        LineEnd::Diamond => {
            let sides = [at(half, 0.0), at(0.0, half), at(-half, 0.0), at(0.0, -half)];
            (polygon(&sides), 0.0)
        }
        LineEnd::Square => {
            let sides = [
                at(half, half),
                at(-half, half),
                at(-half, -half),
                at(half, -half),
            ];
            (polygon(&sides), 0.0)
        }
        LineEnd::Circle => {
            let [x, y] = tip;
            (ellipse([x - half, y - half, x + half, y + half]), 0.0)
        }
    };
    EndLook {
        head: Some((path, matches!(end, LineEnd::OpenArrow))),
        covers,
    }
}

/// One path for all strokes, so the colour is not darker where two cross.
fn ink(lines: &[Vec<Point>], color: Rgb, width: f32, opacity: f32) -> Option<ShapeLook> {
    let pen = line_pen(width);
    let mut path = Vec::new();
    let mut rect = None;
    for stroke in lines.iter().filter(|stroke| !stroke.is_empty()) {
        let [x0, y0, x1, y1] = bounds(stroke.iter().copied())?;
        // A stroke that stays on one point: some viewers draw a dot, others
        // draw nothing.
        if x0 == x1 && y0 == y1 {
            continue;
        }
        path.extend(open_path(stroke));
        rect = join(rect, grow([x0, y0, x1, y1], pen / 2.0));
    }
    let round = Pen {
        round: true,
        ..Pen::solid(pen)
    };
    let part = Part {
        opacity,
        pen: Some(round),
        ..fill(path, color)
    };
    Some(ShapeLook::on_page(rect?, vec![part]))
}

/// Paths in a box of 20 x 20 points with y upwards: `shape` is filled with the
/// colour of the note and gets a black outline, `lines` are black.
#[derive(Deserialize)]
struct Icon {
    shape: String,
    lines: String,
}

#[derive(Deserialize)]
struct Icons {
    comment: Icon,
    check: Icon,
    cross: Icon,
    key: Icon,
    note: Icon,
    insert: Icon,
}

fn icon_of(icon: NoteIcon) -> Option<Icon> {
    let icons: Icons =
        serde_json::from_str(include_str!("../../../src/lib/noteIcons.json")).ok()?;
    Some(match icon {
        NoteIcon::Comment => icons.comment,
        NoteIcon::Check => icons.check,
        NoteIcon::Cross => icons.cross,
        NoteIcon::Key => icons.key,
        NoteIcon::Note => icons.note,
        NoteIcon::Insert => icons.insert,
    })
}

/// `M 1 2 L 3 4 C 1 2 3 4 5 6 Z`
fn icon_path(text: &str) -> Vec<Segment> {
    let mut words = text.split_whitespace();
    let mut path = Vec::new();
    while let Some(step) = words.next() {
        let mut point = || {
            let mut number = || words.next().and_then(|word| word.parse::<f32>().ok());
            Some([number()?, number()?])
        };
        let segment = match step {
            "M" => point().map(Move),
            "L" => point().map(Line),
            "C" => (|| Some(Curve(point()?, point()?, point()?)))(),
            _ => Some(Close),
        };
        path.extend(segment);
    }
    path
}

fn note(corner: Point, icon: NoteIcon, color: Rgb) -> Option<ShapeLook> {
    let [x, y, ..] = bounds([corner])?;
    let icon = icon_of(icon)?;
    let outline = |path| {
        let round = Pen {
            round: true,
            ..Pen::solid(NOTE_OUTLINE_PT)
        };
        stroke(path, BLACK, round)
    };
    let mut parts = vec![
        fill(icon_path(&icon.shape), color),
        outline(icon_path(&icon.shape)),
    ];
    if !icon.lines.is_empty() {
        parts.push(outline(icon_path(&icon.lines)));
    }
    Some(ShapeLook {
        bbox: [0.0, 0.0, NOTE_SIZE_PT, NOTE_SIZE_PT],
        ..ShapeLook::on_page([x, y, x + NOTE_SIZE_PT, y + NOTE_SIZE_PT], parts)
    })
}

fn step(operator: &str, numbers: &[f32]) -> Operation {
    let operands = numbers.iter().map(|number| Object::Real(*number));
    Operation::new(operator, operands.collect())
}

fn path_step(segment: &Segment) -> Operation {
    match segment {
        Move(to) => step("m", to),
        Line(to) => step("l", to),
        Curve(first, second, to) => step("c", &[*first, *second, *to].concat()),
        Close => step("h", &[]),
    }
}

impl Pen {
    fn steps(&self) -> Vec<Operation> {
        let mut steps = vec![step("w", &[self.width])];
        if self.round {
            let round = || vec![Object::Integer(1)];
            steps.push(Operation::new("J", round()));
            steps.push(Operation::new("j", round()));
        }
        if !self.dash.is_empty() {
            let dash = self.dash.iter().map(|length| Object::Real(*length));
            let operands = vec![Object::Array(dash.collect()), Object::Integer(0)];
            steps.push(Operation::new("d", operands));
        }
        steps
    }
}

impl Part {
    /// `None` for paint with no transparency.
    fn graphics_state(&self) -> Option<Dictionary> {
        let opacity = self.opacity.clamp(0.0, 1.0);
        if opacity >= 1.0 && !self.multiply {
            return None;
        }
        let blend = if self.multiply { "Multiply" } else { "Normal" };
        Some(dictionary! {
            "Type" => "ExtGState", "ca" => opacity, "CA" => opacity, "BM" => blend,
        })
    }

    fn steps(&self, state: Option<&str>) -> Vec<Operation> {
        let mut steps = vec![step("q", &[])];
        if let Some(name) = state {
            steps.push(Operation::new("gs", vec![Object::from(name)]));
        }
        let (color, paint) = match self.pen {
            Some(_) => ("RG", "S"),
            None => ("rg", "f"),
        };
        steps.push(step(color, &self.color));
        steps.extend(self.pen.iter().flat_map(Pen::steps));
        steps.extend(self.path.iter().map(path_step));
        steps.extend([step(paint, &[]), step("Q", &[])]);
        steps
    }
}

impl ShapeLook {
    pub(super) fn appearance(&self) -> Result<Stream> {
        let mut states = Dictionary::new();
        let mut operations = Vec::new();
        for (index, part) in self.parts.iter().enumerate() {
            let name = format!("GS{index}");
            let state = part.graphics_state();
            operations.extend(part.steps(state.is_some().then_some(name.as_str())));
            if let Some(state) = state {
                states.set(name, state);
            }
        }
        let mut resources = Dictionary::new();
        if !states.is_empty() {
            // pdf.js uses the stream of a highlight only when this is here.
            resources.set("ExtGState", states);
        }
        let sides = self.bbox.iter().map(|side| Object::Real(*side));
        Ok(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "FormType" => 1i64,
                "BBox" => sides.collect::<Vec<_>>(),
                "Resources" => resources,
            },
            Content { operations }.encode()?,
        ))
    }
}
