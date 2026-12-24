//! The fonts here are built in memory (`test_fonts`). A test that needs a
//! real font of Windows says so when it is not on the PC.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use lopdf::{dictionary, Document, Object};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use ttf_parser::{Face, OutlineBuilder};

use super::test_fonts::{collection, Outlines, TestFont, NO_SUBSETTING, RESTRICTED};
use super::*;
use crate::error::AppError;
use crate::services::annotations::{missing_characters, save_annotations_with, Annotation};
use crate::services::font_embed::FontSubsetter;
use crate::services::pdf_guard::load_guarded;
use crate::services::text_style::TextStyle;

const LETTERS: &[(char, i16)] = &[('A', 300), ('B', 400), ('C', 500)];
const WIDE_LETTERS: &[(char, i16)] = &[('A', 800), ('B', 810), ('C', 820)];

/// A PC with its fonts in a folder. It is a fake: a test adds and removes
/// fonts, and `reads` counts how often the app read the whole system.
struct FakePc {
    dir: TempDir,
    fonts: Arc<Mutex<Installed>>,
}

#[derive(Default)]
struct Installed {
    listed: Vec<ListedFace>,
    registered: Vec<RegisteredFont>,
    reads: u32,
    broken: bool,
}

struct FakeSource(Arc<Mutex<Installed>>);

impl FontSource for FakeSource {
    fn registered(&self) -> Vec<RegisteredFont> {
        self.0.lock().unwrap().registered.clone()
    }

    fn listed(&self) -> anyhow::Result<Vec<ListedFace>> {
        let mut fonts = self.0.lock().unwrap();
        fonts.reads += 1;
        anyhow::ensure!(!fonts.broken, "the font service does not answer");
        Ok(fonts.listed.clone())
    }
}

impl FakePc {
    fn new() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
            fonts: Arc::default(),
        }
    }

    fn cache(&self) -> FontCache {
        FontCache::new(FakeSource(self.fonts.clone()))
    }

    fn reads(&self) -> u32 {
        self.fonts.lock().unwrap().reads
    }

    /// A file in the font folder that the registry names.
    fn register(&self, file: &str, bytes: &[u8], name: &str) -> PathBuf {
        let path = self.dir.path().join(file);
        std::fs::write(&path, bytes).unwrap();
        self.fonts.lock().unwrap().registered.push(RegisteredFont {
            name: name.to_string(),
            path: path.clone(),
        });
        path
    }

    fn list_face(&self, family: &str, system_name: &str, path: &Path, index: u32) {
        self.fonts.lock().unwrap().listed.push(ListedFace {
            family: family.to_string(),
            system_name: system_name.to_string(),
            path: path.to_path_buf(),
            index,
        });
    }

    /// A family with one face.
    fn install(&self, family: &str, font: TestFont) -> PathBuf {
        let file = format!("{}.ttf", font.postscript_name);
        let path = self.register(&file, &font.build(), &format!("{family} (TrueType)"));
        self.list_face(family, font.postscript_name, &path, 0);
        path
    }
}

fn families(list: &FontList) -> Vec<&str> {
    list.fonts
        .iter()
        .filter(|font| !font.is_standard_14)
        .map(|font| font.family.as_str())
        .collect()
}

fn text_item(postscript_name: &str, contents: &str) -> Annotation {
    Annotation::FreeText {
        page: 0,
        rect: [10.0, 10.0, 200.0, 60.0],
        contents: contents.to_string(),
        style: TextStyle {
            font_family: "Any".to_string(),
            font_postscript_name: postscript_name.to_string(),
            ..TextStyle::default()
        },
        background_fill: None,
        border_color: [0.0; 3],
        border_width: 0.0,
        auto_resize: false,
    }
}

/// Saves the items into a PDF with one empty page and gives the saved file.
fn save(fonts: &FontCache, dir: &Path, items: &[Annotation]) -> anyhow::Result<Document> {
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), 300.into(), 300.into()],
    });
    doc.set_object(
        pages,
        dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let input = dir.join("input.pdf");
    let output = dir.join("output.pdf");
    doc.save(&input)?;
    save_annotations_with(fonts, &input, &output, items, &[])?;
    Ok(load_guarded(&output)?)
}

