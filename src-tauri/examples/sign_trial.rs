//! Signs one PDF with a `.pfx` file: the trial of the certificate signature
//! (plan 177 A5, part T). It is not a part of the app or of the setup.
//!
//! `sign_trial <input.pdf> <output.pdf> <certificate.pfx> <variable>`
//!
//! `<variable>` is the name of the environment variable that holds the
//! password of the `.pfx`, so the password is in no command line.
use anyhow::{bail, Context, Result};
use pdf_editor_lib::services::pades::{
    sign_pades_bb, OlderSignatures, Signing, SigningCertificate,
};
use std::path::Path;

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, pfx, variable] = arguments.as_slice() else {
        bail!("usage: sign_trial <input.pdf> <output.pdf> <certificate.pfx> <variable>");
    };
    let password = std::env::var(variable).with_context(|| format!("the variable {variable}"))?;
    let pfx = std::fs::read(pfx).with_context(|| format!("the certificate file {pfx}"))?;
    let certificate = SigningCertificate::from_pfx(&pfx, &password)?;
    let document = std::fs::read(input).with_context(|| format!("the document {input}"))?;
    let signing = Signing {
        certificate: &certificate,
        older: OlderSignatures::StayRight,
        is_cancelled: &|| false,
    };
    sign_pades_bb(document, Path::new(output), &signing)?;
    println!("signed");
    Ok(())
}
