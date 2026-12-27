//! What a signature does with the key, with older signatures and with a
//! result that is wrong. Oracles: the controller calls 35 to 40 of plan 177
//! A5, the texts of the codes in `winerror.h`, and the check of
//! `signature_check`, which shares no code with the signer.
use super::super::key::{CANCELLED, KEY_IS_AWAY};
use super::identity::{Identity, ECDSA};
use super::shelf::{KeyMood, Shelf};
use super::*;
use windows::Win32::Foundation::{E_FAIL, NTE_BAD_FLAGS};

fn state(file: &[u8]) -> Option<SignatureState> {
    state_of(&load(file).unwrap(), file)
}

/// The copy of `document` that the RSA certificate of `shelf` signs. On an
/// error nothing may be in the folder of the copy.
fn sign_from(
    shelf: &Shelf,
    document: Vec<u8>,
    older: OlderSignatures,
) -> Result<Vec<u8>, PadesError> {
    let hash = shelf.hash("Test RSA");
    let owner = Some(OwnerWindow(0x1234));
    let certificate = shelf.certificates.signing_certificate(&hash, owner)?;
    let folder = tempfile::tempdir().unwrap();
    let output = folder.path().join("signed.pdf");
    let signing = Signing {
        certificate: &certificate,
        older,
        is_cancelled: &|| false,
    };
    let result = sign_pades_bb(document, &output, &signing);
    if result.is_err() {
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }
    result.map(|()| std::fs::read(output).unwrap())
}

fn failure(mood: KeyMood) -> (PadesError, Shelf) {
    let shelf = Shelf::full();
    shelf.keys.mood.set(mood);
    let error = sign_from(&shelf, plain_pdf(), OlderSignatures::StayRight).unwrap_err();
    (error, shelf)
}

/// Controller call 40 and the brief of part C: a card asks for a PIN at each
/// call that signs, so there is one, and the window is known before it.
#[test]
fn one_signature_asks_the_key_one_time() {
    let shelf = Shelf::full();

    let signed = sign_from(&shelf, plain_pdf(), OlderSignatures::StayRight).unwrap();

    assert_eq!(state(&signed), Some(SignatureState::Unchanged));
    assert_eq!(shelf.keys.opened.get(), 1);
    assert_eq!(shelf.keys.signed.get(), 1);
    assert_eq!(shelf.keys.owner.get(), Some(OwnerWindow(0x1234)));
}

#[test]
fn each_code_of_a_closed_window_is_a_cancel() {
    // winerror.h: NTE_USER_CANCELLED, SCARD_W_CANCELLED_BY_USER,
    // SCARD_E_CANCELLED and ERROR_CANCELLED (1223) as an HRESULT.
    let codes = [0x8009_0036, 0x8010_006E, 0x8010_0002, 0x8007_04C7_u32];
    assert_eq!(CANCELLED.map(|code| code.0 as u32), codes);
    for code in CANCELLED {
        for mood in [KeyMood::DoesNotOpen(code), KeyMood::Refuses(code)] {
            let (error, _) = failure(mood);

            assert!(matches!(error, PadesError::Cancelled), "{mood:?}: {error}");
        }
    }
}

#[test]
fn a_card_that_is_out_is_a_key_that_is_away() {
    for code in KEY_IS_AWAY {
        for mood in [KeyMood::DoesNotOpen(code), KeyMood::Refuses(code)] {
            let (error, _) = failure(mood);

            assert!(matches!(error, PadesError::KeyAway), "{mood:?}: {error}");
        }
    }
}

/// The app does not try again: a wrong PIN counts, and a card locks itself.
#[test]
fn a_key_that_refuses_is_asked_one_time() {
    for code in [E_FAIL, NTE_BAD_FLAGS] {
        let (error, shelf) = failure(KeyMood::Refuses(code));

        assert!(matches!(&error, PadesError::KeyRefused(e) if e.code() == code));
        assert_eq!(shelf.keys.signed.get(), 1);
    }
}

