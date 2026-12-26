//! The certificate signature: PAdES B-B (plan 177 A5, spec 6.5).
//!
//! `sign_pades_bb` appends one incremental update to a PDF and signs the
//! result with a key in Windows CNG. The parts:
//! - `append`: the update, its `/ByteRange` and the place of the signature;
//! - `cms`: the detached CMS that goes into `/Contents`;
//! - `key`: the certificate and its key, which stays in Windows.
//!
//! The signature is the last write: the file is complete in memory before it
//! goes to disk in one step, and the input never changes.
//!
//! Sources: ETSI EN 319 142-1 V1.2.1 (clause 6.3, table 1), ISO 32000-1
//! (7.5.6 and 12.8), RFC 5652 and RFC 5035.

mod append;
mod cms;
mod key;
#[cfg(test)]
#[path = "pades/pades_tests.rs"]
pub(crate) mod tests;

pub use cms::CertificateDate;
pub use key::SigningCertificate;

use crate::services::pdf_guard::load_guarded_bytes;
use crate::util::atomic_write::{write_replace, SaveError};
use chrono::{DateTime, Utc};
use std::path::Path;

/// Why a file was not signed. No variant leaves an output file behind.
#[derive(Debug, thiserror::Error)]
pub enum PadesError {
    #[error("the signed copy must have another name than the document")]
    SamePath,
    #[error("the document cannot be read: {0}")]
    Read(SaveError),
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
    #[error("the key refused to sign: {0}")]
    KeyRefused(windows::core::Error),
    #[error("the certificate or the signature has a wrong form: {0}")]
    Encoding(#[from] der::Error),
    /// An embedded copy would differ from the certificate that was signed.
    #[error("the certificate is not in the DER form")]
    CertificateNotDer,
    #[error("the signature needs {needed} bytes and has a place for {reserved}")]
    TooLarge { needed: usize, reserved: usize },
    #[error("the signed copy cannot be written: {0}")]
    Save(#[from] SaveError),
}

/// What the caller tells the user about a signature that was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signed {
    /// A certificate that is out of date signs all the same.
    pub certificate: CertificateDate,
}

/// Signs the PDF at `input` with `certificate` and writes the signed copy to
/// `output`. The input keeps every byte; on an error `output` stays as it was.
pub fn sign_pades_bb(
    input: &Path,
    output: &Path,
    certificate: &SigningCertificate,
) -> Result<Signed, PadesError> {
    let room = cms::room_for(certificate.chain());
    sign_at(input, output, certificate, Utc::now(), room)
}

/// `room` is the number of bytes that the file keeps for the CMS.
fn sign_at(
    input: &Path,
    output: &Path,
    certificate: &SigningCertificate,
    now: DateTime<Utc>,
    room: usize,
) -> Result<Signed, PadesError> {
    if is_same_file(input, output) {
        return Err(PadesError::SamePath);
    }
    let bytes = std::fs::read(input).map_err(|e| PadesError::Read(e.into()))?;
    let document = load_guarded_bytes(&bytes, input)?;
    let prepared = append::prepare(bytes, document, now, room)?;
    let signature = cms::detached_signature(certificate, &prepared.digest())?;
    let signed_file = prepared.finish(&signature)?;
    write_replace(output, &signed_file)?;
    Ok(Signed {
        certificate: cms::date_state(certificate.chain(), now)?,
    })
}

/// True when both paths lead to one file that exists.
fn is_same_file(input: &Path, output: &Path) -> bool {
    match (input.canonicalize(), output.canonicalize()) {
        (Ok(input), Ok(output)) => input == output,
        _ => false,
    }
}
