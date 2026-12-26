//! Oracle: plan 177 A5, controller calls 5, 17 and 21, and the brief of part
//! S ("The library belongs to the user"): the entries of version 1.1.0 stay
//! as they are, a write that fails leaves the old index and the old pictures,
//! and nothing writes over a damaged index.
use super::*;
use image::ImageFormat;
use std::io::Cursor;

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([0, 0, 255, 80]));
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("encode PNG fixture");
    bytes.into_inner()
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().expect("an own library folder")
}

fn library_in(folder: &tempfile::TempDir) -> Library {
    Library::open(folder.path().to_path_buf())
}

fn signature<'a>(png: &'a [u8], name: &'a str) -> NewPicture<'a> {
    NewPicture {
        png,
        name,
        kind: SignatureKind::Signature,
    }
}

fn stamp<'a>(png: &'a [u8], name: &'a str) -> NewPicture<'a> {
    NewPicture {
        png,
        name,
        kind: SignatureKind::Stamp,
    }
}

/// The name and the bytes of each file, in order of the names.
fn files(folder: &tempfile::TempDir) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap())
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(entry.path()).unwrap())
        })
        .collect();
    files.sort();
    files
}

fn full_disk_for_the_index(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    if path.ends_with(INDEX_FILE) {
        return Err(SaveError::DiskFull);
    }
    write_replace(path, bytes)
}

fn full_disk(_: &Path, _: &[u8]) -> Result<(), SaveError> {
    Err(SaveError::DiskFull)
}

fn assert_disk_full<T: std::fmt::Debug>(result: AppResult<T>) {
    let error = result.expect_err("the disk is full");
    assert_eq!(error.key(), "io_error");
    assert_eq!(error.detail().as_deref(), Some("disk_full"));
}

/// `index.json` as version 1.1.0 writes it: no `kind`.
const OLD_INDEX: &str = r#"{
  "signatures": [
    {
      "id": "1760000000000-00112233aabbccdd",
      "name": "Môj podpis",
      "width": 20,
      "height": 10
    },
    {
      "id": "1760000000000-00112233aabbccdd-2",
      "name": "Paid",
      "width": 180,
      "height": 60
    }
  ]
}"#;

fn write_old_library(folder: &tempfile::TempDir) {
    std::fs::write(folder.path().join(INDEX_FILE), OLD_INDEX).unwrap();
    for (id, picture) in [
        ("1760000000000-00112233aabbccdd", png(20, 10)),
        ("1760000000000-00112233aabbccdd-2", png(180, 60)),
    ] {
        std::fs::write(folder.path().join(format!("{id}.png")), picture).unwrap();
    }
}

#[test]
fn create_list_rename_delete_preserves_png_and_index_state() {
    let folder = folder();
    let library = library_in(&folder);
    let created = library.add(&signature(&png(20, 10), "Môj podpis")).unwrap();

    assert_eq!(created.name, "Môj podpis");
    assert_eq!((created.width, created.height), (20, 10));
    assert_eq!(std::fs::read(&created.file_path).unwrap(), png(20, 10));
    assert_eq!(library.list().unwrap(), vec![created.clone()]);

    let renamed = library.rename(&created.id, "Faktúry").unwrap();
    assert_eq!(renamed.name, "Faktúry");
    assert_eq!(library.list().unwrap(), vec![renamed]);

    library.delete(&created.id).unwrap();
    assert_eq!(library.list().unwrap(), vec![]);
    assert!(!Path::new(&created.file_path).exists());
}

#[test]
fn old_library_entries_stay_signatures() {
    let folder = folder();
    write_old_library(&folder);
    let old_files = files(&folder);
    let library = library_in(&folder);

    let shown = |records: &[SignatureRecord]| -> Vec<(String, SignatureKind)> {
        records
            .iter()
            .map(|record| (record.name.clone(), record.kind))
            .collect()
    };
    let old = [
        ("Môj podpis".to_string(), SignatureKind::Signature),
        ("Paid".to_string(), SignatureKind::Signature),
    ];
    let before = library.list().unwrap();
    assert_eq!(shown(&before), old);
    assert_eq!(files(&folder), old_files, "a list writes nothing");

    let added = library.add(&stamp(&png(30, 30), "Kópia")).unwrap();
    let after = library.list().unwrap();
    assert_eq!(added.kind, SignatureKind::Stamp);
    assert_eq!(after[0], added);
    assert_eq!(after[1..], before[..], "ids, names, sizes and paths stay");
    for record in &before {
        let name = format!("{}.png", record.id);
        let old = old_files.iter().find(|(file, _)| *file == name).unwrap();
        assert_eq!(std::fs::read(&record.file_path).unwrap(), old.1);
    }
}

#[test]
fn the_kind_is_in_the_index_file() {
    let folder = folder();
    let library = library_in(&folder);
    library.add(&signature(&png(2, 2), "a")).unwrap();
    library.add(&stamp(&png(3, 3), "b")).unwrap();

    let index: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.path().join(INDEX_FILE)).unwrap()).unwrap();
    assert_eq!(index["signatures"][0]["kind"], "stamp");
    assert_eq!(index["signatures"][1]["kind"], "signature");
}

#[test]
fn the_same_picture_of_the_same_kind_is_stored_once() {
    let folder = folder();
    let library = library_in(&folder);
    let first = library.add(&stamp(&png(20, 10), "Paid")).unwrap();
    let stored = files(&folder);

    let again = library.add(&stamp(&png(20, 10), "Other name")).unwrap();
    assert_eq!(again, first);
    assert_eq!(files(&folder), stored);

    let as_signature = library.add(&signature(&png(20, 10), "Paid")).unwrap();
    assert_ne!(as_signature.id, first.id);
    let other_picture = library.add(&stamp(&png(20, 11), "Paid")).unwrap();
    assert_ne!(other_picture.id, first.id);
    assert_eq!(library.list().unwrap().len(), 3);
}

