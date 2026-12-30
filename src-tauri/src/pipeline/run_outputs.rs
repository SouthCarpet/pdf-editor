//! The files that one run writes. A Save step asks here for a free path, so
//! no result of a run lands on another result or on an input of the same run
//! (plan 177 A6, controller call 2). A run over a folder has one `RunOutputs`
//! for all its files.
//!
//! A step only says what it saves (`hold`). The files take their places when
//! the steps of the run are done (`place`), so a cancel leaves none of them
//! (controller call 32). A run that fails puts the finished ones in place.
//!
//! A file from before the run is replaced, as in every other tool, and
//! `atomic_write` keeps a signed one.
//!
//! "One path" is what Windows says: each result is on the disk before the
//! next one asks, so the volume and the number of the file answer for
//! capitals, a dot at the end, a short name and a junction.
use crate::error::{AppError, AppResult};
use crate::pipeline::dag::{NodeKind, Pipeline};
use crate::pipeline::output_name::OutputName;
use crate::pipeline::run_file::RunFile;
use crate::util::same_file::is_same_file;
use crate::util::work_dir::WorkFolder;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio_util::sync::CancellationToken;

/// A result that waits for the end of its run.
struct Held {
    file: RunFile,
    folder: PathBuf,
    name: OutputName,
}

pub(crate) struct RunOutputs {
    /// Each file that the run reads.
    inputs: Vec<PathBuf>,
    written: Mutex<Vec<PathBuf>>,
    held: Mutex<Vec<Held>>,
    /// The file of the user that a step works on now.
    current: Mutex<Option<PathBuf>>,
}

impl RunOutputs {
    pub(crate) fn new(pipeline: &Pipeline, inputs: &[PathBuf]) -> Self {
        let named = pipeline.nodes.iter().flat_map(|node| files_of(&node.kind));
        Self {
            inputs: inputs.iter().cloned().chain(named).collect(),
            written: Mutex::default(),
            held: Mutex::default(),
            current: Mutex::default(),
        }
    }

    /// Each file that the run reads.
    pub(crate) fn inputs(&self) -> &[PathBuf] {
        &self.inputs
    }

    /// The first path of `name` in `folder` that this run does not use: the
    /// name, then the name with ` (2)`, ` (3)` and so on.
    pub(crate) fn free_path(&self, folder: &Path, name: &OutputName) -> AppResult<PathBuf> {
        let mut number = 1;
        loop {
            let path = folder.join(name.numbered(number));
            if !self.is_used(&path)? {
                return Ok(path);
            }
            number += 1;
        }
    }

    /// Notes `file` as a result for `folder`, and gives it with its number.
    pub(crate) fn hold(&self, file: &RunFile, folder: &Path, name: OutputName) -> RunFile {
        let mut held = locked(&self.held);
        let number = held.len();
        held.push(Held {
            file: file.clone(),
            folder: folder.to_path_buf(),
            name,
        });
        file.saved_as(number)
    }

    /// Nothing waits any more: the run was cancelled.
    pub(crate) fn drop_held(&self) {
        locked(&self.held).clear();
    }

    /// Puts each result that waits into its folder, under a name that no other
    /// file of the run has, and gives the paths in the order of their numbers.
    pub(crate) fn place(
        &self,
        run: &WorkFolder,
        cancel: &CancellationToken,
    ) -> AppResult<Vec<PathBuf>> {
        let held = std::mem::take(&mut *locked(&self.held));
        let beside = |held: &Held| {
            let source = held.file.path().to_path_buf();
            (source, held.folder.join(held.name.numbered(1)))
        };
        let results: Vec<(PathBuf, PathBuf)> = held.iter().map(beside).collect();
        let ready = run.make_ready(&results, cancel)?;
        let mut placed = Vec::with_capacity(held.len());
        for (new, held) in ready.into_iter().zip(&held) {
            self.begin(held.file.origin());
            let target = self.free_path(&held.folder, &held.name)?;
            new.place(&target)?;
            self.add(target.clone());
            placed.push(target);
        }
        Ok(placed)
    }

    fn is_used(&self, path: &Path) -> AppResult<bool> {
        if !path.exists() {
            return Ok(false);
        }
        let written = self.written();
        for used in self.inputs.iter().chain(written.iter()) {
            if is_same_file(path, used).map_err(AppError::from)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(crate) fn add(&self, path: PathBuf) {
        self.written().push(path);
    }

    /// The number of files that the run wrote and that are on the disk now,
    /// also after a run that failed or was cancelled.
    pub(crate) fn count_on_disk(&self) -> usize {
        self.written().iter().filter(|path| path.is_file()).count()
    }

    /// A step starts with `file`. When the run fails, `current` names it.
    pub(crate) fn begin(&self, file: &Path) {
        *locked(&self.current) = Some(file.to_path_buf());
    }

    pub(crate) fn current(&self) -> Option<PathBuf> {
        locked(&self.current).clone()
    }

    fn written(&self) -> MutexGuard<'_, Vec<PathBuf>> {
        locked(&self.written)
    }
}

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The files that a step brings into the run.
fn files_of(kind: &NodeKind) -> Vec<PathBuf> {
    match kind {
        NodeKind::OpenFile { paths } => paths.iter().map(PathBuf::from).collect(),
        NodeKind::ConvertImport { extra_inputs, .. } => {
            extra_inputs.iter().map(PathBuf::from).collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Oracle: controller call 2 of plan 177 A6: "that number is counted on the
    // disk". Input: two results, and one of them is gone at the end.
    #[test]
    fn a_result_that_is_gone_is_not_counted() {
        let folder = tempfile::tempdir().unwrap();
        let pipeline = Pipeline {
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        let outputs = RunOutputs::new(&pipeline, &[]);
        for name in ["a.pdf", "b.pdf"] {
            let path = folder.path().join(name);
            std::fs::write(&path, b"result").unwrap();
            outputs.add(path);
        }
        std::fs::remove_file(folder.path().join("a.pdf")).unwrap();

        assert_eq!(outputs.count_on_disk(), 1);
    }
}
