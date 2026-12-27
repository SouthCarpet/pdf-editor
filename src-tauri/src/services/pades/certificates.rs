//! The certificates of the user that can sign (plan 177 A5, controller calls
//! 33 to 36).
//!
//! The list reads certificates and their properties only. A key opens in
//! `SigningCertificate::sign_hash` and nowhere else, so the list never makes
//! Windows or a card ask for a PIN.
use super::cms::{date_of, problem_of, CertificateDate, CertificateProblem};
use super::key::{KeyCalls, OwnerWindow, SigningCertificate, WindowsKeys};
use super::store::{CertificateContext, CertificateStore};
use super::PadesError;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::Security::Cryptography::CERT_NAME_ISSUER_FLAG;

/// The longest name that the app shows, in characters.
const MAX_NAME: usize = 160;

/// One certificate as the user sees it. The names are texts from the
/// certificate. They prove nothing about a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CertificateInfo {
    /// SHA-256 of the certificate. The signature finds it by this.
    pub hash: String,
    /// Empty when the certificate names nobody.
    pub name: String,
    pub issuer: String,
    pub starts_at_ms: i64,
    pub ends_at_ms: i64,
    pub date: CertificateDate,
    /// Why it cannot be chosen.
    pub problem: Option<CertificateProblem>,
}

/// The stores that the app reads. A store that this PC does not have is
/// `None`.
pub struct Certificates {
    my: Option<CertificateStore>,
    /// The certificates between one of `my` and its root.
    authorities: Option<CertificateStore>,
    keys: Rc<dyn KeyCalls>,
}

impl Certificates {
    /// The stores "MY" and "CA" of the Windows user, read only.
    pub fn of_user() -> Result<Self, PadesError> {
        let [my, authorities] = [w!("MY"), w!("CA")].map(user_store);
        Ok(Self::new(my?, authorities?, Rc::new(WindowsKeys)))
    }

    pub(super) fn new(
        my: Option<CertificateStore>,
        authorities: Option<CertificateStore>,
        keys: Rc<dyn KeyCalls>,
    ) -> Self {
        Self {
            my,
            authorities,
            keys,
        }
    }

    /// Each certificate that Windows links to a key: first those that can
    /// sign today, then those out of date, then those that cannot sign.
    pub fn list(&self, now: DateTime<Utc>) -> Vec<CertificateInfo> {
        let certificates = self.with_a_key();
        let mut list: Vec<_> = certificates.iter().map(|c| describe(c, now)).collect();
        let mut seen = HashSet::new();
        list.retain(|certificate| seen.insert(certificate.hash.clone()));
        list.sort_by_cached_key(|certificate| {
            (
                certificate.problem.is_some(),
                certificate.date != CertificateDate::Valid,
                certificate.name.to_lowercase(),
                Reverse(certificate.ends_at_ms),
            )
        });
        list
    }

    /// The certificate with the SHA-256 hash `hash`, and no other one. Its
    /// key opens at the signature. A window of Windows belongs to `owner`.
    pub fn signing_certificate(
        &self,
        hash: &str,
        owner: Option<OwnerWindow>,
    ) -> Result<SigningCertificate, PadesError> {
        let mut certificates = self.with_a_key().into_iter();
        let certificate = certificates
            .find(|certificate| hash_of(&certificate.der()) == hash)
            .ok_or(PadesError::CertificateGone)?;
        if let Some(problem) = problem_of(&certificate.der()) {
            return Err(PadesError::CertificateUnusable(problem));
        }
        let stores: Vec<_> = self.my.iter().chain(&self.authorities).collect();
        let keys = Rc::clone(&self.keys);
        Ok(SigningCertificate::new(certificate, &stores, keys, owner))
    }

    fn with_a_key(&self) -> Vec<CertificateContext> {
        let all = self.my.iter().flat_map(CertificateStore::certificates);
        all.filter(CertificateContext::names_a_key).collect()
    }
}

fn user_store(name: PCWSTR) -> Result<Option<CertificateStore>, PadesError> {
    match CertificateStore::of_user(name) {
        Ok(store) => Ok(Some(store)),
        Err(error) if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
        Err(error) => Err(PadesError::Store(error)),
    }
}

fn describe(certificate: &CertificateContext, now: DateTime<Utc>) -> CertificateInfo {
    let der = certificate.der();
    let dates = certificate.dates();
    CertificateInfo {
        hash: hash_of(&der),
        name: one_line(&certificate.name(0)),
        issuer: one_line(&certificate.name(CERT_NAME_ISSUER_FLAG)),
        starts_at_ms: dates[0].timestamp_millis(),
        ends_at_ms: dates[1].timestamp_millis(),
        date: date_of(dates, now),
        problem: problem_of(&der),
    }
}

fn hash_of(der: &[u8]) -> String {
    let hash = Sha256::digest(der);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Anybody can write a name into a certificate. It stays on one line, it does
/// not turn the direction of the text beside it, and it has an end.
fn one_line(name: &str) -> String {
    let visible: String = name
        .chars()
        .filter(|letter| !is_hidden_mark(*letter))
        .map(|letter| if is_break(letter) { ' ' } else { letter })
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    let line = words.join(" ");
    if line.chars().count() <= MAX_NAME {
        return line;
    }
    let start: String = line.chars().take(MAX_NAME - 1).collect();
    format!("{}\u{2026}", start.trim_end())
}

/// Control characters, and the separators of lines and paragraphs.
fn is_break(letter: char) -> bool {
    letter.is_control() || matches!(letter, '\u{2028}' | '\u{2029}')
}

/// Marks with no width: the ones that set the direction of the text (Unicode
/// UAX #9, 2.1 to 2.6) and the ones that hide between letters.
fn is_hidden_mark(letter: char) -> bool {
    matches!(letter,
        '\u{061C}' | '\u{180E}' | '\u{200B}' | '\u{200E}' | '\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

#[cfg(test)]
#[path = "certificates_tests.rs"]
mod tests;
