//! Where the letters of a field go. The numbers and the rules are those of
//! pdf.js 5 (`_getAppearance`, `_computeFontSize`, `_splitLine`), so the copy
//! looks as the open document does.

/// The height of a line for text of size 1, and the part under the text.
const LINE: f32 = 1.35;
const UNDER: f32 = 0.35;
const SIDE: f32 = 2.0;
const EDGE: f32 = 1.0;
/// Rounding must not call a text "cut" that fits.
const TOLERANCE: f32 = 0.5;

/// The box, and the font through `measure`: the width of a text of size 1.
pub struct TextBox<'a> {
    pub width: f32,
    pub height: f32,
    /// 0 is automatic.
    pub size: f32,
    pub align: i64,
    pub measure: &'a dyn Fn(&str) -> f32,
}

pub enum Shape<'a> {
    Line(&'a str),
    Lines(&'a str),
    Comb(&'a str, u32),
    List(&'a [(String, bool)]),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placed {
    pub size: f32,
    pub runs: Vec<Run>,
    /// `[x, y, width, height]` of the selected rows of a list.
    pub marked_rows: Vec<[f32; 4]>,
    /// The box does not show the whole text.
    pub is_cut: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub x: f32,
    /// The base line, from the lower edge of the box.
    pub y: f32,
    pub text: String,
}

/// The size of the text and the height of its lines.
struct Lines {
    size: f32,
    height: f32,
}

impl TextBox<'_> {
    pub fn arrange(&self, shape: Shape) -> Placed {
        match shape {
            Shape::Line(text) => self.line(&text.replace('\n', "")),
            Shape::Lines(text) => self.lines(text),
            Shape::Comb(text, cells) => self.comb(text, cells.max(1)),
            Shape::List(rows) => self.list(rows),
        }
    }

    fn line(&self, text: &str) -> Placed {
        let text = text.trim_end();
        let lines = self.one_line(text, self.height - 2.0 * EDGE);
        let width = self.width_of(text, lines.size);
        Placed {
            runs: vec![Run {
                x: self.start(width),
                y: self.base_line(&lines),
                text: text.to_string(),
            }],
            is_cut: width > self.inner_width() + TOLERANCE,
            ..self.sized(&lines)
        }
    }

    fn comb(&self, text: &str, cells: u32) -> Placed {
        let text = text.replace('\n', "");
        let lines = self.one_line(&text, self.height - 2.0 * EDGE);
        let cell = self.width / cells as f32;
        let count = text.chars().count();
        let free = self.width - cell * count as f32;
        let start = match self.align {
            1 => SIDE + (free / (2.0 * cell)).floor() * cell,
            2 => SIDE + free,
            _ => SIDE,
        };
        let y = self.base_line(&lines);
        let runs = text.chars().enumerate().map(|(at, letter)| Run {
            x: start + at as f32 * cell,
            y,
            text: letter.to_string(),
        });
        Placed {
            runs: runs.collect(),
            is_cut: count > cells as usize,
            ..self.sized(&lines)
        }
    }

    fn lines(&self, text: &str) -> Placed {
        let rows: Vec<&str> = text.trim_end().split('\n').collect();
        let lines = self.many_lines(&rows);
        let rows: Vec<String> = rows
            .iter()
            .flat_map(|row| self.wrap(row, lines.size))
            .collect();
        let under = UNDER / LINE * lines.height;
        let first = self.height - self.edge(lines.size) - (lines.height - under);
        let used = rows.len() as f32 * lines.height;
        Placed {
            is_cut: used > self.height + lines.height / 2.0,
            runs: rows
                .into_iter()
                .enumerate()
                .map(|(at, text)| Run {
                    x: self.start(self.width_of(&text, lines.size)),
                    y: first - at as f32 * lines.height,
                    text,
                })
                .collect(),
            ..self.sized(&lines)
        }
    }

    fn list(&self, rows: &[(String, bool)]) -> Placed {
        let widest = rows
            .iter()
            .map(|(text, _)| text.as_str())
            .max_by(|a, b| (self.measure)(a).total_cmp(&(self.measure)(b)))
            .unwrap_or_default();
        let size = if self.size > 0.0 {
            self.size
        } else {
            let row = (self.height - EDGE) / rows.len().max(1) as f32;
            self.one_line(widest, row).size
        };
        let height = size * LINE;
        let fitting = (self.height / height).floor() as usize;
        let selected = |row: &(String, bool)| row.1;
        let first_marked = rows.iter().position(selected).unwrap_or(0);
        let last_marked = rows.iter().rposition(selected).unwrap_or(0);
        let first = (last_marked + 1).saturating_sub(fitting).min(first_marked);
        let top = |at: usize| self.height - (at - first + 1) as f32 * height;
        let shown = || rows.iter().enumerate().skip(first).take(fitting + 1);
        Placed {
            size,
            marked_rows: shown()
                .filter(|(_, row)| row.1)
                .map(|(at, _)| [EDGE, top(at), self.width, height])
                .collect(),
            runs: shown()
                .map(|(at, (text, _))| Run {
                    x: SIDE,
                    y: top(at) + (height - size) / 2.0,
                    text: text.clone(),
                })
                .collect(),
            is_cut: last_marked >= first + fitting.max(1),
        }
    }

    fn sized(&self, lines: &Lines) -> Placed {
        Placed {
            size: lines.size,
            ..Placed::default()
        }
    }

    fn inner_width(&self) -> f32 {
        self.width - 2.0 * SIDE
    }

    fn width_of(&self, text: &str, size: f32) -> f32 {
        (self.measure)(text) * size
    }

    fn start(&self, width: f32) -> f32 {
        match self.align {
            1 => (self.width - width) / 2.0,
            2 => self.width - width - SIDE,
            _ => SIDE,
        }
    }

    /// The free space over and under the text.
    fn edge(&self, size: f32) -> f32 {
        ((self.height - size) / 2.0).floor().min(EDGE)
    }

    fn base_line(&self, lines: &Lines) -> f32 {
        self.edge(lines.size) + UNDER / LINE * lines.height
    }

    /// One line in a row of the height `height`.
    fn one_line(&self, text: &str, height: f32) -> Lines {
        if self.size > 0.0 {
            return self.given_size(height);
        }
        let widest = self.inner_width() / (self.measure)(text).max(f32::EPSILON);
        Lines {
            // A box with no room still gets its text, so that a reader can find
            // it; `is_cut` tells that nobody sees it.
            size: two_digits((height / LINE).min(widest)).max(0.1),
            height,
        }
    }

    fn given_size(&self, height: f32) -> Lines {
        let count = (height / (self.size * LINE)).round().max(1.0);
        Lines {
            size: self.size,
            height: height / count,
        }
    }

    fn many_lines(&self, rows: &[&str]) -> Lines {
        let height = self.height - 2.0 * EDGE;
        if self.size > 0.0 {
            return self.given_size(height);
        }
        let mut count = (height / (12.0 * LINE)).round().max(rows.len() as f32);
        loop {
            let size = two_digits(height / count / LINE);
            let used: usize = rows.iter().map(|row| self.wrap(row, size).len()).sum();
            // The size gets smaller in each round; 1 point ends the search.
            if used as f32 * size <= height || size < 1.0 {
                return Lines {
                    size: size.max(1.0),
                    height: height / count,
                };
            }
            count += 1.0;
        }
    }

    /// `row` in parts that fit into the box, cut after a space when there is
    /// one.
    fn wrap(&self, row: &str, size: f32) -> Vec<String> {
        let mut parts = Vec::new();
        let mut part = String::new();
        let mut width = 0.0;
        for letter in row.chars() {
            let step = self.width_of(letter.encode_utf8(&mut [0; 4]), size);
            if width + step > self.inner_width() && !part.is_empty() {
                let rest = match part.rfind(' ') {
                    Some(space) if letter != ' ' => part.split_off(space + 1),
                    _ => String::new(),
                };
                parts.push(std::mem::replace(&mut part, rest));
                width = self.width_of(&part, size);
            }
            part.push(letter);
            width += step;
        }
        parts.push(part);
        parts
    }
}

fn two_digits(size: f32) -> f32 {
    (size * 100.0).floor() / 100.0
}
