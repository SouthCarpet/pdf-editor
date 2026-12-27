//! The detached CMS of a PAdES B-B signature (RFC 5652, EN 319 142-1 table
//! 1): SHA-256, the certificate and its chain, and three signed attributes.
//! The time of the signature is `/M` of the PDF, so there is no signing-time
//! attribute.
use super::{PadesError, SigningCertificate};
use chrono::{DateTime, Utc};
use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use cms::content_info::{CmsVersion, ContentInfo};
use cms::signed_data::{
    CertificateSet, EncapsulatedContentInfo, SignedAttributes, SignedData, SignerIdentifier,
    SignerInfo, SignerInfos,
};
use der::asn1::{Null, OctetString, SetOfVec, UintRef};
use der::oid::db::{rfc5911, rfc5912};
use der::oid::ObjectIdentifier;
use der::{Any, Decode, Encode, Sequence};
use serde::Serialize;
use sha2::{Digest, Sha256};
use x509_cert::attr::Attribute;
use x509_cert::ext::pkix::KeyUsage;
use x509_cert::spki::{AlgorithmIdentifierOwned, SubjectPublicKeyInfoOwned};
use x509_cert::Certificate;

/// Room for the names, the attributes and an RSA signature of 16384 bits,
/// next to the certificates.
const ROOM_BESIDE_CERTIFICATES: usize = 8192;

/// The kinds of keys that sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyKind {
    /// PKCS#1 v1.5.
    Rsa,
    EcdsaP256,
}

/// The certificate at the time of the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum CertificateDate {
    Valid,
    NotYetValid,
    /// The date of the certificate is over.
    Over,
}

/// Why a certificate cannot sign here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum CertificateProblem {
    /// Its key is not RSA (PKCS#1 v1.5) and not ECDSA P-256.
    KeyKind,
    /// Its bytes are not in the DER form.
    Form,
    /// It says what its key is for, and a signature is not in the list.
    KeyUsage,
}

/// RFC 5035, section 3. A hash with SHA-256 names no algorithm, because that
/// is the default. EN 319 122-1 asks for no `issuerSerial`.
#[derive(Sequence)]
struct SigningCertificateV2 {
    certs: Vec<EssCertIdV2>,
}

#[derive(Sequence)]
struct EssCertIdV2 {
    cert_hash: OctetString,
}

/// RFC 3279, 2.2.3. CNG gives the two numbers with no structure.
#[derive(Sequence)]
struct EcdsaSignature<'a> {
    r: UintRef<'a>,
    s: UintRef<'a>,
}

/// Enough bytes for the CMS of `chain`.
pub(super) fn room_for(chain: &[Vec<u8>]) -> usize {
    chain.iter().map(Vec::len).sum::<usize>() + ROOM_BESIDE_CERTIFICATES
}

/// The CMS over a file with the SHA-256 hash `file_digest`, in DER.
pub(super) fn detached_signature(
    certificate: &SigningCertificate,
    file_digest: &[u8; 32],
) -> Result<Vec<u8>, PadesError> {
    let chain = certificate.chain();
    // Before the key signs: a user must not enter a PIN for nothing.
    let certificates = certificate_set(chain)?;
    let signer = &chain[0];
    let parsed = Certificate::from_der(signer)?;
    let kind = key_kind(&parsed.tbs_certificate.subject_public_key_info)?;
    let attributes = signed_attributes(signer, file_digest)?;
    // RFC 5652, 5.4: the signature covers the attributes as a SET OF in DER.
    let attributes_digest: [u8; 32] = Sha256::digest(attributes.to_der()?).into();
    let raw_signature = certificate.sign_hash(kind, &attributes_digest)?;
    let signer_info = SignerInfo {
        version: CmsVersion::V1,
        sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
            issuer: parsed.tbs_certificate.issuer,
            serial_number: parsed.tbs_certificate.serial_number,
        }),
        digest_alg: sha256(),
        signed_attrs: Some(attributes),
        signature_algorithm: signature_algorithm(kind)?,
        signature: OctetString::new(signature_value(kind, &raw_signature)?)?,
        unsigned_attrs: None,
    };
    let signed_data = SignedData {
        version: CmsVersion::V1,
        digest_algorithms: SetOfVec::try_from(vec![sha256()])?,
        encap_content_info: EncapsulatedContentInfo {
            econtent_type: rfc5911::ID_DATA,
            econtent: None,
        },
        certificates: Some(certificates),
        crls: None,
        signer_infos: SignerInfos::try_from(vec![signer_info])?,
    };
    let content = ContentInfo {
        content_type: rfc5911::ID_SIGNED_DATA,
        content: Any::encode_from(&signed_data)?,
    };
    Ok(content.to_der()?)
}

