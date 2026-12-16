//! Admin contact-mail campaigns: recipient selection, task progress, and cancellation.

use leptos::prelude::*;
use leptos::server_fn::codec::{MultipartData, MultipartFormData};
use serde::{Deserialize, Serialize};

use crate::server_fns::contacts::ContactType;
use crate::server_fns::pagination::Page;
use crate::server_fns::property_filters::PropertyFilter;

pub const MAX_MAIL_SUBJECT: usize = 200;
pub const MAX_MAIL_BODY: usize = 20_000;
/// Recipients per hidden-recipient email (ACS Email's per-message cap).
pub const MAIL_RECIPIENTS_PER_EMAIL: usize = 50;
/// Seconds between batches of a contact-mail task.
pub const MAIL_SEND_INTERVAL_SECS: u64 = 60;
/// Images one email can carry. Every recipient downloads them, so keep it small.
pub const MAX_MAIL_IMAGES: usize = 3;
/// Combined size of an email's images, well under the provider's 10 MB limit.
pub const MAX_MAIL_IMAGE_BYTES: usize = 5 * 1024 * 1024;

/// An image uploaded for the email being written, not yet sent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMailImage {
    pub id: String,
    pub file_name: String,
    pub size: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMailFilters {
    pub query: String,
    pub category_ids: Vec<String>,
    pub contact_type: Option<ContactType>,
    pub organization_id: String,
    /// Custom-property facets. Part of the filters rather than the page state
    /// because `all_matching` snapshots this struct and re-runs it at send time.
    #[serde(default)]
    pub property_filters: Vec<PropertyFilter>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMailCandidate {
    pub id: String,
    pub name: String,
    pub email: String,
    pub organization: String,
    pub types: Vec<ContactType>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMailSelection {
    /// Select every eligible contact matching the snapshotted filters.
    pub all_matching: bool,
    pub filters: ContactMailFilters,
    /// Explicit selections when `all_matching` is false.
    pub contact_ids: Vec<String>,
    /// Explicit exceptions when `all_matching` is true.
    pub excluded_contact_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactMailTaskStatus {
    Queued,
    Running,
    Cancelling,
    Completed,
    Cancelled,
    Failed,
}

impl ContactMailTaskStatus {
    pub fn from_slug(value: &str) -> Option<Self> {
        match value {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "cancelling" => Some(Self::Cancelling),
            "completed" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Cancelling => "Cancelling",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Failed",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Queued | Self::Running | Self::Cancelling)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMailFailure {
    pub name: String,
    pub email: String,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactMailTask {
    pub id: String,
    pub status: ContactMailTaskStatus,
    pub subject: String,
    pub body: String,
    pub created_by_name: String,
    pub recipient_total: i32,
    pub accepted_count: i32,
    pub failed_count: i32,
    pub created_at: String,
    pub started_at: String,
    pub completed_at: String,
    pub next_send_at: String,
    pub cancel_requested_at: String,
    pub cancel_requested_by_name: String,
    pub error: String,
    pub failures: Vec<ContactMailFailure>,
}

impl ContactMailTask {
    pub fn processed_count(&self) -> i32 {
        self.accepted_count + self.failed_count
    }

    pub fn remaining_count(&self) -> i32 {
        (self.recipient_total - self.processed_count()).max(0)
    }
}

#[cfg(feature = "ssr")]
fn normalize_filters(mut filters: ContactMailFilters) -> ContactMailFilters {
    filters.query = filters.query.trim().to_string();
    filters.organization_id = filters.organization_id.trim().to_string();
    filters.category_ids = filters
        .category_ids
        .into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    filters.category_ids.sort();
    filters.category_ids.dedup();
    filters.property_filters = crate::server_fns::property_filters::clean(filters.property_filters);
    filters
}

#[server(prefix = "/api", input = leptos::server_fn::codec::Json)]
pub async fn list_contact_mail_candidates(
    filters: ContactMailFilters,
    offset: i64,
    limit: i64,
) -> Result<Page<ContactMailCandidate>, ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;
    crate::server::db::contact_mail::candidate_page(&normalize_filters(filters), offset, limit)
        .await
        .map_err(ServerFnError::new)
}

#[server(prefix = "/api")]
pub async fn load_contact_mail_task() -> Result<Option<ContactMailTask>, ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;
    if let Some(task) = crate::server::contact_mail::current_task().await {
        Ok(Some(task))
    } else {
        crate::server::db::contact_mail::latest_task()
            .await
            .map_err(ServerFnError::new)
    }
}

/// One selected contact that will be skipped because it is no longer eligible.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockedRecipient {
    pub name: String,
    pub email: String,
    /// True for "do not contact"; false when the contact was archived instead.
    pub do_not_contact: bool,
}

#[server(prefix = "/api", input = leptos::server_fn::codec::Json)]
pub async fn preview_blocked_recipients(
    selection: ContactMailSelection,
) -> Result<Vec<BlockedRecipient>, ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;
    // "All matching" is re-resolved server-side through the eligibility filter,
    // so only an explicit id selection can carry newly-blocked contacts.
    if selection.all_matching {
        return Ok(Vec::new());
    }
    let ids = clean_ids(selection.contact_ids);
    let blocked = crate::server::db::contact_mail::blocked_selection_preview(&ids)
        .await
        .map_err(ServerFnError::new)?;
    Ok(blocked
        .into_iter()
        .map(|(name, email, do_not_contact)| BlockedRecipient {
            name,
            email,
            do_not_contact,
        })
        .collect())
}

#[server(prefix = "/api", input = leptos::server_fn::codec::Json)]
pub async fn start_contact_mail_task(
    selection: ContactMailSelection,
    subject: String,
    body: String,
    #[server(default)] image_ids: Vec<String>,
) -> Result<ContactMailTask, ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;
    let subject = subject.trim().to_string();
    let body = body.trim().to_string();
    if subject.is_empty() {
        return Err(ServerFnError::new("Enter an email subject."));
    }
    if subject.chars().count() > MAX_MAIL_SUBJECT {
        return Err(ServerFnError::new(format!(
            "The subject must be {MAX_MAIL_SUBJECT} characters or fewer."
        )));
    }
    if subject.chars().any(char::is_control) {
        return Err(ServerFnError::new(
            "The subject cannot contain line breaks or control characters.",
        ));
    }
    if body.is_empty() {
        return Err(ServerFnError::new("Enter an email message."));
    }
    if body.chars().count() > MAX_MAIL_BODY {
        return Err(ServerFnError::new(format!(
            "The message must be {MAX_MAIL_BODY} characters or fewer."
        )));
    }
    if body.contains('\0') {
        return Err(ServerFnError::new(
            "The message contains an unsupported null character.",
        ));
    }

    let mut seen = std::collections::HashSet::new();
    let image_ids: Vec<String> = image_ids
        .into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty() && seen.insert(id.clone()))
        .collect();
    if image_ids.len() > MAX_MAIL_IMAGES {
        return Err(ServerFnError::new(format!(
            "An email can include up to {MAX_MAIL_IMAGES} images."
        )));
    }

    let selection = ContactMailSelection {
        all_matching: selection.all_matching,
        filters: normalize_filters(selection.filters),
        contact_ids: clean_ids(selection.contact_ids),
        excluded_contact_ids: clean_ids(selection.excluded_contact_ids),
    };
    crate::server::contact_mail::start(
        &selection,
        &subject,
        &body,
        &image_ids,
        &user.id,
        &user.full_name(),
    )
    .await
    .map_err(ServerFnError::new)
}

