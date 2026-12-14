//! Possible duplicate records: cases that may be for the same client (similar
//! names, or a client email or phone in common), and contacts that share a name,
//! email address, or phone number.
//!
//! Nothing is merged automatically: two people can genuinely share a name, so a
//! site admin chooses which contact to keep and confirms a merge after seeing a
//! preview. Duplicate cases are still resolved by hand.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::server_fns::cases::CaseStatus;
use crate::server_fns::contacts::ContactType;

/// The most groups returned per list, so a large directory cannot produce an
/// unbounded page. The UI says when the list was cut short.
pub const MAX_GROUPS: usize = 100;

/// One case in a group of cases with the same name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuplicateCase {
    pub id: String,
    pub name: String,
    pub status: CaseStatus,
    /// The account the case is filed under.
    pub filed_by: String,
    /// Contacts linked to the case with the Client role.
    pub clients: Vec<String>,
    /// Case notes that were not discarded.
    pub note_count: i64,
    pub message_count: i64,
    /// When the latest chat message was sent, if any (`YYYY-MM-DD HH:MM`).
    pub last_message: Option<String>,
}

/// Cases that may be for the same client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuplicateCaseGroup {
    /// What linked them: a similar name, a client email, or a client phone.
    #[serde(default)]
    pub reasons: Vec<MatchReason>,
    pub cases: Vec<DuplicateCase>,
    /// Someone marked this exact set of cases as not duplicates.
    #[serde(default)]
    pub dismissed: bool,
}

impl DuplicateCaseGroup {
    pub fn ids(&self) -> Vec<String> {
        self.cases.iter().map(|case| case.id.clone()).collect()
    }
}

/// Why contacts were grouped together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MatchReason {
    Name,
    Email,
    Phone,
}

impl MatchReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Same name",
            Self::Email => "Same email",
            Self::Phone => "Same phone number",
        }
    }

    /// The label for a group of cases, which match on similar client names.
    pub fn case_label(self) -> &'static str {
        match self {
            Self::Name => "Similar name",
            Self::Email => "Same client email",
            Self::Phone => "Same client phone",
        }
    }
}

/// Cases that may already exist for the client of a case about to be created.
/// Volunteers who can't see every case get only the count, not the names.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExistingCaseMatches {
    pub count: usize,
    pub cases: Vec<DuplicateCase>,
}

/// Before a staff member creates a case, the existing cases whose name or
/// client's name looks like `name`. Clients get nothing.
#[server(prefix = "/api")]
pub async fn similar_cases(name: String) -> Result<ExistingCaseMatches, ServerFnError> {
    use crate::server::db::duplicates;
    use crate::server::permissions::require_user;

    let user = require_user().await?;
    if !user.role.has_volunteer_privileges() {
        return Ok(ExistingCaseMatches::default());
    }
    let cases = duplicates::similar_cases(&name, "")
        .await
        .map_err(ServerFnError::new)?;
    Ok(ExistingCaseMatches {
        count: cases.len(),
        cases: if user.role.has_operations_admin_permissions() {
            cases
        } else {
            Vec::new()
        },
    })
}

/// For each case waiting for review, the cases that may be for the same client.
#[server(prefix = "/api")]
pub async fn pending_request_duplicates() -> Result<Vec<(String, Vec<DuplicateCase>)>, ServerFnError>
{
    use crate::server::db::duplicates;
    use crate::server::permissions::{require_operations_admin, require_user};

    let user = require_user().await?;
    require_operations_admin(&user)?;
    duplicates::pending_duplicates()
        .await
        .map_err(ServerFnError::new)
}

/// One contact in a group of contacts that may be the same person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuplicateContact {
    pub id: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub types: Vec<ContactType>,
    /// Cases this contact is linked to, in any role.
    pub case_count: i64,
    pub has_account: bool,
    /// Last change to the record (`YYYY-MM-DD`).
    pub updated_on: String,
}

/// Contacts connected by at least one shared name, email, or phone number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuplicateContactGroup {
    pub reasons: Vec<MatchReason>,
    pub contacts: Vec<DuplicateContact>,
    /// Someone marked this exact set of contacts as not duplicates.
    #[serde(default)]
    pub dismissed: bool,
}

impl DuplicateContactGroup {
    pub fn ids(&self) -> Vec<String> {
        self.contacts
            .iter()
            .map(|contact| contact.id.clone())
            .collect()
    }
}

