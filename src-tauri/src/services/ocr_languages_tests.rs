use super::*;
use crate::services::update_install::{BodyStream, Hop};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

/// The two folders of the store in a temp folder.
struct Folders {
    root: TempDir,
    store: OcrLanguageStore,
}

impl Folders {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let store = OcrLanguageStore::new(
            root.path().join("bundled"),
            Some(root.path().join("app-data")),
        );
        std::fs::create_dir_all(root.path().join("bundled")).unwrap();
        Self { root, store }
    }

    fn bundled(&self, name: &str) -> PathBuf {
        self.root.path().join("bundled").join(name)
    }

    fn extra(&self, name: &str) -> PathBuf {
        self.root.path().join("app-data/tessdata-extra").join(name)
    }

    fn merged(&self, name: &str) -> PathBuf {
        self.root.path().join("app-data/tessdata-merged").join(name)
    }

    /// A file that the user picks, outside the folders of the store.
    fn picked(&self, name: &str, content: &[u8]) -> PathBuf {
        put(self.root.path().join("downloads").join(name), content)
    }

    fn codes(&self) -> Vec<String> {
        self.store
            .installed()
            .into_iter()
            .map(|file| file.code)
            .collect()
    }

    fn extra_files(&self) -> Vec<String> {
        names_in(&self.extra(""))
    }
}

fn put(path: PathBuf, content: &[u8]) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, content).unwrap();
    path
}

fn names_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn error_json(error: AppError) -> serde_json::Value {
    serde_json::to_value(error).unwrap()
}

// ---- Codes ----

#[test]
fn language_code_takes_only_the_pattern_and_no_device_name() {
    let good = [
        "eng",
        "chi_sim",
        "Latin",
        "ab",
        "a123456789012345678901234567890",
    ];
    for code in good {
        assert!(is_language_code(code), "{code:?} is a code");
    }
    let bad = [
        "",
        "e",
        "a1234567890123456789012345678901",
        r"..\x",
        "../x",
        "eng+deu",
        "eng-old",
        "my eng",
        "1eng",
        "_eng",
        "en.g",
        "čes",
        "con",
        "NUL",
        "Com1",
        "lpt9",
    ];
    for code in bad {
        assert!(!is_language_code(code), "{code:?} is no code");
    }
}

// ---- M3: the list comes from the files ----

#[test]
fn installed_lists_both_folders_once_and_the_added_file_wins() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"bundled");
    put(folders.bundled("slk.traineddata"), b"bundled");
    let added = put(folders.extra("eng.traineddata"), b"added by the user");

    let installed = folders.store.installed();

    let codes: Vec<&str> = installed.iter().map(|file| file.code.as_str()).collect();
    assert_eq!(codes, ["eng", "slk"]);
    assert_eq!(installed[0].path, added);
    assert!(!installed[0].bundled);
}

#[test]
fn installed_skips_an_empty_file_a_bad_name_a_part_file_and_a_folder() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"data");
    put(folders.bundled("deu.traineddata"), b"");
    put(folders.extra("eng+deu.traineddata"), b"data");
    put(folders.extra("con.traineddata"), b"data");
    put(folders.extra("fra.traineddata.part"), b"data");
    put(folders.extra("readme.txt"), b"data");
    std::fs::create_dir_all(folders.extra("ita.traineddata")).unwrap();

    assert_eq!(folders.codes(), ["eng"]);
}

#[test]
fn installed_drops_a_language_whose_bundled_file_is_gone() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"data");
    let polish = put(folders.bundled("pol.traineddata"), b"data");
    assert_eq!(folders.codes(), ["eng", "pol"]);

    std::fs::remove_file(polish).unwrap();

    assert_eq!(folders.codes(), ["eng"]);
}

#[test]
fn installed_takes_an_extension_in_capital_letters() {
    let folders = Folders::new();
    put(folders.extra("FRA.TRAINEDDATA"), b"data");

    assert_eq!(folders.codes(), ["FRA"]);
    assert_eq!(folders.store.resolve("fra").unwrap()[0].code, "FRA");
}

