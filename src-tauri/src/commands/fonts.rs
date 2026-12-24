//! The fonts for the text tools. Both commands read files, so they run on a
//! blocking thread. The list is in one cache for the whole app
//! (`services::fonts::system_fonts`).

use crate::error::{run_blocking, AppResult};
use crate::services::annotations::missing_characters;
use crate::services::fonts::{system_fonts, FontList};

#[tauri::command]
#[specta::specta]
pub async fn list_fonts_cmd() -> AppResult<FontList> {
    run_blocking(|| Ok(system_fonts().list()?.as_ref().clone())).await
}

/// The characters of `text` that a save cannot write in this font.
#[tauri::command]
#[specta::specta]
pub async fn missing_characters_cmd(
    postscript_name: String,
    text: String,
) -> AppResult<Vec<String>> {
    run_blocking(move || {
        let missing = missing_characters(system_fonts(), &postscript_name, &text)?;
        Ok(missing.into_iter().map(String::from).collect())
    })
    .await
}