/// Upload an image (PNG, JPEG or GIF) to show in the email being written. It is
/// only sent once the email is started with its id.
#[server(prefix = "/api", input = MultipartFormData)]
pub async fn upload_contact_mail_image(
    data: MultipartData,
) -> Result<ContactMailImage, ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;

    let mut multipart = data
        .into_inner()
        .ok_or_else(|| ServerFnError::new("Malformed upload."))?;
    let mut file_name = String::new();
    let mut bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerFnError::new(format!("Malformed upload: {e}")))?
    {
        if field.name() == Some("file") && bytes.is_none() {
            file_name = field.file_name().unwrap_or("image").to_string();
            let mut field = field;
            let mut buf = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| ServerFnError::new(format!("Could not read that image: {e}")))?
            {
                buf.extend_from_slice(&chunk);
                if buf.len() > MAX_MAIL_IMAGE_BYTES {
                    return Err(ServerFnError::new(
                        "That image is too large. Images in one email can add up to 5 MB.",
                    ));
                }
            }
            bytes = Some(buf);
        } else {
            let mut field = field;
            while let Ok(Some(_)) = field.chunk().await {}
        }
    }
    let bytes = bytes.ok_or_else(|| ServerFnError::new("Choose an image to add."))?;
    if bytes.is_empty() {
        return Err(ServerFnError::new("That image is empty."));
    }
    if bytes.len() > MAX_MAIL_IMAGE_BYTES {
        return Err(ServerFnError::new(
            "That image is too large. Images in one email can add up to 5 MB.",
        ));
    }
    let content_type = match infer::get(&bytes).map(|kind| kind.mime_type()) {
        Some(mime @ ("image/png" | "image/jpeg" | "image/gif")) => mime,
        _ => {
            return Err(ServerFnError::new(
                "Use a PNG, JPG or GIF image. Most email programs can't show other kinds.",
            ))
        }
    };
    let file_name = file_name
        .rsplit(['/', '\\'])
        .next()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("image")
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect::<String>();
    let id =
        crate::server::db::contact_mail::store_image(&file_name, content_type, &bytes, &user.id)
            .await
            .map_err(ServerFnError::new)?;
    Ok(ContactMailImage {
        id,
        file_name,
        size: bytes.len(),
    })
}

/// Remove an uploaded image from the email being written.
#[server(prefix = "/api")]
pub async fn discard_contact_mail_image(id: String) -> Result<(), ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;
    crate::server::db::contact_mail::discard_image(id.trim(), &user.id)
        .await
        .map_err(ServerFnError::new)
}

#[cfg(feature = "ssr")]
fn clean_ids(ids: Vec<String>) -> Vec<String> {
    let mut ids = ids
        .into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    ids
}

#[server(prefix = "/api")]
pub async fn cancel_contact_mail_task(task_id: String) -> Result<ContactMailTask, ServerFnError> {
    let user = crate::server::permissions::require_user().await?;
    crate::server::permissions::require_operations_admin(&user)?;
    crate::server::permissions::require_information_management_access(&user)?;
    let task_id = task_id.trim();
    if task_id.is_empty() {
        return Err(ServerFnError::new("No mail task was requested."));
    }
    if let Some(task) = crate::server::contact_mail::cancel(task_id, &user.id, &user.full_name())
        .await
        .map_err(ServerFnError::new)?
    {
        return Ok(task);
    }
    let latest = crate::server::db::contact_mail::latest_task()
        .await
        .map_err(ServerFnError::new)?;
    latest
        .filter(|task| task.id == task_id)
        .ok_or_else(|| ServerFnError::new("Mail task not found."))
}
