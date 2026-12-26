//! Certificates for the tests. Each key is an ephemeral CNG key: it has no
//! name, so Windows writes nothing to the disk ("this function will create
//! an ephemeral key that is not persisted", NCryptCreatePersistedKey).
use super::cms::KeyKind;
use super::key::{CertificateContext, CertificateStore};
use super::SigningCertificate;
use der::asn1::BitString;
use der::{Decode, Encode};
use sha2::{Digest, Sha256};
use std::ffi::c_void;
use windows::core::{w, HSTRING, PCWSTR, PSTR, PWSTR};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Security::Cryptography::*;
use x509_cert::Certificate;

pub(super) const PASSWORD: &str = "heslo ľščť 1";

/// The name and the time of a test certificate.
pub(super) struct Plan {
    pub name: &'static str,
    pub kind: KeyKind,
    pub years: (u16, u16),
}

pub(super) const RSA: Plan = Plan {
    name: "CN=Test RSA",
    kind: KeyKind::Rsa,
    years: (2020, 2050),
};
pub(super) const ECDSA: Plan = Plan {
    name: "CN=Test ECDSA",
    kind: KeyKind::EcdsaP256,
    years: (2020, 2050),
};

/// A certificate in memory with the handle of its key.
pub(super) struct Identity {
    context: CertificateContext,
    key: NCRYPT_KEY_HANDLE,
}

impl Identity {
    /// A certificate that its own key signed.
    pub(super) fn self_signed(plan: &Plan) -> Self {
        let key = ephemeral_key(plan.kind, NCRYPT_ALLOW_ALL_USAGES);
        let context = certificate_for(key, plan, CERT_CREATE_SELFSIGN_NO_KEY_INFO);
        Self { context, key }
    }

    /// A certificate whose RSA key may decrypt and may not sign.
    pub(super) fn that_may_not_sign() -> Self {
        let key = ephemeral_key(KeyKind::Rsa, NCRYPT_ALLOW_DECRYPT_FLAG);
        let flags = CERT_CREATE_SELFSIGN_FLAGS(
            CERT_CREATE_SELFSIGN_NO_KEY_INFO.0 | CERT_CREATE_SELFSIGN_NO_SIGN.0,
        );
        let context = certificate_for(key, &RSA, flags);
        Self { context, key }
    }

    /// `self` with a certificate that the RSA key of `issuer` signed.
    pub(super) fn issued_by(self, issuer: &Identity) -> Self {
        let mut certificate = Certificate::from_der(&self.der()).unwrap();
        let above = Certificate::from_der(&issuer.der()).unwrap();
        certificate.tbs_certificate.issuer = above.tbs_certificate.subject;
        let algorithm = above.signature_algorithm;
        certificate.tbs_certificate.signature = algorithm.clone();
        certificate.signature_algorithm = algorithm;
        let hash = Sha256::digest(certificate.tbs_certificate.to_der().unwrap());
        certificate.signature = BitString::from_bytes(&rsa_signature(issuer.key, &hash)).unwrap();
        let der = certificate.to_der().unwrap();
        // SAFETY: the bytes live until the call returns; the result is owned.
        let context = unsafe {
            CertificateContext::from_owned(CertCreateCertificateContext(X509_ASN_ENCODING, &der))
        };
        Self {
            context: context.expect("Windows reads the certificate"),
            key: self.key,
        }
    }

    pub(super) fn der(&self) -> Vec<u8> {
        self.certificate().chain()[0].clone()
    }

    /// The certificate with its key, and no file in between.
    pub(super) fn certificate(&self) -> SigningCertificate {
        // SAFETY: a second reference to a valid context.
        let copy = unsafe {
            CertificateContext::from_owned(CertDuplicateCertificateContext(Some(
                self.context.as_ptr(),
            )))
        };
        let copy = copy.unwrap();
        set_key(&copy, self.key);
        SigningCertificate::new(copy, &empty_store())
    }

