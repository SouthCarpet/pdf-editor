//! Which signature says what part of the file is covered. Oracles: ISO
//! 32000-1, 12.7.2 (`/Fields`), 12.7.3.1 (what a field gets from its parent)
//! and 12.7.4.5 (the value of a signature field), and finding F1 of the check
//! of plan 177 A5: only a signature that a field of the form uses counts.
//! Each signature here is right for the whole file at the time it was made.
use super::*;
use crate::services::pades::tests::{placeholder, sign_in_place};
use lopdf::ObjectId;

/// A one-page PDF with the catalog entries of `fill`, signed as a whole.
fn signed_pdf(fill: impl FnOnce(&mut Document) -> Dictionary) -> Vec<u8> {
    sign_in_place(pdf_with(fill))
}

fn with_form(fields: Vec<Object>) -> Dictionary {
    dictionary! { "AcroForm" => dictionary! { "Fields" => fields, "SigFlags" => 3 } }
}

fn signature_field(value: ObjectId) -> Dictionary {
    dictionary! { "FT" => "Sig", "T" => Object::string_literal("Signature"), "V" => value }
}

/// The page of `bytes` gets another size and a signature that no field uses
/// goes to the end, right for the whole new file.
fn with_loose_signature(bytes: &[u8]) -> Vec<u8> {
    let after = append(bytes, |both| {
        let pages = both.get_prev_documents().get_pages();
        let mut page = both.get_prev_documents().get_dictionary(pages[&1]).cloned();
        let page = page.as_mut().unwrap();
        page.set("MediaBox", vec![0.into(), 0.into(), 300.into(), 300.into()]);
        both.new_document.set_object(pages[&1], page.clone());
        both.new_document.add_object(placeholder());
    });
    sign_in_place(after)
}

#[test]
fn a_loose_signature_does_not_hide_a_change_after_the_real_one() {
    let attacked = with_loose_signature(&fixture(SIGNED));

    assert_eq!(state(&attacked), Some(AddedAfter));
    assert!(is_kept_bytes(&attacked, true), "a save still breaks it");
}

#[test]
fn a_loose_signature_alone_cannot_be_checked() {
    let no_form = signed_pdf(|doc| {
        doc.add_object(placeholder());
        Dictionary::new()
    });
    let other_form = signed_pdf(|doc| {
        doc.add_object(placeholder());
        let text = doc.add_object(dictionary! { "FT" => "Tx", "T" => Object::string_literal("a") });
        with_form(vec![text.into()])
    });

    for (name, file) in [("no form", no_form), ("a form", other_form)] {
        assert_eq!(state(&file), Some(CannotCheck), "{name}");
        assert!(is_kept_bytes(&file, false), "{name}, another file");
        assert!(is_kept_bytes(&file, true), "{name}, the copy of the tab");
    }
}

/// The real signature is in the file, and a later revision took it out of its
/// field.
#[test]
fn a_signature_that_its_field_lost_cannot_be_checked() {
    let signed = signed_pdf(|doc| {
        let value = doc.add_object(placeholder());
        with_form(vec![doc.add_object(signature_field(value)).into()])
    });
    assert_eq!(state(&signed), Some(Unchanged));

    let lost = append(&signed, |both| {
        let old = both.get_prev_documents();
        let field = old.objects.iter().find(|(_, object)| {
            let field = object.as_dict().ok();
            field.is_some_and(|field| field.has(b"FT"))
        });
        let (id, field) = field.unwrap();
        let mut field = field.as_dict().unwrap().clone();
        field.remove(b"V");
        both.new_document.set_object(*id, field);
    });

    assert_eq!(state(&lost), Some(CannotCheck));
    assert!(is_kept_bytes(&lost, true));
}

#[test]
fn a_field_that_the_form_does_not_list_does_not_count() {
    let hidden = |doc: &mut Document| {
        let value = doc.add_object(placeholder());
        doc.add_object(signature_field(value));
        with_form(vec![])
    };

    assert_eq!(state(&signed_pdf(hidden)), Some(CannotCheck));
}