/// A lost picture must not be the answer for a new one: the new stamp would
/// have no file.
#[test]
fn a_picture_whose_file_is_gone_is_stored_again() {
    let folder = folder();
    let library = library_in(&folder);
    let lost = library.add(&stamp(&png(20, 10), "Paid")).unwrap();
    std::fs::remove_file(&lost.file_path).unwrap();

    let again = library.add(&stamp(&png(20, 10), "Paid")).unwrap();

    assert_ne!(again.id, lost.id);
    assert_eq!(std::fs::read(&again.file_path).unwrap(), png(20, 10));
}

#[test]
fn a_write_that_fails_leaves_the_old_index_and_the_old_pictures() {
    let folder = folder();
    let id = library_in(&folder)
        .add(&signature(&png(20, 10), "Old"))
        .unwrap()
        .id;
    let before = files(&folder);

    let writers: [WriteFile; 2] = [full_disk, full_disk_for_the_index];
    for write in writers {
        let library = Library::with_writer(folder.path().to_path_buf(), write);
        assert_disk_full(library.add(&stamp(&png(5, 5), "New")));
        assert_eq!(files(&folder), before, "add");
        assert_disk_full(library.rename(&id, "Other"));
        assert_eq!(files(&folder), before, "rename");
        assert_disk_full(library.delete(&id));
        assert_eq!(files(&folder), before, "delete");
    }
}

/// A picture that Windows keeps (another program has it open) stays in the
/// list, so the user knows that it is still on the disk.
#[cfg(windows)]
#[test]
fn a_picture_that_windows_keeps_stays_in_the_list() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = folder();
    let library = library_in(&folder);
    let record = library.add(&signature(&png(20, 10), "Mine")).unwrap();
    let holder = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1) // FILE_SHARE_READ
        .open(&record.file_path)
        .unwrap();

    let error = library.delete(&record.id).unwrap_err();

    assert_eq!(error.detail().as_deref(), Some("file_locked"));
    assert_eq!(library.list().unwrap(), vec![record.clone()]);
    drop(holder);
    library.delete(&record.id).unwrap();
    assert_eq!(files(&folder).len(), 1, "only the index stays");
}

/// A program that reads the index during a write gets the whole old file. A
/// write in place would give it a part of the new one.
#[test]
fn the_index_is_replaced_and_not_written_in_place() {
    use std::io::Read;
    let folder = folder();
    let library = library_in(&folder);
    library.add(&signature(&png(20, 10), "Old")).unwrap();
    let old = std::fs::read(folder.path().join(INDEX_FILE)).unwrap();
    let mut reader = std::fs::File::open(folder.path().join(INDEX_FILE)).unwrap();

    library.add(&stamp(&png(5, 5), "New")).unwrap();

    let mut seen = Vec::new();
    reader.read_to_end(&mut seen).unwrap();
    assert_eq!(seen, old);
}

#[test]
fn no_action_writes_over_a_damaged_index() {
    let whole = OLD_INDEX.as_bytes();
    let outside = OLD_INDEX.replace("1760000000000-00112233aabbccdd-2", "..\\\\other");
    let damaged: [(&str, &[u8]); 5] = [
        ("empty", b""),
        ("cut off", &whole[..whole.len() / 2]),
        ("no index", b"[1, 2]"),
        ("zeros", &[0; 64]),
        ("an id that leaves the folder", outside.as_bytes()),
    ];
    for (name, bytes) in damaged {
        let folder = folder();
        write_old_library(&folder);
        std::fs::write(folder.path().join(INDEX_FILE), bytes).unwrap();
        let before = files(&folder);
        let library = library_in(&folder);
        let id = "1760000000000-00112233aabbccdd";

        let errors = [
            library.list().err(),
            library.add(&stamp(&png(5, 5), "New")).err(),
            library.rename(id, "New").err(),
            library.delete(id).err(),
        ];
        for error in errors {
            assert_eq!(error.map(|e| e.key()), Some("library_damaged"), "{name}");
        }
        assert_eq!(files(&folder), before, "{name}");
    }
}

/// The limits of the library, and the picture that shows nothing: a drawing
/// with no stroke.
#[test]
fn a_picture_that_the_library_refuses_leaves_no_file() {
    let clear = image::RgbaImage::from_pixel(9, 9, image::Rgba([0, 0, 0, 0]));
    let mut empty = Cursor::new(Vec::new());
    clear.write_to(&mut empty, ImageFormat::Png).unwrap();
    let refused: [(&str, Vec<u8>, &str); 4] = [
        (
            "too wide",
            png(MAX_SIGNATURE_DIMENSION + 1, 1),
            "picture_too_large",
        ),
        (
            "too many bytes",
            vec![0; MAX_SIGNATURE_BYTES + 1],
            "picture_too_large",
        ),
        ("no picture", b"text".to_vec(), "picture_format"),
        ("empty", empty.into_inner(), "picture_empty"),
    ];
    let folder = folder();
    let library = library_in(&folder);
    for (name, bytes, key) in refused {
        let error = library.add(&signature(&bytes, "New")).unwrap_err();
        assert_eq!(error.key(), key, "{name}");
        assert_eq!(files(&folder), vec![], "{name}");
    }
    let widest = png(MAX_SIGNATURE_DIMENSION, 1);
    assert!(library.add(&signature(&widest, "Widest")).is_ok());
}
