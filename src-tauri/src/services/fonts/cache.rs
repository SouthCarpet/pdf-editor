//! One list of fonts for the whole app: the pickers, the save and the OCR
//! text layer. To read the fonts of a PC takes long, and the timed save runs
//! every few minutes, so the system is read only when it changed or when a
//! font is not in the list.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use anyhow::Result;

use super::face::{read_facts, FaceFacts};
use super::{standard_14_fonts, FontList, SystemFont};

/// A face that Windows lists: its family, its file and its number there.
#[derive(Debug, Clone, PartialEq)]
pub struct ListedFace {
    pub family: String,
    /// The PostScript name that Windows gives. For a named style of a
    /// variable font it is not the name in the file.
    pub system_name: String,
    pub path: PathBuf,
    pub index: u32,
}

/// A font file that the registry names, such as `Arial (TrueType)`.
#[derive(Debug, Clone, PartialEq)]
pub struct RegisteredFont {
    pub name: String,
    pub path: PathBuf,
}

/// Where the fonts come from. The app uses `WindowsFonts`.
pub trait FontSource: Send + Sync {
    fn registered(&self) -> Vec<RegisteredFont>;
    fn listed(&self) -> Result<Vec<ListedFace>>;
}

/// What one read of the system gave.
struct Snapshot {
    /// The registered fonts at the time of the read. When they are the same,
    /// the fonts of the PC are the same.
    registered: Vec<RegisteredFont>,
    list: Arc<FontList>,
    /// The names that Windows gives to the styles of a variable font, each
    /// with the name in the file. An item from version 1.1 can have such a
    /// name.
    aliases: HashMap<String, String>,
}

impl Snapshot {
    /// The face with this name, when its file is on the disk.
    fn find(&self, postscript_name: &str) -> Option<SystemFont> {
        let named = |name: &str| {
            self.list
                .fonts
                .iter()
                .find(|font| font.postscript_name == name && !font.is_standard_14)
        };
        named(postscript_name)
            .or_else(|| named(self.aliases.get(postscript_name)?))
            .filter(|font| Path::new(&font.file_path).exists())
            .cloned()
    }
}

#[derive(Default)]
struct Known {
    last: Option<Arc<Snapshot>>,
    /// Names that a new read did not find, each with the registered fonts of
    /// that time. The next timed save does not read the system again for the
    /// same font.
    missing: HashMap<String, Vec<RegisteredFont>>,
}

pub struct FontCache {
    source: Box<dyn FontSource>,
    /// Locked only to copy or replace the list, never while the system is
    /// read. So a save that reads the fonts does not stop a picker that has
    /// its list.
    known: Mutex<Known>,
    /// Held during a read, so that two callers share one read.
    reading: Mutex<()>,
}

impl FontCache {
    pub fn new(source: impl FontSource + 'static) -> Self {
        Self {
            source: Box::new(source),
            known: Mutex::default(),
            reading: Mutex::default(),
        }
    }

    /// The fonts for a picker: read again when a font was installed or
    /// removed. A failed read is not kept, so the next call tries again.
    pub fn list(&self) -> Result<Arc<FontList>> {
        let registered = self.source.registered();
        let still_true = |snapshot: &Arc<Snapshot>| snapshot.registered == registered;
        if let Some(snapshot) = self.last().filter(still_true) {
            return Ok(snapshot.list.clone());
        }
        let _reading = lock(&self.reading);
        // Another thread can have read the system while this one waited.
        if let Some(snapshot) = self.last().filter(still_true) {
            return Ok(snapshot.list.clone());
        }
        Ok(self.read(registered)?.list.clone())
    }

    /// The last list. Reads the system only when there is no list yet.
    pub fn current(&self) -> Result<Arc<FontList>> {
        Ok(self.snapshot()?.list.clone())
    }

    /// The face with this PostScript name and a file on the disk. A name
    /// that is not in the list reads the system once more, because the font
    /// can be newer than the list.
    pub fn find(&self, postscript_name: &str) -> Option<SystemFont> {
        if let Some(font) = self.snapshot().ok()?.find(postscript_name) {
            return Some(font);
        }
        let _reading = lock(&self.reading);
        if let Some(font) = self.last()?.find(postscript_name) {
            return Some(font);
        }
        let registered = self.source.registered();
        if lock(&self.known).missing.get(postscript_name) == Some(&registered) {
            return None;
        }
        let found = self.read(registered.clone()).ok()?.find(postscript_name);
        if found.is_none() {
            let mut known = lock(&self.known);
            known
                .missing
                .insert(postscript_name.to_string(), registered);
        }
        found
    }

