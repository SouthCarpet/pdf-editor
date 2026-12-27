//! "Save to send" (plan 177 A5 part F). Two steps:
//!
//! 1. `make_flat_copy_cmd` makes the finished copy in the work folder and
//!    reads it again. The list that the user sees is the report of this file.
//! 2. `save_flat_copy_cmd` puts that file at the name the user chose.
//!
//! So a lost letter or a file that mutool cannot read stops the action before
//! the user chooses a name, and the target appears only as a whole. With the
//! option to sign, `certificates::sign_copy_cmd` takes the place of step 2: it
//! reads the finished copy of step 1, so the signature is the last write.
use crate::app_state::AppState;
use crate::error::{on_blocking_thread, AppError, AppResult};
use crate::services::flatten::{
    self, missing_values, FieldValue, FlattenProblem, FlattenReport, Prepared, Wishes,
};
use crate::services::fonts::system_fonts;
use crate::sidecars::mupdf::MupdfWrapper;
use crate::util::atomic_write::replace_with;
use crate::util::same_file::is_same_file;
use crate::util::work_dir::{open_work_file_in, work_file_path_in, WorkFolder};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use tauri::ipc::Channel;
use tauri::State;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Deserialize, specta::Type)]
pub struct FlatCopyArgs {
    /// The document with its pending items: a work file, or the source when
    /// nothing is pending.
    pub input: String,
    /// The file that the tab works on. It says if the document is protected
    /// or signed, because a work file has lost that.
    pub source: String,
    pub without_notes: bool,
    /// The user agreed that the copy has no digital signature.
    pub signature_may_go: bool,
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct FlatCopy {
    /// A file in the work folder. The caller deletes it.
    pub path: String,
    pub report: FlattenReport,
}

/// What the run does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum FlatCopyStage {
    Reading,
    Drawing,
    Checking,
}

/// `cancel_job(job_id)` stops the run.
#[tauri::command]
#[specta::specta]
pub async fn make_flat_copy_cmd(
    state: State<'_, AppState>,
    args: FlatCopyArgs,
    on_stage: Channel<FlatCopyStage>,
) -> AppResult<FlatCopy> {
    make_flat_copy(&state, args, move |stage| {
        let _ = on_stage.send(stage);
    })
    .await
}

/// `keep` names the files that the target must not be: the open file, its
/// saved file, its original and the other open documents.
#[tauri::command]
#[specta::specta]
pub async fn save_flat_copy_cmd(
    state: State<'_, AppState>,
    copy: String,
    target: String,
    keep: Vec<String>,
) -> AppResult<()> {
    let work = state.work_root()?;
    on_blocking_thread(move || save_flat_copy(&work, &copy, Path::new(&target), &keep)).await
}

pub(crate) fn save_flat_copy(
    work: &Path,
    copy: &str,
    target: &Path,
    keep: &[String],
) -> AppResult<()> {
    refuse_open_files(target, keep)?;
    let mut source = open_work_file_in(work, copy)?;
    replace_with(target, |file| io::copy(&mut source, file).map(|_| ()))?;
    Ok(())
}

/// The target of a new copy is none of `files`, also through another spelling
/// of the path or a hard link.
pub(crate) fn refuse_open_files<'a>(
    target: &Path,
    files: impl IntoIterator<Item = &'a String>,
) -> AppResult<()> {
    for file in files {
        if is_same_file(target, Path::new(file))? {
            return Err(FlattenProblem::TargetOpen.into());
        }
    }
    Ok(())
}

pub async fn make_flat_copy(
    state: &AppState,
    args: FlatCopyArgs,
    on_stage: impl Fn(FlatCopyStage) + Send + Sync,
) -> AppResult<FlatCopy> {
    let folder = state.work_folder("flatten")?;
    let copy = work_file_path_in(&state.work_root()?, "flat-copy")?;
    let token = state.cancellation.register(&args.job_id);
    let run = Run {
        mupdf: &state.mupdf,
        folder: &folder,
        token,
        on_stage: &on_stage,
    };
    let result = run.make(&args, &copy).await;
    state.cancellation.forget(&args.job_id);
    let report = folder.finish_with(result)?;
    Ok(FlatCopy {
        path: copy.display().to_string(),
        report,
    })
}