    /// A store that holds the certificate with its key, and that names the
    /// container `Not there` for the key. Windows marks a key that it wrote
    /// to the disk like this. The container does not exist, and this call
    /// does not make it.
    pub(super) fn store_that_names_a_container(&self) -> CertificateStore {
        let (store, handle) = memory_store();
        let added = add_to(handle, &self.context);
        set_key(&added, self.key);
        let name = PWSTR(w!("Not there").0.cast_mut());
        let info = CRYPT_KEY_PROV_INFO {
            pwszContainerName: name,
            pwszProvName: name,
            ..Default::default()
        };
        // SAFETY: Windows copies the structure and its two texts.
        unsafe {
            CertSetCertificateContextProperty(
                added.as_ptr(),
                CERT_KEY_PROV_INFO_PROP_ID,
                0,
                Some((&raw const info).cast()),
            )
        }
        .unwrap();
        store
    }

    /// The bytes of a `.pfx` with this certificate, its key and the
    /// certificates `above`.
    pub(super) fn pfx(&self, above: &[&Identity]) -> Vec<u8> {
        let (store, handle) = memory_store();
        let added = add_to(handle, &self.context);
        set_key(&added, self.key);
        for identity in above {
            add_to(handle, &identity.context);
        }
        let pfx = export(
            handle,
            EXPORT_PRIVATE_KEYS | REPORT_NO_PRIVATE_KEY | REPORT_NOT_ABLE_TO_EXPORT_PRIVATE_KEY,
        );
        drop(store);
        pfx
    }

    pub(super) fn pfx_with_no_key(&self) -> Vec<u8> {
        let (store, handle) = memory_store();
        add_to(handle, &self.context);
        let pfx = export(handle, 0);
        drop(store);
        pfx
    }
}

fn ephemeral_key(kind: KeyKind, usage: u32) -> NCRYPT_KEY_HANDLE {
    let mut provider = NCRYPT_PROV_HANDLE::default();
    let mut key = NCRYPT_KEY_HANDLE::default();
    let algorithm = match kind {
        KeyKind::Rsa => BCRYPT_RSA_ALGORITHM,
        KeyKind::EcdsaP256 => BCRYPT_ECDSA_P256_ALGORITHM,
    };
    let export = NCRYPT_ALLOW_EXPORT_FLAG | NCRYPT_ALLOW_PLAINTEXT_EXPORT_FLAG;
    let none = NCRYPT_FLAGS(0);
    // SAFETY: each handle is valid when the next call gets it. The process
    // of the test releases them at its end.
    unsafe {
        NCryptOpenStorageProvider(&mut provider, MS_KEY_STORAGE_PROVIDER, 0).unwrap();
        // The null name makes the key ephemeral.
        NCryptCreatePersistedKey(
            provider,
            &mut key,
            algorithm,
            PCWSTR::null(),
            CERT_KEY_SPEC(0),
            none,
        )
        .unwrap();
        if kind == KeyKind::Rsa {
            let bits = 2048u32.to_le_bytes();
            NCryptSetProperty(key.into(), NCRYPT_LENGTH_PROPERTY, &bits, none).unwrap();
        }
        let export = export.to_le_bytes();
        NCryptSetProperty(key.into(), NCRYPT_EXPORT_POLICY_PROPERTY, &export, none).unwrap();
        let usage = usage.to_le_bytes();
        NCryptSetProperty(key.into(), NCRYPT_KEY_USAGE_PROPERTY, &usage, none).unwrap();
        NCryptFinalizeKey(key, none).unwrap();
    }
    key
}

fn certificate_for(
    key: NCRYPT_KEY_HANDLE,
    plan: &Plan,
    flags: CERT_CREATE_SELFSIGN_FLAGS,
) -> CertificateContext {
    let name = encoded_name(plan.name);
    let name = CRYPT_INTEGER_BLOB {
        cbData: name.len() as u32,
        pbData: name.as_ptr().cast_mut(),
    };
    let algorithm = match plan.kind {
        KeyKind::Rsa => szOID_RSA_SHA256RSA,
        KeyKind::EcdsaP256 => szOID_ECDSA_SHA256,
    };
    let algorithm = CRYPT_ALGORITHM_IDENTIFIER {
        pszObjId: PSTR(algorithm.0.cast_mut()),
        ..Default::default()
    };
    let new_year = |year| SYSTEMTIME {
        wYear: year,
        wMonth: 1,
        wDay: 1,
        ..Default::default()
    };
    // SAFETY: every pointer is to a local value that outlives the call.
    unsafe {
        CertificateContext::from_owned(CertCreateSelfSignCertificate(
            Some(HCRYPTPROV_OR_NCRYPT_KEY_HANDLE(key.0)),
            &name,
            flags,
            None,
            Some(&algorithm),
            Some(&new_year(plan.years.0)),
            Some(&new_year(plan.years.1)),
            None,
        ))
    }
    .unwrap_or_else(|| panic!("no certificate: {}", windows::core::Error::from_win32()))
}