#[test]
fn installed_is_empty_when_the_folders_are_missing_or_are_no_folders() {
    let folders = Folders::new();
    std::fs::remove_dir(folders.bundled("")).unwrap();
    assert!(folders.codes().is_empty(), "missing folders");

    put(folders.root.path().join("bundled"), b"a file, no folder");
    put(
        folders.root.path().join("app-data/tessdata-extra"),
        b"a file",
    );
    assert!(folders.codes().is_empty(), "files in place of the folders");
}

#[test]
fn installed_works_without_an_app_data_folder() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"data");

    let store = OcrLanguageStore::new(folders.bundled(""), None);

    assert_eq!(store.installed().len(), 1);
}

#[test]
fn resolve_names_each_language_that_is_not_installed() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"data");

    let error = folders.store.resolve("eng+fra+ita").unwrap_err();

    assert_eq!(
        error_json(error),
        serde_json::json!({"key": "ocr_language_missing", "data": {"detail": "fra, ita"}})
    );
}

#[test]
fn resolve_says_that_no_language_is_installed_at_all() {
    let error = Folders::new().store.resolve("eng").unwrap_err();

    assert_eq!(
        error_json(error),
        serde_json::json!({"key": "ocr_no_language", "data": {}})
    );
}

/// A path as a language finds nothing, also when the file exists.
#[test]
fn resolve_refuses_a_path_and_an_empty_text() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"data");
    put(folders.root.path().join("x.traineddata"), b"data");

    let path = folders.store.resolve(r"..\x").unwrap_err();
    let empty = folders.store.resolve(" + ").unwrap_err();

    assert_eq!(error_json(path)["key"], "ocr_language_missing");
    assert_eq!(error_json(empty)["key"], "ocr_language_none");
}

// ---- M4: one folder for a run ----

#[tokio::test]
async fn open_for_run_uses_the_one_folder_directly_and_copies_nothing() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"eng");
    put(folders.bundled("slk.traineddata"), b"slk");
    put(folders.extra("fra.traineddata"), b"fra");
    put(folders.extra("ita.traineddata"), b"ita");

    let bundled = folders.store.open_for_run("eng+slk").await.unwrap();
    let extra = folders.store.open_for_run("fra+ita").await.unwrap();

    assert_eq!(bundled.dir, folders.root.path().join("bundled"));
    assert_eq!(bundled.languages, "eng+slk");
    assert_eq!(
        extra.dir,
        folders.root.path().join("app-data/tessdata-extra")
    );
    assert!(!folders.merged("").exists(), "no copy was made");
}

#[tokio::test]
async fn open_for_run_merges_the_files_of_two_folders() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"bundled eng");
    put(folders.extra("fra.traineddata"), b"added fra");

    let run = folders.store.open_for_run("eng+fra").await.unwrap();

    assert_eq!(
        run.dir,
        folders.root.path().join("app-data/tessdata-merged")
    );
    assert_eq!(run.languages, "eng+fra");
    assert_eq!(names_in(&run.dir), ["eng.traineddata", "fra.traineddata"]);
    let eng = std::fs::read(folders.merged("eng.traineddata")).unwrap();
    assert_eq!(eng, b"bundled eng");
    let fra = std::fs::read(folders.merged("fra.traineddata")).unwrap();
    assert_eq!(fra, b"added fra");
    assert_eq!(names_in(&folders.bundled("")), ["eng.traineddata"]);
}

fn set_time(path: &Path, time: SystemTime) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// The new source has the same size, so only its time tells.
#[tokio::test]
async fn open_for_run_copies_again_when_a_source_has_another_time() {
    let folders = Folders::new();
    let eng = put(folders.bundled("eng.traineddata"), b"old");
    put(folders.extra("fra.traineddata"), b"fra");
    drop(folders.store.open_for_run("eng+fra").await.unwrap());

    std::fs::write(&eng, b"new").unwrap();
    set_time(&eng, SystemTime::now() + Duration::from_secs(60));
    drop(folders.store.open_for_run("eng+fra").await.unwrap());

    let copy = std::fs::read(folders.merged("eng.traineddata")).unwrap();
    assert_eq!(copy, b"new");
}