struct Run<'a> {
    mupdf: &'a MupdfWrapper,
    folder: &'a WorkFolder,
    token: CancellationToken,
    on_stage: &'a (dyn Fn(FlatCopyStage) + Send + Sync),
}

impl Run<'_> {
    /// A step on a blocking thread always runs to its end, because the folder
    /// goes away with the run. So a cancel counts between the steps, and
    /// mutool stops at once.
    async fn make(&self, args: &FlatCopyArgs, copy: &Path) -> AppResult<FlattenReport> {
        self.start(FlatCopyStage::Reading)?;
        let prepared_file = self.folder.file("prepared.pdf");
        let prepared = self.prepare(args, prepared_file.clone()).await?;

        self.start(FlatCopyStage::Drawing)?;
        let baked = self.folder.file("baked.pdf");
        let cancel = Some(self.token.clone());
        self.mupdf.bake(&prepared_file, &baked, cancel).await?;

        self.start(FlatCopyStage::Checking)?;
        let finished = self.folder.file("finished.pdf");
        let values = prepared.values.clone();
        let output = finished.clone();
        let report =
            on_blocking_thread(move || flatten::finish(&baked, &output, &prepared)).await?;
        self.values_are_there(&values, &prepared_file, &finished)
            .await?;

        self.stop_if_cancelled()?;
        self.folder.commit(&finished, copy)?;
        Ok(report)
    }

    async fn prepare(&self, args: &FlatCopyArgs, output: PathBuf) -> AppResult<Prepared> {
        let (input, source) = (PathBuf::from(&args.input), PathBuf::from(&args.source));
        let wishes = Wishes {
            without_notes: args.without_notes,
            signature_may_go: args.signature_may_go,
        };
        on_blocking_thread(move || {
            flatten::check_source(&source, wishes)?;
            let find = |name: &str| system_fonts().find(name);
            flatten::prepare(&input, &output, wishes, &find)
        })
        .await
    }

    /// Controller call 32: each value of a field is in the text of the copy.
    async fn values_are_there(
        &self,
        values: &[FieldValue],
        before: &Path,
        after: &Path,
    ) -> AppResult<()> {
        let mut missing = missing_values(values, &self.text_of(after, values).await?);
        if missing.iter().any(|value| value.had_look) {
            // A look that was in the file can show another text than the value,
            // or have a font with no names for its letters. What the text of
            // the document did not have, the copy cannot lose.
            let text = self.text_of(before, values).await?;
            let unknown = missing_values(values, &text);
            missing.retain(|value| !(value.had_look && unknown.contains(value)));
        }
        match missing.first() {
            Some(lost) => Err(FlattenProblem::TextLost {
                field: lost.field.clone(),
                page: lost.page,
                letters: lost.text.clone(),
            }
            .into()),
            None => Ok(()),
        }
    }

    async fn text_of(&self, file: &Path, values: &[FieldValue]) -> AppResult<String> {
        let pages = || values.iter().map(|value| value.page);
        let (Some(first), Some(last)) = (pages().min(), pages().max()) else {
            return Ok(String::new());
        };
        let cancel = Some(self.token.clone());
        self.mupdf
            .text_with_hidden_parts(file, first..=last, cancel)
            .await
    }

    fn start(&self, stage: FlatCopyStage) -> AppResult<()> {
        self.stop_if_cancelled()?;
        (self.on_stage)(stage);
        Ok(())
    }

    fn stop_if_cancelled(&self) -> AppResult<()> {
        if self.token.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "flatten_tests.rs"]
mod tests;
