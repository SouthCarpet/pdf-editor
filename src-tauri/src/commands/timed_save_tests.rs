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

/// Long enough for a slow machine: these cases do not test the limit.
const AMPLE: Duration = Duration::from_secs(20);

fn exit(start: &Start, pool: &mut Option<SqlitePool>, limit: Duration) {
    clear_base_copies_at_exit(pool, start.copies(), limit);
}

/// Fix round 1, F2: a window that closes with nothing unsaved leaves no copy.
#[tokio::test(flavor = "multi_thread")]
async fn the_exit_deletes_a_base_copy_that_no_record_names() {
    let start = Start::new().await;
    let left = start.old_copy();

    exit(&start, &mut Some(start.pool.clone()), AMPLE);

    assert!(!left.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_exit_keeps_a_base_copy_that_a_record_names() {
    let start = Start::new().await;
    let needed = start.old_copy();
    let left = start.old_copy();
    let record = serde_json::json!({ "version": 2, "basePath": needed }).to_string();
    put_autosave(&start.pool, "C:/docs/a.pdf", &record)
        .await
        .unwrap();

    exit(&start, &mut Some(start.pool.clone()), AMPLE);

    assert_eq!((needed.exists(), left.exists()), (true, false));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_exit_deletes_nothing_when_the_records_cannot_be_read() {
    let start = Start::new().await;
    let copy = start.old_copy();
    start.pool.close().await;

    exit(&start, &mut Some(start.pool.clone()), AMPLE);

    assert!(copy.exists());
}

/// All connections of the pool are taken, so the read of the records waits far
/// longer than the limit (the pool gives up after 30 s).
#[tokio::test(flavor = "multi_thread")]
async fn the_exit_gives_up_after_its_limit_when_the_records_do_not_come() {
    let start = Start::new().await;
    let copy = start.old_copy();
    let mut held = Vec::new();
    for _ in 0..start.pool.options().get_max_connections() {
        held.push(start.pool.acquire().await.unwrap());
    }
    let limit = Duration::from_millis(300);

    let began = std::time::Instant::now();
    exit(&start, &mut Some(start.pool.clone()), limit);

    let waited = began.elapsed();
    assert!(
        waited >= limit && waited < Duration::from_secs(10),
        "{waited:?}"
    );
    assert!(copy.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_exit_cleanup_runs_once_for_two_exit_events() {
    let start = Start::new().await;
    let mut pool = Some(start.pool.clone());
    exit(&start, &mut pool, AMPLE);
    let later = start.old_copy();

    exit(&start, &mut pool, AMPLE);

    assert!(later.exists());
}

/// A test cannot run the app without a window and the real data folder, so
/// this reads the source: the run loop calls the cleanup at its exit event,
/// with the limit of the app.
#[test]
fn the_app_runs_the_cleanup_at_the_exit_event() {
    let main: String = include_str!("../main.rs").split_whitespace().collect();
    let arm = main
        .split_once("tauri::RunEvent::Exit=")
        .expect("main.rs has an arm for the exit event")
        .1;
    assert!(arm.contains("clear_base_copies_at_exit(&mutexit_pool,dir,EXIT_CLEANUP_LIMIT)"));
    assert_eq!(EXIT_CLEANUP_LIMIT, Duration::from_secs(2));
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

/// Plan 177 A5, controller call 23: the question of the front end before a
/// save. Expected values: right stays for all, broken stays for all but the
/// tab with the stamp of its last save.
#[test]
fn the_question_before_a_save_knows_the_copy_of_the_tab() {
    let signed: &[u8] = include_bytes!("../../tests/fixtures/signed/pyhanko-rsa.pdf");
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("copy.pdf");
    let is_kept = |last_save| signed_file_is_kept_now(&file, last_save).unwrap();

    std::fs::write(&file, signed).unwrap();
    let old = FileStamp::of(&file).unwrap();
    assert!(is_kept(None) && is_kept(Some(old)), "right");

    let mut broken = signed.to_vec();
    broken[7] = b'6';
    broken.push(b'\n');
    std::fs::write(&file, broken).unwrap();
    assert!(is_kept(None), "another tab");
    assert!(is_kept(Some(old)), "another program wrote it");
    assert!(!is_kept(Some(FileStamp::of(&file).unwrap())), "this tab");
}
