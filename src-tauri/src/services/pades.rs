//! The certificate signature: PAdES B-B (plan 177 A5, spec 6.5).
//!
//! `sign_pades_bb` appends one incremental update to a PDF and signs the
//! result with a key in Windows CNG. The parts:
//! - `form_looks`: the looks of a form that asks its reader to draw them;
//! - `append`: the update, its `/ByteRange` and the place of the signature;
//! - `cms`: the detached CMS that goes into `/Contents`;
//! - `store`: certificates and stores of Windows, with no way to a key;
//! - `key`: the key, which stays in Windows;
//! - `certificates`: the list of the user and the choice from it.
//!
//! The signature is the last write: the file is complete in memory, and the
//! check of `signature_check` has read it, before it goes to disk in one step.
//!
//! Sources: ETSI EN 319 142-1 V1.2.1 (clause 6.3, table 1), ISO 32000-1
//! (7.5.6 and 12.8), RFC 5652 and RFC 5035.

mod append;
mod certificates;
mod cms;
mod form_looks;
mod key;
mod store;
#[cfg(test)]
#[path = "pades/pades_tests.rs"]
pub(crate) mod tests;

pub use certificates::{CertificateInfo, Certificates};
pub use cms::{CertificateDate, CertificateProblem};
pub use key::{OwnerWindow, SigningCertificate};

use crate::error::AppError;
use crate::services::flatten::asks_for_looks;
use crate::services::pdf_guard::load_even_locked_bytes;
use crate::services::signature_check::{is_covered, state_of, SignatureState};
use crate::util::atomic_write::{write_replace, SaveError};
use chrono::{DateTime, Utc};
use lopdf::Document;
use std::path::Path;

/// Why a file was not signed. No variant leaves an output file behind.
#[derive(Debug, thiserror::Error)]
pub enum PadesError {
    #[error("the document is not a PDF that can be read: {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("the PDF is encrypted")]
    Encrypted,
    #[error("the PDF has no page")]
    NoPage,
    /// The structure is legal or readable, but an append to it is not safe.
    #[error("the PDF cannot take a signature: {0}")]
    Structure(&'static str),
    #[error("the author of the PDF certified it and allows no change")]
    ChangesForbidden,
    #[error("the password of the certificate file is wrong")]
    WrongPassword,
    #[error("the certificate file cannot be read: {0}")]
    CertificateFile(windows::core::Error),
    #[error("the certificate has no private key")]
    NoKey,
    /// The key of a certificate file must stay in memory.
    #[error("Windows stored the key of the certificate file")]
    KeyWasStored,
    #[error("a key of this kind cannot sign (only RSA and ECDSA P-256)")]
    UnsupportedKey,
    #[error("the certificate store cannot be read: {0}")]
    Store(windows::core::Error),
    /// The certificate that the user chose is not in the store any more.
    #[error("the certificate is not there")]
    CertificateGone,
    #[error("the certificate cannot sign: {0:?}")]
    CertificateUnusable(CertificateProblem),
    #[error("the certificate is out of date, and the user did not agree")]
    OutOfDate,
    /// The user closed the window of Windows, or left the action.
    #[error("cancelled")]
    Cancelled,
    /// The card is out, or somebody deleted the key.
    #[error("the key is not there")]
    KeyAway,
    #[error("the key refused to sign: {0}")]
    KeyRefused(windows::core::Error),
    #[error("the certificate or the signature has a wrong form: {0}")]
    Encoding(#[from] der::Error),
    /// An embedded copy would differ from the certificate that was signed.
    #[error("the certificate is not in the DER form")]
    CertificateNotDer,
    /// An older signature of the file is broken or cannot be checked, so no
    /// new one makes the file whole.
    #[error("an older signature of the document is not right")]
    OlderSignature,
    /// The form asks its reader to draw the fields again. Adobe Reader then
    /// shows no signature, and new looks would break the older signature.
    #[error("the form asks for new looks, and an older signature allows none")]
    FormAsksForLooks,
    /// The look of a form field was not written, for example because no font
    /// has its letters.
    #[error("the look of a form field: {0}")]
    FormLook(Box<AppError>),
    #[error("the check of the signed copy says {0:?}")]
    NotProved(Option<SignatureState>),
    #[error("the signature needs {needed} bytes and has a place for {reserved}")]
    TooLarge { needed: usize, reserved: usize },
    #[error("the signed copy cannot be written: {0}")]
    Save(#[from] SaveError),
}

/// What the signatures that the document already has must be in the copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OlderSignatures {
    StayRight,
    /// The user agreed that the edits in the document break them.
    MayBeBroken,
}

/// One signature.
pub struct Signing<'a> {
    pub certificate: &'a SigningCertificate,
    pub older: OlderSignatures,
    /// Asked after the key has signed, right before the file appears.
    pub is_cancelled: &'a dyn Fn() -> bool,
}

/// Signs the PDF `document` and writes the signed copy to `output`. On an
/// error `output` stays as it was, and a key was asked at most one time.
pub fn sign_pades_bb(
    document: Vec<u8>,
    output: &Path,
    signing: &Signing,
) -> Result<(), PadesError> {
    let room = cms::room_for(signing.certificate.chain());
    sign_at(document, output, signing, Utc::now(), room)
}

/// `room` is the number of bytes that the file keeps for the CMS.
fn sign_at(
    bytes: Vec<u8>,
    output: &Path,
    signing: &Signing,
    now: DateTime<Utc>,
    room: usize,
) -> Result<(), PadesError> {
    let document = read(&bytes)?;
    let (bytes, document) = form_looks::written(bytes, document, signing.older)?;
    let prepared = append::prepare(bytes, document, signing.older, now, room)?;
    let signature = cms::detached_signature(signing.certificate, &prepared.digest())?;
    let signed_file = prepared.finish(&signature)?;
    prove(&signed_file, signing.older)?;
    if (signing.is_cancelled)() {
        return Err(PadesError::Cancelled);
    }
    Ok(write_replace(output, &signed_file)?)
}

fn read(bytes: &[u8]) -> lopdf::Result<Document> {
    load_even_locked_bytes(bytes, Path::new("the document to sign"))
}

/// Reads the finished file again, before it is on the disk (controller call
/// 39): a key that gives a wrong signature leaves no file.
///
/// Edits in a signed document break its older signature, and the user agreed
/// to that. Then the new signature alone must be right for the whole file.
///
/// No path writes a signed form that a reader changes at the opening
/// (controller call 44).
fn prove(signed_file: &[u8], older: OlderSignatures) -> Result<(), PadesError> {
    let document = read(signed_file)?;
    if asks_for_looks(&document) {
        return Err(PadesError::FormAsksForLooks);
    }
    let state = state_of(&document, signed_file);
    let is_proved = match older {
        OlderSignatures::StayRight => state == Some(SignatureState::Unchanged),
        OlderSignatures::MayBeBroken => is_covered(&document, signed_file),
    };
    if is_proved {
        Ok(())
    } else {
        Err(PadesError::NotProved(state))
    }
}
