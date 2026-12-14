//! Guides the organization uploads for the AI plan to draw on, such as a court
//! guide or a list of resources for parents.

use leptos::prelude::*;
use leptos::server_fn::codec::{MultipartData, MultipartFormData};
use serde::{Deserialize, Serialize};

/// Largest guide file accepted.
pub const MAX_GUIDE_BYTES: usize = 15 * 1024 * 1024;
/// What a guide may be, in the words the page and the errors use.
pub const GUIDE_ACCEPT_LABEL: &str = "Word, PDF or plain text files";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GuideDocument {
    pub id: String,
    pub title: String,
    pub file_name: String,
    /// A two-letter state code, or empty for a guide that applies everywhere.
    pub state: String,
    /// Length of the text read from the file.
    pub chars: usize,
    pub archived: bool,
    pub uploaded_by_name: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GuideUpdate {
    pub id: String,
    pub title: String,
    pub state: String,
    pub archived: bool,
}

#[cfg(feature = "ssr")]
fn list_error(e: sqlx::Error) -> ServerFnError {
    tracing::warn!("listing the AI guides failed: {e}");
    ServerFnError::new("The guides couldn't be loaded. Try again.")
}

#[cfg(feature = "ssr")]
fn clean_state(state: &str) -> Result<String, ServerFnError> {
    if state.trim().is_empty() {
        return Ok(String::new());
    }
    crate::helpers::us_states::state_code(state)
        .map(str::to_string)
        .ok_or_else(|| ServerFnError::new("Choose a state from the list."))
}

/// Every guide, those in use first. Any staff member can read the list, since
/// plans cite the guides and they hold no client details.
#[server(prefix = "/api")]
pub async fn list_ai_guides() -> Result<Vec<GuideDocument>, ServerFnError> {
    use crate::server::db::ai_guide;
    use crate::server::permissions::require_user;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    ai_guide::list().await.map_err(list_error)
}

/// Upload a guide (site admins). The body carries `file`, `title` and `state`;
/// only the text read from the file is kept.
#[server(prefix = "/api", input = MultipartFormData)]
pub async fn upload_ai_guide(data: MultipartData) -> Result<Vec<GuideDocument>, ServerFnError> {
    use crate::server::ai_case::documents;
    use crate::server::db::ai_guide;
    use crate::server::permissions::{require_site_admin, require_user};
    use crate::server_fns::crm::{clean_text, MAX_SHORT_TEXT};
    use crate::server_fns::documents::sanitize_filename;

    let user = require_user().await?;
    require_site_admin(&user)?;
    let mut multipart = data
        .into_inner()
        .ok_or_else(|| ServerFnError::new("Malformed upload."))?;
    let (mut file_name, mut bytes, mut title, mut state) =
        (String::new(), None::<Vec<u8>>, String::new(), String::new());
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerFnError::new(format!("Malformed upload: {e}")))?
    {
        match field.name() {
            Some("file") => {
                file_name = field.file_name().unwrap_or("guide").to_string();
                let data = field
                    .bytes()
                    .await
                    .map_err(|e| ServerFnError::new(format!("Could not read file: {e}")))?;
                bytes = Some(data.to_vec());
            }
            Some("title") => title = field.text().await.unwrap_or_default(),
            Some("state") => state = field.text().await.unwrap_or_default(),
            _ => {
                let _ = field.bytes().await;
            }
        }
    }
    let Some(bytes) = bytes.filter(|b| !b.is_empty()) else {
        return Err(ServerFnError::new("Choose a file to upload."));
    };
    if bytes.len() > MAX_GUIDE_BYTES {
        return Err(ServerFnError::new(format!(
            "That file is too large; the limit is {} MB.",
            MAX_GUIDE_BYTES / (1024 * 1024)
        )));
    }
    let file_name = sanitize_filename(&file_name);
    if !documents::readable_name(&file_name) {
        return Err(ServerFnError::new(format!(
            "Upload {GUIDE_ACCEPT_LABEL} (.docx, .pdf, .txt or .md)."
        )));
    }
    let state = clean_state(&state)?;
    let mut title = clean_text(&title, "title", MAX_SHORT_TEXT).map_err(ServerFnError::new)?;
    if title.is_empty() {
        title = file_name
            .rsplit_once('.')
            .map_or(file_name.as_str(), |(stem, _)| stem)
            .to_string();
    }
    let Some(body) = documents::extract_text(&file_name, bytes).await else {
        return Err(ServerFnError::new(
            "No text could be read from that file. Scanned pages and images can't be read.",
        ));
    };
    ai_guide::add(
        &title,
        &file_name,
        &state,
        &body,
        &user.id,
        &user.full_name(),
    )
    .await
    .map_err(|e| {
        tracing::warn!("saving an AI guide failed: {e}");
        ServerFnError::new("The guide couldn't be saved. Try again.")
    })?;
    ai_guide::list().await.map_err(list_error)
}

/// Rename a guide, change its state, or archive or restore it (site admins).
#[server(prefix = "/api")]
pub async fn update_ai_guide(input: GuideUpdate) -> Result<Vec<GuideDocument>, ServerFnError> {
    use crate::server::db::ai_guide;
    use crate::server::permissions::{require_site_admin, require_user};
    use crate::server_fns::crm::{clean_text, MAX_SHORT_TEXT};

    let user = require_user().await?;
    require_site_admin(&user)?;
    let title = clean_text(&input.title, "title", MAX_SHORT_TEXT).map_err(ServerFnError::new)?;
    if title.is_empty() {
        return Err(ServerFnError::new("Give the guide a title."));
    }
    let state = clean_state(&input.state)?;
    ai_guide::update(
        &input.id,
        &title,
        &state,
        input.archived,
        &user.id,
        &user.full_name(),
    )
    .await
    .map_err(|e| match e {
        sqlx::Error::Protocol(message) => ServerFnError::new(message),
        other => {
            tracing::warn!("updating an AI guide failed: {other}");
            ServerFnError::new("The guide couldn't be saved. Try again.")
        }
    })?;
    ai_guide::list().await.map_err(list_error)
}
