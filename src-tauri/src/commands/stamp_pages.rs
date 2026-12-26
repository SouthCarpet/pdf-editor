//! The watermark of the Stamp and watermark panel (plan 177 A5).
use crate::error::{on_blocking_thread, AppResult};
use crate::services::stamp_pages::{stamp_pages, StampPlace};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct StampPagesArgs {
    pub input: String,
    pub output: String,
    /// The PNG in the library of the user.
    pub picture: String,
    pub place: StampPlace,
    /// Page numbers from 1. Null means every page.
    pub pages: Option<Vec<u32>>,
    /// From 0 to 1.
    pub opacity: f32,
}

#[tauri::command]
#[specta::specta]
pub async fn stamp_pages_cmd(args: StampPagesArgs) -> AppResult<()> {
    on_blocking_thread(move || {
        stamp_pages(
            Path::new(&args.input),
            Path::new(&args.output),
            Path::new(&args.picture),
            &args.place,
            args.pages.as_deref(),
            args.opacity,
        )
    })
    .await
}