/// The time stays, so only the size tells.
#[tokio::test]
async fn open_for_run_copies_again_when_a_source_has_another_size() {
    let folders = Folders::new();
    let eng = put(folders.bundled("eng.traineddata"), b"old");
    let time = std::fs::metadata(&eng).unwrap().modified().unwrap();
    put(folders.extra("fra.traineddata"), b"fra");
    drop(folders.store.open_for_run("eng+fra").await.unwrap());

    std::fs::write(&eng, b"longer").unwrap();
    set_time(&eng, time);
    drop(folders.store.open_for_run("eng+fra").await.unwrap());

    let copy = std::fs::read(folders.merged("eng.traineddata")).unwrap();
    assert_eq!(copy, b"longer");
}

/// A marked copy with the size and time of its source is still there after
/// the next run, so that run copied nothing.
#[tokio::test]
async fn open_for_run_keeps_a_copy_that_is_up_to_date() {
    let folders = Folders::new();
    let eng = put(folders.bundled("eng.traineddata"), b"eng");
    put(folders.extra("fra.traineddata"), b"fra");
    drop(folders.store.open_for_run("eng+fra").await.unwrap());
    let copy = put(folders.merged("eng.traineddata"), b"ENG");
    set_time(&copy, std::fs::metadata(&eng).unwrap().modified().unwrap());

    drop(folders.store.open_for_run("eng+fra").await.unwrap());

    assert_eq!(std::fs::read(copy).unwrap(), b"ENG");
}

#[tokio::test]
async fn open_for_run_fails_when_the_merged_folder_cannot_be_made() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"eng");
    put(folders.extra("fra.traineddata"), b"fra");
    put(
        folders.root.path().join("app-data/tessdata-merged"),
        b"a file",
    );

    assert!(folders.store.open_for_run("eng+fra").await.is_err());
}

/// The bytes of the merged file of `code`, after a check that they come from
/// one version: every version is 64 KiB of one byte.
fn whole_version(dir: &Path, code: &str) -> u8 {
    let bytes = std::fs::read(dir.join(file_name(code))).unwrap();
    assert_eq!(bytes.len(), 64 * 1024, "{code} is whole");
    assert!(bytes.iter().all(|b| *b == bytes[0]), "{code} is mixed");
    bytes[0]
}

/// Four runs read the merged folder again and again while the user replaces
/// the French file. No run sees a half file, and no file changes in a run.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merged_folder_never_changes_under_a_run() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), &[b'e'; 64 * 1024]);
    put(folders.extra("fra.traineddata"), &[0; 64 * 1024]);
    let runs: Vec<_> = (0..4)
        .map(|_| {
            let store = folders.store.clone();
            tokio::spawn(async move {
                for _ in 0..25 {
                    let run = store.open_for_run("eng+fra").await.unwrap();
                    assert_eq!(whole_version(&run.dir, "eng"), b'e');
                    let before = whole_version(&run.dir, "fra");
                    tokio::time::sleep(Duration::from_millis(1)).await;
                    assert_eq!(whole_version(&run.dir, "fra"), before);
                }
            })
        })
        .collect();

    for version in 1..=25 {
        let picked = folders.picked("fra.traineddata", &[version; 64 * 1024]);
        let store = folders.store.clone();
        tokio::task::spawn_blocking(move || store.add(&picked))
            .await
            .unwrap()
            .unwrap();
    }
    for run in runs {
        run.await.unwrap();
    }

    let last = folders.store.open_for_run("eng+fra").await.unwrap();
    assert_eq!(whole_version(&last.dir, "fra"), 25);
}

// ---- Add a file of the user ----

#[test]
fn add_puts_the_file_into_the_extra_folder_and_gives_the_code() {
    let folders = Folders::new();
    let picked = folders.picked("Fra.TrainedData", b"french");

    let code = folders.store.add(&picked).unwrap();

    assert_eq!(code, "Fra");
    assert_eq!(folders.extra_files(), ["Fra.traineddata"]);
    assert_eq!(
        std::fs::read(folders.extra("Fra.traineddata")).unwrap(),
        b"french"
    );
    assert_eq!(std::fs::read(picked).unwrap(), b"french");
}

