use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::server_fns::case_plan::PlanAssignee;
use crate::server_fns::crm::coded_enum;

coded_enum!(AiRunStatus {
    Generating => ("generating", "Generating"),
    Ready => ("ready", "Ready"),
    Failed => ("failed", "Failed"),
});

coded_enum!(AiTrigger {
    Manual => ("manual", "First generation, started manually"),
    Refresh => ("refresh", "Refresh"),
    Auto => ("auto", "Automatic update"),
});

coded_enum!(SummaryReviewStatus {
    NotReviewed => ("not_reviewed", "Not reviewed"),
    Reviewed => ("reviewed", "Reviewed"),
    ReviewedWithEdits => ("reviewed_with_edits", "Reviewed with edits"),
});

coded_enum!(SummarySection {
    NeedsGoals => ("needs_goals", "Client's needs and goals"),
    Background => ("background", "Background and case history"),
    CurrentStatus => ("current_status", "Current legal and social service status"),
    DoneSoFar => ("done_so_far", "Done so far"),
    RecentDevelopments => ("recent_developments", "Recent developments"),
    MissingConflicting => ("missing_conflicting", "Missing or conflicting information"),
    StillNeeded => ("still_needed", "Still needed"),
    ProfessionalEye => ("professional_eye", "Worth a professional's eye"),
});

coded_enum!(FactKind {
    ClientReport => ("client_report", "Client report"),
    ThirdParty => ("third_party", "Third-party statement"),
    CaseRecord => ("case_record", "Case record"),
    Guide => ("guide", "Next-steps guide"),
});

coded_enum!(ActionPriority {
    High => ("high", "High priority"),
    Medium => ("medium", "Medium priority"),
    Low => ("low", "Low priority"),
});

coded_enum!(ActionArea {
    Legal => ("legal", "Legal"),
    SocialServices => ("social_services", "Social services"),
    MentalHealth => ("mental_health", "Mental health"),
    Housing => ("housing", "Housing"),
    Benefits => ("benefits", "Benefits"),
    Employment => ("employment", "Employment"),
    Immigration => ("immigration", "Immigration"),
    Other => ("other", "Other"),
});

coded_enum!(ActionDecision {
    Approved => ("approved", "Approved"),
    Deferred => ("deferred", "Deferred"),
    Rejected => ("rejected", "Rejected"),
});

coded_enum!(SourceKind {
    Note => ("note", "Case notes"),
    LegacyNote => ("legacy_note", "Legacy notes"),
    CaseInfo => ("case_info", "Case information"),
    People => ("people", "People on this case"),
    StatusHistory => ("status_history", "Case status history"),
    Task => ("task", "Approved case plan"),
    Intake => ("intake", "Intake answers"),
    LegalMemo => ("legal_memo", "Legal memos"),
    Document => ("document", "Uploaded documents"),
    Guide => ("guide", "Next-steps guide"),
});

coded_enum!(EligibilityStatus {
    Met => ("met", "Met"),
    PotentiallyUnmet => ("potentially_unmet", "Potentially unmet"),
    Unknown => ("unknown", "Still unknown"),
});

pub const AI_NOT_CONFIGURED: &str =
    "AI case summaries aren't turned on or connected on this server.";
pub const NOTHING_NEW: &str = "Nothing new since the last summary.";
pub const CASE_DAILY_LIMIT: i32 = 6;
pub const USER_DAILY_LIMIT: i32 = 20;
pub const LEGAL_MEMO_RESTRICTED: &str =
    "This version draws on legal memos or case documents you don't have access to.";
