//! The box of a field: its size, its turn, its background and its border.
use super::numbers;
use lopdf::{Dictionary, Document, Object};

/// The box as the text sees it. For a field that is turned by 90 or 270
/// degrees the width is the height of `/Rect`.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub width: f32,
    pub height: f32,
    turn: i64,
    background: Option<String>,
    border: Option<Border>,
}

#[derive(Debug, Clone, PartialEq)]
struct Border {
    colour: String,
    width: f32,
    dash: Option<Vec<f32>>,
    is_underline: bool,
}

impl Frame {
    pub fn of(doc: &Document, widget: &Dictionary) -> Self {
        let entry = |dict: &Dictionary, key: &[u8]| {
            let value = dict.get(key).ok()?;
            Some(doc.dereference(value).ok()?.1.clone())
        };
        let rect = numbers(doc, widget.get(b"Rect").ok()).unwrap_or_default();
        let (across, up) = match rect[..] {
            [x0, y0, x1, y1] => ((x1 - x0).abs(), (y1 - y0).abs()),
            _ => (0.0, 0.0),
        };
        let colours = entry(widget, b"MK").and_then(|mk| mk.as_dict().ok().cloned());
        let colours = colours.unwrap_or_default();
        let turn = entry(&colours, b"R").and_then(|turn| turn.as_i64().ok());
        let turn = turn.unwrap_or(0).rem_euclid(360) / 90 * 90;
        let (width, height) = if turn % 180 == 90 {
            (up, across)
        } else {
            (across, up)
        };
        Self {
            width,
            height,
            turn,
            background: colour(doc, &colours, b"BG", ["g", "rg", "k"]),
            border: colour(doc, &colours, b"BC", ["G", "RG", "K"])
                .and_then(|colour| Border::of(doc, widget, colour)),
        }
    }

    /// `/Matrix` of the look: it turns the text back into `/Rect`.
    pub fn matrix(&self) -> Vec<Object> {
        let (width, height) = (self.width, self.height);
        let matrix = match self.turn {
            90 => [0.0, 1.0, -1.0, 0.0, height, 0.0],
            180 => [-1.0, 0.0, 0.0, -1.0, width, height],
            270 => [0.0, -1.0, 1.0, 0.0, 0.0, width],
            _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        };
        matrix.iter().map(|value| Object::Real(*value)).collect()
    }

    /// The operators for the background and the border.
    pub fn paint(&self) -> String {
        let mut out = String::from("q\n");
        if let Some(colour) = &self.background {
            out += &format!("{colour}\n0 0 {} {} re f\n", self.width, self.height);
        }
        if let Some(border) = &self.border {
            out += &border.paint(self.width, self.height);
        }
        out + "Q\n"
    }

    /// `paint` for a round button: a circle in the middle of the box.
    pub fn paint_round(&self) -> String {
        let radius = self.width.min(self.height) / 2.0;
        let round = |radius: f32| circle(self.width, self.height, radius);
        let mut out = String::from("q\n");
        if let Some(colour) = &self.background {
            out += &format!("{colour}\n{}f\n", round(radius));
        }
        if let Some(Border { colour, width, .. }) = &self.border {
            out += &format!("{colour}\n{width} w\n{}S\n", round(radius - width / 2.0));
        }
        out + "Q\n"
    }
}

/// The path of a circle in the middle of a box, from four curves.
pub fn circle(width: f32, height: f32, radius: f32) -> String {
    /// How far the control points of a quarter are from its ends.
    const CURVE: f32 = 0.5523;
    let (x, y, curve) = (width / 2.0, height / 2.0, radius * CURVE);
    let (left, right, down, up) = (x - radius, x + radius, y - radius, y + radius);
    format!(
        "{right} {y} m\n\
         {right} {} {} {up} {x} {up} c\n\
         {} {up} {left} {} {left} {y} c\n\
         {left} {} {} {down} {x} {down} c\n\
         {} {down} {right} {} {right} {y} c h\n",
        y + curve,
        x + curve,
        x - curve,
        y + curve,
        y - curve,
        x - curve,
        x + curve,
        y - curve
    )
}

impl Border {
    fn of(doc: &Document, widget: &Dictionary, colour: String) -> Option<Self> {
        let style = widget.get(b"BS").ok();
        let style = style.and_then(|style| doc.dereference(style).ok()?.1.as_dict().ok());
        let old_width = || numbers(doc, widget.get(b"Border").ok())?.get(2).copied();
        let width = match style {
            Some(style) => style.get(b"W").ok().and_then(|width| width.as_float().ok()),
            None => old_width(),
        };
        let name = style.and_then(|style| style.get(b"S").ok()?.as_name().ok());
        let dash = style.and_then(|style| numbers(doc, style.get(b"D").ok()));
        let width = width.unwrap_or(1.0);
        (width > 0.0).then(|| Self {
            colour,
            width,
            dash: (name == Some(b"D")).then(|| dash.unwrap_or_else(|| vec![3.0])),
            is_underline: name == Some(b"U"),
        })
    }

    /// The whole line lies inside the box.
    fn paint(&self, width: f32, height: f32) -> String {
        let half = self.width / 2.0;
        let mut out = format!("{}\n{} w\n", self.colour, self.width);
        if let Some(dash) = &self.dash {
            let dash: Vec<String> = dash.iter().map(f32::to_string).collect();
            out += &format!("[{}] 0 d\n", dash.join(" "));
        }
        if self.is_underline {
            return out + &format!("0 {half} m {width} {half} l S\n");
        }
        let (inner_width, inner_height) = (width - self.width, height - self.width);
        out + &format!("{half} {half} {inner_width} {inner_height} re S\n")
    }
}

/// A colour with 1, 3 or 4 parts; no part means "no colour".
fn colour(doc: &Document, from: &Dictionary, key: &[u8], operators: [&str; 3]) -> Option<String> {
    let parts = numbers(doc, from.get(key).ok())?;
    let operator = match parts.len() {
        1 => operators[0],
        3 => operators[1],
        4 => operators[2],
        _ => return None,
    };
    let parts: Vec<String> = parts.iter().map(f32::to_string).collect();
    Some(format!("{} {operator}", parts.join(" ")))
}
