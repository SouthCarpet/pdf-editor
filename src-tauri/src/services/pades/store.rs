//! Certificates and certificate stores of Windows. Nothing here reaches a
//! private key. Each handle has an owner that releases it.
use super::cms::is_der;
use super::PadesError;
use chrono::{DateTime, Utc};
use windows::core::{Error, PCWSTR};
use windows::Win32::Foundation::{ERROR_INVALID_PASSWORD, FILETIME};
use windows::Win32::Security::Cryptography::*;

/// The key of a `.pfx` goes to a CNG provider and stays in memory. With no
/// `PKCS12_NO_PERSIST_KEY` Windows writes it to the disk.
pub(super) const PFX_FLAGS: CRYPT_KEY_FLAGS =
    CRYPT_KEY_FLAGS(PKCS12_NO_PERSIST_KEY.0 | PKCS12_ALWAYS_CNG_KSP.0);

/// Owns one reference to a certificate of Windows. Never null.
pub(super) struct CertificateContext(*const CERT_CONTEXT);

impl CertificateContext {
    /// Takes over the reference that `context` holds.
    ///
    /// # Safety
    /// `context` is null or a certificate context that the caller owns.
    pub(super) unsafe fn from_owned(context: *const CERT_CONTEXT) -> Option<Self> {
        (!context.is_null()).then_some(Self(context))
    }

    pub(super) fn as_ptr(&self) -> *const CERT_CONTEXT {
        self.0
    }

    pub(super) fn der(&self) -> Vec<u8> {
        // SAFETY: the context is valid until `drop`, and Windows never
        // changes its bytes.
        unsafe {
            let context = &*self.0;
            let length = context.cbCertEncoded as usize;
            std::slice::from_raw_parts(context.pbCertEncoded, length).to_vec()
        }
    }

    /// True when Windows links the certificate to a private key. This reads
    /// two properties of the certificate and never the key.
    pub(super) fn names_a_key(&self) -> bool {
        self.has_stored_key() || self.has_property(CERT_KEY_CONTEXT_PROP_ID)
    }

    /// True when the certificate names a key container, which is how Windows
    /// marks a key on the disk or on a card.
    pub(super) fn has_stored_key(&self) -> bool {
        self.has_property(CERT_KEY_PROV_INFO_PROP_ID)
    }

    fn has_property(&self, property: u32) -> bool {
        let mut size = 0;
        // SAFETY: the call only asks for the size of the property.
        unsafe { CertGetCertificateContextProperty(self.0, property, None, &mut size) }.is_ok()
    }

    /// The name that Windows shows for the certificate, or for its issuer
    /// (`CERT_NAME_ISSUER_FLAG`). Empty when it has none.
    pub(super) fn name(&self, flags: u32) -> String {
        let name = |buffer: Option<&mut [u16]>| {
            // SAFETY: the certificate is valid, and the buffer lives until
            // the call returns.
            unsafe {
                CertGetNameStringW(self.0, CERT_NAME_SIMPLE_DISPLAY_TYPE, flags, None, buffer)
            }
        };
        let mut buffer = vec![0; name(None) as usize];
        let length = name(Some(&mut buffer)) as usize;
        // The length counts the zero at the end.
        String::from_utf16_lossy(&buffer[..length.saturating_sub(1)])
    }

    /// The first and the last moment of the certificate.
    pub(super) fn dates(&self) -> [DateTime<Utc>; 2] {
        // SAFETY: the context is valid, and so is the information in it.
        let info = unsafe { &*(*self.0).pCertInfo };
        [info.NotBefore, info.NotAfter].map(moment)
    }

    /// The certificate and the ones above it that `stores` hold. The walk
    /// reads the stores only, so it makes no network call.
    ///
    /// A certificate above that is not in the DER form ends the chain: a
    /// signature needs the one of the signer, and a changed copy helps nobody.
    pub(super) fn chain_in(&self, stores: &[&CertificateStore]) -> Vec<Vec<u8>> {
        let issuer_of = |subject: &Self| stores.iter().find_map(|store| store.issuer_of(subject));
        let mut chain = vec![self.der()];
        let mut above = issuer_of(self);
        while let Some(issuer) = above {
            let der = issuer.der();
            // Two certificates can sign each other.
            if chain.contains(&der) || !is_der(&der) {
                break;
            }
            chain.push(der);
            above = issuer_of(&issuer);
        }
        chain
    }
}