/// Controller call 39: the check reads the finished bytes before they are a
/// file.
#[test]
fn a_wrong_signature_never_becomes_a_file() {
    let (error, _) = failure(KeyMood::SignsWrong);

    assert!(
        matches!(error, PadesError::NotProved(Some(SignatureState::Changed))),
        "{error}"
    );
}

/// The user left while Windows waited for the PIN.
#[test]
fn a_cancel_during_the_signature_leaves_no_file() {
    let case = Case::of(&plain_pdf());
    let certificate = rsa();
    let signing = Signing {
        is_cancelled: &|| true,
        ..signing(&certificate)
    };

    let error = sign_pades_bb(plain_pdf(), &case.output(), &signing).unwrap_err();

    assert!(matches!(error, PadesError::Cancelled), "{error}");
    assert!(!case.output().exists());
}

/// A PIN for nothing: what cannot be signed is refused before the key.
#[test]
fn a_document_that_cannot_be_signed_never_gets_to_the_key() {
    let broken = {
        let mut signed = Case::of(&plain_pdf()).sign(&rsa());
        let at = signed.windows(8).position(|part| part == b"MediaBox");
        signed[at.unwrap()] = b'N';
        signed
    };
    for (what, document) in [
        ("encrypted", fixture("pdfs/password-permission.pdf")),
        ("bytes before", [b"\n", &plain_pdf()[..]].concat()),
        ("no PDF", b"no pdf at all".to_vec()),
        ("a broken signature", broken),
    ] {
        let shelf = Shelf::full();

        let result = sign_from(&shelf, document, OlderSignatures::StayRight);

        assert!(result.is_err(), "{what}");
        assert_eq!(shelf.keys.opened.get(), 0, "{what}");
    }
}

/// The embedded certificate must have the bytes that the signature names, so
/// a wrong form is an error. It is found before the PIN.
#[test]
fn a_certificate_with_a_wrong_form_never_gets_to_the_key() {
    let shelf = Shelf::full();
    let mut der = Identity::self_signed(&ECDSA).der();
    der.push(0);
    let keys = std::rc::Rc::clone(&shelf.keys);
    let certificate = Identity::self_signed(&ECDSA).with_chain(vec![der], keys);

    let error = sign_pades_bb(plain_pdf(), Path::new("never.pdf"), &signing(&certificate));

    assert!(error.is_err());
    assert_eq!(shelf.keys.opened.get(), 0);
}

// --- older signatures ---

/// Controller call 38: with nothing pending the older signature stays right.
#[test]
fn a_second_signature_leaves_the_whole_file_unchanged() {
    for older in [rsa(), ecdsa()] {
        let first = Case::of(&plain_pdf()).sign(&older);

        let second = sign_from(&Shelf::full(), first.clone(), OlderSignatures::StayRight).unwrap();

        assert!(second.starts_with(&first));
        assert_eq!(state(&second), Some(SignatureState::Unchanged));
        assert_eq!(signatures_in(&second).len(), 2);
    }
}

/// Brief of part C: a file with two signatures takes one more, and all three
/// are right.
#[test]
fn a_third_signature_leaves_the_first_two_right() {
    let first = Case::of(&plain_pdf()).sign(&rsa());
    let second = Case::of(&first).sign(&ecdsa());

    let third = sign_from(&Shelf::full(), second.clone(), OlderSignatures::StayRight).unwrap();

    assert!(third.starts_with(&second));
    assert_eq!(state(&third), Some(SignatureState::Unchanged));
    assert_eq!(signatures_in(&third).len(), 3);
}

