//! `/DA`, the default look of a field (ISO 32000-1, 12.7.3.3).

#[derive(Debug, Clone, PartialEq)]
pub struct DefaultLook {
    /// The name of the font in `/DR`.
    pub font: String,
    /// 0 is "as large as the box allows".
    pub size: f32,
    /// The operator that sets the colour of the text.
    pub colour: String,
}

impl DefaultLook {
    /// A `/DA` that is damaged or missing gives black Helvetica of automatic
    /// size, as the viewer does.
    pub fn parse(source: &str) -> Self {
        let spaced = source.replace('/', " /");
        let tokens: Vec<&str> = spaced.split_ascii_whitespace().collect();
        let mut look = Self {
            font: "Helvetica".into(),
            size: 0.0,
            colour: "0 g".into(),
        };
        for (at, token) in tokens.iter().enumerate() {
            match *token {
                "Tf" => look.set_font(&tokens[..at]),
                "g" => look.set_colour(&tokens[..at], 1, "g"),
                "rg" => look.set_colour(&tokens[..at], 3, "rg"),
                "k" => look.set_colour(&tokens[..at], 4, "k"),
                _ => {}
            }
        }
        look
    }

    fn set_font(&mut self, before: &[&str]) {
        let [.., name, size] = before else { return };
        self.font = name.trim_start_matches('/').to_string();
        let size = size.parse::<f32>().unwrap_or(0.0);
        self.size = if size.is_finite() { size.abs() } else { 0.0 };
    }

    fn set_colour(&mut self, before: &[&str], count: usize, operator: &str) {
        let Some(start) = before.len().checked_sub(count) else {
            return;
        };
        let values = &before[start..];
        if values.iter().all(|value| value.parse::<f32>().is_ok()) {
            self.colour = format!("{} {operator}", values.join(" "));
        }
    }
}
