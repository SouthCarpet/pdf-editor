//! The write path of the app for the tests of the front end (plan 177 A3 P4).
//!
//! `src/test/realDisk.ts` starts this program and sends one JSON request on
//! each line. The save flow of the front end then runs on real PDF files,
//! with the same functions as the Tauri commands. `cargo test` builds it; it
//! is not a part of the app.
use pdf_editor_lib::commands::edit_annotations::ApplyAnnotsArgs;
use pdf_editor_lib::commands::edit_forms::SetFormArgs;
use pdf_editor_lib::commands::workspace::replace_document;
use pdf_editor_lib::error::{run_blocking, AppResult};
use pdf_editor_lib::services::annotations::save_annotations;
use pdf_editor_lib::services::forms::{read_form_fields, set_form_values};
use pdf_editor_lib::services::signature_check;
use pdf_editor_lib::util::base_copies::{delete_base_copy_in, make_base_copy_in};
use pdf_editor_lib::util::file_stamp::FileStamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Request {
    id: u64,
    #[serde(flatten)]
    call: Call,
}

#[derive(Deserialize)]
#[serde(tag = "call", content = "args", rename_all = "camelCase")]
enum Call {
    ApplyAnnotations(ApplyAnnotsArgs),
    ReadFormFields(PathBuf),
    SetFormValues(SetFormArgs),
    SaveDocument {
        work: PathBuf,
        source: String,
        target: PathBuf,
        expected: Option<FileStamp>,
    },
    MakeBaseCopy {
        dir: PathBuf,
        source: PathBuf,
    },
    DeleteBaseCopy {
        dir: PathBuf,
        path: String,
    },
    FileStamp(PathBuf),
    IsSigned(PathBuf),
    /// The texts of the annotations in the file, read with lopdf alone.
    Contents(PathBuf),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    for line in std::io::stdin().lock().lines() {
        let request: Request = serde_json::from_str(&line?)?;
        let answer = match answer(request.call).await {
            Ok(data) => json!({ "id": request.id, "status": "ok", "data": data }),
            Err(error) => json!({ "id": request.id, "status": "error", "error": error }),
        };
        println!("{answer}");
        std::io::stdout().flush()?;
    }
    Ok(())
}

async fn answer(call: Call) -> AppResult<Value> {
    match call {
        Call::ApplyAnnotations(args) => {
            blocking(move || {
                let (input, output) = (Path::new(&args.input), Path::new(&args.output));
                save_annotations(input, output, &args.annotations, &args.replaced)
            })
            .await
        }
        Call::ReadFormFields(path) => blocking(move || read_form_fields(&path)).await,
        Call::SetFormValues(args) => {
            blocking(move || {
                let (input, output) = (Path::new(&args.input), Path::new(&args.output));
                set_form_values(input, output, &args.updates)
            })
            .await
        }
        Call::SaveDocument {
            work,
            source,
            target,
            expected,
        } => Ok(json!(
            replace_document(work, source, target, expected).await?
        )),
        Call::MakeBaseCopy { dir, source } => Ok(json!(make_base_copy_in(&dir, &source)?)),
        Call::DeleteBaseCopy { dir, path } => Ok(json!(delete_base_copy_in(&dir, &path)?)),
        Call::FileStamp(path) => Ok(json!(FileStamp::of(&path)?)),
        Call::IsSigned(path) => blocking(move || signature_check::is_signed(&path)).await,
        Call::Contents(path) => blocking(move || annotation_texts(&path)).await,
    }
}

async fn blocking<T: Serialize + Send + 'static>(
    job: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> AppResult<Value> {
    Ok(json!(run_blocking(job).await?))
}

/// The `/Contents` of each annotation that a page of the file shows, in page
/// order. An annotation without one gives its subtype.
fn annotation_texts(path: &Path) -> anyhow::Result<Vec<String>> {
    let doc = lopdf::Document::load(path)?;
    let mut texts = Vec::new();
    for page in doc.get_pages().into_values() {
        for annotation in doc.get_page_annotations(page)? {
            let text = annotation
                .get(b"Contents")
                .and_then(lopdf::decode_text_string)
                .or_else(|_| annotation.get(b"Subtype").and_then(name_text))?;
            texts.push(text);
        }
    }
    Ok(texts)
}

fn name_text(object: &lopdf::Object) -> lopdf::Result<String> {
    Ok(String::from_utf8_lossy(object.as_name()?).into_owned())
}
