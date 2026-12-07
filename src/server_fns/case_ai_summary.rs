//! AI case summary and proposed action plan, shown on a case's Overview.
//!
//! Staff only, like the approved case plan: reading needs `ViewCase`, the same
//! gate as the case notes the summary is drawn from, so it never shows anyone
//! more than they could already read. Generating a new version and deciding on
//! a proposed action both need `EditCase`.
//!
//! Nothing the model proposes takes effect by itself. A proposed action becomes
//! part of the approved case plan only when someone approves it and assigns it;
//! the summary is labelled as AI-generated until someone marks it reviewed.

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::server_fns::crm::coded_enum;

coded_enum!(AiSourceKind {
    CaseNote => ("case_note", "Case note"),
    LegacyNote => ("legacy_note", "Earlier note"),
    IntakeAnswers => ("intake_answers", "Intake answers"),
    CaseInformation => ("case_information", "Case information"),
    ApprovedPlan => ("approved_plan", "Approved case plan"),
});

coded_enum!(AiBasis {
    ClientReport => ("client_report", "Client report"),
    ThirdParty => ("third_party", "Third-party statement"),
    StaffObservation => ("staff_observation", "Staff observation"),
    CaseRecord => ("case_record", "Case record"),
});

coded_enum!(AiSectionKind {
    NeedsAndGoals => ("needs_and_goals", "Client's needs and goals"),
    Background => ("background", "Background and case history"),
    CurrentStatus => ("current_status", "Current legal and social service status"),
    DoneSoFar => ("done_so_far", "Services provided and actions completed"),
    RecentDevelopments => ("recent_developments", "Recent developments"),
    OutstandingNeeds => ("outstanding_needs", "Outstanding needs and unresolved issues"),
    MissingOrConflicting => ("missing_or_conflicting", "Missing or conflicting information"),
    ProfessionalReview => ("professional_review", "Worth a professional's review"),
});

coded_enum!(AiArea {
    Legal => ("legal", "Legal"),
    SocialServices => ("social_services", "Social services"),
    MentalHealth => ("mental_health", "Mental health"),
    CareerBuilding => ("career_building", "Career building"),
    CaseManagement => ("case_management", "Case management"),
});

coded_enum!(AiPriority {
    High => ("high", "High priority"),
    Medium => ("medium", "Medium priority"),
    Low => ("low", "Low priority"),
});

coded_enum!(AiDecision {
    Proposed => ("proposed", "Proposed"),
    Approved => ("approved", "Approved"),
    Deferred => ("deferred", "Deferred"),
    Rejected => ("rejected", "Rejected"),
});

coded_enum!(AiMode {
    Live => ("live", "Azure OpenAI"),
    Demo => ("demo", "Demo generator"),
    Off => ("off", "Turned off"),
});

/// One record the summary was given, as listed under "View sources".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiSource {
    /// Short handle the model cites, e.g. "N3" for the third case note.
    pub id: String,
    pub kind: AiSourceKind,
    /// What a person reads: "Case note · Telephone call · Oct 9".
    pub label: String,
    /// `YYYY-MM-DD` when the record has a date, else empty.
    pub date: String,
    /// The case note's id, so a source can be opened on the Case notes tab.
    #[serde(default)]
    pub note_id: String,
}

/// One statement in a summary section or in an action's rationale, always tied
/// to at least one source and to what kind of statement it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiPoint {
    pub text: String,
    pub basis: AiBasis,
    pub sources: Vec<String>,
    /// `YYYY-MM-DD`, for recent developments.
    #[serde(default)]
    pub date: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiSection {
    pub kind: AiSectionKind,
    pub points: Vec<AiPoint>,
}

