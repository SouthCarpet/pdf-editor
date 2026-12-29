//! The file name of one result of a Pipeline run: the template of the Save
//! step, or the name of the input. The name is always one that Windows takes.
use crate::pipeline::run_file::RunFile;
use chrono::{DateTime, TimeZone, Utc};
use std::path::PathBuf;

/// The longest name in UTF-16 units. Windows takes 255. The temp file of an
/// atomic write (`util/atomic_write.rs`) adds 14 to the name.
const LONGEST: usize = 240;

/// Extensions that name one kind of content. The first one is the usual one.
const SAME_CONTENT: [&[&str]; 10] = [
    &["pdf"],
    &["png"],
    &["jpg", "jpeg"],
    &["tiff", "tif"],
    &["txt"],
    &["html", "htm"],
    &["docx"],
    &["odt"],
    &["rtf"],
    &["epub"],
];

/// The `{date}` of a name: the day that the user sees on the PC, also in the
/// first hours of a day, when Greenwich still has the day before.
pub(crate) fn day_in(zone: &impl TimeZone, now: DateTime<Utc>) -> String {
    now.with_timezone(zone).date_naive().to_string()
}

/// What the variables of a template stand for.
pub(crate) struct Variables<'a> {
    pub(crate) file: &'a RunFile,
    /// The place of the file in its step, from 0.
    pub(crate) index: usize,
    pub(crate) date: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputName {
    /// The folders that the template names, under the folder of the step.
    folder: PathBuf,
    stem: String,
    extension: String,
}

impl OutputName {
    /// The name of the input, with the extension of the content.
    pub(crate) fn of(file: &RunFile) -> Self {
        Self {
            folder: PathBuf::new(),
            stem: allowed(file.stem()),
            extension: file.extension(),
        }
    }

    pub(crate) fn from_template(template: &str, variables: &Variables<'_>) -> Self {
        let cut = template.rfind(['/', '\\']).map_or(0, |at| at + 1);
        let (folder, name) = template.split_at(cut);
        let content = variables.file.extension();
        let (stem, extension) = split_extension(name, &content);
        let mut stem = allowed(&variables.expand(stem));
        if stem.trim_matches([' ', '.']).is_empty() {
            stem = allowed(variables.file.stem());
        }
        Self {
            folder: PathBuf::from(variables.expand(folder)),
            stem,
            extension,
        }
    }

    /// The path under the folder of the step. A `number` from 2 on stands
    /// before the extension, as in `report (2).pdf`.
    pub(crate) fn numbered(&self, number: usize) -> PathBuf {
        let end = match number {
            1 => String::new(),
            _ => format!(" ({number})"),
        };
        let end = match self.extension.as_str() {
            "" => end,
            extension => format!("{end}.{extension}"),
        };
        let room = LONGEST.saturating_sub(units(&end));
        self.folder
            .join(format!("{}{end}", first_units(&self.stem, room)))
    }
}

impl Variables<'_> {
    /// Puts the values in, once: a file name that holds `{date}` stays.
    fn expand(&self, template: &str) -> String {
        let mut out = String::new();
        let mut rest = template;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            rest = &rest[start..];
            let end = rest.find('}').map_or(rest.len(), |end| end + 1);
            let word = &rest[..end];
            match self.value(word) {
                Some(value) => out.push_str(&value),
                None => {
                    out.push('{');
                    rest = &rest[1..];
                    continue;
                }
            }
            rest = &rest[end..];
        }
        out + rest
    }

    fn value(&self, word: &str) -> Option<String> {
        match word {
            "{stem}" => Some(self.file.stem().to_string()),
            "{i}" => Some(self.index.to_string()),
            "{date}" => Some(self.date.to_string()),
            "{tool}" => Some("pipeline".to_string()),
            "{ext}" => Some(self.file.extension()),
            _ => None,
        }
    }
}

/// The template without its extension, and the extension of the file. The
/// template keeps an extension of its own (`{stem}.bak`), but a picture is
/// never named `.pdf`: the content then gives the extension. A dot in the name
/// of the input is no extension, so only the text of the template counts.
fn split_extension<'a>(name: &'a str, content: &str) -> (&'a str, String) {
    let content_wins = |stem: &'a str| (stem, content.to_string());
    let Some((stem, own)) = name.rsplit_once('.') else {
        return content_wins(name);
    };
    if own == "{ext}" {
        return content_wins(stem);
    }
    if !is_extension(own) {
        return content_wins(name);
    }
    match (content_of(own), content_of(content)) {
        (Some(own), Some(content)) if own != content => content_wins(stem),
        _ => (stem, own.to_string()),
    }
}

/// `pdf`, `bak` or `v2`, and not `{i}`, `12` or `2 final`.
fn is_extension(text: &str) -> bool {
    text.len() <= 5
        && text.starts_with(|first: char| first.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric())
}

fn content_of(extension: &str) -> Option<usize> {
    let is_known = |kind: &&[&str]| {
        kind.iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    };
    SAME_CONTENT.iter().position(is_known)
}

/// `stem` as Windows takes it: no character that it refuses, and no name of a
/// device (`CON`, `NUL`, `COM1`).
fn allowed(stem: &str) -> String {
    let refused = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    let stem: String = stem
        .chars()
        .map(|c| if refused(c) { '_' } else { c })
        .collect();
    let base = stem.split('.').next().unwrap_or_default().trim_end();
    if is_device(base) {
        return format!("{base}_{}", &stem[base.len()..]);
    }
    stem
}

