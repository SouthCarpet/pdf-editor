//! The Stamp step of a run (plan 177 A6, controller call 26).
//!
//! A preset holds the id of a stamp and never a path, so a preset from
//! somewhere else cannot put another file of the disk into a PDF. The pictures
//! are read once, before the first file of the run: a stamp that is gone or
//! damaged stops the run there, and a stamp that the user deletes later does
//! not stop it half way.
use crate::app_state::AppState;
use crate::commands::signatures::read_stamp;
use crate::error::{on_blocking_thread, AppResult, Reason};
use crate::pipeline::dag::{NodeKind, Pipeline};
use crate::services::stamp_pages::{PageSpot, StampPlace};
use crate::util::work_dir::WorkFolder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
pub struct StampOptions {
    /// The id of a stamp in the library of the user. Empty: none is chosen.
    pub stamp: String,
    pub spot: PageSpot,
    /// The width of the stamp as a share of the page width, above 0 and up
    /// to 1.
    pub width: f32,
    /// From 0 to 1.
    pub opacity: f32,
    pub pages: StampedPages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum StampedPages {
    First,
    Last,
    All,
}

impl StampOptions {
    pub(crate) fn place(&self) -> StampPlace {
        StampPlace {
            spot: self.spot,
            width: self.width,
            angle: 0.0,
        }
    }
}

impl StampedPages {
    /// The page numbers for `stamp_pages` in a file with `total` pages.
    pub(crate) fn of(self, total: u32) -> Option<Vec<u32>> {
        match self {
            Self::First => Some(vec![1]),
            Self::Last => Some(vec![total]),
            Self::All => None,
        }
    }
}

/// The picture of each Stamp step, copied into the app work folder for the
/// time of the run.
#[derive(Default)]
pub(crate) struct StampPictures {
    by_id: HashMap<String, PathBuf>,
    /// It goes with the run.
    _folder: Option<WorkFolder>,
}

impl StampPictures {
    /// Reads the picture of each Stamp step of `pipeline`.
    pub(crate) async fn read(state: &AppState, pipeline: &Pipeline) -> AppResult<Self> {
        let steps: Vec<StampOptions> = pipeline.nodes.iter().filter_map(stamp_of).collect();
        if steps.is_empty() {
            return Ok(Self::default());
        }
        let library = state.library()?;
        let folder = state.work_folder("pipeline-stamps")?;
        let copies = folder.path().to_path_buf();
        let by_id = on_blocking_thread(move || copy_pictures(&steps, &library, &copies)).await?;
        Ok(Self {
            by_id,
            _folder: Some(folder),
        })
    }

    pub(crate) fn picture(&self, id: &str) -> AppResult<&Path> {
        let picture = self.by_id.get(id).map(PathBuf::as_path);
        Ok(picture.ok_or(Reason::PipelineStampGone)?)
    }
}

fn stamp_of(node: &crate::pipeline::dag::PipelineNode) -> Option<StampOptions> {
    match &node.kind {
        NodeKind::Stamp { options } => Some(options.clone()),
        _ => None,
    }
}

fn copy_pictures(
    steps: &[StampOptions],
    library: &Path,
    copies: &Path,
) -> AppResult<HashMap<String, PathBuf>> {
    let mut by_id = HashMap::new();
    for step in steps {
        step.place().check(step.opacity)?;
        if by_id.contains_key(&step.stamp) {
            continue;
        }
        let png = read_stamp(library, &step.stamp)?;
        let copy = copies.join(format!("{}.png", by_id.len()));
        std::fs::write(&copy, png)?;
        by_id.insert(step.stamp.clone(), copy);
    }
    Ok(by_id)
}
