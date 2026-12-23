//! The size and the last write time of a file (plan 177 A3 P4). The app
//! keeps the stamp of each file that it saved. A stamp that differs later
//! says that another program changed the file, or that the file is gone.
use serde::{Deserialize, Serialize};
use std::fs::{File, Metadata};
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct FileStamp {
    pub size_bytes: u64,
    /// Milliseconds since 1970.
    pub modified_ms: u64,
}

impl FileStamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        Self::from_metadata(&std::fs::metadata(path)?)
    }

    pub fn of_open(file: &File) -> io::Result<Self> {
        Self::from_metadata(&file.metadata()?)
    }

    fn from_metadata(metadata: &Metadata) -> io::Result<Self> {
        let since_1970 = metadata.modified()?.duration_since(UNIX_EPOCH);
        Ok(Self {
            size_bytes: metadata.len(),
            modified_ms: since_1970.map_or(0, |age| age.as_millis() as u64),
        })
    }
}