/// A text field can hold any value. No reader shows it as a signature.
#[test]
fn a_signature_in_a_field_of_another_kind_does_not_count() {
    let text = signed_pdf(|doc| {
        let value = doc.add_object(placeholder());
        let mut field = signature_field(value);
        field.set("FT", "Tx");
        with_form(vec![doc.add_object(field).into()])
    });

    assert_eq!(state(&text), Some(CannotCheck));
}

/// The usage rights of an old Reader form (12.8.2.3) stand on the catalog.
#[test]
fn usage_rights_with_no_field_cannot_be_checked_and_are_kept() {
    let rights = signed_pdf(|doc| {
        let value = doc.add_object(placeholder());
        dictionary! { "Perms" => dictionary! { "UR3" => value } }
    });

    assert_eq!(state(&rights), Some(CannotCheck));
    assert!(is_kept_bytes(&rights, false), "another file");
    assert!(is_kept_bytes(&rights, true), "the copy of the tab");
}

#[test]
fn a_certification_that_a_field_uses_is_unchanged() {
    let certified = signed_pdf(|doc| {
        let value = doc.add_object(placeholder());
        let mut catalog = with_form(vec![doc.add_object(signature_field(value)).into()]);
        catalog.set("Perms", dictionary! { "DocMDP" => value });
        catalog
    });

    assert_eq!(state(&certified), Some(Unchanged));
}