/// Signatures of another program. `pyhanko-certified.pdf` allows filling
/// forms, and that includes a signature (12.8.2.2, `/P` 2).
#[test]
fn files_of_other_programs_take_one_more_signature() {
    for name in [
        "signed/pyhanko-rsa.pdf",
        "signed/pyhanko-ecdsa-cades.pdf",
        "signed/pyhanko-certified.pdf",
        "signed/pyhanko-then-time-stamp.pdf",
        "signed/pyhanko-time-stamp-only.pdf",
    ] {
        let document = fixture(name);

        let signed = sign_from(&Shelf::full(), document.clone(), OlderSignatures::StayRight);

        let signed = signed.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(signed.starts_with(&document), "{name}");
        assert_eq!(state(&signed), Some(SignatureState::Unchanged), "{name}");
    }
}

/// Adobe Reader draws the fields of such a form again at the opening and then
/// shows no signature (look of 2026-12-27, controller call 44). What the
/// looks hold is tested with the command.
#[test]
fn a_form_that_asks_for_new_looks_is_signed_and_does_not_ask_any_more() {
    let signed = sign_from(&Shelf::full(), flagged_form(), OlderSignatures::StayRight).unwrap();

    assert_eq!(state(&signed), Some(SignatureState::Unchanged));
    assert_eq!(field_names(&signed), ["Name", "Signature1"]);
    assert!(!form_of(&load(&signed).unwrap()).has(b"NeedAppearances"));
}

fn flagged_form() -> Vec<u8> {
    form_with_the_flag(true)
}

fn form_with_the_flag(flag: bool) -> Vec<u8> {
    pdf_with(|doc, _, catalog| {
        let field = doc.add_object(text_field("Name"));
        let form = dictionary! { "Fields" => vec![field.into()], "NeedAppearances" => flag };
        catalog.set("AcroForm", form);
    })
}

/// The last check stands on its own: it refuses a form with the flag whose
/// signature is right, whatever the steps before did.
#[test]
fn a_finished_form_that_asks_for_new_looks_is_not_proved() {
    let quiet = signed_form_with_the_flag(b"false");
    prove(&quiet, OlderSignatures::StayRight).expect("the flag says no");
    let flagged = signed_form_with_the_flag(b"true ");
    assert_eq!(state(&flagged), Some(SignatureState::Unchanged));

    for older in [OlderSignatures::StayRight, OlderSignatures::MayBeBroken] {
        let error = prove(&flagged, older).unwrap_err();

        assert!(matches!(error, PadesError::FormAsksForLooks), "{error}");
    }
}

/// A form whose flag is `flag` in the signed bytes. The signer refuses such a
/// form, so the test writes the word before it signs.
fn signed_form_with_the_flag(flag: &[u8; 5]) -> Vec<u8> {
    let bytes = form_with_the_flag(false);
    let document = load(&bytes).unwrap();
    let older = OlderSignatures::StayRight;
    let prepared = prepare(bytes, document, older, Utc::now(), 8192).unwrap();
    let mut file = prepared.finish(&[]).unwrap();
    let key = b"/NeedAppearances ";
    let flags = (0..file.len()).filter(|&at| file[at..].starts_with(key));
    let flags: Vec<usize> = flags.map(|at| at + key.len()).collect();
    assert_eq!(flags.len(), 2, "the old form and its new version");
    for at in flags {
        assert_eq!(&file[at..at + 5], b"false");
        file[at..at + 5].copy_from_slice(flag);
    }
    sign_in_place(file)
}

/// The user agreed to break the older signatures. The new one alone must then
/// be right for the whole file, and it must be the one that a reader shows.
#[test]
fn a_file_whose_only_whole_signature_is_in_no_field_is_not_proved() {
    let loose = |doc: &mut Document, _: &mut Dictionary, _: &mut Dictionary| {
        doc.add_object(placeholder());
    };
    let file = sign_in_place(pdf_with(loose));

    for older in [OlderSignatures::StayRight, OlderSignatures::MayBeBroken] {
        let error = prove(&file, older).unwrap_err();

        assert!(matches!(error, PadesError::NotProved(_)), "{error}");
    }
}

