//! What the file of the copy holds, when there is no copy, and where it goes.
use super::*;
use crate::commands::certificates::{sign_copy, SignCopyArgs};
use crate::services::pades::tests::shelf::Shelf;
use crate::services::signature_check::{signature_state, SignatureState};
use lopdf::Stream;

// ---- nothing of the old items stays in the file ----

mutool_test! {
    async fn a_tagged_file_keeps_no_note_text_and_no_field_value() {
        let mut paper = Paper::new(1);
        let text = |text: &str| Object::string_literal(text);
        let keys = dictionary! { "Contents" => text("internal remark") };
        let note = paper.item(0, "Text", [200, 150, 220, 170], keys);
        let field = paper.text(0, "name", BOX, "visible");
        paper.set(field, "TU", text("internal help"));
        let secret = paper.text(0, "secret", [10, 100, 60, 120], "hidden value");
        paper.set(secret, "F", 2);
        let named = |item| dictionary! { "Type" => "OBJR", "Obj" => item }.into();
        let kids: Vec<Object> = [note, field, secret].map(named).to_vec();
        let element = dictionary! { "Type" => "StructElem", "S" => "Form", "K" => kids };
        let element = paper.doc.add_object(element);
        let tree = dictionary! { "Type" => "StructTreeRoot", "K" => element };
        let tree = paper.doc.add_object(tree);
        paper.catalog.set("StructTreeRoot", tree);

        let desk = Desk::with(paper);
        let copy = desk.copy().await;

        let bytes = all_bytes(&read(&copy));
        for secret in ["internal remark", "internal help", "hidden value"] {
            assert!(!bytes.contains(secret), "{secret} is in the copy");
        }
    }
}

mutool_test! {
    async fn a_copy_of_a_copy_keeps_the_items_of_the_first() {
        let mut paper = Paper::new(1);
        let look = paper.look(100, 50, RED);
        let keys = dictionary! { "AP" => look };
        let first = paper.item(0, "Stamp", [10, 100, 60, 125], keys);
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        // A new item with the object number that names the first one.
        let mut doc = read(&copy);
        let green = dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => [0, 0, 100, 50].map(Object::from).to_vec(),
        };
        let green = Stream::new(green, b"0 1 0 rg 0 0 100 50 re f".to_vec());
        let green = doc.add_object(green);
        doc.set_object(first, dictionary! {
            "Type" => "Annot", "Subtype" => "Stamp", "F" => 4,
            "Rect" => [100, 100, 150, 125].map(Object::from).to_vec(),
            "AP" => dictionary! { "N" => green },
        });
        page_of(&mut doc).set("Annots", vec![Object::Reference(first)]);
        doc.save(desk.document()).unwrap();

        let second = desk.copy().await;

        let picture = desk.picture_of_copy(&second).await;
        assert_eq!(colour_at(&picture, 30, 110), RED_PIXEL);
        assert_eq!(colour_at(&picture, 125, 110), [0, 255, 0]);
    }
}

fn page_of(doc: &mut Document) -> &mut lopdf::Dictionary {
    let page = doc.get_pages()[&1];
    doc.get_object_mut(page).unwrap().as_dict_mut().unwrap()
}

// ---- a lost letter ----

mutool_test! {
    async fn a_letter_that_no_font_has_stops_the_action_and_names_the_field() {
        let mut paper = Paper::new(2);
        paper.text(1, "Meno", BOX, "abc \u{12000}");
        let desk = Desk::with(paper);
        let error = desk.make(desk.args()).await.unwrap_err();
        let expected = FlattenProblem::TextLost {
            field: "Meno".into(),
            page: 2,
            letters: "\u{12000}".into(),
        };
        assert_eq!(problem(error), expected);
        assert_eq!(desk.work_files(), NO_FILES);
    }
}

mutool_test! {
    async fn a_drawing_that_shows_another_text_than_the_value_is_no_error() {
        // A script of the form wrote `1 234,50` for the value 1234.5.
        let mut paper = Paper::new(1);
        let look = paper.look(200, 20, "0 g 5 5 50 10 re f");
        let field = paper.text(0, "price", BOX, "1234.5");
        paper.set(field, "AP", look);
        let copy = Desk::with(paper).copy().await;
        assert_eq!(copy.report.form_fields, 1);
    }
}