fn encoded_name(name: &str) -> Vec<u8> {
    let name = HSTRING::from(name);
    let mut bytes = vec![0; 256];
    let mut length = bytes.len() as u32;
    // SAFETY: the buffer has `length` bytes.
    unsafe {
        CertStrToNameW(
            X509_ASN_ENCODING,
            &name,
            CERT_X500_NAME_STR,
            None,
            Some(bytes.as_mut_ptr()),
            &mut length,
            None,
        )
    }
    .unwrap();
    bytes.truncate(length as usize);
    bytes
}

fn rsa_signature(key: NCRYPT_KEY_HANDLE, hash: &[u8]) -> Vec<u8> {
    let padding = BCRYPT_PKCS1_PADDING_INFO {
        pszAlgId: w!("SHA256"),
    };
    let mut signature = vec![0; 256];
    let mut length = 0;
    // SAFETY: the padding and the buffers outlive the call.
    unsafe {
        NCryptSignHash(
            key,
            Some((&raw const padding).cast::<c_void>()),
            hash,
            Some(&mut signature),
            &mut length,
            NCRYPT_PAD_PKCS1_FLAG,
        )
    }
    .unwrap();
    signature
}

/// Gives `context` the key. The key stays open when the context goes.
fn set_key(context: &CertificateContext, key: NCRYPT_KEY_HANDLE) {
    let value = CERT_KEY_CONTEXT {
        cbSize: size_of::<CERT_KEY_CONTEXT>() as u32,
        Anonymous: CERT_KEY_CONTEXT_0 { hNCryptKey: key },
        dwKeySpec: CERT_NCRYPT_KEY_SPEC.0,
    };
    // SAFETY: Windows copies the structure.
    unsafe {
        CertSetCertificateContextProperty(
            context.as_ptr(),
            CERT_KEY_CONTEXT_PROP_ID,
            CERT_STORE_NO_CRYPT_RELEASE_FLAG.0,
            Some((&raw const value).cast()),
        )
    }
    .unwrap();
}

fn empty_store() -> CertificateStore {
    memory_store().0
}

/// A store in memory. The handle is valid while the store lives.
fn memory_store() -> (CertificateStore, HCERTSTORE) {
    // SAFETY: a memory store has no parameter.
    let store = unsafe {
        CertOpenStore(
            CERT_STORE_PROV_MEMORY,
            CERT_QUERY_ENCODING_TYPE(0),
            None,
            CERT_OPEN_STORE_FLAGS(0),
            None,
        )
    }
    .unwrap();
    (CertificateStore::from_owned(store), store)
}

fn add_to(store: HCERTSTORE, context: &CertificateContext) -> CertificateContext {
    let mut added = std::ptr::null_mut();
    // SAFETY: the store and the context are valid; the result is owned.
    unsafe {
        CertAddCertificateContextToStore(
            Some(store),
            context.as_ptr(),
            CERT_STORE_ADD_ALWAYS,
            Some(&mut added),
        )
        .unwrap();
        CertificateContext::from_owned(added).unwrap()
    }
}

fn export(store: HCERTSTORE, flags: u32) -> Vec<u8> {
    let password = HSTRING::from(PASSWORD);
    let mut blob = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the first call asks for the size, the second one fills a
    // buffer of that size.
    unsafe {
        PFXExportCertStoreEx(store, &mut blob, &password, std::ptr::null(), flags).unwrap();
        let mut bytes = vec![0; blob.cbData as usize];
        blob.pbData = bytes.as_mut_ptr();
        PFXExportCertStoreEx(store, &mut blob, &password, std::ptr::null(), flags).unwrap();
        bytes.truncate(blob.cbData as usize);
        bytes
    }
}