/// `FILETIME` counts steps of 100 ns from 1601.
fn moment(time: FILETIME) -> DateTime<Utc> {
    const MS_FROM_1601_TO_1970: i64 = 11_644_473_600_000;
    let steps = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    let ms = i64::try_from(steps / 10_000).unwrap_or(i64::MAX);
    DateTime::from_timestamp_millis(ms.saturating_sub(MS_FROM_1601_TO_1970))
        .unwrap_or(DateTime::<Utc>::MAX_UTC)
}

impl Drop for CertificateContext {
    fn drop(&mut self) {
        // SAFETY: this value owns the reference. The call cannot fail.
        let _ = unsafe { CertFreeCertificateContext(Some(self.0)) };
    }
}

/// Owns a certificate store: one in memory, or one of the user, read only.
pub(super) struct CertificateStore(HCERTSTORE);

impl CertificateStore {
    /// Takes over `store`, which the caller opened.
    pub(super) fn from_owned(store: HCERTSTORE) -> Self {
        Self(store)
    }

    /// The store `name` of the user, read only: Windows refuses each write
    /// and makes no store that is not there. A PC with no such store gives an
    /// error with `ERROR_FILE_NOT_FOUND`.
    pub(super) fn of_user(name: PCWSTR) -> windows::core::Result<Self> {
        let flags = CERT_OPEN_STORE_FLAGS(CERT_SYSTEM_STORE_CURRENT_USER)
            | CERT_STORE_READONLY_FLAG
            | CERT_STORE_OPEN_EXISTING_FLAG;
        // SAFETY: for this provider the last parameter is the name as text
        // with a zero at its end, and the call only reads it.
        let store = unsafe {
            CertOpenStore(
                CERT_STORE_PROV_SYSTEM_W,
                CERT_QUERY_ENCODING_TYPE(0),
                None,
                flags,
                Some(name.as_ptr().cast()),
            )
        };
        store.map(Self)
    }

    pub(super) fn from_pfx(pfx: &[u8], password: &str) -> Result<Self, PadesError> {
        let blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(pfx.len())
                .map_err(|e| PadesError::CertificateFile(Error::from(e)))?,
            pbData: pfx.as_ptr().cast_mut(),
        };
        let password: Vec<u16> = password.encode_utf16().chain([0]).collect();
        // SAFETY: the blob and the password live until the call returns, and
        // the call only reads them.
        let store = unsafe { PFXImportCertStore(&blob, PCWSTR(password.as_ptr()), PFX_FLAGS) };
        match store {
            Ok(store) => Ok(Self::from_owned(store)),
            Err(e) if e.code() == ERROR_INVALID_PASSWORD.to_hresult() => {
                Err(PadesError::WrongPassword)
            }
            Err(e) => Err(PadesError::CertificateFile(e)),
        }
    }

    /// Each certificate of the store.
    pub(super) fn certificates(&self) -> Vec<CertificateContext> {
        let mut found = Vec::new();
        let mut previous = None;
        loop {
            // SAFETY: the store is open. The call releases `previous`, which
            // no other value owns, and gives a new reference or null.
            let next = unsafe { CertEnumCertificatesInStore(self.0, previous) }.cast_const();
            // SAFETY: `next` is null or a valid certificate. The copy has a
            // reference of its own.
            let copy = unsafe {
                CertificateContext::from_owned(CertDuplicateCertificateContext(
                    (!next.is_null()).then_some(next),
                ))
            };
            let Some(copy) = copy else {
                return found;
            };
            found.push(copy);
            previous = Some(next);
        }
    }

    /// The certificate whose key signed `subject`. The name alone does not
    /// decide, because a renewed issuer keeps its name. `None` for a
    /// self-signed certificate.
    fn issuer_of(&self, subject: &CertificateContext) -> Option<CertificateContext> {
        let mut previous = None;
        loop {
            let mut checks = CERT_STORE_SIGNATURE_FLAG;
            // SAFETY: the store and `subject` are valid. The call releases
            // `previous`, which no other value owns, and gives a new
            // reference or null.
            let issuer = unsafe {
                CertGetIssuerCertificateFromStore(self.0, subject.as_ptr(), previous, &mut checks)
            };
            if issuer.is_null() {
                return None;
            }
            // Windows clears the bit of a check that passed.
            if checks & CERT_STORE_SIGNATURE_FLAG == 0 {
                // SAFETY: this reference has no other owner.
                return unsafe { CertificateContext::from_owned(issuer) };
            }
            previous = Some(issuer.cast_const());
        }
    }
}

impl Drop for CertificateStore {
    fn drop(&mut self) {
        // SAFETY: this value owns the store. With no flag, a certificate that
        // still has a reference stays valid.
        let _ = unsafe { CertCloseStore(Some(self.0), 0) };
    }
}
