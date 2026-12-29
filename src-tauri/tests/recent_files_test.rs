use chrono::{DateTime, Utc};
use pdf_editor_lib::persistence::{
    db,
    recent_files::{add_recent, list_recent, remove_recent, RecentFile},
};
use tempfile::TempDir;

fn fixed_time() -> DateTime<Utc> {
    "2026-08-29T08:00:00Z".parse().expect("valid fixture time")
}

#[tokio::test]
async fn add_list_remove_recent() {
    let tmp = TempDir::new().unwrap();
    let pool = db::create_pool(&tmp.path().join("t.db")).await.unwrap();
    db::run_migrations(&pool).await.unwrap();

    let f = RecentFile {
        path: "C:/foo.pdf".into(),
        display_name: "foo.pdf".into(),
        last_opened_at: fixed_time(),
        page_count: Some(10),
        size_bytes: Some(1234),
    };
    add_recent(&pool, &f).await.unwrap();

    let list = list_recent(&pool, 10).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].path, "C:/foo.pdf");

    remove_recent(&pool, "C:/foo.pdf").await.unwrap();
    assert!(list_recent(&pool, 10).await.unwrap().is_empty());
}

#[tokio::test]
async fn add_recent_upserts_on_duplicate() {
    let tmp = TempDir::new().unwrap();
    let pool = db::create_pool(&tmp.path().join("t.db")).await.unwrap();
    db::run_migrations(&pool).await.unwrap();

    let mut f = RecentFile {
        path: "C:/dup.pdf".into(),
        display_name: "dup.pdf".into(),
        last_opened_at: fixed_time(),
        page_count: None,
        size_bytes: None,
    };
    add_recent(&pool, &f).await.unwrap();
    f.page_count = Some(99);
    add_recent(&pool, &f).await.unwrap();

    let list = list_recent(&pool, 10).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].page_count, Some(99));
}

// Plan 177 A6, controller call 12.

async fn empty_list(tmp: &TempDir) -> sqlx::SqlitePool {
    let pool = db::create_pool(&tmp.path().join("t.db")).await.unwrap();
    db::run_migrations(&pool).await.unwrap();
    pool
}

/// The file `path`, opened `minute` minutes after eight.
fn opened(path: &str, minute: u32) -> RecentFile {
    RecentFile {
        path: path.into(),
        display_name: path.rsplit(['\\', '/']).next().unwrap().into(),
        last_opened_at: fixed_time() + chrono::Duration::minutes(minute.into()),
        page_count: None,
        size_bytes: None,
    }
}

/// A row as 1.1.0 wrote it: one row for each spelling, and no limit.
async fn insert_as_before(pool: &sqlx::SqlitePool, file: &RecentFile) {
    sqlx::query("INSERT INTO recent_files (path, display_name, last_opened_at) VALUES (?, ?, ?)")
        .bind(&file.path)
        .bind(&file.display_name)
        .bind(file.last_opened_at)
        .execute(pool)
        .await
        .unwrap();
}

async fn paths(pool: &sqlx::SqlitePool) -> Vec<String> {
    let rows = list_recent(pool, 1000).await.unwrap();
    rows.into_iter().map(|row| row.path).collect()
}

#[tokio::test]
async fn one_file_has_one_row_also_with_other_capitals() {
    let tmp = TempDir::new().unwrap();
    let pool = empty_list(&tmp).await;

    add_recent(&pool, &opened(r"C:\Zmluvy\ČIASTKA.pdf", 1))
        .await
        .unwrap();
    add_recent(&pool, &opened("c:/zmluvy/čiastka.PDF", 2))
        .await
        .unwrap();

    assert_eq!(paths(&pool).await, ["c:/zmluvy/čiastka.PDF"]);
    // The list hides a second spelling. It must not take one of the 24 places.
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM recent_files")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[tokio::test]
async fn two_rows_of_one_file_from_before_show_once_and_go_together() {
    let tmp = TempDir::new().unwrap();
    let pool = empty_list(&tmp).await;
    insert_as_before(&pool, &opened(r"C:\Ďakujem.pdf", 1)).await;
    insert_as_before(&pool, &opened(r"c:\ďakujem.pdf", 2)).await;
    insert_as_before(&pool, &opened(r"C:\other.pdf", 3)).await;

    assert_eq!(paths(&pool).await, [r"C:\other.pdf", r"c:\ďakujem.pdf"]);
    remove_recent(&pool, r"c:\ďakujem.pdf").await.unwrap();
    assert_eq!(paths(&pool).await, [r"C:\other.pdf"]);
}

#[tokio::test]
async fn an_older_list_with_20_files_stays_and_the_newest_24_are_kept() {
    let tmp = TempDir::new().unwrap();
    let pool = empty_list(&tmp).await;
    for minute in 0..20 {
        insert_as_before(&pool, &opened(&format!(r"C:\old-{minute}.pdf"), minute)).await;
    }

    add_recent(&pool, &opened(r"C:\new-20.pdf", 20))
        .await
        .unwrap();
    assert_eq!(paths(&pool).await.len(), 21);

    for minute in 21..30 {
        let path = format!(r"C:\new-{minute}.pdf");
        add_recent(&pool, &opened(&path, minute)).await.unwrap();
    }
    let kept = paths(&pool).await;
    assert_eq!(kept.len(), 24);
    assert_eq!(kept[0], r"C:\new-29.pdf");
    assert_eq!(kept[23], r"C:\old-6.pdf");
}