pub const PRIVACY_NOTE: &str = "Free text staff and the client typed is sent to the AI service: note and legacy note text with addenda, the signup message and stated priorities, task titles and outcome notes, legal memo titles and sections, case fields such as the court and outcome, and staff's reasons for earlier decisions. Before it is sent, the names of the client, family members and other people on the case are replaced with their role, and email addresses, phone numbers and docket numbers are masked. Other details staff typed, such as addresses or places, may still reach the service. Staff names and professional contacts' names and organizations are sent as written. The service also receives intake answers picked from lists, dates and the case status. Text from Word, PDF and text files uploaded to the case is sent too, with the masking above plus numbers of five or more digits, labeled birth dates and street addresses; other details in a document may still reach the service. It does not receive the birth dates recorded in the CRM or the case name.";
pub const POTENTIALLY_ELIGIBLE: &str = "Potentially eligible, verification required";
pub const ELIGIBILITY_ESTABLISHED: &str = "Criteria met according to documents on record";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiStatement {
    pub date: String,
    pub text: String,
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SummaryContent {
    pub needs_goals: Vec<AiStatement>,
    pub background: Vec<AiStatement>,
    pub current_status: Vec<AiStatement>,
    pub done_so_far: Vec<AiStatement>,
    pub recent_developments: Vec<AiStatement>,
    pub missing_conflicting: Vec<AiStatement>,
    pub still_needed: Vec<AiStatement>,
    pub professional_eye: Vec<AiStatement>,
}

impl SummaryContent {
    pub fn section(&self, section: SummarySection) -> &[AiStatement] {
        match section {
            SummarySection::NeedsGoals => &self.needs_goals,
            SummarySection::Background => &self.background,
            SummarySection::CurrentStatus => &self.current_status,
            SummarySection::DoneSoFar => &self.done_so_far,
            SummarySection::RecentDevelopments => &self.recent_developments,
            SummarySection::MissingConflicting => &self.missing_conflicting,
            SummarySection::StillNeeded => &self.still_needed,
            SummarySection::ProfessionalEye => &self.professional_eye,
        }
    }

    pub fn section_mut(&mut self, section: SummarySection) -> &mut Vec<AiStatement> {
        match section {
            SummarySection::NeedsGoals => &mut self.needs_goals,
            SummarySection::Background => &mut self.background,
            SummarySection::CurrentStatus => &mut self.current_status,
            SummarySection::DoneSoFar => &mut self.done_so_far,
            SummarySection::RecentDevelopments => &mut self.recent_developments,
            SummarySection::MissingConflicting => &mut self.missing_conflicting,
            SummarySection::StillNeeded => &mut self.still_needed,
            SummarySection::ProfessionalEye => &mut self.professional_eye,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceRecordView {
    pub ref_id: String,
    pub kind: SourceKind,
    pub record_id: String,
    pub label: String,
    pub version_label: String,
    pub as_of: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SummaryEditView {
    pub section: SummarySection,
    pub removed: String,
    pub added: String,
    pub edited_by_name: String,
    pub edited_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SummaryView {
    pub id: String,
    pub case_id: String,
    pub version_no: Option<i32>,
    pub status: AiRunStatus,
    pub trigger: AiTrigger,
    pub trigger_note: String,
    pub started_by_name: String,
    pub started_at: String,
    pub finished_at: String,
    pub error: String,
    pub prompt_version: String,
    pub model: String,
    pub records_through: String,
    pub source_count: i32,
    pub uses_legal_memos: bool,
    pub restricted: bool,
    pub restricted_message: String,
    pub content: Option<SummaryContent>,
    pub review_status: SummaryReviewStatus,
    pub reviewed_by_name: String,
    pub reviewed_by_role: String,
    pub reviewed_at: String,
    pub review_reason: String,
    pub edits: Vec<SummaryEditView>,
    pub sources: Vec<SourceRecordView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WhyFact {
    pub fact: String,
    pub kind: FactKind,
    pub sources: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TeamAssignment {
    pub role: String,
    pub task: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EligibilityCriterion {
    pub criterion: String,
    pub status: EligibilityStatus,
    pub documents_needed: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DecisionEdit {
    pub field: String,
    pub removed: String,
    pub added: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApprovedTask {
    pub role: String,
    pub task: String,
    pub assignee_id: String,
    pub assignee_name: String,
    pub follow_up_on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecisionView {
    pub decision: ActionDecision,
    pub reason: String,
    pub decided_by_name: String,
    pub decided_by_role: String,
    pub decided_at: String,
    pub edits: Vec<DecisionEdit>,
    pub tasks: Vec<ApprovedTask>,
    pub case_plan_action_id: Option<String>,
    pub carried_forward: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanProgress {
    pub open_tasks: i64,
    pub closed_tasks: i64,
    pub completed_tasks: i64,
    pub last_outcome_notes: String,
    pub last_outcome_on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionView {
    pub id: String,
    pub ord: i32,
    pub title: String,
    pub client_need_quote: String,
    pub need_source: String,
    pub step: String,
    pub why: Vec<WhyFact>,
    pub priority: ActionPriority,
    pub priority_reason: String,
    pub area: ActionArea,
    pub required_reviewer_role: String,
    pub suggested_follow_up: String,
    pub deadline_note: String,
    pub clarify: Vec<String>,
    pub documents: Vec<String>,
    pub team_assignments: Vec<TeamAssignment>,
    pub eligibility: Vec<EligibilityCriterion>,
    pub eligibility_note: String,
    pub carried_from_action_id: Option<String>,
    pub decision: Option<DecisionView>,
    pub previous_decision: Option<DecisionView>,
    pub progress: Option<PlanProgress>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanView {
    pub id: String,
    pub case_id: String,
    pub summary_id: String,
    pub version_no: Option<i32>,
    pub status: AiRunStatus,
    pub trigger: AiTrigger,
    pub trigger_note: String,
    pub started_by_name: String,
    pub started_at: String,
    pub finished_at: String,
    pub error: String,
    pub prompt_version: String,
    pub model: String,
    pub records_through: String,
    pub source_count: i32,
    pub uses_legal_memos: bool,
    pub restricted: bool,
    pub restricted_message: String,
    pub actions: Vec<ActionView>,
    pub sources: Vec<SourceRecordView>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NewerInfo {
    pub count: i64,
    pub notes: i64,
    pub contacts: i64,
    pub status_changes: i64,
    pub legal_memos: i64,
    pub tasks: i64,
    pub case_details: i64,
}

pub const SET_BY_STAFF: &str = "set by staff";

/// The state the recommended next steps are written for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AiStateView {
    /// Two-letter code, or empty when unknown.
    pub code: String,
    pub name: String,
    /// Where it came from, e.g. "set by staff".
    pub how: String,
    /// The state the intake points to, or empty.
    pub detected_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaseAiOverview {
    pub summary: Option<SummaryView>,
    pub summary_shown: Option<SummaryView>,
    pub plan: Option<PlanView>,
    pub plan_shown: Option<PlanView>,
    pub records_available: i64,
    pub records_available_through: String,
    pub newer_info: NewerInfo,
    pub ai_configured: bool,
    pub can_edit: bool,
    #[serde(default)]
    pub state: AiStateView,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiRunState {
    pub id: String,
    pub status: AiRunStatus,
    pub started_at: String,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiGenerationProgress {
    pub generating: bool,
    pub summary: Option<AiRunState>,
    pub plan: Option<AiRunState>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SummaryEditInput {
    pub section: SummarySection,
    pub removed: String,
    pub added: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApprovalTaskInput {
    pub from_assignment: Option<usize>,
    pub role: String,
    pub task: String,
    pub assignee_id: String,
    pub follow_up_on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceUsage {
    pub record: SourceRecordView,
    pub in_summary: bool,
    pub in_plan: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceGroup {
    pub kind: SourceKind,
    pub records: Vec<SourceUsage>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiSourceList {
    pub summary_version: Option<i32>,
    pub plan_version: Option<i32>,
    pub generated_at: String,
    pub groups: Vec<SourceGroup>,
    pub draft_notes: i64,
    pub folders_not_connected: Vec<String>,
    pub privacy_note: String,
    pub restricted_message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PastAction {
    pub action_id: String,
    pub title: String,
    pub plan_version: i32,
    pub decision: ActionDecision,
    pub reason: String,
    pub decided_at: String,
    pub completed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionDetail {
    pub case_id: String,
    pub plan_id: String,
    pub plan_version: i32,
    pub plan_is_latest: bool,
    pub position: usize,
    pub total: usize,
    pub prev_action_id: Option<String>,
    pub next_action_id: Option<String>,
    pub action: ActionView,
    pub sources: Vec<SourceRecordView>,
    pub past_actions: Vec<PastAction>,
    pub assignees: Vec<PlanAssignee>,
    pub can_decide: bool,
    pub next_court_date: String,
}

pub const MAX_REVIEW_EDITS: usize = 50;
pub const MAX_APPROVAL_TASKS: usize = 10;

#[server(prefix = "/api")]
pub async fn ai_overview(case_id: String) -> Result<CaseAiOverview, ServerFnError> {
    use crate::server::ai_case::{inputs, jurisdiction};
    use crate::server::config::AzureConfig;
    use crate::server::db::ai_case;

    let user = authorize(&case_id).await?;
    let can_edit = can_edit(&user, &case_id).await;
    let evidence = can_view_evidence(&user, &case_id).await;
    let summary = ai_case::latest_summary(&case_id).await.map_err(db_error)?;
    let summary_shown = match &summary {
        Some(s) if s.status == AiRunStatus::Ready => Some(s.clone()),
        _ => ai_case::latest_ready_summary(&case_id).await.map_err(db_error)?,
    };
    let plan = ai_case::latest_plan(&case_id).await.map_err(db_error)?;
    let plan_shown = match &plan {
        Some(p) if p.status == AiRunStatus::Ready => Some(p.clone()),
        _ => ai_case::latest_ready_plan(&case_id).await.map_err(db_error)?,
    };
    let (records_available, records_through) =
        inputs::availability(&case_id).await.map_err(db_error)?;
    let newer_info = match ai_case::newer_info_since(&case_id)
        .await
        .map_err(db_error)?
    {
        Some(since) => ai_case::newer_info(&case_id, since)
            .await
            .map_err(db_error)?,
        None => NewerInfo::default(),
    };
    let state = jurisdiction::for_case(&case_id).await.map_err(db_error)?;
    Ok(CaseAiOverview {
        summary: summary.map(|v| restrict_summary(v, evidence)),
        summary_shown: summary_shown.map(|v| restrict_summary(v, evidence)),
        plan: plan.map(|v| restrict_plan(v, evidence)),
        plan_shown: plan_shown.map(|v| restrict_plan(v, evidence)),
        records_available,
        records_available_through: records_through
            .map(crate::server::db::local_stamp)
            .unwrap_or_default(),
        newer_info,
        ai_configured: crate::server::ai_case::available(&AzureConfig::from_env()),
        can_edit,
        state: AiStateView {
            name: state.name().to_string(),
            detected_name: crate::helpers::us_states::state_name(&state.detected)
                .unwrap_or_default()
                .to_string(),
            code: state.code,
            how: state.how,
        },
    })
}

/// Set the state the next steps are written for, or clear it (empty) to go back
/// to the one the intake points to.
#[server(prefix = "/api")]
pub async fn set_ai_state(case_id: String, state: String) -> Result<(), ServerFnError> {
    use crate::helpers::us_states::state_code;
    use crate::server::db::ai_case;

    let user = authorize_edit(&case_id).await?;
    let state = if state.trim().is_empty() {
        ""
    } else {
        state_code(&state).ok_or_else(|| ServerFnError::new("Choose a state from the list."))?
    };
    ai_case::set_chosen_state(&case_id, state, &user.id, &user.full_name())
        .await
        .map_err(db_error)
}

#[server(prefix = "/api")]
pub async fn start_ai_generation(case_id: String, refresh: bool) -> Result<(), ServerFnError> {
    use crate::server::ai_case::{start_generation, Starter};
    use crate::server::db::ai_case;
    use crate::server::db::throttle::{self, Action};

    let user = authorize_edit(&case_id).await?;
    if let Some(since) = ai_case::newer_info_since(&case_id).await.map_err(db_error)? {
        let (summary, plan) = ai_case::latest_runs(&case_id).await.map_err(db_error)?;
        let failed = [&summary, &plan]
            .iter()
            .any(|run| run.as_ref().is_some_and(|r| r.status == AiRunStatus::Failed));
        let newer = ai_case::newer_info(&case_id, since).await.map_err(db_error)?;
        if !failed && newer.count == 0 {
            return Err(ServerFnError::new(NOTHING_NEW));
        }
    }
    let case_used = throttle::used_in_last_day(Action::AiCaseGeneration, &case_id)
        .await
        .map_err(db_error)?;
    if case_used >= CASE_DAILY_LIMIT {
        return Err(ServerFnError::new(format!(
            "This case has had {CASE_DAILY_LIMIT} AI refreshes in the last day. Try again tomorrow."
        )));
    }
    let user_used = throttle::used_in_last_day(Action::AiUserGeneration, &user.id)
        .await
        .map_err(db_error)?;
    if user_used >= USER_DAILY_LIMIT {
        return Err(ServerFnError::new(format!(
            "You've started {USER_DAILY_LIMIT} AI refreshes in the last day. Try again tomorrow."
        )));
    }
    let actor = user.full_name();
    start_generation(
        &case_id,
        Starter {
            trigger: if refresh {
                AiTrigger::Refresh
            } else {
                AiTrigger::Manual
            },
            trigger_note: "",
            actor_user_id: Some(&user.id),
            actor: &actor,
        },
    )
    .await
    .map_err(ServerFnError::new)?;
    for (action, identifier) in [
        (Action::AiCaseGeneration, case_id.as_str()),
        (Action::AiUserGeneration, user.id.as_str()),
    ] {
        if let Err(e) = throttle::count_use(action, identifier).await {
            tracing::warn!("counting an AI refresh failed: {e}");
        }
    }
    Ok(())
}

#[server(prefix = "/api")]
pub async fn ai_generation_status(case_id: String) -> Result<AiGenerationProgress, ServerFnError> {
    use crate::server::db::ai_case;

    authorize(&case_id).await?;
    let (summary, plan) = ai_case::latest_runs(&case_id).await.map_err(db_error)?;
    let generating = [&summary, &plan]
        .iter()
        .any(|run| run.as_ref().is_some_and(|r| r.status == AiRunStatus::Generating));
    Ok(AiGenerationProgress {
        generating,
        summary,
        plan,
    })
}

#[server(prefix = "/api")]
pub async fn review_summary(
    summary_id: String,
    status: SummaryReviewStatus,
    reason: String,
    #[server(default)] edits: Vec<SummaryEditInput>,
) -> Result<(), ServerFnError> {
    use crate::server::db::ai_case::{self, ReviewInput};
    use crate::server_fns::crm::{clean_text, MAX_LONG_TEXT};

    let header = ai_case::summary_header(&summary_id)
        .await
        .map_err(db_error)?
        .ok_or_else(|| ServerFnError::new("Summary not found."))?;
    let user = authorize_edit(&header.case_id).await?;
    if header.uses_legal_memos {
        require_evidence(&user, &header.case_id).await?;
    }
    if header.status != AiRunStatus::Ready {
        return Err(ServerFnError::new("Only a finished summary can be reviewed."));
    }
    if header.review_status != SummaryReviewStatus::NotReviewed {
        return Err(ServerFnError::new("This summary has already been reviewed."));
    }
    let reason = clean_text(&reason, "reason", MAX_LONG_TEXT).map_err(ServerFnError::new)?;
    let mut cleaned = Vec::with_capacity(edits.len());
    for edit in &edits {
        let removed =
            clean_text(&edit.removed, "removed text", MAX_LONG_TEXT).map_err(ServerFnError::new)?;
        let added =
            clean_text(&edit.added, "added text", MAX_LONG_TEXT).map_err(ServerFnError::new)?;
        if removed.is_empty() && added.is_empty() {
            continue;
        }
        cleaned.push(SummaryEditInput {
            section: edit.section,
            removed,
            added,
        });
    }
    match status {
        SummaryReviewStatus::NotReviewed => {
            return Err(ServerFnError::new("Choose reviewed or reviewed with edits."));
        }
        SummaryReviewStatus::Reviewed if !cleaned.is_empty() => {
            return Err(ServerFnError::new(
                "You recorded edits. Mark the summary as reviewed with edits.",
            ));
        }
        SummaryReviewStatus::ReviewedWithEdits if cleaned.is_empty() => {
            return Err(ServerFnError::new("Record at least one edit."));
        }
        SummaryReviewStatus::ReviewedWithEdits if reason.is_empty() => {
            return Err(ServerFnError::new("Give a reason for the edits."));
        }
        _ => {}
    }
    if cleaned.len() > MAX_REVIEW_EDITS {
        return Err(ServerFnError::new(format!(
            "A review can record at most {MAX_REVIEW_EDITS} edits."
        )));
    }
    ai_case::review_summary(ReviewInput {
        summary_id: &summary_id,
        status,
        reason: &reason,
        edits: &cleaned,
        actor_user_id: &user.id,
        actor: &user.full_name(),
    })
    .await
    .map_err(db_error)
}

#[server(prefix = "/api")]
pub async fn decide_action(
    action_id: String,
    decision: ActionDecision,
    reason: String,
    #[server(default)] tasks: Vec<ApprovalTaskInput>,
) -> Result<(), ServerFnError> {
    use crate::server::db::ai_case::{self, NewDecision};
    use crate::server::db::case_plan;
    use crate::server_fns::crm::{clean_date, clean_text, MAX_LONG_TEXT, MAX_SHORT_TEXT};

    let header = ai_case::action_header(&action_id)
        .await
        .map_err(db_error)?
        .ok_or_else(|| ServerFnError::new("Proposed action not found."))?;
    let user = authorize_edit(&header.case_id).await?;
    if header.uses_legal_memos {
        require_evidence(&user, &header.case_id).await?;
    }
    let reason = clean_text(&reason, "reason", MAX_LONG_TEXT).map_err(ServerFnError::new)?;
    if decision != ActionDecision::Approved && reason.is_empty() {
        return Err(ServerFnError::new(format!(
            "Give a reason to {} this action.",
            if decision == ActionDecision::Deferred {
                "defer"
            } else {
                "reject"
            }
        )));
    }

    let mut approved = Vec::new();
    let mut edits = Vec::new();
    if decision == ActionDecision::Approved {
        if tasks.is_empty() {
            return Err(ServerFnError::new(
                "Assign at least one task to someone on this case.",
            ));
        }
        if tasks.len() > MAX_APPROVAL_TASKS {
            return Err(ServerFnError::new(format!(
                "An action can have at most {MAX_APPROVAL_TASKS} tasks."
            )));
        }
        let assignees = case_plan::assignees(&header.case_id)
            .await
            .map_err(db_error)?;
        let earliest = (chrono::Local::now() - chrono::Duration::days(1))
            .format("%Y-%m-%d")
            .to_string();
        for task in &tasks {
            let assignee = assignees
                .iter()
                .find(|a| a.id == task.assignee_id)
                .ok_or_else(|| ServerFnError::new("Choose someone who is on this case for each task."))?;
            let role = clean_text(&task.role, "role", MAX_SHORT_TEXT).map_err(ServerFnError::new)?;
            let text = clean_text(&task.task, "task", MAX_LONG_TEXT).map_err(ServerFnError::new)?;
            let follow_up_on =
                clean_date(&task.follow_up_on, "follow-up date").map_err(ServerFnError::new)?;
            if !follow_up_on.is_empty() && follow_up_on < earliest {
                return Err(ServerFnError::new("The follow-up date can't be in the past."));
            }
            match task
                .from_assignment
                .and_then(|i| header.team_assignments.get(i))
            {
                Some(proposed) => {
                    if proposed.role != role {
                        edits.push(DecisionEdit {
                            field: "Responsible role".into(),
                            removed: proposed.role.clone(),
                            added: role.clone(),
                        });
                    }
                    if proposed.task != text {
                        edits.push(DecisionEdit {
                            field: format!("Task for {role}"),
                            removed: proposed.task.clone(),
                            added: text.clone(),
                        });
                    }
                }
                None => edits.push(DecisionEdit {
                    field: "Added task".into(),
                    removed: String::new(),
                    added: format!("{role}: {text}"),
                }),
            }
            approved.push(ApprovedTask {
                role,
                task: text,
                assignee_id: assignee.id.clone(),
                assignee_name: assignee.name.clone(),
                follow_up_on,
            });
        }
    }

    ai_case::decide(NewDecision {
        action_id: &action_id,
        case_id: &header.case_id,
        decision,
        reason: &reason,
        edits,
        tasks: approved,
        actor_user_id: &user.id,
        actor: &user.full_name(),
    })
    .await
    .map_err(db_error)
}

#[server(prefix = "/api")]
pub async fn summary_history(case_id: String) -> Result<Vec<SummaryView>, ServerFnError> {
    let user = authorize(&case_id).await?;
    let evidence = can_view_evidence(&user, &case_id).await;
    Ok(crate::server::db::ai_case::summary_history(&case_id)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(|v| restrict_summary(v, evidence))
        .collect())
}

#[server(prefix = "/api")]
pub async fn plan_history(case_id: String) -> Result<Vec<PlanView>, ServerFnError> {
    let user = authorize(&case_id).await?;
    let evidence = can_view_evidence(&user, &case_id).await;
    Ok(crate::server::db::ai_case::plan_history(&case_id)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(|v| restrict_plan(v, evidence))
        .collect())
}

#[server(prefix = "/api")]
pub async fn ai_sources(case_id: String) -> Result<AiSourceList, ServerFnError> {
    use crate::server::db::ai_case;

    let user = authorize(&case_id).await?;
    let evidence = can_view_evidence(&user, &case_id).await;
    let summary = ai_case::latest_ready_summary(&case_id)
        .await
        .map_err(db_error)?
        .map(|v| restrict_summary(v, evidence));
    let plan = ai_case::latest_ready_plan(&case_id)
        .await
        .map_err(db_error)?
        .map(|v| restrict_plan(v, evidence));
    let mut groups: Vec<SourceGroup> = SourceKind::ALL
        .iter()
        .map(|kind| SourceGroup {
            kind: *kind,
            records: Vec::new(),
        })
        .collect();
    let used = summary
        .iter()
        .flat_map(|s| s.sources.iter().map(|r| (r, true)))
        .chain(plan.iter().flat_map(|p| p.sources.iter().map(|r| (r, false))));
    for (record, from_summary) in used {
        let Some(group) = groups.iter_mut().find(|g| g.kind == record.kind) else {
            continue;
        };
        let existing = group.records.iter_mut().find(|u| {
            u.record.record_id == record.record_id && u.record.label == record.label
        });
        match existing {
            Some(usage) => {
                usage.in_summary |= from_summary;
                usage.in_plan |= !from_summary;
            }
            None => group.records.push(SourceUsage {
                record: record.clone(),
                in_summary: from_summary,
                in_plan: !from_summary,
            }),
        }
    }
    groups.retain(|g| !g.records.is_empty());
    Ok(AiSourceList {
        summary_version: summary.as_ref().and_then(|s| s.version_no),
        plan_version: plan.as_ref().and_then(|p| p.version_no),
        generated_at: summary
            .as_ref()
            .map(|s| s.finished_at.clone())
            .unwrap_or_default(),
        groups,
        draft_notes: ai_case::draft_note_count(&case_id)
            .await
            .map_err(db_error)?,
        folders_not_connected: crate::server::ai_case::documents::SKIPPED_FOLDERS
            .iter()
            .map(|f| f.to_string())
            .collect(),
        privacy_note: PRIVACY_NOTE.to_string(),
        restricted_message: summary
            .iter()
            .map(|s| (s.restricted, &s.restricted_message))
            .chain(plan.iter().map(|p| (p.restricted, &p.restricted_message)))
            .find(|(restricted, _)| *restricted)
            .map(|(_, message)| message.clone())
            .unwrap_or_default(),
    })
}

#[server(prefix = "/api")]
pub async fn ai_action_detail(action_id: String) -> Result<ActionDetail, ServerFnError> {
    use crate::server::db::{ai_case, case_plan};

    let header = ai_case::action_header(&action_id)
        .await
        .map_err(db_error)?
        .ok_or_else(|| ServerFnError::new("Proposed action not found."))?;
    let user = authorize(&header.case_id).await?;
    let evidence = can_view_evidence(&user, &header.case_id).await;
    if header.uses_legal_memos && !evidence {
        return Err(ServerFnError::new(LEGAL_MEMO_RESTRICTED));
    }
    let plan = ai_case::plan(&header.plan_id)
        .await
        .map_err(db_error)?
        .filter(|p| p.status == AiRunStatus::Ready)
        .ok_or_else(|| ServerFnError::new("Proposed action not found."))?;
    let plan_version = plan.version_no.unwrap_or_default();
    let index = plan
        .actions
        .iter()
        .position(|a| a.id == action_id)
        .ok_or_else(|| ServerFnError::new("Proposed action not found."))?;
    let latest = ai_case::latest_ready_plan_id(&header.case_id)
        .await
        .map_err(db_error)?;
    let plan_is_latest = latest.as_deref() == Some(plan.id.as_str());
    let can_edit = can_edit(&user, &header.case_id).await;
    let action = plan.actions[index].clone();
    let past_actions = ai_case::prior_decided_actions(&header.case_id)
        .await
        .map_err(db_error)?
        .into_iter()
        .filter(|p| evidence || !p.uses_legal_memos)
        .map(|p| p.past)
        .filter(|p| p.plan_version < plan_version)
        .collect();
    let next_court_date = crate::server::ai_case::inputs::next_court_date(&header.case_id)
        .await
        .map_err(db_error)?;
    let assignees = if can_edit {
        case_plan::assignees(&header.case_id)
            .await
            .map_err(db_error)?
    } else {
        Vec::new()
    };
    Ok(ActionDetail {
        case_id: header.case_id,
        plan_id: plan.id.clone(),
        plan_version,
        plan_is_latest,
        position: index + 1,
        total: plan.actions.len(),
        prev_action_id: index
            .checked_sub(1)
            .and_then(|i| plan.actions.get(i))
            .map(|a| a.id.clone()),
        next_action_id: plan.actions.get(index + 1).map(|a| a.id.clone()),
        can_decide: can_edit && plan_is_latest && action.decision.is_none(),
        action,
        sources: plan.sources,
        past_actions,
        assignees,
        next_court_date,
    })
}

#[cfg(feature = "ssr")]
async fn authorize(case_id: &str) -> Result<crate::server_fns::users::User, ServerFnError> {
    use crate::server::permissions::{require_cap, require_user};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    crate::server_fns::crm::require_staff(&user)?;
    require_cap(&user, case_id, CaseCapability::ViewCase).await?;
    Ok(user)
}

#[cfg(feature = "ssr")]
async fn authorize_edit(case_id: &str) -> Result<crate::server_fns::users::User, ServerFnError> {
    use crate::server::permissions::require_cap;
    use crate::server_fns::capabilities::CaseCapability;

    let user = authorize(case_id).await?;
    require_cap(&user, case_id, CaseCapability::EditCase).await?;
    Ok(user)
}

#[cfg(feature = "ssr")]
async fn can_edit(user: &crate::server_fns::users::User, case_id: &str) -> bool {
    use crate::server::permissions::require_cap;
    use crate::server_fns::capabilities::CaseCapability;

    require_cap(user, case_id, CaseCapability::EditCase)
        .await
        .is_ok()
}

#[cfg(feature = "ssr")]
async fn can_view_evidence(user: &crate::server_fns::users::User, case_id: &str) -> bool {
    require_evidence(user, case_id).await.is_ok()
}

#[cfg(feature = "ssr")]
async fn require_evidence(
    user: &crate::server_fns::users::User,
    case_id: &str,
) -> Result<(), ServerFnError> {
    use crate::server::permissions::require_cap;
    use crate::server_fns::capabilities::CaseCapability;

    require_cap(user, case_id, CaseCapability::ViewEvidence)
        .await
        .map_err(|_| ServerFnError::new(LEGAL_MEMO_RESTRICTED))
}

#[cfg(feature = "ssr")]
fn restrict_summary(mut view: SummaryView, can_view_evidence: bool) -> SummaryView {
    if view.uses_legal_memos && !can_view_evidence {
        view.content = None;
        view.edits.clear();
        view.review_reason.clear();
        view.sources
            .retain(|s| !matches!(s.kind, SourceKind::LegalMemo | SourceKind::Document));
        view.restricted = true;
        view.restricted_message = LEGAL_MEMO_RESTRICTED.to_string();
    }
    view
}

#[cfg(feature = "ssr")]
fn restrict_plan(mut view: PlanView, can_view_evidence: bool) -> PlanView {
    if view.uses_legal_memos && !can_view_evidence {
        view.actions.clear();
        view.sources
            .retain(|s| !matches!(s.kind, SourceKind::LegalMemo | SourceKind::Document));
        view.restricted = true;
        view.restricted_message = LEGAL_MEMO_RESTRICTED.to_string();
    }
    view
}

#[cfg(feature = "ssr")]
fn db_error(error: sqlx::Error) -> ServerFnError {
    match error {
        sqlx::Error::Protocol(message) => ServerFnError::new(message),
        other => {
            tracing::warn!("AI case request failed: {other}");
            ServerFnError::new("Something went wrong. Try again.")
        }
    }
}
