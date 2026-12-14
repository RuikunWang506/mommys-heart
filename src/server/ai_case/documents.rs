//! Text from the files uploaded to a case's Documents, for the AI summary and plan.

use crate::server::db::case_documents;
use crate::server::sharepoint;

/// Filed case notes are read as notes and approved memos as memos; uploads to the
/// memo folder may be drafts, and videos have no text.
pub const SKIPPED_FOLDERS: &[&str] = &[sharepoint::CASE_NOTES_FOLDER, "Legal Memo", "Zoom Video"];
const READ_EXTENSIONS: &[&str] = &["docx", "pdf", "txt", "md"];
/// The summary's input budget fits a handful of documents, so only the newest are read.
pub const MAX_FILES: usize = 8;
/// Files opened in all, so a case full of scans doesn't download everything.
const MAX_ATTEMPTS: usize = 12;
const MAX_FILE_BYTES: i64 = 10 * 1024 * 1024;
/// Stop opening files after this long, well inside the run's time limit.
const TIME_BUDGET: std::time::Duration = std::time::Duration::from_secs(90);
const MAX_DEPTH: usize = 4;
/// Less than this much text means a scan or an image, which is not read.
const MIN_TEXT_CHARS: usize = 40;

pub struct CaseDocument {
    /// Path inside the case folder, e.g. "Supporting Documents/Court Orders/order.pdf".
    pub path: String,
    /// Last modified, as "YYYY-MM-DD HH:MM".
    pub modified: String,
    pub text: String,
}

#[derive(Default)]
pub struct DocumentScan {
    /// Oldest first.
    pub documents: Vec<CaseDocument>,
    /// Files that were found but had no readable text (scans, images) or failed to open.
    pub unreadable: usize,
    /// Readable files left out because only the newest are read.
    pub over_limit: usize,
    /// The folder couldn't be listed, so documents may be missing.
    pub failed: bool,
}

struct Found {
    path: String,
    modified: String,
}

/// Read the newest readable files in the case's folder. Missing or unreachable
/// storage reads as no documents, so the summary still runs.
pub async fn read(case_id: &str) -> DocumentScan {
    let folder = match case_documents::folder_ref(case_id).await {
        Ok(folder) if folder.is_ready() => folder,
        Ok(_) => return DocumentScan::default(),
        Err(e) => {
            tracing::warn!("reading the documents folder of {case_id} for AI failed: {e}");
            return DocumentScan {
                failed: true,
                ..Default::default()
            };
        }
    };
    let Ok(store) = sharepoint::store() else {
        return DocumentScan::default();
    };
    let started = std::time::Instant::now();
    let mut failed = false;

    let mut found = Vec::new();
    let mut pending = vec![(String::new(), folder.item_id.clone(), 0usize)];
    while let Some((path, item_id, depth)) = pending.pop() {
        let entries = match store.list_children(&item_id).await {
            Ok(entries) => entries,
            Err(e) => {
                tracing::warn!("listing {path:?} of {case_id} for AI failed: {e}");
                failed = true;
                continue;
            }
        };
        for entry in entries {
            let child = if path.is_empty() {
                entry.name.clone()
            } else {
                format!("{path}/{}", entry.name)
            };
            // Only the standing top-level folders have an audience the download link
            // honours, so files at the root or in other folders are left alone.
            if depth == 0
                && (!entry.is_folder || sharepoint::visibility_of(&[entry.name.clone()]).is_none())
            {
                continue;
            }
            let skipped = SKIPPED_FOLDERS
                .iter()
                .any(|f| f.eq_ignore_ascii_case(&entry.name));
            if entry.is_folder {
                if depth + 1 < MAX_DEPTH && !skipped {
                    match store.resolve_path(&folder.item_id, &child).await {
                        Ok(Some(id)) => pending.push((child, id, depth + 1)),
                        Ok(None) => {}
                        Err(e) => {
                            tracing::warn!("opening {child:?} of {case_id} for AI failed: {e}");
                            failed = true;
                        }
                    }
                }
            } else if readable_name(&entry.name) && entry.size_bytes <= MAX_FILE_BYTES {
                found.push(Found {
                    path: child,
                    modified: entry.modified,
                });
            }
        }
    }

    // Newest first, so the limit keeps the most recent files.
    found.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    let mut scan = DocumentScan {
        failed,
        ..Default::default()
    };
    let mut attempts = 0;
    for file in found {
        if scan.documents.len() == MAX_FILES
            || attempts == MAX_ATTEMPTS
            || started.elapsed() > TIME_BUDGET
        {
            scan.over_limit += 1;
            continue;
        }
        attempts += 1;
        let text = match store.resolve_path(&folder.item_id, &file.path).await {
            Ok(Some(id)) => match store.download(&id).await {
                Ok((bytes, _)) => extract_text(&file.path, bytes).await,
                Err(e) => {
                    tracing::warn!(
                        "downloading {:?} of {case_id} for AI failed: {e}",
                        file.path
                    );
                    None
                }
            },
            _ => None,
        };
        match text {
            Some(text) => scan.documents.push(CaseDocument {
                path: file.path,
                modified: file.modified,
                text,
            }),
            None => scan.unreadable += 1,
        }
    }
    scan.documents.reverse();
    scan
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default()
}

pub fn readable_name(name: &str) -> bool {
    READ_EXTENSIONS.contains(&extension(name).as_str())
}

/// The file's text with whitespace tidied, or `None` when there is too little to use.
pub async fn extract_text(path: &str, bytes: Vec<u8>) -> Option<String> {
    let ext = extension(path);
    // PDF parsing can panic on malformed files, so it runs apart from the request.
    let raw = tokio::task::spawn_blocking(move || {
        std::panic::catch_unwind(|| match ext.as_str() {
            "docx" => crate::server::rag::documents::text_from_docx_bytes(&bytes).ok(),
            "pdf" => pdf_extract::extract_text_from_mem(&bytes).ok(),
            _ => Some(String::from_utf8_lossy(&bytes).into_owned()),
        })
        .ok()
        .flatten()
    })
    .await
    .ok()
    .flatten()?;
    let text = tidy(&raw);
    (text.chars().count() >= MIN_TEXT_CHARS).then_some(text)
}

/// Collapse runs of spaces and blank lines, keeping paragraph breaks.
fn tidy(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() && lines.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n").trim().to_string()
}