// ---- the copy is read again ----

/// The drawings of the items lose their content.
fn empty_drawings(doc: &mut Document) {
    for object in doc.objects.values_mut() {
        let Ok(stream) = object.as_stream_mut() else {
            continue;
        };
        let subtype = stream.dict.get(b"Subtype").and_then(Object::as_name);
        if subtype.is_ok_and(|subtype| subtype == b"Form") {
            stream.set_plain_content(Vec::new());
        }
    }
}

mutool_test! {
    async fn a_value_that_the_draw_step_loses_stops_the_action() {
        let mut paper = Paper::new(1);
        paper.text(0, "Meno", BOX, "Ľubica");
        let desk = Desk::with(paper);
        let error = desk.with_a_fault(empty_drawings).await;
        let expected = FlattenProblem::TextLost {
            field: "Meno".into(),
            page: 1,
            letters: "Ľubica".into(),
        };
        assert_eq!(problem(error), expected);
        assert_eq!(desk.work_files(), NO_FILES);
    }
}

mutool_test! {
    async fn an_annotation_that_the_draw_step_leaves_stops_the_action() {
        let desk = Desk::with(Paper::new(1));
        let leave_one = |doc: &mut Document| {
            let left = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Text" });
            page_of(doc).set("Annots", vec![Object::Reference(left)]);
        };
        let error = desk.with_a_fault(leave_one).await;
        assert_eq!(wrong(error), "1 annotations are left");
        assert_eq!(desk.work_files(), NO_FILES);
    }
}

mutool_test! {
    async fn an_item_that_the_draw_step_loses_stops_the_action() {
        let mut paper = Paper::new(1);
        let look = paper.look(100, 50, RED);
        paper.item(0, "Stamp", [100, 100, 150, 125], dictionary! { "AP" => look });
        let desk = Desk::with(paper);
        let lose = |doc: &mut Document| page_of(doc).set("Resources", dictionary! {});
        let detail = wrong(desk.with_a_fault(lose).await);
        assert!(detail.ends_with("on page 1 is not in the copy"), "{detail}");
    }
}

// ---- damaged and large files ----

mutool_test! {
    async fn damaged_entries_do_not_stop_the_copy_of_the_others() {
        let mut paper = Paper::new(2);
        let look = paper.look(100, 50, RED);
        paper.entry(0, Object::Reference((9999, 0)));
        paper.entry(0, Object::Null);
        paper.entry(0, Object::string_literal("text"));
        // Two annotations that are written into the array itself.
        for x in [100, 200] {
            paper.entry(0, dictionary! {
                "Type" => "Annot", "Subtype" => "Stamp", "F" => 4, "AP" => look.clone(),
                "Rect" => [x, 100, x + 50, 125].map(Object::from).to_vec(),
            });
        }
        paper.page(1).set("Annots", 5);
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        assert_eq!(copy.report.items, [counted(ItemKind::Stamp, 2)]);
        assert_eq!(copy.report.empty_items, 2);
        let picture = desk.picture_of_copy(&copy).await;
        assert_eq!(colour_at(&picture, 120, 110), RED_PIXEL);
        assert_eq!(colour_at(&picture, 220, 110), RED_PIXEL);
    }
}

mutool_test! {
    async fn a_page_with_2000_items_has_all_of_them_in_the_copy() {
        let mut paper = Paper::new(1);
        let look = paper.look(100, 50, RED);
        for at in 0..2000 {
            let (x, y) = (at % 50 * 6, at / 50 * 5);
            let keys = dictionary! { "AP" => look.clone() };
            paper.item(0, "Stamp", [x, y, x + 4, y + 3], keys);
        }
        let copy = Desk::with(paper).copy().await;
        assert_eq!(copy.report.items, [counted(ItemKind::Stamp, 2000)]);
    }
}

// ---- no half file ----