type Shape = (&'static str, fn(&mut Document) -> Dictionary);

/// The shapes of a form that ISO 32000-1 allows for one signature.
const SHAPES: [Shape; 6] = [
    ("the value stands in the field", |doc| {
        let mut field = dictionary! { "FT" => "Sig" };
        field.set("V", placeholder());
        with_form(vec![doc.add_object(field).into()])
    }),
    ("the field stands in the list", |doc| {
        let value = doc.add_object(placeholder());
        with_form(vec![signature_field(value).into()])
    }),
    ("the form and its list are objects", |doc| {
        let value = doc.add_object(placeholder());
        let field = doc.add_object(signature_field(value));
        let fields = doc.add_object(vec![field.into()]);
        let form = doc.add_object(dictionary! { "Fields" => fields });
        dictionary! { "AcroForm" => form }
    }),
    ("a kid has the value, its parent the type", |doc| {
        let value = doc.add_object(placeholder());
        let kid = doc.add_object(dictionary! { "V" => value });
        let parent = dictionary! { "FT" => "Sig", "Kids" => vec![kid.into()] };
        with_form(vec![doc.add_object(parent).into()])
    }),
    ("the parent has the value, a kid the type", |doc| {
        let value = doc.add_object(placeholder());
        let kid = doc.add_object(dictionary! { "FT" => "Sig" });
        let parent = dictionary! { "V" => value, "Kids" => vec![kid.into()] };
        with_form(vec![doc.add_object(parent).into()])
    }),
    ("two levels of parents", |doc| {
        let value = doc.add_object(placeholder());
        let kid = doc.add_object(dictionary! { "V" => value });
        let middle = doc.add_object(dictionary! { "Kids" => vec![kid.into()] });
        let top = dictionary! { "FT" => "Sig", "Kids" => vec![middle.into()] };
        with_form(vec![doc.add_object(top).into()])
    }),
];

#[test]
fn a_signature_counts_in_each_shape_of_a_form() {
    for (name, shape) in SHAPES {
        let signed = signed_pdf(shape);

        assert_eq!(state(&signed), Some(Unchanged), "{name}");
        let added = append_note(&signed);
        assert_eq!(state(&added), Some(AddedAfter), "{name}, with an edit");
    }
}

#[test]
fn a_second_signature_beside_each_shape_is_unchanged() {
    for (name, shape) in SHAPES {
        let twice = sign(&signed_pdf(shape));

        assert_eq!(state(&twice), Some(Unchanged), "{name}");
    }
}

/// A damaged form. The right signature is in a good field beside the damage.
const LOOPS: [Shape; 4] = [
    ("a list that holds itself", |doc| {
        let value = doc.add_object(placeholder());
        let field = doc.add_object(signature_field(value));
        let list = doc.new_object_id();
        doc.set_object(list, vec![list.into(), field.into()]);
        dictionary! { "AcroForm" => dictionary! { "Fields" => list } }
    }),
    ("a field that is its own kid", |doc| {
        let value = doc.add_object(placeholder());
        let id = doc.new_object_id();
        let mut field = signature_field(value);
        field.set("Kids", vec![id.into()]);
        field.set("Parent", id);
        doc.set_object(id, field);
        with_form(vec![id.into()])
    }),
    ("two fields that are kids of each other", |doc| {
        let value = doc.add_object(placeholder());
        let (one, two) = (doc.new_object_id(), doc.new_object_id());
        doc.set_object(
            one,
            dictionary! { "FT" => "Sig", "Kids" => vec![two.into()] },
        );
        let two_field = dictionary! { "V" => value, "Kids" => vec![one.into()] };
        doc.set_object(two, two_field);
        with_form(vec![one.into()])
    }),
    ("kids that are not there", |doc| {
        let value = doc.add_object(placeholder());
        let mut field = signature_field(value);
        field.set("Kids", vec![(9000, 0).into(), Object::Null, 7.into()]);
        with_form(vec![(9001, 0).into(), doc.add_object(field).into()])
    }),
];

#[test]
fn a_damaged_tree_of_fields_ends_and_keeps_its_answer() {
    for (name, shape) in LOOPS {
        assert_eq!(state(&signed_pdf(shape)), Some(Unchanged), "{name}");
    }
}

/// The field says that it is signed, and nobody can read the signature.
#[test]
fn a_value_that_leads_to_nothing_cannot_be_checked() {
    let nothing = with_field(signature_field((9000, 0)), 3);

    assert_eq!(state(&nothing), Some(CannotCheck));
}

/// Controller call 25: a wrong signature decides, wherever it stands.
#[test]
fn a_loose_signature_that_is_wrong_or_unknown_still_decides() {
    let beside_a_right_one = |loose: Dictionary| {
        signed_pdf(|doc| {
            doc.add_object(loose);
            let value = doc.add_object(placeholder());
            with_form(vec![doc.add_object(signature_field(value)).into()])
        })
    };
    let mut unknown = broken_signature();
    unknown.set("ByteRange", "no range");

    let changed = beside_a_right_one(broken_signature());
    assert_eq!(state(&changed), Some(Changed));
    let unread = beside_a_right_one(unknown);
    assert_eq!(state(&unread), Some(CannotCheck));
}

/// The files of the verifier that found F1. They stay out of the repo:
/// `PADES_ATTACKS` names their folder.
#[test]
#[ignore = "needs the files of the check of plan 177 A5"]
fn the_files_of_the_check_have_the_answers_of_the_fix_note() {
    let folder = PathBuf::from(std::env::var_os("PADES_ATTACKS").unwrap());
    let answer = |name: &str| signature_state(&folder.join(name)).unwrap();

    let replaced = answer("55-attack-page-replaced-then-orphan-signature.pdf");
    assert_eq!(replaced, Some(AddedAfter), "55");
    let orphan = answer("53-orphan-dictionary-whole-file.pdf");
    assert_eq!(orphan, Some(CannotCheck), "53");
    let removed = answer("58-attack-v-removed.pdf");
    assert_eq!(removed, Some(CannotCheck), "58");
    let second = answer("56-attack-page-replaced-then-second-signature.pdf");
    assert_eq!(second, Some(Unchanged), "56, controller call 25");
}
