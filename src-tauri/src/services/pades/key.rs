//! A certificate and its private key in Windows CNG. The app asks Windows to
//! sign a hash and never reads the key. Each handle has an owner that
//! releases it.
use super::cms::KeyKind;
use super::PadesError;
use std::ffi::c_void;
use windows::core::{w, Error, PCWSTR};
use windows::Win32::Foundation::ERROR_INVALID_PASSWORD;
use windows::Win32::Security::Cryptography::*;

/// The key of a `.pfx` goes to a CNG provider and stays in memory. With no
/// `PKCS12_NO_PERSIST_KEY` Windows writes it to the disk.
pub(super) const PFX_FLAGS: CRYPT_KEY_FLAGS =
    CRYPT_KEY_FLAGS(PKCS12_NO_PERSIST_KEY.0 | PKCS12_ALWAYS_CNG_KSP.0);
/// The bytes of a signature of an RSA key with 16384 bits, the largest of CNG.
const MAX_SIGNATURE: usize = 2048;

/// A certificate that can sign.
pub struct SigningCertificate {
    context: CertificateContext,
    /// DER, the signer first.
    chain: Vec<Vec<u8>>,
}

impl SigningCertificate {
    /// The certificate with a private key in the bytes of a `.pfx` file.
    /// Nothing goes into a certificate store or a key folder of Windows.
    pub fn from_pfx(pfx: &[u8], password: &str) -> Result<Self, PadesError> {
        Self::in_memory(&CertificateStore::from_pfx(pfx, password)?)
    }

    /// The certificate of `store` whose key is in memory only.
    pub(super) fn in_memory(store: &CertificateStore) -> Result<Self, PadesError> {
        let context = store.certificate_with_key().ok_or(PadesError::NoKey)?;
        if context.has_stored_key() {
            return Err(PadesError::KeyWasStored);
        }
        Ok(Self::new(context, store))
    }

    /// `store` gives the certificates above `context`.
    pub(super) fn new(context: CertificateContext, store: &CertificateStore) -> Self {
        let chain = store.chain_of(&context);
        Self { context, chain }
    }

    pub(super) fn chain(&self) -> &[Vec<u8>] {
        &self.chain
    }

    /// The signature of the SHA-256 hash `hash`, as CNG gives it.
    pub(super) fn sign_hash(&self, kind: KeyKind, hash: &[u8; 32]) -> Result<Vec<u8>, PadesError> {
        let key = key_of(&self.context).map_err(PadesError::KeyRefused)?;
        let padding = BCRYPT_PKCS1_PADDING_INFO {
            pszAlgId: w!("SHA256"),
        };
        let (padding, flags) = match kind {
            KeyKind::Rsa => (
                Some(&raw const padding as *const c_void),
                NCRYPT_PAD_PKCS1_FLAG,
            ),
            KeyKind::EcdsaP256 => (None, NCRYPT_FLAGS(0)),
        };
        // One call with a large buffer: a call that asks for the size first
        // could ask the user for the PIN of a card two times.
        let mut signature = vec![0; MAX_SIGNATURE];
        let mut length = 0;
        // SAFETY: `self.context` keeps the key open, and the padding and both
        // buffers live until the call returns.
        unsafe { NCryptSignHash(key, padding, hash, Some(&mut signature), &mut length, flags) }
            .map_err(PadesError::KeyRefused)?;
        signature.truncate(length as usize);
        Ok(signature)
    }
}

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

    fn der(&self) -> Vec<u8> {
        // SAFETY: the context is valid until `drop`, and Windows never
        // changes its bytes.
        unsafe {
            let context = &*self.0;
            let length = context.cbCertEncoded as usize;
            std::slice::from_raw_parts(context.pbCertEncoded, length).to_vec()
        }
    }

    /// True when the certificate names a key container, which is how Windows
    /// marks a key that it wrote to the disk.
    fn has_stored_key(&self) -> bool {
        let mut size = 0;
        // SAFETY: the call only asks for the size of the property.
        unsafe {
            CertGetCertificateContextProperty(self.0, CERT_KEY_PROV_INFO_PROP_ID, None, &mut size)
        }
        .is_ok()
    }
}

impl Drop for CertificateContext {
    fn drop(&mut self) {
        // SAFETY: this value owns the reference. The call cannot fail.
        let _ = unsafe { CertFreeCertificateContext(Some(self.0)) };
    }
}

/// Owns a certificate store in memory.
pub(super) struct CertificateStore(HCERTSTORE);

impl CertificateStore {
    /// Takes over `store`, which the caller opened.
    pub(super) fn from_owned(store: HCERTSTORE) -> Self {
        Self(store)
    }

    fn from_pfx(pfx: &[u8], password: &str) -> Result<Self, PadesError> {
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

    /// The first certificate that gives its key. `CERT_FIND_HAS_PRIVATE_KEY`
    /// does not find a key that is only in memory.
    fn certificate_with_key(&self) -> Option<CertificateContext> {
        let mut previous = None;
        loop {
            // SAFETY: the store is open. The call releases `previous`, which
            // no other value owns, and gives a new reference or null.
            let next = unsafe { CertEnumCertificatesInStore(self.0, previous) };
            // SAFETY: `next` is null or a valid certificate. The copy has a
            // reference of its own.
            let certificate = unsafe {
                CertificateContext::from_owned(CertDuplicateCertificateContext(
                    (!next.is_null()).then_some(next.cast_const()),
                ))
            }?;
            if key_of(&certificate).is_ok() {
                // SAFETY: the walk ends here, so this releases its reference.
                drop(unsafe { CertificateContext::from_owned(next) });
                return Some(certificate);
            }
            previous = Some(next.cast_const());
        }
    }

    /// The certificate and the ones above it that this store holds. The walk
    /// reads the store only, so it makes no network call.
    fn chain_of(&self, signer: &CertificateContext) -> Vec<Vec<u8>> {
        let mut chain = vec![signer.der()];
        let mut above = self.issuer_of(signer);
        while let Some(issuer) = above {
            let der = issuer.der();
            // Two certificates can sign each other.
            if chain.contains(&der) {
                break;
            }
            chain.push(der);
            above = self.issuer_of(&issuer);
        }
        chain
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

/// The CNG handle of the private key. `certificate` owns the handle and
/// releases it with its last reference (`CRYPT_ACQUIRE_CACHE_FLAG`). Without
/// that flag Windows does not find a key that is only in memory.
fn key_of(certificate: &CertificateContext) -> windows::core::Result<NCRYPT_KEY_HANDLE> {
    let mut handle = HCRYPTPROV_OR_NCRYPT_KEY_HANDLE::default();
    // SAFETY: the certificate is valid, and `handle` lives until the call
    // returns. The second flag makes it a CNG handle.
    unsafe {
        CryptAcquireCertificatePrivateKey(
            certificate.as_ptr(),
            CRYPT_ACQUIRE_CACHE_FLAG
                | CRYPT_ACQUIRE_ONLY_NCRYPT_KEY_FLAG
                | CRYPT_ACQUIRE_COMPARE_KEY_FLAG,
            None,
            &mut handle,
            None,
            None,
        )
    }?;
    Ok(NCRYPT_KEY_HANDLE(handle.0))
}