/// The `/BaseFont` names without the subset tag, and the embedded files.
fn embedded_fonts(doc: &Document) -> Vec<(String, Vec<u8>)> {
    doc.objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .filter(|dict| dict.has(b"FontFile2"))
        .map(|dict| {
            let name = dict.get(b"FontName").unwrap().as_name().unwrap();
            let name = String::from_utf8(name.to_vec()).unwrap();
            let file = dict.get(b"FontFile2").and_then(Object::as_reference);
            let file = doc.get_object(file.unwrap()).unwrap().as_stream().unwrap();
            let (_, name) = name.split_once('+').expect("a subset tag");
            (name.to_string(), file.decompressed_content().unwrap())
        })
        .collect()
}

#[derive(Default, PartialEq, Debug)]
struct Outline(Vec<(char, f32, f32)>);

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(('M', x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(('L', x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.extend([('Q', x1, y1), ('q', x, y)]);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        panic!("a TrueType glyph has no cubic curve");
    }
    fn close(&mut self) {}
}

fn outline(file: &[u8], index: u32, character: char) -> Outline {
    let face = Face::parse(file, index).expect("a font that parses");
    let glyph = face.glyph_index(character).expect("a glyph");
    let mut outline = Outline::default();
    face.outline_glyph(glyph, &mut outline).expect("an outline");
    outline
}

// N1: which families the list has.

#[test]
fn n1_a_truetype_family_and_a_face_of_a_collection_are_offered() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let both = collection(&[
        TestFont::new("Twin-One", LETTERS).build(),
        TestFont::new("Twin-Two", WIDE_LETTERS).build(),
    ]);
    let path = pc.register("twin.ttc", &both, "Twin One & Twin Two (TrueType)");
    pc.list_face("Twin One", "Twin-One", &path, 0);
    pc.list_face("Twin Two", "Twin-Two", &path, 1);

    let list = pc.cache().list().unwrap();

    assert_eq!(families(&list), ["Plain", "Twin One", "Twin Two"]);
    let second = list.fonts.last().unwrap();
    assert_eq!(
        (second.postscript_name.as_str(), second.face_index),
        ("Twin-Two", 1)
    );
    assert_eq!(list.hidden_families, 0);
}

#[test]
fn n1_a_font_with_postscript_outlines_is_left_out_and_counted() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    pc.install(
        "Curves",
        TestFont {
            outlines: Outlines::Cff,
            ..TestFont::new("Curves-Regular", LETTERS)
        },
    );

    let list = pc.cache().list().unwrap();

    assert_eq!(families(&list), ["Plain"]);
    assert_eq!(list.hidden_families, 1);
}

#[test]
fn n1_a_licence_that_forbids_embedding_or_subsetting_leaves_the_font_out() {
    let pc = FakePc::new();
    for (family, name, embedding) in [
        ("Restricted", "Restricted-Regular", RESTRICTED),
        ("Whole Only", "WholeOnly-Regular", NO_SUBSETTING),
    ] {
        pc.install(
            family,
            TestFont {
                embedding,
                ..TestFont::new(name, LETTERS)
            },
        );
    }

    let list = pc.cache().list().unwrap();

    assert_eq!(families(&list), [""; 0]);
    assert_eq!(list.hidden_families, 2);
}

#[test]
fn n1_old_bitmap_fonts_are_counted_by_family() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    pc.register("coure.fon", b"MZ", "Courier 10,12,15 (VGA res)");
    pc.register("couref.fon", b"MZ", "Courier 10,12,15 (8514/a res)");
    pc.register("modern.fon", b"MZ", "Modern (All res)");

    assert_eq!(pc.cache().list().unwrap().hidden_families, 2);
}

#[test]
fn n1_a_family_with_one_good_face_is_offered_and_not_counted() {
    let pc = FakePc::new();
    pc.install("Mixed", TestFont::new("Mixed-Regular", LETTERS));
    pc.install(
        "Mixed",
        TestFont {
            embedding: RESTRICTED,
            ..TestFont::new("Mixed-Bold", LETTERS)
        },
    );

    let list = pc.cache().list().unwrap();

    assert_eq!(families(&list), ["Mixed"]);
    assert_eq!(list.hidden_families, 0);
}

#[test]
fn a_damaged_file_is_counted_and_the_other_fonts_load() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let whole = TestFont::new("Cut-Regular", LETTERS).build();
    let cut = pc.register("cut.ttf", &whole[..whole.len() - 40], "Cut (TrueType)");
    pc.list_face("Cut", "Cut-Regular", &cut, 0);
    // Windows does not list a file that it cannot read at all.
    pc.register("noise.ttf", b"no font", "Noise (TrueType)");

    let list = pc.cache().list().unwrap();

    assert_eq!(families(&list), ["Plain"]);
    assert_eq!(list.hidden_families, 2);
}