#[test]
fn add_refuses_a_name_that_is_no_code_and_an_empty_file() {
    let folders = Folders::new();
    let refused = [
        folders.picked("eng+deu.traineddata", b"data"),
        folders.picked("eng-old.traineddata", b"data"),
        folders.picked("my eng.traineddata", b"data"),
        folders.picked("eng.txt", b"data"),
        folders.picked("traineddata", b"data"),
        folders.picked(".traineddata", b"data"),
        folders.picked("fra.traineddata", b""),
        PathBuf::from(r"C:\x\con.traineddata"),
        PathBuf::from(r"C:\"),
    ];
    for path in refused {
        let error = folders.store.add(&path).unwrap_err();
        assert_eq!(error.key(), "ocr_language_file", "{}", path.display());
    }
    assert!(folders.extra_files().is_empty());
}

/// A source that ends early, or fails, after some bytes.
struct CutSource {
    first: VecDeque<u8>,
    then: Option<io::ErrorKind>,
}

impl Read for CutSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.first.is_empty() {
            return self.then.map_or(Ok(0), |kind| Err(kind.into()));
        }
        self.first.read(buf)
    }
}

#[test]
fn add_of_a_cut_copy_leaves_no_language_and_no_part_file() {
    for then in [None, Some(io::ErrorKind::ConnectionReset)] {
        let folders = Folders::new();
        let source = CutSource {
            first: VecDeque::from(b"half".to_vec()),
            then,
        };

        assert!(folders.store.add_from("fra", source, 8).is_err());

        assert!(folders.codes().is_empty(), "{then:?}");
        assert!(folders.extra_files().is_empty(), "{then:?}");
    }
}

#[test]
fn add_of_a_cut_copy_keeps_the_older_file() {
    let folders = Folders::new();
    put(folders.extra("fra.traineddata"), b"the older file");

    let result = folders.store.add_from("fra", &b"half"[..], 8);

    assert!(result.is_err());
    let kept = std::fs::read(folders.extra("fra.traineddata")).unwrap();
    assert_eq!(kept, b"the older file");
}

/// Tesseract has the file open: the run guard makes `add` wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn add_waits_for_the_end_of_a_run() {
    let folders = Folders::new();
    let old = put(folders.extra("fra.traineddata"), b"old");
    let picked = folders.picked("fra.traineddata", b"new");
    let run = folders.store.open_for_run("fra").await.unwrap();
    let store = folders.store.clone();

    let mut adding = tokio::task::spawn_blocking(move || store.add(&picked));
    let early = tokio::time::timeout(Duration::from_millis(200), &mut adding).await;

    assert!(early.is_err(), "add ended while the run was open");
    assert_eq!(std::fs::read(&old).unwrap(), b"old");
    drop(run);
    adding.await.unwrap().unwrap();
    assert_eq!(std::fs::read(&old).unwrap(), b"new");
}

fn open_without_delete_sharing(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(path)
        .unwrap()
}

/// Another program (not a run of this app) holds the file.
#[test]
fn add_fails_whole_when_another_program_holds_the_file_open() {
    let folders = Folders::new();
    let old = put(folders.extra("fra.traineddata"), b"old");
    let picked = folders.picked("fra.traineddata", b"new");
    let held = open_without_delete_sharing(&old);

    let error = folders.store.add(&picked).unwrap_err();

    drop(held);
    assert_eq!(error.detail().as_deref(), Some("file_locked"));
    assert_eq!(std::fs::read(&old).unwrap(), b"old");
    assert_eq!(folders.extra_files(), ["fra.traineddata"]);
}

// ---- M5: download ----

const FRENCH: &[u8] = b"pretend this is a French language file";
const URL: &str =
    "https://github.com/SouthCarpet/pdf-editor/releases/download/ocr-data-1/fra.traineddata";
const CDN: &str = "https://release-assets.githubusercontent.com/fra";

#[derive(Clone)]
enum Reply {
    Chunks(Vec<Result<Vec<u8>, String>>),
    /// Some bytes, then a connection that sends nothing and does not close.
    Stalls(Vec<u8>),
    Redirect(&'static str),
    Status(u16),
}

/// Fake of the HTTP client: a table of replies.
#[derive(Default)]
struct FakeTransport {
    replies: HashMap<&'static str, Reply>,
    requested: Mutex<Vec<String>>,
}

struct FakeBody {
    chunks: VecDeque<Result<Vec<u8>, String>>,
    stalls: bool,
}

impl BodyStream for FakeBody {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.chunks.pop_front() {
            None if self.stalls => std::future::pending().await,
            next => next.transpose(),
        }
    }
}