/// A proposed next step as generated. Stored as-is; the decision lives beside
/// it so the proposal itself is never rewritten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiActionDetail {
    /// The client's need or goal this answers, in the record's own words.
    pub responds_to: AiPoint,
    pub step: String,
    pub rationale: Vec<AiPoint>,
    pub area: AiArea,
    pub priority: AiPriority,
    pub priority_reason: String,
    /// The role that must review it, e.g. "Supervising attorney".
    pub reviewer_role: String,
    /// A suggested follow-up, kept apart from any documented deadline.
    pub suggested_follow_up: String,
    /// Only a deadline that appears in the records, with its source.
    #[serde(default)]
    pub documented_deadline: Option<AiPoint>,
    /// What staff need to find out before acting.
    #[serde(default)]
    pub staff_to_clarify: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiAction {
    pub id: String,
    pub number: i32,
    pub title: String,
    pub detail: AiActionDetail,
    pub decision: AiDecision,
    pub decision_reason: String,
    pub decided_by_name: String,
    pub decided_on: String,
    /// True once an approved proposal is in the approved case plan.
    pub in_plan: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseAiSummary {
    pub id: String,
    pub version: i32,
    pub generator: String,
    pub requested_by_name: String,
    /// `YYYY-MM-DD HH:MM`.
    pub generated_at: String,
    pub sources: Vec<AiSource>,
    pub sections: Vec<AiSection>,
    pub actions: Vec<AiAction>,
    pub reviewed_by_name: String,
    pub reviewed_on: String,
}

impl CaseAiSummary {
    /// The latest dated source, for "records through Oct 20".
    pub fn sources_through(&self) -> String {
        self.sources
            .iter()
            .map(|s| s.date.as_str())
            .filter(|d| !d.is_empty())
            .max()
            .unwrap_or("")
            .to_string()
    }

    pub fn decided_count(&self) -> usize {
        self.actions
            .iter()
            .filter(|a| a.decision != AiDecision::Proposed)
            .count()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiVersionInfo {
    pub version: i32,
    pub generated_at: String,
    pub requested_by_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseAiSummaryView {
    /// The version asked for, else the newest finished one.
    pub summary: Option<CaseAiSummary>,
    pub latest_version: i32,
    pub history: Vec<AiVersionInfo>,
    /// A case note, intake answer or plan change since the newest version.
    pub newer_information_waiting: bool,
    /// The newest attempt failed; the version shown is the last good one.
    pub last_attempt_failed: String,
    pub generating: bool,
    /// Set by Refresh when nothing was generated, e.g. nothing had changed.
    #[serde(default)]
    pub notice: String,
    pub mode: AiMode,
    pub can_refresh: bool,
    pub can_review: bool,
}

/// The summary for a case: the newest version, or `version` when given.
#[server(prefix = "/api")]
pub async fn get_case_ai_summary(
    case_id: String,
    version: Option<i32>,
) -> Result<CaseAiSummaryView, ServerFnError> {
    use crate::server::permissions::{capabilities_on, require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    require_cap(&user, &case_id, CaseCapability::ViewCase).await?;
    // The summary repeats intake answers and case details, which the case page
    // only shows to people who can read the case's material.
    require_cap(&user, &case_id, CaseCapability::ViewEvidence).await?;
    let can_edit = capabilities_on(&user, &case_id)
        .await
        .map(|caps| caps.contains(&CaseCapability::EditCase))
        .unwrap_or(false);
    crate::server::ai_summary::view(&case_id, version, can_edit)
        .await
        .map_err(ServerFnError::new)
}

/// Generate a new version from the case's current records. Refuses when
/// nothing has changed since the newest version, so the same records are never
/// sent twice.
#[server(prefix = "/api")]
pub async fn refresh_case_ai_summary(case_id: String) -> Result<CaseAiSummaryView, ServerFnError> {
    use crate::server::permissions::{require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    require_cap(&user, &case_id, CaseCapability::EditCase).await?;
    require_cap(&user, &case_id, CaseCapability::ViewEvidence).await?;
    let notice = crate::server::ai_summary::refresh(&case_id, &user.id, &user.full_name())
        .await
        .map_err(ServerFnError::new)?;
    let mut view = crate::server::ai_summary::view(&case_id, None, true)
        .await
        .map_err(ServerFnError::new)?;
    view.notice = notice.unwrap_or_default();
    Ok(view)
}

/// Record that a person has read the summary against its sources.
#[server(prefix = "/api")]
pub async fn mark_ai_summary_reviewed(summary_id: String) -> Result<(), ServerFnError> {
    use crate::server::db::case_ai_summary;
    use crate::server::permissions::{require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    let case_id = case_ai_summary::summary_case(&summary_id)
        .await
        .map_err(ServerFnError::new)?
        .ok_or_else(|| ServerFnError::new("Summary not found."))?;
    require_cap(&user, &case_id, CaseCapability::EditCase).await?;
    require_cap(&user, &case_id, CaseCapability::ViewEvidence).await?;
    case_ai_summary::mark_reviewed(&summary_id, &case_id, &user.id, &user.full_name())
        .await
        .map_err(ServerFnError::new)
}

/// Approve, defer or reject one proposed action.
///
/// Approving adds it to the approved case plan, assigned to someone on the
/// case; `title` lets the reviewer reword it first. Deferring or rejecting
/// needs a reason. A decision is final for that version: the next version
/// proposes afresh.
#[server(prefix = "/api")]
pub async fn decide_ai_action(
    action_id: String,
    decision: AiDecision,
    reason: String,
    title: String,
    assignee_id: String,
    follow_up_on: String,
) -> Result<(), ServerFnError> {
    use crate::server::db::{case_ai_summary, case_plan};
    use crate::server::permissions::{require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;
    use crate::server_fns::crm::{clean_date, clean_text, MAX_LONG_TEXT, MAX_SHORT_TEXT};

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    let owner = case_ai_summary::action_owner(&action_id)
        .await
        .map_err(ServerFnError::new)?
        .ok_or_else(|| ServerFnError::new("Proposed action not found."))?;
    require_cap(&user, &owner.case_id, CaseCapability::EditCase).await?;
    require_cap(&user, &owner.case_id, CaseCapability::ViewEvidence).await?;
    let reason = clean_text(&reason, "reason", MAX_LONG_TEXT).map_err(ServerFnError::new)?;

    match decision {
        AiDecision::Proposed => Err(ServerFnError::new("Choose approve, defer or reject.")),
        AiDecision::Deferred | AiDecision::Rejected => {
            if reason.is_empty() {
                return Err(ServerFnError::new(
                    "Give a reason, so the team knows why it was set aside.",
                ));
            }
            case_ai_summary::decide(
                &action_id,
                &owner.case_id,
                decision,
                &reason,
                None,
                &user.id,
                &user.full_name(),
            )
            .await
            .map_err(ServerFnError::new)
        }
        AiDecision::Approved => {
            let title = clean_text(&title, "action", MAX_SHORT_TEXT).map_err(ServerFnError::new)?;
            if title.is_empty() {
                return Err(ServerFnError::new("Describe the action."));
            }
            let follow_up_on =
                clean_date(&follow_up_on, "follow-up date").map_err(ServerFnError::new)?;
            crate::server_fns::case_plan::reject_past(&follow_up_on, "The follow-up date")?;
            let assignee = case_plan::assignees(&owner.case_id)
                .await
                .map_err(ServerFnError::new)?
                .into_iter()
                .find(|a| a.id == assignee_id)
                .ok_or_else(|| ServerFnError::new("Choose someone who is on this case."))?;
            case_ai_summary::decide(
                &action_id,
                &owner.case_id,
                decision,
                &reason,
                Some((&title, &assignee, &follow_up_on)),
                &user.id,
                &user.full_name(),
            )
            .await
            .map_err(ServerFnError::new)
        }
    }
}