#[test]
fn the_normal_width_of_a_family_comes_before_a_narrow_face() {
    let pc = FakePc::new();
    pc.install(
        "Tall",
        TestFont {
            width: 3,
            ..TestFont::new("Tall-Condensed", LETTERS)
        },
    );
    pc.install("Tall", TestFont::new("Tall-Regular", LETTERS));

    let list = pc.cache().list().unwrap();

    let names: Vec<_> = list.fonts[14..]
        .iter()
        .map(|f| f.postscript_name.as_str())
        .collect();
    assert_eq!(names, ["Tall-Regular", "Tall-Condensed"]);
}

#[test]
fn a_font_without_the_letters_of_its_name_says_so() {
    let pc = FakePc::new();
    pc.install("ABBA", TestFont::new("Letters", LETTERS));
    pc.install("Signs", TestFont::new("Signs", LETTERS));

    let list = pc.cache().list().unwrap();

    assert!(list.fonts[14].names_itself, "ABBA");
    assert!(!list.fonts[15].names_itself, "Signs");
}

// N2: the PDF gets the glyphs of the chosen face.

/// Both hashes come from the code of version 1.1 (commit 2ef9e5d), which ran
/// on the same font in a program of its own.
#[test]
fn n2_face_0_gives_the_bytes_of_version_1_1() {
    let font = TestFont::new("Probe-One", LETTERS).build();
    assert_eq!(
        sha256(&font),
        "c3a83b34f3db22ae32adbd9640735ab4a866ee2ae62fe998909042708d537790",
        "the test font itself changed"
    );
    let mut subsetter = FontSubsetter::new_from_bytes(font, 0).unwrap();
    subsetter.add_text("AC");

    assert_eq!(
        sha256(&subsetter.build_subset().unwrap()),
        "584df9d2d6b57bb38cd7480adb7b6dde55a37d440e2ce4c368862720b4acabcf"
    );
    assert_eq!(subsetter.encode_text_as_cids("AC"), [0, 1, 0, 3]);
    assert_eq!(subsetter.text_width_em("AC"), 1.0);
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn n2_the_second_face_writes_its_own_glyphs_and_name_into_the_pdf() {
    let pc = FakePc::new();
    let first = TestFont::new("Twin-One", LETTERS).build();
    let second = TestFont::new("Twin-Two", WIDE_LETTERS).build();
    let path = pc.register(
        "twin.ttc",
        &collection(&[first.clone(), second.clone()]),
        "Twin",
    );
    pc.list_face("Twin One", "Twin-One", &path, 0);
    pc.list_face("Twin Two", "Twin-Two", &path, 1);

    let saved = save(&pc.cache(), pc.dir.path(), &[text_item("Twin-Two", "AB")]).unwrap();

    let fonts = embedded_fonts(&saved);
    assert_eq!(fonts.len(), 1);
    let (name, file) = &fonts[0];
    assert_eq!(name, "Twin-Two");
    assert_eq!(outline(file, 0, 'A'), outline(&second, 0, 'A'));
    assert_ne!(outline(file, 0, 'A'), outline(&first, 0, 'A'));
    let face = Face::parse(file, 0).unwrap();
    assert_eq!(postscript_name(&face).as_deref(), Some("Twin-Two"));
}

/// The same with a real collection: MS Gothic holds MS PGothic as a second
/// face.
#[test]
fn n2_a_second_face_of_a_windows_collection_keeps_its_glyphs() {
    let path = Path::new(r"C:\Windows\Fonts\msgothic.ttc");
    if !path.exists() {
        eprintln!("SKIPPED: msgothic.ttc is not on this PC");
        return;
    }
    let pc = FakePc::new();
    let source = std::fs::read(path).unwrap();
    let name = postscript_name(&Face::parse(&source, 2).unwrap()).unwrap();
    pc.list_face("MS PGothic", &name, path, 2);

    let saved = save(&pc.cache(), pc.dir.path(), &[text_item(&name, "Wm")]).unwrap();

    let (saved_name, file) = &embedded_fonts(&saved)[0];
    assert_eq!(saved_name, &name);
    assert_eq!(outline(file, 0, 'W'), outline(&source, 2, 'W'));
    assert_ne!(outline(file, 0, 'W'), outline(&source, 0, 'W'));
}

// N3: how often the system is read.

#[test]
fn n3_a_second_list_and_three_text_items_read_the_system_once() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let fonts = pc.cache();

    fonts.list().unwrap();
    fonts.list().unwrap();
    let item = text_item("Plain-Regular", "AB");
    save(&fonts, pc.dir.path(), &[item.clone(), item.clone(), item]).unwrap();

    assert_eq!(pc.reads(), 1);
}