/// Which list a "not duplicates" mark belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuplicateKind {
    Case,
    Contact,
}

impl DuplicateKind {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Case => "case",
            Self::Contact => "contact",
        }
    }
}

/// A group's ids in the form they are stored and compared in: sorted, unique.
pub fn normalized_ids(ids: &[String]) -> Vec<String> {
    let mut ids: Vec<String> = ids
        .iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// What merging contacts into one would do, shown before the admin confirms.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMergePreview {
    pub kept_name: String,
    pub merged_names: Vec<String>,
    /// Outreach entries moving to the kept contact.
    pub communications: i64,
    /// Cases the merged contacts are linked to.
    pub case_links: i64,
    /// Grants and funding records that name a merged contact.
    pub funding_links: i64,
    /// Categories the kept contact gains.
    pub new_categories: i64,
    /// Blank fields on the kept contact that get filled in.
    pub filled_fields: Vec<String>,
    /// "Field: value" lines that differ and are saved as a note instead.
    pub differing: Vec<String>,
    /// A merged contact is do-not-contact, so the kept one becomes it too.
    pub becomes_do_not_contact: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DuplicateReport {
    pub case_groups: Vec<DuplicateCaseGroup>,
    pub case_groups_truncated: bool,
    pub contact_groups: Vec<DuplicateContactGroup>,
    pub contact_groups_truncated: bool,
    /// How many groups are hidden because they were marked not duplicates.
    #[serde(default)]
    pub dismissed_case_groups: usize,
    #[serde(default)]
    pub dismissed_contact_groups: usize,
    /// False when the caller may not see contacts, so the UI can say why that
    /// list is missing rather than claim there are no duplicate contacts.
    pub contacts_checked: bool,
}

/// Find cases and contacts that may be duplicates.
///
/// Cases are listed for anyone who can see the admin case directory (which
/// already shows every case's name). Contacts are only checked for callers who
/// may see the contact directory.
///
/// Groups marked "not duplicates" are left out unless `include_dismissed` is
/// set, in which case they are returned with `dismissed` set so they can be
/// restored.
#[server(prefix = "/api")]
pub async fn possible_duplicates(
    include_dismissed: bool,
) -> Result<DuplicateReport, ServerFnError> {
    use crate::server::db::duplicates;
    use crate::server::permissions::{require_operations_admin, require_user};

    let user = require_user().await?;
    require_operations_admin(&user)?;

    let dismissed_cases = duplicates::dismissed_sets(DuplicateKind::Case.slug())
        .await
        .map_err(ServerFnError::new)?;
    let mut case_groups = duplicates::case_groups()
        .await
        .map_err(ServerFnError::new)?;
    for group in &mut case_groups {
        group.dismissed = dismissed_cases.contains(&normalized_ids(&group.ids()));
    }
    let dismissed_case_groups = case_groups.iter().filter(|g| g.dismissed).count();
    if !include_dismissed {
        case_groups.retain(|g| !g.dismissed);
    }
    let case_groups_truncated = case_groups.len() > MAX_GROUPS;
    case_groups.truncate(MAX_GROUPS);

    let contacts_checked = can_check_contacts(&user);
    let mut contact_groups = Vec::new();
    let mut dismissed_contact_groups = 0;
    if contacts_checked {
        let dismissed_contacts = duplicates::dismissed_sets(DuplicateKind::Contact.slug())
            .await
            .map_err(ServerFnError::new)?;
        contact_groups = duplicates::contact_groups()
            .await
            .map_err(ServerFnError::new)?;
        for group in &mut contact_groups {
            group.dismissed = dismissed_contacts.contains(&normalized_ids(&group.ids()));
        }
        dismissed_contact_groups = contact_groups.iter().filter(|g| g.dismissed).count();
        if !include_dismissed {
            contact_groups.retain(|g| !g.dismissed);
        }
    }
    let contact_groups_truncated = contact_groups.len() > MAX_GROUPS;
    contact_groups.truncate(MAX_GROUPS);

    Ok(DuplicateReport {
        case_groups,
        case_groups_truncated,
        contact_groups,
        contact_groups_truncated,
        dismissed_case_groups,
        dismissed_contact_groups,
        contacts_checked,
    })
}

/// Whether the caller may see the contact half of the report (same rule as the directory).
#[cfg(feature = "ssr")]
fn can_check_contacts(user: &crate::server_fns::users::User) -> bool {
    crate::server::permissions::has_information_management_access(user)
}

/// Mark a group as not duplicates (`dismissed = true`), or list it again
/// (`dismissed = false`). Takes the group's record ids as shown.
#[server(prefix = "/api", input = leptos::server_fn::codec::Json)]
pub async fn set_duplicate_dismissed(
    kind: DuplicateKind,
    ids: Vec<String>,
    dismissed: bool,
) -> Result<(), ServerFnError> {
    use crate::server::db::duplicates;
    use crate::server::permissions::{require_operations_admin, require_user};

    let user = require_user().await?;
    require_operations_admin(&user)?;
    if kind == DuplicateKind::Contact && !can_check_contacts(&user) {
        return Err(ServerFnError::new(
            "Access to contacts, organizations, and funding information has not been granted.",
        ));
    }
    let ids = normalized_ids(&ids);
    if ids.len() < 2 || ids.len() > 200 {
        return Err(ServerFnError::new(
            "A group needs between 2 and 200 records.",
        ));
    }
    // Only mark a set that is a current group, so stale or made-up ids leave no row.
    if dismissed {
        let current: Vec<Vec<String>> = match kind {
            DuplicateKind::Case => duplicates::case_groups()
                .await
                .map_err(ServerFnError::new)?
                .iter()
                .map(|g| normalized_ids(&g.ids()))
                .collect(),
            DuplicateKind::Contact => duplicates::contact_groups()
                .await
                .map_err(ServerFnError::new)?
                .iter()
                .map(|g| normalized_ids(&g.ids()))
                .collect(),
        };
        if !current.contains(&ids) {
            return Err(ServerFnError::new(
                "This group has changed; check for duplicates again.",
            ));
        }
    }
    let result = if dismissed {
        duplicates::dismiss(kind.slug(), &ids, &user.id, &user.full_name()).await
    } else {
        duplicates::undismiss(kind.slug(), &ids).await
    };
    result.map_err(ServerFnError::new)
}

/// Check a merge request: a site admin with contact access, and a kept contact
/// plus between 1 and 20 others.
#[cfg(feature = "ssr")]
async fn merge_request(
    keep_id: &str,
    merge_ids: Vec<String>,
) -> Result<(crate::server_fns::users::User, String, Vec<String>), ServerFnError> {
    use crate::server::permissions::{require_site_admin, require_user};

    let user = require_user().await?;
    require_site_admin(&user)?;
    if !can_check_contacts(&user) {
        return Err(ServerFnError::new(
            "Access to contacts, organizations, and funding information has not been granted.",
        ));
    }
    let keep_id = keep_id.trim().to_string();
    let merge_ids: Vec<String> = normalized_ids(&merge_ids)
        .into_iter()
        .filter(|id| *id != keep_id)
        .collect();
    if keep_id.is_empty() || merge_ids.is_empty() || merge_ids.len() > 20 {
        return Err(ServerFnError::new(
            "Choose the contact to keep and between 1 and 20 to merge into it.",
        ));
    }
    Ok((user, keep_id, merge_ids))
}

/// Preview merging `merge_ids` into `keep_id`. Changes nothing.
#[server(prefix = "/api", input = leptos::server_fn::codec::Json)]
pub async fn preview_contact_merge(
    keep_id: String,
    merge_ids: Vec<String>,
) -> Result<ContactMergePreview, ServerFnError> {
    let (_, keep_id, merge_ids) = merge_request(&keep_id, merge_ids).await?;
    crate::server::db::contact_merge::preview(&keep_id, &merge_ids)
        .await
        .map_err(ServerFnError::new)
}

/// Merge `merge_ids` into `keep_id`: history and links move to the kept contact,
/// blanks are filled, and the others are archived with a note. Site admins only.
#[server(prefix = "/api", input = leptos::server_fn::codec::Json)]
pub async fn merge_contacts(
    keep_id: String,
    merge_ids: Vec<String>,
) -> Result<usize, ServerFnError> {
    let (user, keep_id, merge_ids) = merge_request(&keep_id, merge_ids).await?;
    crate::server::db::contact_merge::merge(&keep_id, &merge_ids, &user.id, &user.full_name())
        .await
        .map_err(ServerFnError::new)
}
