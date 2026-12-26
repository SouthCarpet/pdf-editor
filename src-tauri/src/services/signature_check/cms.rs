//! Windows checks a detached CMS (RFC 5652) over two parts of a file: the
//! digest of the bytes, and the signature with the certificate inside the
//! message. No chain, no revocation, no network.
use std::ffi::c_void;
use windows::core::Error;
use windows::Win32::Foundation::{CRYPT_E_HASH_VALUE, NTE_BAD_SIGNATURE, STATUS_INVALID_SIGNATURE};
use windows::Win32::Security::Cryptography::{
    CryptMsgClose, CryptMsgGetAndVerifySigner, CryptMsgGetParam, CryptMsgOpenToDecode,
    CryptMsgUpdate, CMSG_CONTENT_PARAM, CMSG_DETACHED_FLAG, CMSG_SIGNER_COUNT_PARAM,
    PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
};

/// One call of Windows takes at most 4 GB.
const PART: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CmsAnswer {
    Right,
    /// The digest of the bytes or the signature over it is wrong.
    Wrong,
    /// Windows gives no answer: a damaged message, an algorithm that it does
    /// not know, or no certificate.
    Unknown,
}

/// `contents` is the message with the zeros that fill its place.
pub(super) fn check(contents: &[u8], signed: [&[u8]; 2]) -> CmsAnswer {
    match verify(contents, signed) {
        Ok(true) => CmsAnswer::Right,
        Err(error) if is_wrong(&error) => CmsAnswer::Wrong,
        Ok(false) | Err(_) => CmsAnswer::Unknown,
    }
}

/// The codes that say that the bytes and the signature do not agree. Every
/// other code says that the check did not happen. The crypto library of
/// Windows gives its own status for a wrong signature, and `CryptMsg` passes
/// it on with the number as it is.
fn is_wrong(error: &Error) -> bool {
    let code = error.code();
    code == CRYPT_E_HASH_VALUE || code == NTE_BAD_SIGNATURE || code.0 == STATUS_INVALID_SIGNATURE.0
}

/// False for a message of another form than a PDF signature has.
fn verify(contents: &[u8], signed: [&[u8]; 2]) -> windows::core::Result<bool> {
    let Some((message, filling)) =
        message_length(contents).and_then(|length| contents.split_at_checked(length))
    else {
        return Ok(false);
    };
    if filling.iter().any(|byte| *byte != 0) || holds_content(message)? {
        return Ok(false);
    }
    let detached = Message::open(CMSG_DETACHED_FLAG)?;
    detached.update(message, true)?;
    let parts = signed.iter().flat_map(|part| part.chunks(PART));
    for part in parts {
        detached.update(part, false)?;
    }
    detached.update(&[], true)?;
    if detached.number(CMSG_SIGNER_COUNT_PARAM)? != 1 {
        return Ok(false);
    }
    detached.verify_signer()?;
    Ok(true)
}

/// A message that brings its own content says nothing about the file.
fn holds_content(message: &[u8]) -> windows::core::Result<bool> {
    let whole = Message::open(0)?;
    whole.update(message, true)?;
    Ok(whole.length_of(CMSG_CONTENT_PARAM).unwrap_or(0) > 0)
}

/// The length of the first value in `bytes` (X.690, 8.1.3), also of one with
/// the indefinite form that BER allows.
fn message_length(bytes: &[u8]) -> Option<usize> {
    let mut at = 0;
    let mut open = 0;
    loop {
        let rest = bytes.get(at..)?;
        if open > 0 && rest.starts_with(&[0, 0]) {
            at += 2;
            open -= 1;
        } else if rest.get(1)? == &0x80 {
            at += 2;
            open += 1;
        } else {
            at = at.checked_add(definite_length(rest)?)?;
        }
        if open == 0 {
            return Some(at);
        }
    }
}

/// The length of a value with its tag. The tags of CMS have one byte.
fn definite_length(value: &[u8]) -> Option<usize> {
    let first = usize::from(*value.get(1)?);
    if first < 0x80 {
        return Some(2 + first);
    }
    let count = first - 0x80;
    let digits = value.get(2..2 + count).filter(|_| count <= 4)?;
    let length = digits
        .iter()
        .fold(0, |sum, digit| sum * 256 + usize::from(*digit));
    length.checked_add(2 + count)
}

/// Owns a message of Windows.
struct Message(*mut c_void);

impl Message {
    fn open(flags: u32) -> windows::core::Result<Self> {
        let encoding = X509_ASN_ENCODING.0 | PKCS_7_ASN_ENCODING.0;
        // SAFETY: the call takes no pointer.
        let message = unsafe { CryptMsgOpenToDecode(encoding, flags, 0, None, None, None) };
        if message.is_null() {
            return Err(Error::from_win32());
        }
        Ok(Self(message))
    }

    fn update(&self, bytes: &[u8], is_last: bool) -> windows::core::Result<()> {
        // SAFETY: the message is open, and the call only reads `bytes`.
        unsafe { CryptMsgUpdate(self.0, Some(bytes), is_last) }
    }

    fn length_of(&self, parameter: u32) -> windows::core::Result<u32> {
        let mut length = 0;
        // SAFETY: the call only asks for the length of the value.
        unsafe { CryptMsgGetParam(self.0, parameter, 0, None, &mut length) }?;
        Ok(length)
    }

    fn number(&self, parameter: u32) -> windows::core::Result<u32> {
        let mut number = 0_u32;
        let mut length = size_of::<u32>() as u32;
        let place = (&raw mut number).cast();
        // SAFETY: `place` has room for the four bytes that `length` names.
        unsafe { CryptMsgGetParam(self.0, parameter, 0, Some(place), &mut length) }?;
        Ok(number)
    }

    /// The certificate of the signer comes from the message.
    fn verify_signer(&self) -> windows::core::Result<()> {
        // SAFETY: the message is open and has all its bytes. The call gives
        // no certificate back, so there is nothing to release.
        unsafe { CryptMsgGetAndVerifySigner(self.0, None, 0, None, None) }
    }
}

impl Drop for Message {
    fn drop(&mut self) {
        // SAFETY: this value owns the message.
        let _ = unsafe { CryptMsgClose(Some(self.0)) };
    }
}