#[test]
fn n3_a_font_that_appears_after_the_first_load_is_found_at_the_save() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let fonts = pc.cache();
    fonts.list().unwrap();
    pc.install("Late", TestFont::new("Late-Regular", LETTERS));

    let saved = save(&fonts, pc.dir.path(), &[text_item("Late-Regular", "AB")]).unwrap();

    assert_eq!(embedded_fonts(&saved)[0].0, "Late-Regular");
}

#[test]
fn n3_a_picker_sees_a_newly_installed_font() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let fonts = pc.cache();
    fonts.list().unwrap();
    pc.install("Late", TestFont::new("Late-Regular", LETTERS));

    assert_eq!(families(&fonts.list().unwrap()), ["Late", "Plain"]);
}

#[test]
fn n3_the_next_timed_saves_do_not_search_again_for_a_missing_font() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let fonts = pc.cache();
    let item = [text_item("Gone-Regular", "AB")];

    for _ in 0..3 {
        save(&fonts, pc.dir.path(), &item).unwrap_err();
    }

    // The first list, and one more look for the missing font.
    assert_eq!(pc.reads(), 2);
}

#[test]
fn a_failed_read_is_not_kept() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let fonts = pc.cache();
    pc.fonts.lock().unwrap().broken = true;
    assert!(fonts.list().is_err());
    pc.fonts.lock().unwrap().broken = false;

    assert_eq!(families(&fonts.list().unwrap()), ["Plain"]);
}

/// A source whose second read waits for the test.
struct SlowSource {
    path: PathBuf,
    reads: AtomicU32,
    started: mpsc::Sender<()>,
    go_on: Mutex<mpsc::Receiver<()>>,
}

impl FontSource for SlowSource {
    fn registered(&self) -> Vec<RegisteredFont> {
        Vec::new()
    }

    fn listed(&self) -> anyhow::Result<Vec<ListedFace>> {
        if self.reads.fetch_add(1, Ordering::SeqCst) > 0 {
            self.started.send(())?;
            let go_on = self.go_on.lock().unwrap();
            go_on.recv_timeout(Duration::from_secs(20))?;
        }
        Ok(vec![ListedFace {
            family: "Plain".to_string(),
            system_name: "Plain-Regular".to_string(),
            path: self.path.clone(),
            index: 0,
        }])
    }
}

#[test]
fn a_save_that_reads_the_fonts_does_not_stop_the_picker() {
    let pc = FakePc::new();
    let path = pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));
    let (started, has_started) = mpsc::channel();
    let (release, go_on) = mpsc::channel();
    let fonts = FontCache::new(SlowSource {
        path,
        reads: AtomicU32::new(0),
        started,
        go_on: Mutex::new(go_on),
    });
    fonts.list().unwrap();

    std::thread::scope(|scope| {
        scope.spawn(|| fonts.find("Gone-Regular"));
        has_started.recv().unwrap();
        let (answer, picker) = mpsc::channel();
        let fonts = &fonts;
        scope.spawn(move || answer.send(fonts.list().unwrap()));
        let list = picker.recv_timeout(Duration::from_secs(10));
        release.send(()).unwrap();
        assert_eq!(
            families(&list.expect("the picker waits for the save")),
            ["Plain"]
        );
    });
}

// N4: characters that the font does not have.

#[test]
fn n4_slovak_text_in_arial_has_no_missing_character() {
    let path = Path::new(r"C:\Windows\Fonts\arial.ttf");
    if !path.exists() {
        eprintln!("SKIPPED: arial.ttf is not on this PC");
        return;
    }
    let pc = FakePc::new();
    pc.list_face("Arial", "ArialMT", path, 0);

    let missing = missing_characters(&pc.cache(), "ArialMT", "Žltý kôň\r\nžltý kôň").unwrap();

    assert_eq!(missing, Vec::<char>::new());
}

#[test]
fn n4_a_font_without_two_letters_names_each_one_once() {
    let glyphs: Vec<(char, i16)> = " knoptvyÁŽúýňž".chars().map(|c| (c, 300)).collect();
    let mut glyphs = glyphs;
    glyphs.push(('l', 200));
    glyphs.sort();
    let pc = FakePc::new();
    pc.install("Poor", TestFont::new("Poor-Regular", &glyphs));

    let missing = missing_characters(&pc.cache(), "Poor-Regular", "Žltý kôň, ľoľo").unwrap();

    assert_eq!(missing, ['ô', ',', 'ľ']);
}

