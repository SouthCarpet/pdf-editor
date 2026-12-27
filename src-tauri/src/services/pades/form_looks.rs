//! A form with `/NeedAppearances true`, as the Forms step of the app leaves
//! it. A signed copy needs the look of each field in the file and no such
//! flag: Adobe Reader draws the fields again at the opening and then shows no
//! signature (plan 177 A5, controller call 44).
use super::{read, OlderSignatures, PadesError};
use crate::services::flatten::{asks_for_looks, write_form_looks};
use crate::services::fonts::system_fonts;
use crate::services::signature_check::state_of;
use lopdf::Document;

/// The file to sign. It is `bytes` as they are when the form does not ask for
/// looks, or when a signature is in the file that the user did not give up:
/// `append` refuses that file before the key.
pub(super) fn written(
    bytes: Vec<u8>,
    mut document: Document,
    older: OlderSignatures,
) -> Result<(Vec<u8>, Document), PadesError> {
    let stays = older == OlderSignatures::StayRight && state_of(&document, &bytes).is_some();
    if !asks_for_looks(&document) || document.was_encrypted() || stays {
        return Ok((bytes, document));
    }
    let find = |name: &str| system_fonts().find(name);
    write_form_looks(&mut document, &find).map_err(|error| PadesError::FormLook(error.into()))?;
    let mut drawn = Vec::new();
    document
        .save_to(&mut drawn)
        .map_err(|error| PadesError::Pdf(error.into()))?;
    let document = read(&drawn)?;
    Ok((drawn, document))
}