impl Download for FakeTransport {
    type Body = FakeBody;

    async fn get(&self, url: &str) -> Result<Hop<FakeBody>, String> {
        self.requested.lock().unwrap().push(url.to_owned());
        let hop = |status, location: Option<&str>, chunks: Vec<_>, stalls| Hop {
            status,
            location: location.map(str::to_owned),
            body: FakeBody {
                chunks: chunks.into(),
                stalls,
            },
        };
        match self.replies.get(url).cloned() {
            Some(Reply::Chunks(chunks)) => Ok(hop(200, None, chunks, false)),
            Some(Reply::Stalls(first)) => Ok(hop(200, None, vec![Ok(first)], true)),
            Some(Reply::Redirect(to)) => Ok(hop(302, Some(to), Vec::new(), false)),
            Some(Reply::Status(status)) => Ok(hop(status, None, Vec::new(), false)),
            None => Err(format!("connection refused: {url}")),
        }
    }
}

/// GitHub: the release address sends the browser to the asset host.
fn github(reply: Reply) -> FakeTransport {
    FakeTransport {
        replies: HashMap::from([(URL, Reply::Redirect(CDN)), (CDN, reply)]),
        requested: Mutex::default(),
    }
}

fn chunks(bytes: &[u8]) -> Reply {
    Reply::Chunks(bytes.chunks(7).map(|c| Ok(c.to_vec())).collect())
}

fn french() -> ListedLanguage {
    ListedLanguage {
        code: "fra".into(),
        name: "Français".into(),
        file: "fra.traineddata".into(),
        size: FRENCH.len() as u64,
        sha256: format!("{:x}", Sha256::digest(FRENCH)),
    }
}

async fn download(folders: &Folders, transport: &FakeTransport) -> OcrDownload {
    let cancel = CancellationToken::new();
    folders
        .store
        .download("ocr-data-1", &french(), transport, &cancel, |_| {})
        .await
}

#[tokio::test]
async fn download_of_a_right_file_is_listed_and_used_with_no_restart() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"eng");
    let transport = github(chunks(FRENCH));

    let result = download(&folders, &transport).await;

    assert_eq!(result, OcrDownload::of(OcrDownloadStatus::Installed));
    assert_eq!(*transport.requested.lock().unwrap(), [URL, CDN]);
    assert_eq!(folders.extra_files(), ["fra.traineddata"]);
    assert_eq!(folders.codes(), ["fra", "eng"]);
    let run = folders.store.open_for_run("eng+fra").await.unwrap();
    let used = std::fs::read(run.dir.join("fra.traineddata")).unwrap();
    assert_eq!(used, FRENCH);
}

#[tokio::test]
async fn download_reports_each_new_percent_up_to_100() {
    let folders = Folders::new();
    let mut seen = Vec::new();

    let cancel = CancellationToken::new();
    folders
        .store
        .download(
            "ocr-data-1",
            &french(),
            &github(chunks(FRENCH)),
            &cancel,
            |percent| seen.push(percent),
        )
        .await;

    // 38 bytes in chunks of 7.
    assert_eq!(seen, [18, 36, 55, 73, 92, 100]);
}

/// Every reply that is not the right file leaves nothing.
#[tokio::test]
async fn download_of_a_wrong_answer_leaves_no_file_and_the_list_as_it_was() {
    let mut other = FRENCH.to_vec();
    other[0] ^= 1;
    let mut longer = FRENCH.to_vec();
    longer.push(b'!');
    let cut = Reply::Chunks(vec![Ok(FRENCH[..20].to_vec()), Err("reset".into())]);
    let cases = [
        ("wrong hash", chunks(&other), OcrDownloadStatus::WrongFile),
        ("too long", chunks(&longer), OcrDownloadStatus::WrongFile),
        ("cut", cut, OcrDownloadStatus::DownloadFailed),
        (
            "short",
            chunks(&FRENCH[..20]),
            OcrDownloadStatus::DownloadFailed,
        ),
        ("404", Reply::Status(404), OcrDownloadStatus::NotFound),
        ("503", Reply::Status(503), OcrDownloadStatus::DownloadFailed),
        (
            "other host",
            Reply::Redirect("https://example.com/fra"),
            OcrDownloadStatus::WrongFile,
        ),
    ];
    for (name, reply, status) in cases {
        let folders = Folders::new();
        put(folders.bundled("eng.traineddata"), b"eng");

        let result = download(&folders, &github(reply)).await;

        assert_eq!(result.status, status, "{name}: {result:?}");
        assert!(folders.extra_files().is_empty(), "{name}");
        assert_eq!(folders.codes(), ["eng"], "{name}");
    }
}

