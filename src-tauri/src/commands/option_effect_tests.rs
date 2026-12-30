//! Plan 177 A6, controller call 28 (Q-7): no option is shown that the run
//! ignores.
//!
//! The fields come from `src/bindings.ts`, which the build makes from the
//! types of the commands and of the Pipeline steps. Each field has an entry
//! here: why it is no option, or the test that proves its effect. A new field
//! with no entry is a red test.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What a field of a tool or a step is.
enum Field {
    /// Not an option of the user: a file, a folder or the name of the run.
    NoOption,
    /// The option does something, and this test fails when it does not. For an
    /// option that takes private content out, the test looks for that content in
    /// the unpacked result. That a key is gone does not prove it.
    Proof(&'static str),
    /// The command or the step stops with a message for any value.
    Refused,
}
use Field::{NoOption, Proof, Refused};

const FIELDS: &[(&str, Field)] = &[
    ("CompareArgs.left", NoOption),
    ("CompareArgs.right", NoOption),
    ("CompareArgs.job_id", NoOption),
    (
        "CompareArgs.dpi",
        Proof("compare_draws_the_pages_at_its_resolution"),
    ),
    (
        "CompareArgs.tolerance",
        Proof("a_pixel_inside_the_tolerance_is_no_change"),
    ),
    ("CompareTextArgs.left", NoOption),
    ("CompareTextArgs.right", NoOption),
    ("CompareTextArgs.job_id", NoOption),
    ("CompressArgs.input", NoOption),
    ("CompressArgs.output", NoOption),
    ("CompressArgs.job_id", NoOption),
    (
        "CompressOptions.preset",
        Proof("each_preset_makes_the_pictures_smaller_than_the_one_before"),
    ),
    (
        "CompressOptions.quality",
        Proof("custom_compress_follows_its_quality_and_resolution"),
    ),
    (
        "CompressOptions.dpi",
        Proof("custom_compress_follows_its_quality_and_resolution"),
    ),
    (
        "CompressOptions.grey",
        Proof("grey_makes_the_drawings_and_the_text_grey_too"),
    ),
    ("CropArgs.input", NoOption),
    ("CropArgs.output", NoOption),
    ("CropArgs.job_id", NoOption),
    (
        "CropOptions.bbox",
        Proof("a_crop_follows_its_box_and_its_pages"),
    ),
    (
        "CropOptions.pages",
        Proof("a_crop_follows_its_box_and_its_pages"),
    ),
    (
        "CropOptions.auto_detect",
        Proof("an_automatic_crop_follows_its_sample_page_and_its_threshold"),
    ),
    (
        "CropOptions.auto_detect_threshold",
        Proof("an_automatic_crop_follows_its_sample_page_and_its_threshold"),
    ),
    (
        "CropOptions.page_index",
        Proof("an_automatic_crop_follows_its_sample_page_and_its_threshold"),
    ),
    ("DeletePagesArgs.input", NoOption),
    ("DeletePagesArgs.output", NoOption),
    ("DeletePagesArgs.job_id", NoOption),
    (
        "DeletePagesArgs.pages",
        Proof("a_removed_page_leaves_nothing_in_the_file"),
    ),
    ("EstimateArgs.input", NoOption),
    ("ExportArgs.input", NoOption),
    ("ExportArgs.out_dir", NoOption),
    ("ExportArgs.job_id", NoOption),
    (
        "ExportOptions.format",
        Proof("export_writes_only_the_chosen_pages"),
    ),
    (
        "ExportOptions.pages",
        Proof("export_writes_only_the_chosen_pages"),
    ),
    (
        "ExportOptions.dpi",
        Proof("an_exported_picture_follows_its_resolution_colours_and_quality"),
    ),
    (
        "ExportOptions.grey",
        Proof("an_exported_picture_follows_its_resolution_colours_and_quality"),
    ),
    (
        "ExportOptions.jpeg_quality",
        Proof("an_exported_picture_follows_its_resolution_colours_and_quality"),
    ),
    (
        "ExportOptions.pdfa_version",
        Proof("an_export_to_pdf_a_has_the_version_of_the_user"),
    ),
    ("ExtractArgs.input", NoOption),
    ("ExtractArgs.output", NoOption),
    ("ExtractArgs.job_id", NoOption),
    (
        "ExtractArgs.pages",
        Proof("a_removed_page_leaves_nothing_in_the_file"),
    ),
    ("ImportArgs.inputs", NoOption),
    ("ImportArgs.output", NoOption),
    ("ImportArgs.job_id", NoOption),
    (
        "ImportPage.size",
        Proof("import_uses_the_page_size_and_the_margins"),
    ),
    (
        "ImportPage.width_mm",
        Proof("each_page_size_and_orientation_is_the_one_that_the_user_chose"),
    ),
    (
        "ImportPage.height_mm",
        Proof("each_page_size_and_orientation_is_the_one_that_the_user_chose"),
    ),
    (
        "ImportPage.orientation",
        Proof("each_page_size_and_orientation_is_the_one_that_the_user_chose"),
    ),
    (
        "ImportPage.margin_mm",
        Proof("import_uses_the_page_size_and_the_margins"),
    ),
    ("InsertBlankPageArgs.input", NoOption),
    ("InsertBlankPageArgs.output", NoOption),
    ("InsertBlankPageArgs.job_id", NoOption),
    (
        "InsertBlankPageArgs.after_page_index",
        Proof("insert_blank_after_zero_still_inserts_after_the_first_page"),
    ),
    (
        "InsertBlankPageArgs.width",
        Proof("a_blank_page_has_the_size_that_the_user_gave"),
    ),
    (
        "InsertBlankPageArgs.height",
        Proof("a_blank_page_has_the_size_that_the_user_gave"),
    ),
    ("MergeArgs.inputs", NoOption),
    ("MergeArgs.output", NoOption),
    ("MergeArgs.job_id", NoOption),
    ("OcrArgs.input", NoOption),
    ("OcrArgs.output", NoOption),
    ("OcrArgs.job_id", NoOption),
    (
        "OcrOptions.engine",
        Proof("ocr_reads_with_the_engine_the_resolution_and_the_layout_of_the_user"),
    ),
    (
        "OcrOptions.language",
        Proof("ocr_run_names_the_missing_language_before_the_first_page"),
    ),
    (
        "OcrOptions.dpi",
        Proof("ocr_reads_with_the_engine_the_resolution_and_the_layout_of_the_user"),
    ),
    (
        "OcrOptions.psm",
        Proof("ocr_reads_with_the_engine_the_resolution_and_the_layout_of_the_user"),
    ),
    (
        "OcrOptions.output",
        Proof("ocr_writes_the_files_that_its_output_names"),
    ),
    (
        "OcrOptions.pages",
        Proof("this_page_puts_words_on_page_two_of_three_only"),
    ),
    ("OptimizeArgs.input", NoOption),
    ("OptimizeArgs.output", NoOption),
    ("OptimizeArgs.job_id", NoOption),
    (
        "OptimizeOptions.linearize",
        Proof("each_part_of_optimize_changes_the_file"),
    ),
    (
        "OptimizeOptions.remove_unused",
        Proof("each_part_of_optimize_changes_the_file"),
    ),
    (
        "OptimizeOptions.subset_fonts",
        Proof("optimize_subsets_the_fonts"),
    ),
    (
        "OptimizeOptions.object_streams",
        Proof("each_part_of_optimize_changes_the_file"),
    ),
    (
        "OptimizeOptions.remove_metadata",
        Proof("a_kept_metadata_field_stays_and_a_removed_one_is_nowhere"),
    ),
    (
        "OptimizeOptions.ocr_language",
        Proof("optimize_ocr_adds_text_that_can_be_found"),
    ),
    (
        "OptimizeOptions.flatten_annotations",
        Proof("optimize_flatten_leaves_no_loose_item"),
    ),
    (
        "OptimizeOptions.flatten_include_forms",
        Proof("with_the_option_for_fields_off_they_can_still_be_filled"),
    ),
    (
        "OptimizeOptions.remove_form_data",
        Proof("no_value_of_a_form_stays_and_the_rest_does"),
    ),
    (
        "OptimizeOptions.convert_pdfa",
        Proof("optimize_writes_the_version_of_pdf_a_that_the_user_chose"),
    ),
    ("PipelineRunArgs.pipeline", NoOption),
    ("PipelineRunArgs.inputs", NoOption),
    ("PipelineRunArgs.job_id", NoOption),
    ("PipelineRunFolderArgs.pipeline", NoOption),
    ("PipelineRunFolderArgs.folder", NoOption),
    ("PipelineRunFolderArgs.job_id", NoOption),
    ("RecoveryArgs.dictionary.input", NoOption),
    ("RecoveryArgs.dictionary.job_id", NoOption),
    (
        "RecoveryArgs.dictionary.wordlist_path",
        Proof("pdfcrack_dictionary_finds_user_password"),
    ),
    ("RecoveryArgs.mask.input", NoOption),
    ("RecoveryArgs.mask.job_id", NoOption),
    ("RecoveryArgs.mask.mask", Refused),
    ("RecoveryArgs.brute.input", NoOption),
    ("RecoveryArgs.brute.job_id", NoOption),
    (
        "RecoveryArgs.brute.charset",
        Proof("pdfcrack_tries_the_characters_and_the_lengths_of_the_user"),
    ),
    (
        "RecoveryArgs.brute.min_len",
        Proof("pdfcrack_tries_the_characters_and_the_lengths_of_the_user"),
    ),
    (
        "RecoveryArgs.brute.max_len",
        Proof("pdfcrack_tries_the_characters_and_the_lengths_of_the_user"),
    ),
    ("ReorderArgs.input", NoOption),
    ("ReorderArgs.output", NoOption),
    ("ReorderArgs.job_id", NoOption),
    (
        "ReorderArgs.new_order",
        Proof("the_page_tools_follow_their_page_lists"),
    ),
    ("RotateArgs.input", NoOption),
    ("RotateArgs.output", NoOption),
    ("RotateArgs.job_id", NoOption),
    (
        "RotateArgs.rotations",
        Proof("the_page_tools_follow_their_page_lists"),
    ),
    ("SplitArgs.input", NoOption),
    ("SplitArgs.out_dir", NoOption),
    ("SplitArgs.job_id", NoOption),
    (
        "SplitArgs.ranges",
        Proof("a_removed_page_leaves_nothing_in_the_file"),
    ),
    ("StampPagesArgs.input", NoOption),
    ("StampPagesArgs.output", NoOption),
    ("StampPagesArgs.picture", NoOption),
    (
        "StampPagesArgs.place",
        Proof("a_stamp_goes_to_each_of_the_nine_places"),
    ),
    (
        "StampPagesArgs.pages",
        Proof("a_page_that_the_user_left_out_stays_as_it_was"),
    ),
    (
        "StampPagesArgs.opacity",
        Proof("the_opacity_and_the_alpha_are_in_the_file"),
    ),
    ("UnlockArgs.input", NoOption),
    ("UnlockArgs.output", NoOption),
    ("UnlockArgs.job_id", NoOption),
    (
        "UnlockArgs.password",
        Proof("an_unlock_with_the_password_opens_the_file_and_a_wrong_one_does_not"),
    ),
    (
        "step.unlock.password",
        Proof("an_unlock_with_the_password_opens_the_file_and_a_wrong_one_does_not"),
    ),
    (
        "step.convert.out_dir",
        Proof("outputs_of_external_programs_have_the_names_of_their_inputs"),
    ),
    ("step.convert_import.extra_inputs", NoOption),
    (
        "step.split.ranges",
        Proof("a_removed_page_leaves_nothing_in_the_file"),
    ),
    (
        "step.extract.pages",
        Proof("a_removed_page_leaves_nothing_in_the_file"),
    ),
    (
        "step.organize_rotate.rotations",
        Proof("the_page_steps_follow_their_page_lists"),
    ),
    (
        "step.organize_delete.pages",
        Proof("a_removed_page_leaves_nothing_in_the_file"),
    ),
    (
        "step.organize_reorder.new_order",
        Proof("the_page_steps_follow_their_page_lists"),
    ),
    (
        "step.organize_insert_blank.after_page_index",
        Proof("the_page_steps_follow_their_page_lists"),
    ),
    (
        "step.organize_insert_blank.width",
        Proof("the_page_steps_follow_their_page_lists"),
    ),
    (
        "step.organize_insert_blank.height",
        Proof("the_page_steps_follow_their_page_lists"),
    ),
    ("step.ocr.engine", Proof("an_ocr_step_hands_on_each_option")),
    (
        "step.ocr.language",
        Proof("an_ocr_step_hands_on_each_option"),
    ),
    ("step.ocr.dpi", Proof("an_ocr_step_hands_on_each_option")),
    (
        "step.ocr.output",
        Proof("an_ocr_step_gives_the_files_that_its_output_names"),
    ),
    (
        "StampOptions.stamp",
        Proof("stamp_step_draws_the_stamp_with_the_id_of_the_preset"),
    ),
    (
        "StampOptions.spot",
        Proof("stamp_step_draws_what_the_panel_draws"),
    ),
    (
        "StampOptions.width",
        Proof("stamp_step_draws_what_the_panel_draws"),
    ),
    (
        "StampOptions.opacity",
        Proof("stamp_step_draws_what_the_panel_draws"),
    ),
    (
        "StampOptions.pages",
        Proof("stamp_step_draws_on_the_first_the_last_or_all_pages"),
    ),
    // The step stops with `pipeline_watermark`.
    ("step.watermark.text", Refused),
    ("step.watermark.opacity", Refused),
    (
        "step.save.dir",
        Proof("pipeline_outputs_have_the_names_of_their_inputs"),
    ),
    (
        "step.save.name_template",
        Proof("a_template_keeps_its_meaning"),
    ),
    ("step.open_file.paths", NoOption),
];

/// The commands that change the open document or draw it. Their arguments are
/// the edits and the pages on the screen, not the options of a tool.
const OF_THE_DOCUMENT: &[&str] = &[
    "ApplyAnnotsArgs",
    "EditOcrWordsArgs",
    "FlatCopyArgs",
    "PagePicturesArgs",
    "RedactReplaceArgs",
    "ReplaceRunArgs",
    "SetFormArgs",
    "SignCopyArgs",
];

fn source(path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

/// The generated types with no comments: the name and the text after `=`.
fn types() -> BTreeMap<String, String> {
    let bindings = source("../src/bindings.ts");
    let mut plain = String::new();
    for (index, part) in bindings.split("/*").enumerate() {
        plain.push_str(if index == 0 {
            part
        } else {
            part.split_once("*/").expect("a comment ends").1
        });
    }
    let types = plain.split("export type ").skip(1);
    types
        .filter_map(|text| text.split_once(" = "))
        .map(|(name, body)| (name.to_string(), parts(body, ';')[0].trim().to_string()))
        .collect()
}

/// `text` cut at each `mark` that is in no bracket.
fn parts(text: &str, mark: char) -> Vec<String> {
    let (mut depth, mut found) = (0, vec![String::new()]);
    for letter in text.chars() {
        match letter {
            '{' | '(' | '[' | '<' => depth += 1,
            '}' | ')' | ']' | '>' => depth -= 1,
            _ => {}
        }
        if letter == mark && depth == 0 {
            found.push(String::new());
        } else {
            found.last_mut().unwrap().push(letter);
        }
    }
    found
}

/// The name and the type of each field of `{ a: number, b?: string }`.
fn fields_of(object: &str) -> Vec<(String, String)> {
    let inside = object.trim().trim_start_matches('{').trim_end_matches('}');
    let mark = if inside.contains(';') { ';' } else { ',' };
    parts(inside, mark)
        .iter()
        .filter_map(|field| field.split_once(':'))
        .map(|(name, kind)| {
            let name = name.trim().trim_end_matches('?');
            (name.to_string(), kind.trim().to_string())
        })
        .collect()
}

/// Puts each field of `object` into `found`. A field with a type that has
/// fields of its own stands for those fields.
fn add_fields(
    types: &BTreeMap<String, String>,
    owner: &str,
    object: &str,
    found: &mut BTreeSet<String>,
) {
    for (name, kind) in fields_of(object) {
        let inner = kind.split(" | ").next().unwrap();
        match types.get(inner) {
            Some(body) if inner.ends_with("Options") || inner.starts_with("Import") => {
                add_fields(types, inner, body, found)
            }
            _ => {
                found.insert(format!("{owner}.{name}"));
            }
        }
    }
}

/// Each variant of a union in which `tag` names the variant.
fn variants(body: &str, tag: &str) -> Vec<(String, String)> {
    let variants = parts(body, '|');
    let named = variants.iter().map(|object| {
        let mut fields = fields_of(object);
        let at = fields.iter().position(|(name, _)| name == tag).unwrap();
        let name = fields.remove(at).1.trim_matches('"').to_string();
        let rest = fields
            .iter()
            .map(|(name, kind)| format!("{name}: {kind}; "));
        (name, format!("{{ {} }}", rest.collect::<String>()))
    });
    named.collect()
}

/// Each field that a tool or a step takes, as `Type.field`.
fn option_fields() -> BTreeSet<String> {
    let types = types();
    let mut found = BTreeSet::new();
    for (name, body) in &types {
        let of_the_document = OF_THE_DOCUMENT.iter().any(|of| name.starts_with(of));
        if !name.ends_with("Args") || of_the_document {
            continue;
        }
        if name == "RecoveryArgs" {
            for (mode, object) in variants(body, "mode") {
                add_fields(&types, &format!("{name}.{mode}"), &object, &mut found);
            }
            continue;
        }
        assert!(
            body.starts_with('{'),
            "{name} has a form that this test cannot read"
        );
        add_fields(&types, name, body, &mut found);
    }
    for (step, object) in variants(&types["NodeKind"], "type") {
        add_fields(&types, &format!("step.{step}"), &object, &mut found);
    }
    found
}

/// The names of the test functions of the crate.
fn test_names() -> BTreeSet<String> {
    fn walk(folder: &Path, names: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, names);
            } else if path.extension().is_some_and(|end| end == "rs") {
                names.extend(tests_in(&std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut names = BTreeSet::new();
    walk(&root.join("src"), &mut names);
    walk(&root.join("tests"), &mut names);
    names
}

/// The functions of `code` that come after a test attribute.
fn tests_in(code: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut is_test = false;
    for line in code.lines().map(str::trim) {
        let marks = ["#[test]", "#[tokio::test", "real_test! {", "mutool_test! {"];
        is_test |= marks.iter().any(|mark| line.starts_with(mark));
        let function = line.trim_start_matches("async ").strip_prefix("fn ");
        if let Some(function) = function {
            if is_test {
                names.push(function.split('(').next().unwrap().to_string());
            }
            is_test = false;
        }
    }
    names
}

/// Oracle: controller call 28, "no_option_is_shown_that_the_run_ignores".
#[test]
fn no_option_is_shown_that_the_run_ignores() {
    let known: BTreeMap<&str, &Field> = FIELDS.iter().map(|(name, field)| (*name, field)).collect();
    let shown = option_fields();
    let tests = test_names();

    let no_entry: Vec<_> = shown
        .iter()
        .filter(|name| !known.contains_key(name.as_str()))
        .collect();
    let gone: Vec<_> = known
        .keys()
        .filter(|name| !shown.contains(**name))
        .collect();
    let no_proof: Vec<_> = FIELDS
        .iter()
        .filter(|(_, field)| matches!(field, Proof(test) if !tests.contains(*test)))
        .map(|(name, _)| name)
        .collect();

    assert!(
        no_entry.is_empty(),
        "no test proves the effect of: {no_entry:#?}"
    );
    assert!(gone.is_empty(), "the types have no such field: {gone:#?}");
    assert!(
        no_proof.is_empty(),
        "the named test is not there: {no_proof:#?}"
    );
}

/// A step that takes a field as `_` or leaves it out with `..` ignores a
/// choice of the user. Watermark of the old presets has no choice: it never
/// runs (`a_run_with_a_watermark_step_stops_before_the_first_file`).
#[test]
fn a_step_reads_each_of_its_fields() {
    let executor = source("src/pipeline/executor.rs");
    let dispatch = executor
        .split("match kind {")
        .nth(2)
        .expect("the dispatch of the steps");
    let dispatch = dispatch.split("running.await").next().unwrap();
    assert!(
        dispatch.contains("NodeKind::Crop"),
        "this is not the dispatch"
    );

    let skipped = dispatch
        .lines()
        .filter(|line| line.contains(": _") || line.contains(".. }"))
        .filter(|line| !line.contains("NodeKind::Watermark"));
    let skipped: Vec<_> = skipped.map(str::trim).collect();
    assert!(skipped.is_empty(), "{skipped:#?}");
}