fn is_device(name: &str) -> bool {
    let name = name.to_uppercase();
    let numbered = |device: &str| {
        let number = name.strip_prefix(device).and_then(|rest| {
            let mut chars = rest.chars();
            chars.next().filter(|_| chars.next().is_none())
        });
        number.is_some_and(|number| "123456789¹²³".contains(number))
    };
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&name.as_str())
        || numbered("COM")
        || numbered("LPT")
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The start of `text` that fits into `room` UTF-16 units.
fn first_units(text: &str, room: usize) -> &str {
    let mut used = 0;
    let end = text.char_indices().find(|(_, c)| {
        used += c.len_utf16();
        used > room
    });
    end.map_or(text, |(at, _)| &text[..at])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 23:30 in Greenwich on 28 December is 0:30 on 29 December in Slovakia.
    #[test]
    fn the_date_is_the_day_of_the_pc() {
        let now = DateTime::parse_from_rfc3339("2026-12-28T23:30:00Z").unwrap();
        let slovakia = chrono::FixedOffset::east_opt(3600).unwrap();

        assert_eq!(day_in(&slovakia, now.into()), "2026-12-29");
    }

    const LONG: &str = "Výročná správa o hospodárení";

    /// The name of `C:\in\<input>` (its content is `content`) for `template`.
    fn named(template: &str, input: &str, content: &str) -> String {
        let input = RunFile::input(PathBuf::from(r"C:\in").join(input));
        let file = input.after(PathBuf::from(r"C:\run\crop_2_0").with_extension(content));
        let date = "2026-12-28";
        let name = OutputName::from_template(
            template,
            &Variables {
                file: &file,
                index: 4,
                date,
            },
        );
        name.numbered(1).to_string_lossy().into_owned()
    }

    // Oracle: the brief of plan 177 A6 D1. The variables keep their meaning,
    // and the name of the input stays as it is.
    #[test]
    fn a_template_keeps_its_meaning() {
        let table = [
            ("{stem}", "a.pdf", "a.pdf"),
            (
                "{stem}_{i}_{date}_{tool}",
                "a.pdf",
                "a_4_2026-12-28_pipeline.pdf",
            ),
            ("{stem}.{ext}", "a.pdf", "a.pdf"),
            ("report", "a.pdf", "report.pdf"),
            ("report.pdf", "a.pdf", "report.pdf"),
            ("{stem}.BAK", "a.pdf", "a.BAK"),
            ("{name}{", "a.pdf", "{name}{.pdf"),
            // A dot, letters with marks, a percent sign and a brace in the
            // name of the input are a part of the name.
            ("{stem}", "Zmluva č. 1.2.pdf", "Zmluva č. 1.2.pdf"),
            ("{stem}", "100% done.pdf", "100% done.pdf"),
            ("{stem}", "{date}.pdf", "{date}.pdf"),
        ];
        for (template, input, expected) in table {
            assert_eq!(
                named(template, input, "pdf"),
                expected,
                "{template} of {input}"
            );
        }
    }

    // A picture is never named `.pdf`, and an extension of the user stays.
    #[test]
    fn the_extension_says_what_the_file_holds() {
        let table = [
            ("{stem}_processed.pdf", "png", "a_processed.png"),
            ("{stem}", "txt", "a.txt"),
            ("{stem}.jpeg", "jpg", "a.jpeg"),
            ("{stem}.scan", "png", "a.scan"),
            ("{stem} v1.2", "pdf", "a v1.2.pdf"),
        ];
        for (template, content, expected) in table {
            assert_eq!(named(template, "a.pdf", content), expected, "{template}");
        }
    }

    // Oracle: "Naming Files, Paths, and Namespaces" of Microsoft: the refused
    // characters and the names of the devices.
    #[test]
    fn a_name_that_windows_refuses_becomes_one_that_it_takes() {
        let table = [
            ("a<b>c:d\"e|f?g*", "a_b_c_d_e_f_g_.pdf"),
            ("con", "con_.pdf"),
            ("NUL.txt", "NUL_.pdf"),
            ("com1", "com1_.pdf"),
            ("LPT9.x.pdf", "LPT9_.x.pdf"),
            ("Com10", "Com10.pdf"),
            ("Console", "Console.pdf"),
            ("", "a.pdf"),
            ("...", "a.pdf"),
        ];
        for (template, expected) in table {
            assert_eq!(named(template, "a.pdf", "pdf"), expected, "{template}");
        }
    }

    #[test]
    fn a_long_name_gets_shorter_and_keeps_its_number_and_extension() {
        let long = LONG.repeat(12);
        let file = RunFile::input(PathBuf::from(format!(r"C:\in\{long}.pdf")));
        let name = OutputName::of(&file).numbered(12);
        let name = name.to_string_lossy();
        assert_eq!(units(&name), 240);
        assert!(name.starts_with(LONG), "{name}");
        assert!(name.ends_with(" (12).pdf"), "{name}");
    }

    #[test]
    fn a_folder_in_a_template_stays_a_folder() {
        assert_eq!(named(r"{date}\{stem}", "a.pdf", "pdf"), r"2026-12-28\a.pdf");
    }
}