mutool_test! {
    async fn a_cancel_leaves_no_file_at_each_stage() {
        use FlatCopyStage::{Checking, Drawing, Reading};
        for at in [Reading, Drawing, Checking] {
            // No field, so no run of mutool after the last stage sees the
            // cancel in place of the app.
            let desk = Desk::with(Paper::new(1));
            let registry = desk.state.cancellation.clone();
            let stop = move |stage| {
                if stage == at {
                    registry.cancel(JOB);
                }
            };
            let result = make_flat_copy(&desk.state, desk.args(), stop).await;
            assert_eq!(result.unwrap_err().key(), "cancelled", "{at:?}");
            assert_eq!(desk.work_files(), NO_FILES, "{at:?}");
        }
    }
}

#[tokio::test]
async fn a_file_that_is_no_pdf_leaves_no_file() {
    let desk = Desk::new();
    fs::write(desk.document(), b"no pdf").unwrap();
    let error = desk.make(desk.args()).await.unwrap_err();
    assert_eq!(error.key(), "pdf_corrupted");
    assert_eq!(desk.work_files(), NO_FILES);
}

mutool_test! {
    async fn a_run_that_mutool_ends_with_an_error_says_so_and_leaves_no_file() {
        let desk = Desk::with(Paper::new(1));
        let work = desk.work.path().to_path_buf();
        // mutool cannot repair a file with no page.
        let damage = move |stage| {
            if stage == FlatCopyStage::Drawing {
                fs::write(work_file(&work, "prepared.pdf"), b"no pdf").unwrap();
            }
        };
        let error = make_flat_copy(&desk.state, desk.args(), damage).await.unwrap_err();
        assert_eq!(error.detail().as_deref(), Some("mutool exit 1"));
        assert_eq!(desk.work_files(), NO_FILES);
    }
}

// ---- signed and protected files ----

#[tokio::test]
async fn save_to_send_refused_by_default_on_signed_pdf() {
    let desk = Desk::new();
    fs::copy(fixture("signed/pyhanko-rsa.pdf"), desk.document()).unwrap();
    let error = desk.make(desk.args()).await.unwrap_err();
    assert_eq!(problem(error), FlattenProblem::Signed);
    assert_eq!(desk.work_files(), NO_FILES);
}

#[tokio::test]
async fn a_signed_source_is_refused_when_its_work_file_lost_the_signature() {
    let desk = Desk::with(Paper::new(1));
    let source = fixture("signed/pyhanko-rsa.pdf").display().to_string();
    let args = FlatCopyArgs {
        source,
        ..desk.args()
    };
    let error = desk.make(args).await.unwrap_err();
    assert_eq!(problem(error), FlattenProblem::Signed);
}

mutool_test! {
    async fn a_signed_file_gives_a_copy_with_no_signature_when_the_user_agrees() {
        let desk = Desk::new();
        fs::copy(fixture("signed/pyhanko-rsa.pdf"), desk.document()).unwrap();
        let before = fs::read(desk.document()).unwrap();
        let args = FlatCopyArgs { signature_may_go: true, ..desk.args() };
        let copy = desk.make(args).await.unwrap();
        assert_eq!(copy.report.signatures, 1);
        let state = crate::services::signature_check::signature_state(Path::new(&copy.path));
        assert_eq!(state.unwrap(), None);
        assert_eq!(fs::read(desk.document()).unwrap(), before);
    }
}

#[tokio::test]
async fn a_protected_file_is_refused() {
    for name in ["pdfs/password-permission.pdf", "pdfs/password-open.pdf"] {
        let desk = Desk::new();
        fs::copy(fixture(name), desk.document()).unwrap();
        let error = desk.make(desk.args()).await.unwrap_err();
        assert_eq!(problem(error), FlattenProblem::Protected, "{name}");
        assert_eq!(desk.work_files(), NO_FILES, "{name}");
    }
}

// ---- the certificate signature ----

