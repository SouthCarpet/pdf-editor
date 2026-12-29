//! A file on its way through a Pipeline run. Its name goes with it: the steps
//! write into files of the run with names of their own (`crop_2_0.pdf`), and
//! the result still has the name of the input that it comes from (plan 177
//! A6, controller call 2).
//!
//! A step returns `RunFile`s and has three ways to make one: the same document
//! (`after`), a part of it (`part`) and a picture of one page (`page`). Only
//! the start of a run and the steps that bring in files use `input`.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunFile {
    path: PathBuf,
    stem: String,
    /// The file of the user that it comes from. An error names this one.
    origin: PathBuf,
    /// Its number among the results of the run, once a step saved it.
    saved: Option<usize>,
}

impl RunFile {
    /// A file that the user chose. The result has its name.
    pub(crate) fn input(path: PathBuf) -> Self {
        let stem = path.file_stem().unwrap_or_default();
        let stem = stem.to_string_lossy().into_owned();
        let origin = path.clone();
        Self {
            path,
            stem,
            origin,
            saved: None,
        }
    }

    /// The same file, which is result `number` of the run.
    pub(crate) fn saved_as(&self, number: usize) -> Self {
        Self {
            saved: Some(number),
            ..self.clone()
        }
    }

    pub(crate) fn saved(&self) -> Option<usize> {
        self.saved
    }

    /// The same document after a step, now at `path`.
    pub(crate) fn after(&self, path: PathBuf) -> Self {
        self.named(self.stem.clone(), path)
    }

    /// Part `number` (from 1) of a split, named as the Split tool names it.
    pub(crate) fn part(&self, number: usize, path: PathBuf) -> Self {
        self.named(format!("{}_{number:02}", self.stem), path)
    }

    /// The picture of page `number` (from 1), named as the Convert tool names
    /// it.
    pub(crate) fn page(&self, number: usize, path: PathBuf) -> Self {
        self.named(format!("{}-{number}", self.stem), path)
    }

    fn named(&self, stem: String, path: PathBuf) -> Self {
        Self {
            path,
            stem,
            origin: self.origin.clone(),
            saved: None,
        }
    }

    pub(crate) fn origin(&self) -> &Path {
        &self.origin
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn stem(&self) -> &str {
        &self.stem
    }

    /// The extension of the content, without its dot.
    pub(crate) fn extension(&self) -> String {
        let extension = self.path.extension().unwrap_or_default();
        extension.to_string_lossy().into_owned()
    }
}
