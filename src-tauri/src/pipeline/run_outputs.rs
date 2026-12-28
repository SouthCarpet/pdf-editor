//! The files that one run writes. A Save step asks here for a free path, so
//! no result of a run lands on another result or on an input of the same run
//! (plan 177 A6, controller call 2). A run over a folder has one `RunOutputs`
//! for all its files.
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
use crate::util::same_file::is_same_file;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) struct RunOutputs {
    /// Each file that the run reads.
    inputs: Vec<PathBuf>,
    written: Mutex<Vec<PathBuf>>,
    /// The file of the user that a step works on now.
    current: Mutex<Option<PathBuf>>,
}

impl RunOutputs {
    pub(crate) fn new(pipeline: &Pipeline, inputs: &[PathBuf]) -> Self {
        let named = pipeline.nodes.iter().flat_map(|node| files_of(&node.kind));
        Self {
            inputs: inputs.iter().cloned().chain(named).collect(),
            written: Mutex::default(),
            current: Mutex::default(),
        }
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