    fn snapshot(&self) -> Result<Arc<Snapshot>> {
        if let Some(snapshot) = self.last() {
            return Ok(snapshot);
        }
        let _reading = lock(&self.reading);
        match self.last() {
            Some(snapshot) => Ok(snapshot),
            None => self.read(self.source.registered()),
        }
    }

    fn last(&self) -> Option<Arc<Snapshot>> {
        lock(&self.known).last.clone()
    }

    /// Call with `reading` locked.
    fn read(&self, registered: Vec<RegisteredFont>) -> Result<Arc<Snapshot>> {
        let snapshot = Arc::new(snapshot_of(&self.source.listed()?, registered));
        lock(&self.known).last = Some(snapshot.clone());
        Ok(snapshot)
    }
}

/// A panic in another thread does not make the list wrong: each value is
/// replaced as a whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The faces that a PDF can hold, and the number of installed families with
/// no such face.
fn snapshot_of(listed: &[ListedFace], registered: Vec<RegisteredFont>) -> Snapshot {
    let mut aliases = HashMap::new();
    let mut faces: Vec<(u16, SystemFont)> = Vec::new();
    for listed in listed {
        if let Some((facts, font)) = offered_face(listed) {
            if facts.variable && listed.system_name != font.postscript_name {
                aliases.insert(listed.system_name.clone(), font.postscript_name.clone());
            }
            faces.push((facts.width, font));
        }
    }
    // In a family the normal width comes first, so a picker that takes the
    // first regular face of Arial does not take Arial Narrow.
    faces.sort_by(|(a_width, a), (b_width, b)| {
        (&a.family, a_width.abs_diff(5), &a.postscript_name).cmp(&(
            &b.family,
            b_width.abs_diff(5),
            &b.postscript_name,
        ))
    });
    // A variable font is listed once for each of its named styles.
    faces.dedup_by(|(_, a), (_, b)| a.family == b.family && a.postscript_name == b.postscript_name);
    let hidden_families = hidden_families(&faces, listed, &registered);
    let mut fonts = standard_14_fonts();
    fonts.extend(faces.into_iter().map(|(_, font)| font));
    let list = Arc::new(FontList {
        fonts,
        hidden_families,
    });
    Snapshot {
        registered,
        list,
        aliases,
    }
}

fn offered_face(listed: &ListedFace) -> Option<(FaceFacts, SystemFont)> {
    let facts = read_facts(&listed.path, listed.index, &listed.family)
        .inspect_err(|error| {
            tracing::debug!(
                target: "fonts",
                file = %listed.path.display(),
                face = listed.index,
                "not offered: {error:#}"
            );
        })
        .ok()?;
    let style = match (facts.italic, facts.weight >= 600) {
        (true, true) => "BoldItalic",
        (true, false) => "Italic",
        (false, true) => "Bold",
        (false, false) => "Regular",
    };
    let font = SystemFont {
        family: listed.family.clone(),
        postscript_name: facts.postscript_name.clone(),
        style: style.to_string(),
        weight: facts.weight,
        italic: facts.italic,
        monospace: facts.monospace,
        file_path: listed.path.display().to_string(),
        face_index: listed.index,
        names_itself: facts.names_itself,
        is_standard_14: false,
    };
    Some((facts, font))
}

/// DirectWrite does not list old bitmap fonts (`.fon`) and files that it
/// cannot read. The registry names them, so they are counted from there.
fn hidden_families(
    offered: &[(u16, SystemFont)],
    listed: &[ListedFace],
    registered: &[RegisteredFont],
) -> u32 {
    let offered: HashSet<&str> = offered.iter().map(|(_, f)| f.family.as_str()).collect();
    let mut hidden: HashSet<&str> = listed
        .iter()
        .map(|face| face.family.as_str())
        .filter(|family| !offered.contains(family))
        .collect();
    let key = |path: &Path| path.to_string_lossy().to_lowercase();
    let listed_files: HashSet<String> = listed.iter().map(|face| key(&face.path)).collect();
    hidden.extend(
        registered
            .iter()
            .filter(|font| !listed_files.contains(&key(&font.path)) && font.path.exists())
            .map(|font| registered_family(&font.name))
            .filter(|name| !offered.iter().any(|family| is_style_of(name, family))),
    );
    hidden.len() as u32
}

/// `Courier 10,12,15 (VGA res)` and `Modern (All res)` name the families
/// Courier and Modern.
fn registered_family(name: &str) -> &str {
    let name = name.split(" (").next().unwrap_or(name);
    name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ',' || c == ' ')
}

/// `Arial Bold` is a style of the family Arial.
fn is_style_of(name: &str, family: &str) -> bool {
    name.strip_prefix(family)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}
