//! A certificate and its private key in Windows CNG. The app asks Windows to
//! sign a hash and never reads the key.
//!
//! A key can ask its user for a PIN, so `KeyCalls` holds the only two calls
//! that reach one. Everything else reads the certificate alone.
use super::cms::{date_of, CertificateDate, KeyKind};
use super::store::{CertificateContext, CertificateStore};
use super::PadesError;
use chrono::{DateTime, Utc};
use std::ffi::c_void;
use std::rc::Rc;
use windows::core::{w, Error, HRESULT};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;

/// The bytes of a signature of an RSA key with 16384 bits, the largest of CNG.
const MAX_SIGNATURE: usize = 2048;

/// The window of the app. A window of Windows for a key opens on top of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerWindow(pub isize);

/// The two calls to Windows that reach a private key. Each one can open a
/// window of Windows.
pub(super) trait KeyCalls {
    /// The handle of the key. `certificate` owns it and releases it.
    fn open(
        &self,
        certificate: &CertificateContext,
        owner: Option<OwnerWindow>,
    ) -> windows::core::Result<NCRYPT_KEY_HANDLE>;

    /// Signs `hash` into `signature` and gives the length of the signature.
    fn sign(
        &self,
        key: NCRYPT_KEY_HANDLE,
        kind: KeyKind,
        hash: &[u8; 32],
        signature: &mut [u8],
    ) -> windows::core::Result<usize>;
}

pub(super) struct WindowsKeys;

impl KeyCalls for WindowsKeys {
    /// `CRYPT_ACQUIRE_CACHE_FLAG` makes the certificate the owner of the
    /// handle. Without it Windows does not find a key that is only in memory.
    fn open(
        &self,
        certificate: &CertificateContext,
        owner: Option<OwnerWindow>,
    ) -> windows::core::Result<NCRYPT_KEY_HANDLE> {
        let mut flags = CRYPT_ACQUIRE_CACHE_FLAG
            | CRYPT_ACQUIRE_ONLY_NCRYPT_KEY_FLAG
            | CRYPT_ACQUIRE_COMPARE_KEY_FLAG;
        if owner.is_some() {
            flags |= CRYPT_ACQUIRE_WINDOW_HANDLE_FLAG;
        }
        let window = owner.map(|OwnerWindow(handle)| HWND(handle as *mut c_void));
        let mut handle = HCRYPTPROV_OR_NCRYPT_KEY_HANDLE::default();
        // SAFETY: the certificate is valid, and `window` and `handle` live
        // until the call returns. The second flag makes it a CNG handle.
        unsafe {
            CryptAcquireCertificatePrivateKey(
                certificate.as_ptr(),
                flags,
                window.as_ref().map(|window| (&raw const *window).cast()),
                &mut handle,
                None,
                None,
            )
        }?;
        Ok(NCRYPT_KEY_HANDLE(handle.0))
    }

    fn sign(
        &self,
        key: NCRYPT_KEY_HANDLE,
        kind: KeyKind,
        hash: &[u8; 32],
        signature: &mut [u8],
    ) -> windows::core::Result<usize> {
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
        let mut length = 0;
        // SAFETY: the caller keeps the key open, and the padding and both
        // buffers live until the call returns.
        unsafe { NCryptSignHash(key, padding, hash, Some(signature), &mut length, flags) }?;
        Ok(length as usize)
    }
}

/// A certificate that can sign.
pub struct SigningCertificate {
    context: CertificateContext,
    /// DER, the signer first.
    pub(super) chain: Vec<Vec<u8>>,
    pub(super) keys: Rc<dyn KeyCalls>,
    owner: Option<OwnerWindow>,
}

impl SigningCertificate {
    /// The certificate with a private key in the bytes of a `.pfx` file.
    /// Nothing goes into a certificate store or a key folder of Windows.
    pub fn from_pfx(pfx: &[u8], password: &str) -> Result<Self, PadesError> {
        Self::in_memory(&CertificateStore::from_pfx(pfx, password)?)
    }

    /// The certificate of `store` whose key is in memory only.
    pub(super) fn in_memory(store: &CertificateStore) -> Result<Self, PadesError> {
        let mut certificates = store.certificates().into_iter();
        let context = certificates
            .find(CertificateContext::names_a_key)
            .ok_or(PadesError::NoKey)?;
        if context.has_stored_key() {
            return Err(PadesError::KeyWasStored);
        }
        Ok(Self::new(context, &[store], Rc::new(WindowsKeys), None))
    }

    /// `stores` give the certificates above `context`.
    pub(super) fn new(
        context: CertificateContext,
        stores: &[&CertificateStore],
        keys: Rc<dyn KeyCalls>,
        owner: Option<OwnerWindow>,
    ) -> Self {
        let chain = context.chain_in(stores);
        Self {
            context,
            chain,
            keys,
            owner,
        }
    }

    pub(super) fn chain(&self) -> &[Vec<u8>] {
        &self.chain
    }

    /// A certificate that is out of date signs all the same.
    pub fn date(&self, now: DateTime<Utc>) -> CertificateDate {
        date_of(self.context.dates(), now)
    }

    /// The signature of the SHA-256 hash `hash`, as CNG gives it.
    ///
    /// The key signs one time with a large buffer. A call that asks for the
    /// size first could ask the user for the PIN of a card two times.
    pub(super) fn sign_hash(&self, kind: KeyKind, hash: &[u8; 32]) -> Result<Vec<u8>, PadesError> {
        let key = self
            .keys
            .open(&self.context, self.owner)
            .map_err(key_error)?;
        let mut signature = vec![0; MAX_SIGNATURE];
        let length = self
            .keys
            .sign(key, kind, hash, &mut signature)
            .map_err(key_error)?;
        signature.truncate(length);
        Ok(signature)
    }
}

/// The user closed a window of Windows. The codes and their texts are in
/// `winerror.h` of the Windows SDK. "The action was cancelled by the user"
/// stands for the first two of them.
pub(super) const CANCELLED: [HRESULT; 4] = [
    NTE_USER_CANCELLED,
    SCARD_W_CANCELLED_BY_USER,
    SCARD_E_CANCELLED,
    ERROR_CANCELLED.to_hresult(),
];

/// The key is not there now: no card, no reader, no service for cards, or a
/// key that somebody deleted (`winerror.h`).
pub(super) const KEY_IS_AWAY: [HRESULT; 9] = [
    SCARD_E_NO_SMARTCARD,
    SCARD_W_REMOVED_CARD,
    SCARD_E_NO_READERS_AVAILABLE,
    SCARD_E_READER_UNAVAILABLE,
    SCARD_E_NO_SERVICE,
    SCARD_E_SERVICE_STOPPED,
    NTE_BAD_KEYSET,
    NTE_NO_KEY,
    CRYPT_E_NO_KEY_PROPERTY,
];

fn key_error(error: Error) -> PadesError {
    if CANCELLED.contains(&error.code()) {
        PadesError::Cancelled
    } else if KEY_IS_AWAY.contains(&error.code()) {
        PadesError::KeyAway
    } else {
        PadesError::KeyRefused(error)
    }
}
