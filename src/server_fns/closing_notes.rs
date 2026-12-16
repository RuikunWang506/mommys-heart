use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::helpers::dates::{parse_iso, parse_strict_iso};
use crate::server_fns::cases::CaseStatus;
use crate::server_fns::crm::{coded_enum, MAX_LONG_TEXT, MAX_SHORT_TEXT};

coded_enum!(NoteState {
    Draft => ("draft", "Draft"),
    Finalized => ("finalized", "Finalized"),
});

coded_enum!(CloseOutcome {
    ServicesCompleted => ("services_completed", "Services completed"),
    JurisdictionalReferral => ("jurisdictional_referral", "Jurisdictional referral"),
    Ineligible => ("ineligible", "Ineligible"),
    ReferredElsewhere => ("referred_elsewhere", "Referred elsewhere"),
    ClientWithdrawal => ("client_withdrawal", "Client withdrawal"),
    UnableToContact => ("unable_to_contact", "Unable to contact"),
    IncompleteIntake => ("incomplete_intake", "Incomplete intake"),
    CapacityLimitations => ("capacity_limitations", "Capacity limitations"),
});

impl CloseOutcome {
    pub fn description(self) -> &'static str {
        match self {
            CloseOutcome::ServicesCompleted => "We finished the work we took on for the client.",
            CloseOutcome::JurisdictionalReferral => {
                "The case belongs with services in another state or county."
            }
            CloseOutcome::Ineligible => "The client doesn't meet the program's requirements.",
            CloseOutcome::ReferredElsewhere => {
                "Another provider is a better fit for what the client needs."
            }
            CloseOutcome::ClientWithdrawal => "The client chose to stop.",
            CloseOutcome::UnableToContact => "No response after at least 3 tries.",
            CloseOutcome::IncompleteIntake => "The intake was never finished.",
            CloseOutcome::CapacityLimitations => "We can't take the case on right now.",
        }
    }
}

coded_enum!(ServiceKind {
    Legal => ("legal", "Legal"),
    MentalHealth => ("mental_health", "Mental health support"),
    Housing => ("housing", "Housing"),
    Benefits => ("benefits", "Benefits"),
    Other => ("other", "Other"),
});

coded_enum!(ServiceStatus {
    Completed => ("completed", "Completed"),
    Referred => ("referred", "Referred"),
    Pending => ("pending", "Pending"),
    Declined => ("declined", "Declined"),
});

coded_enum!(LegalScope {
    LimitedAdvice => ("limited_advice", "Limited advice"),
    DraftingAndFiling => ("drafting_and_filing", "Drafting and filing support"),
    FullRepresentation => ("full_representation", "Full representation"),
});

coded_enum!(ContactMethod {
    Phone => ("phone", "Phone"),
    Text => ("text", "Text"),
    Email => ("email", "Email"),
    Letter => ("letter", "Letter"),
    InPerson => ("in_person", "In person"),
});