/// The field of the signature goes to the page, and the page keeps its turn
/// and its visible part (7.7.3.3, Table 30).
#[test]
fn a_turned_and_cropped_page_stays_turned_and_cropped() {
    let visible: Vec<Object> = vec![10.into(), 20.into(), 110.into(), 170.into()];
    let document = pdf_with(|_, page, _| {
        page.set("Rotate", 90);
        page.set("CropBox", visible.clone());
    });

    let signed = sign_from(&Shelf::full(), document, OlderSignatures::StayRight).unwrap();

    assert_eq!(state(&signed), Some(SignatureState::Unchanged));
    let doc = load(&signed).unwrap();
    let page = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
    assert_eq!(page.get(b"Rotate").unwrap(), &Object::Integer(90));
    assert_eq!(page.get(b"CropBox").unwrap(), &Object::Array(visible));
    assert_eq!(page.get(b"Annots").unwrap().as_array().unwrap().len(), 1);
}

/// A form can hold a field that waits for the signature of somebody else.
#[test]
fn an_empty_signature_field_stays_empty() {
    let document = pdf_with(|doc, _, catalog| {
        let field = dictionary! { "FT" => "Sig", "T" => Object::string_literal("Signature1") };
        let field = doc.add_object(field);
        let form = dictionary! { "Fields" => vec![field.into()], "SigFlags" => 3 };
        catalog.set("AcroForm", form);
    });

    let signed = sign_from(&Shelf::full(), document, OlderSignatures::StayRight).unwrap();

    assert_eq!(state(&signed), Some(SignatureState::Unchanged));
    assert_eq!(field_names(&signed), ["Signature1", "Signature2"]);
    let doc = load(&signed).unwrap();
    let fields = form_of(&doc).get_deref(b"Fields", &doc).unwrap();
    let first = fields.as_array().unwrap()[0].as_reference().unwrap();
    assert!(!doc.get_dictionary(first).unwrap().has(b"V"));
}

/// Controller call 39: a file that would not be "unchanged" gets no
/// signature, and the user enters no PIN for it.
#[test]
fn a_signature_that_the_app_cannot_check_stops_a_second_one() {
    let shelf = Shelf::full();

    let result = sign_from(
        &shelf,
        fixture("signed/openssl-ed25519.pdf"),
        OlderSignatures::StayRight,
    );

    assert!(matches!(result, Err(PadesError::OlderSignature)));
    assert_eq!(shelf.keys.opened.get(), 0);
}

/// The edits of the user broke the older signature, and the user agreed. The
/// new one is right for the whole file all the same.
#[test]
fn a_broken_older_signature_needs_the_yes_of_the_user() {
    let mut document = Case::of(&plain_pdf()).sign(&ecdsa());
    let at = document.windows(8).position(|part| part == b"MediaBox");
    document[at.unwrap() + 12] = b'1';

    let refused = sign_from(&Shelf::full(), document.clone(), OlderSignatures::StayRight);
    let signed = sign_from(&Shelf::full(), document, OlderSignatures::MayBeBroken).unwrap();

    assert!(matches!(refused, Err(PadesError::OlderSignature)));
    assert_eq!(state(&signed), Some(SignatureState::Changed));
    let found = signatures_in(&signed);
    assert!(found[0].check(&signed).is_err(), "the older one");
    found[1].check(&signed).expect("the new one");
    let [_, _, after, length] = found[1].range;
    assert_eq!(after + length, signed.len());
}

/// The yes is for the older signature. A wrong new one is still an error.
#[test]
fn a_wrong_signature_is_an_error_also_after_the_yes() {
    let document = Case::of(&plain_pdf()).sign(&ecdsa());
    let shelf = Shelf::full();
    shelf.keys.mood.set(KeyMood::SignsWrong);

    let result = sign_from(&shelf, document, OlderSignatures::MayBeBroken);

    assert!(matches!(result, Err(PadesError::NotProved(_))));
}