/// `SetOfVec` puts the attributes into the order of DER.
fn signed_attributes(
    signer: &[u8],
    file_digest: &[u8; 32],
) -> Result<SignedAttributes, PadesError> {
    let signing_certificate = SigningCertificateV2 {
        certs: vec![EssCertIdV2 {
            cert_hash: OctetString::new(Sha256::digest(signer).to_vec())?,
        }],
    };
    let attributes = vec![
        attribute(
            rfc5911::ID_CONTENT_TYPE,
            Any::encode_from(&rfc5911::ID_DATA)?,
        )?,
        attribute(
            rfc5911::ID_MESSAGE_DIGEST,
            Any::encode_from(&OctetString::new(file_digest.as_slice())?)?,
        )?,
        attribute(
            rfc5911::ID_AA_SIGNING_CERTIFICATE_V_2,
            Any::encode_from(&signing_certificate)?,
        )?,
    ];
    Ok(SetOfVec::try_from(attributes)?)
}

fn attribute(oid: ObjectIdentifier, value: Any) -> Result<Attribute, PadesError> {
    let values = SetOfVec::try_from(vec![value])?;
    Ok(Attribute { oid, values })
}

/// The chain as it goes into the CMS. The signature names the certificate by
/// the hash of its bytes, so the embedded copy must have the same bytes.
fn certificate_set(chain: &[Vec<u8>]) -> Result<CertificateSet, PadesError> {
    let mut certificates = Vec::with_capacity(chain.len());
    for bytes in chain {
        certificates.push(CertificateChoices::Certificate(exact_der(bytes)?));
    }
    Ok(CertificateSet::try_from(certificates)?)
}

/// The certificate whose DER form has exactly these bytes.
fn exact_der(bytes: &[u8]) -> Result<Certificate, PadesError> {
    let certificate = Certificate::from_der(bytes)?;
    if certificate.to_der()? != *bytes {
        return Err(PadesError::CertificateNotDer);
    }
    Ok(certificate)
}

pub(super) fn is_der(bytes: &[u8]) -> bool {
    exact_der(bytes).is_ok()
}

/// What the bytes of a certificate say against a signature. The key is not
/// asked.
pub(super) fn problem_of(bytes: &[u8]) -> Option<CertificateProblem> {
    let Ok(certificate) = exact_der(bytes) else {
        return Some(CertificateProblem::Form);
    };
    let content = certificate.tbs_certificate;
    if key_kind(&content.subject_public_key_info).is_err() {
        return Some(CertificateProblem::KeyKind);
    }
    match content.get::<KeyUsage>() {
        Ok(Some((_, usage))) if !may_sign(&usage) => Some(CertificateProblem::KeyUsage),
        Ok(_) => None,
        Err(_) => Some(CertificateProblem::Form),
    }
}

/// RFC 5280, 4.2.1.3: one of the two bits is for signatures of documents.
/// The second one was renamed to contentCommitment.
fn may_sign(usage: &KeyUsage) -> bool {
    usage.digital_signature() || usage.non_repudiation()
}

fn key_kind(key: &SubjectPublicKeyInfoOwned) -> Result<KeyKind, PadesError> {
    let curve = key.algorithm.parameters.as_ref();
    let curve = curve.and_then(|p| p.decode_as::<ObjectIdentifier>().ok());
    match (key.algorithm.oid, curve) {
        (rfc5912::RSA_ENCRYPTION, _) => Ok(KeyKind::Rsa),
        (rfc5912::ID_EC_PUBLIC_KEY, Some(rfc5912::SECP_256_R_1)) => Ok(KeyKind::EcdsaP256),
        _ => Err(PadesError::UnsupportedKey),
    }
}

/// RFC 5754, section 2: SHA-256 has no parameters.
fn sha256() -> AlgorithmIdentifierOwned {
    AlgorithmIdentifierOwned {
        oid: rfc5912::ID_SHA_256,
        parameters: None,
    }
}

/// RFC 4055, section 5 (RSA has NULL parameters) and RFC 5758, 3.2 (ECDSA
/// has none).
fn signature_algorithm(kind: KeyKind) -> Result<AlgorithmIdentifierOwned, PadesError> {
    Ok(match kind {
        KeyKind::Rsa => AlgorithmIdentifierOwned {
            oid: rfc5912::SHA_256_WITH_RSA_ENCRYPTION,
            parameters: Some(Any::encode_from(&Null)?),
        },
        KeyKind::EcdsaP256 => AlgorithmIdentifierOwned {
            oid: rfc5912::ECDSA_WITH_SHA_256,
            parameters: None,
        },
    })
}

/// The signature of CNG in the form of CMS.
pub(super) fn signature_value(kind: KeyKind, raw: &[u8]) -> Result<Vec<u8>, PadesError> {
    if kind == KeyKind::Rsa {
        return Ok(raw.to_vec());
    }
    let (r, s) = raw.split_at(raw.len() / 2);
    let signature = EcdsaSignature {
        r: UintRef::new(r)?,
        s: UintRef::new(s)?,
    };
    Ok(signature.to_der()?)
}

/// Where `now` lies between the first and the last moment of a certificate.
pub(super) fn date_of([start, end]: [DateTime<Utc>; 2], now: DateTime<Utc>) -> CertificateDate {
    if now < start {
        CertificateDate::NotYetValid
    } else if now > end {
        CertificateDate::Over
    } else {
        CertificateDate::Valid
    }
}