coded_enum!(Responsible {
    Client => ("client", "Client"),
    MommysHeart => ("mommys_heart", "Mommy's Heart"),
});

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServiceBlock {
    pub kind: ServiceKind,
    #[serde(default)]
    pub provided: bool,
    #[serde(default)]
    pub what: String,
    #[serde(default)]
    pub dates: String,
    #[serde(default)]
    pub status: Option<ServiceStatus>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PendingItem {
    pub item: String,
    pub date: String,
    pub responsible: Option<Responsible>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClosingNoteContent {
    pub client_reason: String,
    pub reason_for_intake: String,
    pub services: Vec<ServiceBlock>,
    pub legal_scope: Option<LegalScope>,
    pub safety_concern: Option<bool>,
    pub safety_action: String,
    pub contact_date: String,
    pub contact_method: Option<ContactMethod>,
    pub contact_staff: String,
    pub told_how_to_return: Option<bool>,
    pub pending: Vec<PendingItem>,
}

impl ClosingNoteContent {
    pub fn with_all_services(mut self) -> Self {
        for kind in ServiceKind::ALL {
            if !self.services.iter().any(|s| s.kind == *kind) {
                self.services.push(ServiceBlock {
                    kind: *kind,
                    provided: false,
                    what: String::new(),
                    dates: String::new(),
                    status: None,
                });
            }
        }
        self.services
            .sort_by_key(|s| ServiceKind::ALL.iter().position(|k| *k == s.kind));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosingNoteSummary {
    pub id: String,
    pub state: NoteState,
    pub outcome: Option<CloseOutcome>,
    pub author_name: String,
    pub finalized_by_name: String,
    pub finalized_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseClosingNotes {
    pub notes: Vec<ClosingNoteSummary>,
    pub case_status: CaseStatus,
    pub can_start: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosingNote {
    pub id: String,
    pub case_id: String,
    pub case_name: String,
    pub case_status: CaseStatus,
    pub state: NoteState,
    pub outcome: Option<CloseOutcome>,
    pub content: ClosingNoteContent,
    pub author_id: String,
    pub author_name: String,
    pub finalized_by_name: String,
    pub finalized_at: String,
    pub revision: String,
    pub is_author: bool,
    pub can_edit: bool,
    pub can_finalize: bool,
    pub can_delete: bool,
}

impl ClosingNote {
    pub fn declining(&self) -> bool {
        self.case_status == CaseStatus::PendingReview
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClosingProblem {
    pub anchor: &'static str,
    pub message: String,
}

pub const STALE_NOTE_ERROR: &str =
    "This closing note changed since you opened it. Reload to see the latest version.";
pub const NOTE_FINALIZED_ERROR: &str = "This closing note is finalized and can't be changed.";
pub const NOTE_NOT_FOUND: &str = "Closing note not found.";
pub const CASE_FROZEN_ERROR: &str =
    "This case is closed, declined or withdrawn, so its closing notes can't be changed.";
pub const NOT_AUTHOR_ERROR: &str = "Only the person who started this closing note can change it.";
pub const NO_NOTE_ACCESS_ERROR: &str = "You can't change closing notes on this case.";
pub const CASE_CHANGED_ERROR: &str =
    "The case changed while you were working. Reload and try again.";
pub const FINAL_NOTE_ERRORS: &[&str] = &[
    STALE_NOTE_ERROR,
    NOTE_FINALIZED_ERROR,
    NOTE_NOT_FOUND,
    CASE_FROZEN_ERROR,
    NOT_AUTHOR_ERROR,
    NO_NOTE_ACCESS_ERROR,
    CASE_CHANGED_ERROR,
];
pub const MAX_CLIENT_REASON: usize = 1_000;
pub const MAX_ROWS: usize = 30;

pub fn needs_reload(message: &str) -> bool {
    FINAL_NOTE_ERRORS.iter().any(|e| message.contains(e))
}

pub fn takes_closing_notes(status: CaseStatus) -> bool {
    matches!(
        status,
        CaseStatus::Open | CaseStatus::Monitor | CaseStatus::PendingReview
    )
}

pub fn validate_draft(content: &ClosingNoteContent, today: &str) -> Result<(), String> {
    let short = |value: &str, label: &str| check_len(value, label, MAX_SHORT_TEXT);
    let long = |value: &str, label: &str| check_len(value, label, MAX_LONG_TEXT);
    check_len(
        &content.client_reason,
        "reason the client sees",
        MAX_CLIENT_REASON,
    )?;
    long(&content.reason_for_intake, "reason for intake")?;
    long(&content.safety_action, "safety action")?;
    short(&content.contact_staff, "staff member")?;
    if !content.contact_date.is_empty() {
        let Some(date) = parse_strict_iso(&content.contact_date) else {
            return Err("The last contact date must be a real date.".to_string());
        };
        if parse_iso(today).is_some_and(|today| date > today) {
            return Err("The last contact date can't be in the future.".to_string());
        }
    }
    if content.services.len() > ServiceKind::ALL.len() {
        return Err("This closing note has too many services.".to_string());
    }
    for (i, service) in content.services.iter().enumerate() {
        if content.services[..i].iter().any(|s| s.kind == service.kind) {
            return Err("Each service can only be listed once.".to_string());
        }
        long(&service.what, "service description")?;
        short(&service.dates, "service dates")?;
    }
    if content.pending.len() > MAX_ROWS {
        return Err(format!("Pending items can have at most {MAX_ROWS} rows."));
    }
    for item in &content.pending {
        short(&item.item, "pending item")?;
        if !item.date.is_empty() && parse_strict_iso(&item.date).is_none() {
            return Err("Each pending item date must be a real date.".to_string());
        }
    }
    Ok(())
}

pub fn problems_before_finalize(
    outcome: Option<CloseOutcome>,
    content: &ClosingNoteContent,
    declining: bool,
) -> Vec<ClosingProblem> {
    let mut out = Vec::new();
    let mut push = |anchor: &'static str, message: &str| {
        out.push(ClosingProblem {
            anchor,
            message: message.to_string(),
        })
    };
    if outcome.is_none() {
        push("outcome", "Choose the outcome.");
    }
    if declining && outcome == Some(CloseOutcome::ServicesCompleted) {
        push(
            "outcome",
            "This case is awaiting review, so it can't be closed as Services completed.",
        );
    }
    if declining && content.client_reason.trim().is_empty() {
        push(
            "outcome",
            "Add the reason the client will see. This case is awaiting review, so it will be declined.",
        );
    }
    let provided: Vec<&ServiceBlock> = content.services.iter().filter(|s| s.provided).collect();
    if provided.is_empty() {
        push("services", "Mark at least one service as provided.");
    }
    for service in &provided {
        if service.what.trim().is_empty() {
            push(
                "services",
                &format!("{}: say what was provided.", service.kind.label()),
            );
        }
        if service.status.is_none() {
            push(
                "services",
                &format!("{}: choose a status at closure.", service.kind.label()),
            );
        }
    }
    if provided.iter().any(|s| s.kind == ServiceKind::Legal) && content.legal_scope.is_none() {
        push("services", "Choose the scope of legal services.");
    }
    match content.safety_concern {
        None => push(
            "safety",
            "Answer whether the client reported any immediate safety concerns.",
        ),
        Some(true) if content.safety_action.trim().is_empty() => {
            push("safety", "Say what was done about the safety concern.")
        }
        _ => {}
    }
    if content.contact_date.trim().is_empty() {
        push("contact", "Add the date of the last contact.");
    }
    if content.contact_method.is_none() {
        push("contact", "Choose how the client was contacted.");
    }
    if content.contact_staff.trim().is_empty() {
        push("contact", "Add the staff member who made the contact.");
    }
    if content.told_how_to_return.is_none() {
        push(
            "contact",
            "Answer whether the client was told how to contact us again.",
        );
    }
    if content.pending.iter().any(|p| p.item.trim().is_empty()) {
        push("pending", "Fill in or remove each empty pending item.");
    }
    out
}

fn check_len(value: &str, label: &str, max: usize) -> Result<(), String> {
    if value.chars().count() > max {
        Err(format!("The {label} must be {max} characters or fewer."))
    } else {
        Ok(())
    }
}

#[server(prefix = "/api")]
pub async fn list_closing_notes(case_id: String) -> Result<CaseClosingNotes, ServerFnError> {
    use crate::server::db::{cases, closing_notes};
    use crate::server::permissions::{require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    require_cap(&user, &case_id, CaseCapability::ViewEvidence).await?;
    let case_status = cases::status(&case_id)
        .await
        .map_err(note_error)?
        .ok_or_else(|| ServerFnError::new("Case not found."))?;
    let notes = closing_notes::list(&case_id).await.map_err(note_error)?;
    let has_draft = notes.iter().any(|n| n.state == NoteState::Draft);
    let can_start = !has_draft && can_write(&user, &case_id, case_status).await;
    Ok(CaseClosingNotes {
        notes,
        case_status,
        can_start,
    })
}

#[server(prefix = "/api")]
pub async fn load_closing_note(note_id: String) -> Result<ClosingNote, ServerFnError> {
    use crate::server::db::closing_notes;
    use crate::server::permissions::require_user;

    let user = require_user().await?;
    let header = authorize_read(&user, &note_id).await?;
    let mut note = closing_notes::get(&note_id)
        .await
        .map_err(note_error)?
        .ok_or_else(|| ServerFnError::new("Closing note not found."))?;
    let draft = note.state == NoteState::Draft;
    note.is_author = note.author_id == user.id;
    note.can_edit =
        draft && note.is_author && can_write(&user, &header.case_id, note.case_status).await;
    note.can_finalize = draft && authorize_close(&user, &header.case_id).await.is_ok();
    note.can_delete = draft
        && delete_access(&user, &header, note.case_status)
            .await
            .is_ok();
    Ok(note)
}

#[server(prefix = "/api")]
pub async fn start_closing_note(case_id: String) -> Result<String, ServerFnError> {
    use crate::server::db::{cases, closing_notes};
    use crate::server::permissions::{require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    require_cap(&user, &case_id, CaseCapability::ViewEvidence).await?;
    let status = cases::status(&case_id)
        .await
        .map_err(note_error)?
        .ok_or_else(|| ServerFnError::new("Case not found."))?;
    if !can_write(&user, &case_id, status).await {
        return Err(ServerFnError::new(
            "You can't start a closing note on this case.",
        ));
    }
    let content = ClosingNoteContent {
        contact_staff: user.full_name(),
        ..Default::default()
    }
    .with_all_services();
    closing_notes::create(&case_id, &content, &user.id, &user.full_name())
        .await
        .map_err(note_error)
}

#[server(prefix = "/api")]
pub async fn save_closing_note_draft(
    note_id: String,
    outcome: Option<CloseOutcome>,
    content: ClosingNoteContent,
    revision: String,
) -> Result<String, ServerFnError> {
    use crate::server::db::closing_notes;
    use crate::server::permissions::require_user;

    let user = require_user().await?;
    authorize_author(&user, &note_id).await?;
    validate_draft(&content, &crate::helpers::dates::today()).map_err(ServerFnError::new)?;
    closing_notes::save_draft(&note_id, &user.id, &revision, outcome, &content)
        .await
        .map_err(note_error)
}

#[server(prefix = "/api")]
pub async fn delete_closing_note_draft(note_id: String) -> Result<(), ServerFnError> {
    use crate::server::db::closing_notes;
    use crate::server::permissions::require_user;

    let user = require_user().await?;
    let header = authorize_read(&user, &note_id).await?;
    let status = crate::server::db::cases::status(&header.case_id)
        .await
        .map_err(note_error)?
        .ok_or_else(|| ServerFnError::new("Case not found."))?;
    let closer = delete_access(&user, &header, status).await?;
    closing_notes::delete_draft(
        &note_id,
        &header.case_id,
        &user.id,
        &user.full_name(),
        closer,
    )
    .await
    .map_err(note_error)
}

#[server(prefix = "/api")]
pub async fn finalize_closing_note(
    note_id: String,
    outcome: Option<CloseOutcome>,
    content: ClosingNoteContent,
    revision: String,
) -> Result<(), ServerFnError> {
    use crate::server::db::closing_notes;
    use crate::server::notifications::{notify_case, notify_case_decision, Audience};
    use crate::server::permissions::require_user;
    use crate::server_fns::settings::NotificationKind;

    let user = require_user().await?;
    let case_id = authorize_read(&user, &note_id).await?.case_id;
    let status = authorize_close(&user, &case_id).await?;
    validate_draft(&content, &crate::helpers::dates::today()).map_err(ServerFnError::new)?;
    let done = closing_notes::finalize(
        &note_id,
        &case_id,
        status,
        outcome,
        &content,
        &revision,
        &user.id,
        &user.full_name(),
    )
    .await
    .map_err(note_error)?;

    if status == CaseStatus::PendingReview {
        notify_case_decision(
            case_id,
            user.id.clone(),
            user.full_name(),
            false,
            done.client_reason,
        );
    } else {
        notify_case(
            case_id.clone(),
            user.id.clone(),
            user.full_name(),
            NotificationKind::CaseData,
            "closed the case".to_string(),
            Audience::Everyone,
        );
        notify_case(
            case_id,
            user.id.clone(),
            user.full_name(),
            NotificationKind::CaseData,
            format!("recorded the closing outcome: {}", done.outcome.label()),
            Audience::StaffOnly,
        );
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn authorize_read(
    user: &crate::server_fns::users::User,
    note_id: &str,
) -> Result<crate::server::db::closing_notes::NoteHeader, ServerFnError> {
    use crate::server::db::closing_notes;
    use crate::server::permissions::require_cap;
    use crate::server_fns::capabilities::CaseCapability;

    crate::server_fns::crm::require_staff(user)?;
    let not_found = || ServerFnError::new(NOTE_NOT_FOUND);
    let header = closing_notes::header(note_id)
        .await
        .map_err(note_error)?
        .ok_or_else(not_found)?;
    require_cap(user, &header.case_id, CaseCapability::ViewEvidence)
        .await
        .map_err(|_| not_found())?;
    Ok(header)
}

#[cfg(feature = "ssr")]
async fn authorize_author(
    user: &crate::server_fns::users::User,
    note_id: &str,
) -> Result<String, ServerFnError> {
    let header = authorize_read(user, note_id).await?;
    if header.author_id != user.id {
        return Err(ServerFnError::new(NOT_AUTHOR_ERROR));
    }
    let status = crate::server::db::cases::status(&header.case_id)
        .await
        .map_err(note_error)?
        .ok_or_else(|| ServerFnError::new("Case not found."))?;
    if !takes_closing_notes(status) {
        return Err(ServerFnError::new(CASE_FROZEN_ERROR));
    }
    if !can_write(user, &header.case_id, status).await {
        return Err(ServerFnError::new(NO_NOTE_ACCESS_ERROR));
    }
    Ok(header.case_id)
}

#[cfg(feature = "ssr")]
async fn delete_access(
    user: &crate::server_fns::users::User,
    header: &crate::server::db::closing_notes::NoteHeader,
    status: CaseStatus,
) -> Result<Option<CaseStatus>, ServerFnError> {
    if header.author_id == user.id && can_write(user, &header.case_id, status).await {
        return Ok(None);
    }
    authorize_close(user, &header.case_id)
        .await
        .map(Some)
        .map_err(|_| ServerFnError::new(NO_NOTE_ACCESS_ERROR))
}

#[cfg(feature = "ssr")]
async fn can_write(
    user: &crate::server_fns::users::User,
    case_id: &str,
    status: CaseStatus,
) -> bool {
    takes_closing_notes(status)
        && crate::server::permissions::require_cap(
            user,
            case_id,
            crate::server_fns::capabilities::CaseCapability::AddNotes,
        )
        .await
        .is_ok()
}

#[cfg(feature = "ssr")]
async fn authorize_close(
    user: &crate::server_fns::users::User,
    case_id: &str,
) -> Result<CaseStatus, ServerFnError> {
    use crate::server::permissions::{has_volunteer_access, require_cap, require_operations_admin};
    use crate::server_fns::capabilities::CaseCapability;

    if !has_volunteer_access(user) {
        return Err(ServerFnError::new("Only staff can close a case."));
    }
    // Read outside the transaction; `finalize` re-checks it under the row lock.
    let status = crate::server::db::cases::status(case_id)
        .await
        .map_err(note_error)?
        .ok_or_else(|| ServerFnError::new("Case not found."))?;
    match status {
        CaseStatus::PendingReview => {
            require_operations_admin(user).map_err(|_| {
                ServerFnError::new("Only an operations admin can decline a case awaiting review.")
            })?;
            require_cap(user, case_id, CaseCapability::AddNotes).await?;
        }
        CaseStatus::Open | CaseStatus::Monitor => {
            require_cap(user, case_id, CaseCapability::EditCase).await?;
        }
        CaseStatus::Closed | CaseStatus::Declined | CaseStatus::Withdrawn => {
            return Err(ServerFnError::new(format!(
                "This case is {} and can't be closed again.",
                status.label().to_lowercase()
            )));
        }
    }
    Ok(status)
}

#[cfg(feature = "ssr")]
fn note_error(error: sqlx::Error) -> ServerFnError {
    match error {
        sqlx::Error::Protocol(message) => ServerFnError::new(message),
        sqlx::Error::Database(db) if db.code().as_deref() == Some("P0001") => {
            ServerFnError::new(NOTE_FINALIZED_ERROR)
        }
        other => {
            tracing::warn!("closing note request failed: {other}");
            ServerFnError::new("Something went wrong with the closing note. Try again.")
        }
    }
}