#[test]
fn n4_a_standard_font_names_the_letters_that_no_installed_font_gives() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));

    let missing = missing_characters(&pc.cache(), "Helvetica", "Žilina, dĺžka, dĺž").unwrap();

    assert_eq!(missing, ['ĺ']);
}

// A font that is not there.

#[test]
fn save_with_a_missing_font_names_the_font() {
    let pc = FakePc::new();
    pc.install("Plain", TestFont::new("Plain-Regular", LETTERS));

    let error = save(
        &pc.cache(),
        pc.dir.path(),
        &[text_item("Gone-Regular", "AB")],
    )
    .unwrap_err();

    assert_eq!(
        serde_json::to_value(AppError::from(error)).unwrap(),
        serde_json::json!({ "key": "font_not_available", "data": { "font": "Gone-Regular" } })
    );
    assert!(!pc.dir.path().join("output.pdf").exists());
}

#[test]
fn a_font_removed_after_the_choice_is_named_at_the_save() {
    let pc = FakePc::new();
    let file = pc.install("Removed", TestFont::new("Removed-Regular", LETTERS));
    let fonts = pc.cache();
    fonts.list().unwrap();
    std::fs::remove_file(file).unwrap();

    let error = save(&fonts, pc.dir.path(), &[text_item("Removed-Regular", "AB")]).unwrap_err();
    assert_eq!(
        AppError::from(error).detail().as_deref(),
        Some("Removed-Regular")
    );
}

#[test]
fn a_font_file_that_holds_another_font_now_is_not_used_at_the_save() {
    let pc = FakePc::new();
    let file = pc.install("Replaced", TestFont::new("Replaced-Regular", LETTERS));
    let fonts = pc.cache();
    fonts.list().unwrap();
    std::fs::write(file, TestFont::new("Other-Regular", LETTERS).build()).unwrap();

    let error = save(
        &fonts,
        pc.dir.path(),
        &[text_item("Replaced-Regular", "AB")],
    )
    .unwrap_err();
    assert_eq!(
        AppError::from(error).detail().as_deref(),
        Some("Replaced-Regular")
    );
}

/// Version 1.1 stored the name that Windows gives to a style of a variable
/// font. The PDF then got the outlines of the file, and it still does.
#[test]
fn an_item_with_the_style_name_of_a_variable_font_still_saves() {
    let pc = FakePc::new();
    let font = TestFont {
        variable: true,
        ..TestFont::new("Flex", LETTERS)
    }
    .build();
    let path = pc.register("flex.ttf", &font, "Flex (TrueType)");
    pc.list_face("Flex", "Flex-Light", &path, 0);
    pc.list_face("Flex", "Flex-Bold", &path, 0);
    let fonts = pc.cache();
    assert_eq!(families(&fonts.list().unwrap()), ["Flex"]);

    let saved = save(&fonts, pc.dir.path(), &[text_item("Flex-Light", "AB")]).unwrap();

    assert_eq!(embedded_fonts(&saved)[0].0, "Flex");
}

// This PC.

#[cfg(windows)]
#[test]
fn the_list_of_this_pc_has_arial_with_its_four_faces() {
    if !Path::new(r"C:\Windows\Fonts\arialbi.ttf").exists() {
        eprintln!("SKIPPED: Arial is not on this PC");
        return;
    }

    let list = system_fonts().list().unwrap();

    for name in [
        "ArialMT",
        "Arial-BoldMT",
        "Arial-ItalicMT",
        "Arial-BoldItalicMT",
    ] {
        let face = list.fonts.iter().find(|font| font.postscript_name == name);
        assert_eq!(face.expect(name).family, "Arial");
    }
}

/// `cargo test --release first_load -- --ignored --nocapture`
#[test]
#[ignore = "a measurement of the first load on this PC"]
fn first_load_of_the_font_list() {
    let start = std::time::Instant::now();
    let list = system_fonts().list().unwrap();
    let time = start.elapsed();
    let mut names = families(&list);
    let faces = names.len();
    names.dedup();
    println!(
        "first load {} ms: {} families, {faces} faces, {} families not offered",
        time.as_millis(),
        names.len(),
        list.hidden_families
    );
}
