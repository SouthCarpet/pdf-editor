//! A certificate store in memory and a record of what reaches a key, for the
//! tests of the list, the signature and its command. No test opens a store
//! of Windows, and no key is on the disk.
use super::super::key::{KeyCalls, WindowsKeys};
use super::super::store::CertificateContext;
use super::super::Certificates;
use super::identity::{store_with_keys, store_with_no_keys, Identity, Plan, ECDSA, RSA};
use super::*;
use std::cell::Cell;
use std::rc::Rc;
use windows::core::HRESULT;
use windows::Win32::Security::Cryptography::NCRYPT_KEY_HANDLE;

/// What a key does when it must sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum KeyMood {
    #[default]
    Signs,
    /// Windows gives this code in place of the key.
    DoesNotOpen(HRESULT),
    /// The key opens, and Windows gives this code in place of a signature.
    Refuses(HRESULT),
    /// It gives bytes that are no signature.
    SignsWrong,
}

/// A forwarding fake: it passes the calls to Windows and counts them.
#[derive(Default)]
pub(crate) struct KeyLog {
    pub mood: Cell<KeyMood>,
    pub opened: Cell<u32>,
    pub signed: Cell<u32>,
    pub owner: Cell<Option<OwnerWindow>>,
}

impl KeyCalls for KeyLog {
    fn open(
        &self,
        certificate: &CertificateContext,
        owner: Option<OwnerWindow>,
    ) -> windows::core::Result<NCRYPT_KEY_HANDLE> {
        self.opened.set(self.opened.get() + 1);
        self.owner.set(owner);
        if let KeyMood::DoesNotOpen(code) = self.mood.get() {
            return Err(code.into());
        }
        // The window of a test does not exist.
        WindowsKeys.open(certificate, None)
    }

    fn sign(
        &self,
        key: NCRYPT_KEY_HANDLE,
        kind: KeyKind,
        hash: &[u8; 32],
        signature: &mut [u8],
    ) -> windows::core::Result<usize> {
        self.signed.set(self.signed.get() + 1);
        if let KeyMood::Refuses(code) = self.mood.get() {
            return Err(code.into());
        }
        let length = WindowsKeys.sign(key, kind, hash, signature)?;
        if self.mood.get() == KeyMood::SignsWrong {
            signature[length / 2] ^= 1;
        }
        Ok(length)
    }
}

/// The certificates of an invented user, and the record of their keys.
pub(crate) struct Shelf {
    pub certificates: Certificates,
    pub keys: Rc<KeyLog>,
}

impl Shelf {
    pub(in crate::services::pades) fn of(identities: &[&Identity]) -> Self {
        Self::with_authorities(identities, &[])
    }

    pub(in crate::services::pades) fn with_authorities(
        mine: &[&Identity],
        above: &[&Identity],
    ) -> Self {
        let keys = Rc::new(KeyLog::default());
        let certificates = Certificates::new(
            Some(store_with_keys(mine)),
            Some(store_with_no_keys(above)),
            Rc::clone(&keys) as Rc<dyn KeyCalls>,
        );
        Self { certificates, keys }
    }

    /// One RSA and one ECDSA certificate, one that is out of date and one
    /// that cannot sign.
    pub(crate) fn full() -> Self {
        let plan = |name, years| Plan { name, years, ..RSA };
        Self::of(&[
            &Identity::self_signed(&RSA),
            &Identity::self_signed(&ECDSA),
            &Identity::self_signed(&plan("CN=Test Old", (2020, 2021))),
            &Identity::self_signed(&plan("CN=Test PSS", (2020, 2050))).with_a_pss_key(),
        ])
    }

    /// The hash of the certificate with this name.
    pub(crate) fn hash(&self, name: &str) -> String {
        let list = self.certificates.list(Utc::now());
        let found = list.into_iter().find(|entry| entry.name == name);
        found.expect("the shelf holds the name").hash
    }
}
