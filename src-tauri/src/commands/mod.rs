pub mod autosave;
pub mod certificates;
pub mod compare;
pub mod compress;
pub mod convert_export;
pub mod convert_import;
pub mod crop;
pub mod detect_form_fields;
pub mod edit_annotations;
pub mod edit_forms;
pub mod edit_text;
pub mod extract;
pub mod flatten;
pub mod fonts;
pub mod hello;
pub mod libreoffice;
pub mod merge;
pub mod meta;
pub mod ocr;
pub mod ocr_edit;
pub mod optimize;
pub mod organize;
pub mod pipeline_presets;
pub mod pipeline_run;
pub mod project_io;
pub mod projects;
pub mod recovery;
pub mod render;
pub mod session;
pub mod signatures;
pub mod split;
pub mod stamp_pages;
pub mod startup;
pub mod tessdata;
pub mod timed_save;
pub mod unlock;
pub mod update;
pub mod workspace;

#[cfg(test)]
mod compare_text_tests;
#[cfg(test)]
mod compress_tests;
#[cfg(test)]
mod damaged_file_tests;
#[cfg(test)]
mod drawn_looks_tests;
#[cfg(test)]
mod epub_import_tests;
#[cfg(test)]
mod export_tests;
#[cfg(test)]
mod form_data_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod inherited_page_tests;
#[cfg(test)]
mod job_cancel_tests;
#[cfg(test)]
mod job_progress_tests;
#[cfg(test)]
mod locked_file_tests;
#[cfg(test)]
mod missing_page_tests;
#[cfg(test)]
mod ocr_language_tests;
#[cfg(test)]
mod optimize_flatten_tests;
#[cfg(test)]
mod optimize_parts_tests;
#[cfg(test)]
mod option_effect_tests;
#[cfg(test)]
mod option_proof_tests;
#[cfg(test)]
mod pipeline_cause_tests;
#[cfg(test)]
mod pipeline_names_tests;
#[cfg(test)]
mod pipeline_pages_tests;
#[cfg(test)]
mod pipeline_stamp_tests;
#[cfg(test)]
mod pipeline_stop_tests;
#[cfg(test)]
mod read_cause_tests;
#[cfg(test)]
mod removed_page_content_tests;
#[cfg(test)]
mod removed_page_tests;
#[cfg(test)]
mod save_cause_tests;
#[cfg(test)]
mod stage_location_tests;
#[cfg(test)]
mod tiff_import_tests;
#[cfg(test)]
mod user_path_writes_tests;
#[cfg(test)]
mod whole_result_tests;