/// The size limit works while the body is read: a body with no end stops.
#[tokio::test]
async fn download_stops_reading_when_the_body_is_too_long() {
    let folders = Folders::new();
    let endless = Reply::Stalls([FRENCH, b"!"].concat());

    let result = tokio::time::timeout(Duration::from_secs(5), async {
        download(&folders, &github(endless)).await
    })
    .await
    .expect("the download ends before the body does");

    assert_eq!(result.status, OcrDownloadStatus::WrongFile);
}

#[tokio::test]
async fn download_offline_fails_and_keeps_the_older_file() {
    let folders = Folders::new();
    let older = put(folders.extra("fra.traineddata"), b"older");

    let result = download(&folders, &FakeTransport::default()).await;

    assert_eq!(result.status, OcrDownloadStatus::DownloadFailed);
    assert_eq!(std::fs::read(older).unwrap(), b"older");
}

#[tokio::test]
async fn download_can_be_cancelled_while_the_server_sends_nothing() {
    let folders = Folders::new();
    let transport = github(Reply::Stalls(FRENCH[..20].to_vec()));
    let cancel = CancellationToken::new();

    // The first percent proves that the .part file is open.
    let result = folders
        .store
        .download("ocr-data-1", &french(), &transport, &cancel, |_| {
            assert_eq!(folders.extra_files(), ["fra.traineddata.part"]);
            cancel.cancel();
        })
        .await;

    assert_eq!(result, OcrDownload::of(OcrDownloadStatus::Cancelled));
    assert!(folders.extra_files().is_empty());
}

#[tokio::test]
async fn download_names_the_disk_when_the_folder_cannot_be_made() {
    let folders = Folders::new();
    put(folders.root.path().join("app-data"), b"a file, no folder");

    let result = download(&folders, &github(chunks(FRENCH))).await;

    assert_eq!(result.status, OcrDownloadStatus::DiskError);
}

/// The write into the `.part` file fails: the cause goes to the UI, not the
/// text of the stream.
#[test]
fn progress_sink_keeps_the_cause_of_a_failed_write() {
    let folders = Folders::new();
    let read_only = File::open(folders.picked("x", b"x")).unwrap();
    let mut sink = ProgressSink::new(&read_only, 10, |_| {});

    assert!(sink.write(b"data").is_err());

    assert_eq!(sink.error.unwrap().to_string(), "access_denied");
}

/// ERROR_DISK_FULL.
#[test]
fn download_on_a_full_disk_names_the_full_disk() {
    let result = OcrDownload::disk(io::Error::from_raw_os_error(112));

    assert_eq!(result.status, OcrDownloadStatus::DiskError);
    assert_eq!(result.detail.as_deref(), Some("disk_full"));
}

// ---- The next start ----

#[test]
fn clear_parts_deletes_only_the_part_files() {
    let folders = Folders::new();
    put(folders.extra("fra.traineddata.part"), b"half");
    put(folders.extra("ita.traineddata"), b"whole");
    put(folders.extra("notes.part"), b"of the user");
    put(folders.merged("eng.traineddata.part"), b"half");

    folders.store.clear_parts();

    assert_eq!(folders.extra_files(), ["ita.traineddata", "notes.part"]);
    assert!(names_in(&folders.merged("")).is_empty());
}

