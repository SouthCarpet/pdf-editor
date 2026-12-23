//! Plan 177 A3 P4, M13: the start keeps each base copy that a recovery
//! record names, whatever its age, and deletes each other one.
use super::*;
use crate::persistence::autosave::put_autosave;
use crate::persistence::db::{create_pool, run_migrations};
use tempfile::TempDir;

struct Start {
    dir: TempDir,
    pool: SqlitePool,
}

impl Start {
    async fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let pool = create_pool(&dir.path().join("app.db")).await.unwrap();
        run_migrations(&pool).await.unwrap();
        std::fs::create_dir(dir.path().join("base-copies")).unwrap();
        Self { dir, pool }
    }

    fn copies(&self) -> PathBuf {
        self.dir.path().join("base-copies")
    }

    /// A base copy of a real PDF, last written 30 days ago.
    fn old_copy(&self) -> PathBuf {
        let source = Path::new("tests/fixtures/pdfs/sample.pdf");
        let copy = base_copies::make_base_copy_in(&self.copies(), source).unwrap();
        let month = std::time::Duration::from_secs(30 * 24 * 60 * 60);
        let file = std::fs::File::options()
            .write(true)
            .open(&copy.path)
            .unwrap();
        file.set_modified(std::time::SystemTime::now() - month)
            .unwrap();
        PathBuf::from(copy.path)
    }
}

/// M13, the false alarm: a private copy that nothing needs does not stay.
#[tokio::test]
async fn the_start_deletes_a_base_copy_that_no_record_names() {
    let start = Start::new().await;
    let left = start.old_copy();
    put_autosave(&start.pool, "C:/docs/a.pdf", r#"{"version":2}"#)
        .await
        .unwrap();

    clear_base_copies_in(start.copies(), &start.pool)
        .await
        .unwrap();

    assert!(!left.exists());
}

/// M13, the missed case: the crash is a month old, and Restore needs the
/// copy. The record holds the path as JSON text, with `\\`.
#[tokio::test]
async fn the_start_keeps_a_base_copy_that_a_record_names() {
    let start = Start::new().await;
    let needed = start.old_copy();
    let record = serde_json::json!({ "version": 2, "basePath": needed }).to_string();
    put_autosave(&start.pool, "C:/docs/a.pdf", &record)
        .await
        .unwrap();

    clear_base_copies_in(start.copies(), &start.pool)
        .await
        .unwrap();

    assert!(needed.exists());
}

/// A database that cannot be read does not say that no record needs a copy.
#[tokio::test]
async fn the_start_deletes_nothing_when_the_records_cannot_be_read() {
    let start = Start::new().await;
    let copy = start.old_copy();
    start.pool.close().await;

    let outcome = clear_base_copies_in(start.copies(), &start.pool).await;

    assert!(outcome.is_err());
    assert!(copy.exists());
}