mutool_test! {
    // Controller calls 14 and 37: the signature covers the finished copy, and
    // no step of the copy runs after it.
    async fn save_to_send_signs_last() {
        let mut paper = Paper::new(1);
        let look = paper.look(100, 50, RED);
        paper.item(0, "Stamp", [100, 100, 150, 125], dictionary! { "AP" => look });
        paper.text(0, "Name", BOX, "Anna");
        let desk = Desk::with(paper);
        let copy = desk.copy().await;
        let flat = fs::read(&copy.path).unwrap();
        let target = desk.files.path().join("to send.pdf");
        let shelf = Shelf::full();
        let args = SignCopyArgs {
            input: copy.path.clone(),
            source: desk.document().display().to_string(),
            target: target.display().to_string(),
            keep: Vec::new(),
            certificate: shelf.hash("Test RSA"),
            out_of_date_is_fine: false,
            older_may_break: false,
            job_id: JOB.into(),
        };

        sign_copy(desk.work.path(), &args, &shelf.certificates, None, &|| false).unwrap();

        assert!(fs::read(&target).unwrap().starts_with(&flat));
        let state = signature_state(&target).unwrap();
        assert_eq!(state, Some(SignatureState::Unchanged));
        let picture = desk.picture(&target, 0).await;
        assert_eq!(colour_at(&picture, 120, 110), RED_PIXEL);
        let text = desk.state.mupdf.text_with_hidden_parts(&target, 1..=1, None).await;
        assert!(text.unwrap().contains("Anna"));
        // The form is gone. The field of the signature is the only one.
        let doc = load_guarded(&target).unwrap();
        let form = doc.catalog().unwrap().get_deref(b"AcroForm", &doc).unwrap();
        let fields = form.as_dict().unwrap().get_deref(b"Fields", &doc).unwrap();
        assert_eq!(fields.as_array().unwrap().len(), 1);
    }
}

// ---- the name of the copy ----

/// A work folder with a finished copy, and a folder with `open.pdf`.
struct Saving {
    files: TempDir,
    work: TempDir,
    copy: String,
    open: PathBuf,
}

impl Saving {
    fn new() -> Self {
        let files = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let copy = work_file_path_in(work.path(), "flat-copy").unwrap();
        fs::write(&copy, b"the copy").unwrap();
        let open = files.path().join("open.pdf");
        fs::write(&open, b"the open file").unwrap();
        Self {
            copy: copy.display().to_string(),
            files,
            work,
            open,
        }
    }

    fn save(&self, target: &Path) -> AppResult<()> {
        let keep = [self.open.display().to_string()];
        save_flat_copy(self.work.path(), &self.copy, target, &keep)
    }
}

#[test]
fn the_copy_gets_the_chosen_name() {
    let saving = Saving::new();
    let target = saving.files.path().join("to send.pdf");
    saving.save(&target).unwrap();
    assert_eq!(fs::read(target).unwrap(), b"the copy");
}

#[test]
fn the_target_is_never_a_file_that_the_app_has_open() {
    let saving = Saving::new();
    let folder = saving.files.path();
    let name = folder.file_name().unwrap();
    let round_about = folder.join("..").join(name).join("OPEN.pdf");
    let error = saving.save(&round_about).unwrap_err();
    assert_eq!(problem(error), FlattenProblem::TargetOpen);
    assert_eq!(fs::read(&saving.open).unwrap(), b"the open file");
}

#[test]
fn a_target_that_another_program_holds_stays_and_the_error_says_so() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    let saving = Saving::new();
    let target = saving.files.path().join("held.pdf");
    fs::write(&target, b"old").unwrap();
    let mut held = fs::OpenOptions::new();
    let held = held.read(true).share_mode(SHARE_READ).open(&target);
    let error = saving.save(&target).unwrap_err();
    assert_eq!(error.detail().as_deref(), Some("file_locked"));
    drop(held);
    assert_eq!(fs::read(&target).unwrap(), b"old");
    let files = fs::read_dir(saving.files.path()).unwrap().count();
    assert_eq!(files, 2, "no temp file stays");
}

#[test]
fn a_signed_target_stays_as_it_is() {
    let saving = Saving::new();
    let target = saving.files.path().join("signed.pdf");
    fs::copy(fixture("signed/pyhanko-rsa.pdf"), &target).unwrap();
    let before = fs::read(&target).unwrap();
    let error = saving.save(&target).unwrap_err();
    assert_eq!(error.detail().as_deref(), Some("signed_file_kept"));
    assert_eq!(fs::read(&target).unwrap(), before);
}