#[test]
fn clear_parts_keeps_the_file_of_a_download_that_runs() {
    let folders = Folders::new();
    let folder = folders.store.pin(EXTRA_DIR).unwrap();
    let part = PartFile::open_new(&folder, "fra").unwrap();
    put(folders.extra("ita.traineddata.part"), b"half");

    folders.store.clear_parts();
    part.fill(FRENCH, FRENCH.len() as u64).unwrap();
    part.place().unwrap();

    assert_eq!(folders.extra_files(), ["fra.traineddata"]);
}

#[test]
fn clear_parts_makes_no_folder() {
    let folders = Folders::new();

    folders.store.clear_parts();

    assert_eq!(names_in(folders.root.path()), ["bundled"]);
}

/// A `.part` file that a crash left does not stop the next add.
#[test]
fn add_replaces_a_part_file_that_a_crash_left() {
    let folders = Folders::new();
    put(
        folders.extra("fra.traineddata.part"),
        b"a longer half of a file",
    );

    folders
        .store
        .add(&folders.picked("fra.traineddata", b"french"))
        .unwrap();

    assert_eq!(folders.extra_files(), ["fra.traineddata"]);
    let added = std::fs::read(folders.extra("fra.traineddata")).unwrap();
    assert_eq!(added, b"french");
}

// ---- The list of the app and the rows of Settings ----

#[test]
fn language_list_of_the_app_names_the_twelve_languages() {
    let list = language_list().unwrap();

    let codes: Vec<&str> = list.languages.iter().map(|l| l.code.as_str()).collect();
    assert_eq!(list.release, "ocr-data-1");
    assert_eq!(
        codes,
        ["eng", "slk", "ces", "deu", "fra", "ita", "pol", "spa", "por", "hun", "ukr", "nld"]
    );
}

#[test]
fn parse_list_refuses_a_damaged_list() {
    let entry = |code: &str, file: &str, size: u64, sha: &str| {
        serde_json::json!({
            "release": "ocr-data-1",
            "languages": [{"code": code, "name": "X", "file": file, "size": size, "sha256": sha}],
        })
        .to_string()
    };
    let sha = "ab".repeat(32);
    let good = entry("fra", "fra.traineddata", 5, &sha);
    assert!(parse_list(&good).is_ok());

    let damaged = [
        String::new(),
        good[..good.len() - 4].to_owned(),
        entry("../x", "../x.traineddata", 5, &sha),
        entry("fra", "../fra.traineddata", 5, &sha),
        entry("fra", "fra.traineddata", 0, &sha),
        entry("fra", "fra.traineddata", u64::MAX, &sha),
        entry("fra", "fra.traineddata", 5, "ab"),
        entry("fra", "fra.traineddata", 5, &"AB".repeat(32)),
    ];
    for json in damaged {
        assert!(parse_list(&json).is_err(), "{json}");
    }
}

#[test]
fn overview_shows_the_source_of_each_language_in_the_order_of_the_list() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"12345");
    put(folders.extra("fra.traineddata"), b"123");
    put(folders.extra("deu.traineddata"), b"12");
    put(folders.extra("lat.traineddata"), b"1");
    let list = language_list().map(|mut list| {
        list.languages
            .retain(|l| ["eng", "deu", "fra", "ita"].contains(&l.code.as_str()));
        list
    });

    let overview = folders.store.overview(&list, &["fra".to_owned()]);

    let rows: Vec<_> = overview
        .languages
        .iter()
        .map(|row| (row.code.as_str(), row.name.as_deref(), row.size, row.source))
        .collect();
    use OcrLanguageSource::{App, Downloaded, User};
    assert_eq!(
        rows,
        [
            ("eng", Some("English"), 5, Some(App)),
            ("deu", Some("Deutsch"), 2, Some(User)),
            ("fra", Some("Français"), 3, Some(Downloaded)),
            ("ita", Some("Italiano"), 8_863_635, None),
            ("lat", None, 1, Some(User)),
        ]
    );
    assert_eq!(overview.download_error, None);
}

#[test]
fn overview_of_a_damaged_list_keeps_the_installed_languages() {
    let folders = Folders::new();
    put(folders.bundled("eng.traineddata"), b"12345");

    let overview = folders.store.overview(&parse_list("{"), &[]);

    assert_eq!(overview.languages.len(), 1);
    assert_eq!(overview.languages[0].code, "eng");
    assert!(overview.download_error.is_some());
}
