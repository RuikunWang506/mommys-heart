//! Structured Case Notes persistence (SSR only).
//!
//! This repository owns note lifecycle transactions, draft isolation, immutable
//! final records/addenda, and the restricted note audit table.

use serde_json::json;

use crate::server::db::case_plan::{self, NewPlanAction, NewPlanTask};
use crate::server::db::{ids, now_stamp, pool};
use crate::server_fns::case_notes::{
    AddendumCategory, CaseNoteAddendum, CaseNoteAddendumInput, CaseNoteAudience,
    CaseNoteAuditAction, CaseNoteAuditEntry, CaseNoteContext, CaseNoteDetail, CaseNoteDraftInput,
    CaseNoteFollowUp, CaseNoteValidationError, SavedDraft, DRAFT_CHANGED_ELSEWHERE,
    follow_up_field,
    CaseNoteInteractionType, CaseNoteListFilters, CaseNoteListItem, CaseNoteState,
    CompletionOutcome, ContactCategory, ContactDirection, ContactStatus, InformationSource,
    NoteParticipant, ServiceArea,
    UrgencyLevel, ValidatedCaseNoteFinalization, NARRATIVE_PROMPTS,
};
use crate::server_fns::case_plan::{PlanAssignee, PlanSource};
use crate::server_fns::cases::{CaseNote as LegacyCaseNote, LegacyCaseNoteAddendum};
use crate::server_fns::pagination::Page;
use crate::server_fns::users::{AccountRole, User};

#[derive(sqlx::FromRow)]
struct CaseNoteListRow {
    id: String,
    case_id: String,
    state: String,
    audience: String,
    author_user_id: String,
    author: String,
    author_role_snapshot: String,
    created_at: String,
    updated_at: String,
    finalized_at: String,
    discarded_at: String,
    activity_date: String,
    total_minutes: Option<i32>,
    primary_interaction: String,
    urgency: String,
    addendum_count: i64,
    excerpt: String,
}

impl CaseNoteListRow {
    fn into_item(self) -> CaseNoteListItem {
        CaseNoteListItem {
            id: self.id,
            case_id: self.case_id,
            state: CaseNoteState::from_slug(&self.state).unwrap_or(CaseNoteState::Legacy),
            audience: CaseNoteAudience::from_slug(&self.audience)
                .unwrap_or(CaseNoteAudience::SharedLegacy),
            author_user_id: self.author_user_id,
            author: self.author,
            author_role_snapshot: AccountRole::from_slug(&self.author_role_snapshot),
            created_at: self.created_at,
            updated_at: self.updated_at,
            finalized_at: self.finalized_at,
            discarded_at: self.discarded_at,
            activity_date: self.activity_date,
            total_minutes: self.total_minutes,
            primary_interaction: CaseNoteInteractionType::from_slug(&self.primary_interaction),
            urgency: UrgencyLevel::from_slug(&self.urgency),
            addendum_count: self.addendum_count,
            excerpt: excerpt(&self.excerpt),
        }
    }
}

#[derive(sqlx::FromRow)]
struct CaseNoteDetailRow {
    id: String,
    version: String,
    case_id: String,
    state: String,
    audience: String,
    author_user_id: String,
    author: String,
    author_role_snapshot: String,
    created_at: String,
    updated_at: String,
    finalized_at: String,
    discarded_at: String,
    signature_name: String,
    signature_signed_at: String,
    body: String,
    activity_date: String,
    start_time: String,
    end_time: String,
    total_minutes: Option<i32>,
    location: String,
    delayed_entry_reason: String,
    primary_interaction: String,
    contact_category: String,
    contact_direction: String,
    completion_outcome: String,
    participant_summary: String,
    service_areas: Vec<String>,
    purpose: String,
    client_reported_info: String,
    verified_observed_info: String,
    information_sources: Vec<String>,
    actions_taken: String,
    outcome_response: String,
    progress_barriers: String,
    urgency: String,
    urgency_details: String,
    next_steps: String,
    next_steps_not_applicable: bool,
    narrative: String,
    contact_status: String,
    participants: Vec<String>,
    form_version: i16,
}

impl CaseNoteDetailRow {
    fn into_detail(
        self,
        addenda: Vec<CaseNoteAddendum>,
        follow_ups: Vec<CaseNoteFollowUp>,
    ) -> CaseNoteDetail {
        CaseNoteDetail {
            id: self.id,
            case_id: self.case_id,
            state: CaseNoteState::from_slug(&self.state).unwrap_or(CaseNoteState::Legacy),
            audience: CaseNoteAudience::from_slug(&self.audience)
                .unwrap_or(CaseNoteAudience::SharedLegacy),
            author_user_id: self.author_user_id,
            author: self.author,
            author_role_snapshot: AccountRole::from_slug(&self.author_role_snapshot),
            created_at: self.created_at,
            updated_at: self.updated_at,
            finalized_at: self.finalized_at,
            discarded_at: self.discarded_at,
            signature_name: self.signature_name,
            signature_signed_at: self.signature_signed_at,
            total_minutes: self.total_minutes,
            form_version: self.form_version,
            version: self.version,
            draft: CaseNoteDraftInput {
                activity_date: self.activity_date,
                start_time: self.start_time,
                end_time: self.end_time,
                location: self.location,
                delayed_entry_reason: self.delayed_entry_reason,
                primary_interaction: CaseNoteInteractionType::from_slug(&self.primary_interaction),
                contact_category: ContactCategory::from_slug(&self.contact_category),
                contact_direction: ContactDirection::from_slug(&self.contact_direction),
                completion_outcome: CompletionOutcome::from_slug(&self.completion_outcome),
                participant_summary: self.participant_summary,
                service_areas: self
                    .service_areas
                    .iter()
                    .filter_map(|s| ServiceArea::from_slug(s))
                    .collect(),
                purpose: self.purpose,
                client_reported_info: self.client_reported_info,
                verified_observed_info: self.verified_observed_info,
                information_sources: self
                    .information_sources
                    .iter()
                    .filter_map(|s| InformationSource::from_slug(s))
                    .collect(),
                actions_taken: self.actions_taken,
                outcome_response: self.outcome_response,
                progress_barriers: self.progress_barriers,
                urgency: UrgencyLevel::from_slug(&self.urgency),
                urgency_details: self.urgency_details,
                next_steps: self.next_steps,
                next_steps_not_applicable: self.next_steps_not_applicable,
                narrative: self.narrative,
                total_minutes: self.total_minutes,
                contact_status: ContactStatus::from_slug(&self.contact_status),
                participants: self
                    .participants
                    .iter()
                    .filter_map(|s| NoteParticipant::from_slug(s))
                    .collect(),
                follow_ups,
            },
            legacy_body: self.body,
            content_revealed: true,
            addenda,
        }
    }
}

#[derive(sqlx::FromRow)]
struct AddendumRow {
    id: String,
    note_id: String,
    case_id: String,
    audience: String,
    author_user_id: String,
    author: String,
    author_role_snapshot: String,
    reason: String,
    information: String,
    affected_categories: Vec<String>,
    follow_up: String,
    signature_name: String,
    signed_at: String,
}

impl AddendumRow {
    fn into_addendum(self) -> CaseNoteAddendum {
        CaseNoteAddendum {
            id: self.id,
            note_id: self.note_id,
            case_id: self.case_id,
            audience: CaseNoteAudience::from_slug(&self.audience)
                .unwrap_or(CaseNoteAudience::SharedLegacy),
            author_user_id: self.author_user_id,
            author: self.author,
            author_role_snapshot: AccountRole::from_slug(&self.author_role_snapshot)
                .unwrap_or(AccountRole::Volunteer),
            reason: self.reason,
            information: self.information,
            affected_categories: self
                .affected_categories
                .iter()
                .filter_map(|s| AddendumCategory::from_slug(s))
                .collect(),
            follow_up: self.follow_up,
            signature_name: self.signature_name,
            signed_at: self.signed_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct AuditRow {
    id: String,
    note_id: String,
    case_id: String,
    addendum_id: String,
    actor_user_id: String,
    actor: String,
    actor_role_snapshot: String,
    action: String,
    at: String,
    metadata: serde_json::Value,
}

impl AuditRow {
    fn into_entry(self) -> CaseNoteAuditEntry {
        CaseNoteAuditEntry {
            id: self.id,
            note_id: self.note_id,
            case_id: self.case_id,
            addendum_id: self.addendum_id,
            actor_user_id: self.actor_user_id,
            actor: self.actor,
            actor_role_snapshot: AccountRole::from_slug(&self.actor_role_snapshot)
                .unwrap_or(AccountRole::Volunteer),
            action: CaseNoteAuditAction::from_slug(&self.action)
                .unwrap_or(CaseNoteAuditAction::SaveDraft),
            at: self.at,
            metadata: self.metadata.to_string(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct LockedNoteRow {
    version: String,
    case_id: String,
    state: String,
    author_user_id: String,
    audience: String,
}

const DETAIL_SELECT: &str = "SELECT id, updated_at_utc::text AS version, case_id, state, audience, author_user_id, author,
    author_role_snapshot, created_at, updated_at, finalized_at, discarded_at,
    signature_name, signature_signed_at, body,
    COALESCE(activity_date::text, '') AS activity_date,
    COALESCE(to_char(start_time, 'HH24:MI'), '') AS start_time,
    COALESCE(to_char(end_time, 'HH24:MI'), '') AS end_time,
    total_minutes, location, delayed_entry_reason, primary_interaction,
    contact_category, contact_direction, completion_outcome, participant_summary,
    service_areas, purpose, client_reported_info, verified_observed_info,
    information_sources, actions_taken, outcome_response, progress_barriers,
    urgency, urgency_details,
    next_steps, next_steps_not_applicable, narrative,
    contact_status, participants, form_version
 FROM case_notes";

/// The case a note belongs to, if it exists. Used before capability checks so the
/// capability target always comes from storage rather than the caller.
pub async fn case_id(note_id: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT case_id FROM case_notes WHERE id = $1")
        .bind(note_id)
        .fetch_optional(pool())
        .await
}

/// The migrated legacy notes for the old case detail model. This intentionally
/// exposes no structured-note metadata and no new staff-only notes.
pub async fn legacy_notes_for_case(case_id: &str) -> Result<Vec<LegacyCaseNote>, sqlx::Error> {
    let rows = sqlx::query_as::<_, (String, String, String, String)>(
        "SELECT id, author, body, created_at
         FROM case_notes
         WHERE case_id = $1 AND state = 'legacy' AND audience = 'shared_legacy'
         ORDER BY seq DESC
         LIMIT 10",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await?;

    let mut notes = Vec::with_capacity(rows.len());
    for (id, author, body, created_at) in rows.into_iter().rev() {
        let addenda = sqlx::query_as::<_, (String, String, String, String, String)>(
            "SELECT author, reason, information, follow_up, signed_at
             FROM case_note_addenda
             WHERE note_id = $1 AND audience = 'shared_legacy'
             ORDER BY seq ASC",
        )
        .bind(&id)
        .fetch_all(pool())
        .await?
        .into_iter()
        .map(
            |(author, reason, information, follow_up, signed_at)| LegacyCaseNoteAddendum {
                author,
                reason,
                information,
                follow_up,
                signed_at,
            },
        )
        .collect();
        notes.push(LegacyCaseNote {
            id,
            author,
            body,
            created_at,
            addenda,
        });
    }
    Ok(notes)
}

/// Server-side filtered, paginated note listing for one selected case.
pub async fn page(
    case_id: &str,
    filters: &CaseNoteListFilters,
    offset: i64,
    limit: i64,
    viewer: &User,
) -> Result<Page<CaseNoteListItem>, sqlx::Error> {
    let limit = limit.clamp(1, 100);
    let offset = offset.max(0);
    let is_admin = viewer.role.has_operations_admin_permissions();
    let interaction = filters
        .primary_interaction
        .map(|v| v.slug())
        .unwrap_or_default();
    let state = filters.state.map(|v| v.slug()).unwrap_or_default();
    let urgency = filters.urgency.map(|v| v.slug()).unwrap_or_default();

    const WHERE: &str = "n.case_id = $1
        AND ($8 = 'discarded' OR n.state <> 'discarded')
        AND (n.state IN ('finalized', 'legacy')
             OR n.author_user_id = $2
             OR ($3 AND n.state IN ('draft', 'discarded')))
        AND ($4 = '' OR COALESCE(n.activity_date, NULLIF(left(n.created_at, 10), '')::date) >= NULLIF($4, '')::date)
        AND ($5 = '' OR COALESCE(n.activity_date, NULLIF(left(n.created_at, 10), '')::date) <= NULLIF($5, '')::date)
        AND ($6 = '' OR n.author ILIKE '%' || $6 || '%')
        AND ($7 = '' OR n.primary_interaction = $7)
        AND ($8 = '' OR n.state = $8)
        AND ($9 = '' OR n.urgency = $9 OR ($9 = 'none' AND n.urgency = ''))
        AND ($10 = '' OR n.author ILIKE '%' || $10 || '%'
             OR ((n.state IN ('finalized', 'legacy') OR n.author_user_id = $2)
                 AND to_tsvector('simple', concat_ws(' ', n.body, n.narrative, n.purpose,
                        n.client_reported_info, n.verified_observed_info, n.actions_taken,
                        n.outcome_response, n.progress_barriers, n.urgency_details, n.next_steps,
                        n.participant_summary, n.location)) @@ plainto_tsquery('simple', $10)))";

    let count_sql = format!("SELECT count(*) FROM case_notes n WHERE {WHERE}");
    let total: i64 = sqlx::query_scalar(&count_sql)
        .bind(case_id)
        .bind(&viewer.id)
        .bind(is_admin)
        .bind(&filters.start_date)
        .bind(&filters.end_date)
        .bind(&filters.author)
        .bind(interaction)
        .bind(state)
        .bind(urgency)
        .bind(&filters.keyword)
        .fetch_one(pool())
        .await?;

    let rows_sql = format!(
        "SELECT n.id, n.case_id, n.state, n.audience, n.author_user_id, n.author,
                n.author_role_snapshot, n.created_at, n.updated_at, n.finalized_at,
                n.discarded_at,
                COALESCE(n.activity_date::text, left(n.created_at, 10), '') AS activity_date,
                n.total_minutes, n.primary_interaction, n.urgency,
                (SELECT count(*) FROM case_note_addenda a WHERE a.note_id = n.id) AS addendum_count,
                CASE WHEN n.state IN ('finalized', 'legacy') OR n.author_user_id = $2
                     THEN left(CASE WHEN n.body <> '' THEN n.body ELSE n.narrative END, 1000)
                     ELSE '' END AS excerpt
         FROM case_notes n
         WHERE {WHERE}
         ORDER BY COALESCE(n.activity_date, NULLIF(left(n.created_at, 10), '')::date) DESC NULLS LAST,
                  n.seq DESC
         LIMIT $11 OFFSET $12"
    );
    let rows = sqlx::query_as::<_, CaseNoteListRow>(&rows_sql)
        .bind(case_id)
        .bind(&viewer.id)
        .bind(is_admin)
        .bind(&filters.start_date)
        .bind(&filters.end_date)
        .bind(&filters.author)
        .bind(interaction)
        .bind(state)
        .bind(urgency)
        .bind(&filters.keyword)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool())
        .await?;

    Ok(Page {
        total,
        items: rows.into_iter().map(CaseNoteListRow::into_item).collect(),
    })
}

/// A note detail if it is visible without administrative draft inspection.
pub async fn get_visible(
    note_id: &str,
    viewer: &User,
    include_admin_drafts: bool,
) -> Result<Option<CaseNoteDetail>, sqlx::Error> {
    let Some(detail) = detail(note_id).await? else {
        return Ok(None);
    };
    let own = detail.author_user_id == viewer.id;
    let admin_view =
        include_admin_drafts && viewer.role.has_operations_admin_permissions() && !own;
    let admin_shell = admin_view && detail.state == CaseNoteState::Draft;
    let admin_tombstone = admin_view && detail.state == CaseNoteState::Discarded;
    let visible = matches!(
        detail.state,
        CaseNoteState::Finalized | CaseNoteState::Legacy
    ) || own
        || admin_shell
        || admin_tombstone;
    if !visible {
        return Ok(None);
    }
    if admin_shell || admin_tombstone {
        return Ok(Some(CaseNoteDetail {
            draft: CaseNoteDraftInput::default(),
            legacy_body: String::new(),
            addenda: Vec::new(),
            content_revealed: admin_tombstone,
            ..detail
        }));
    }
    Ok(Some(detail))
}

pub async fn create_draft(
    case_id: &str,
    author: &User,
    draft: &CaseNoteDraftInput,
) -> Result<SavedDraft, sqlx::Error> {
    let mut tx = pool().begin().await?;
    lock_writable_case(&mut tx, case_id).await?;
    let note_id = ids::next(&mut *tx, "n").await?;
    let now = now_stamp();
    write_insert(&mut tx, &note_id, case_id, author, draft, &now).await?;
    replace_follow_ups(&mut tx, &note_id, &draft.follow_ups).await?;
    record_audit(
        &mut tx,
        &note_id,
        case_id,
        "",
        author,
        CaseNoteAuditAction::CreateDraft,
        json!({ "state": CaseNoteState::Draft.slug() }).to_string(),
    )
    .await?;
    let version: String =
        sqlx::query_scalar("SELECT updated_at_utc::text FROM case_notes WHERE id = $1")
            .bind(&note_id)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(SavedDraft { id: note_id, version })
}

pub async fn save_draft(
    note_id: &str,
    author: &User,
    draft: &CaseNoteDraftInput,
    expected_version: &str,
) -> Result<SavedDraft, sqlx::Error> {
    let mut tx = pool().begin().await?;
    let (_, version) = save_in(&mut tx, note_id, author, draft, expected_version).await?;
    tx.commit().await?;
    Ok(SavedDraft { id: note_id.to_string(), version })
}

pub enum SaveAndFinalize {
    Finalized(Box<CaseNoteDetail>),
    Invalid { errors: Vec<CaseNoteValidationError>, version: String },
}

pub async fn save_and_finalize(
    note_id: &str,
    author: &User,
    draft: &CaseNoteDraftInput,
    expected_version: &str,
    finalization: Result<ValidatedCaseNoteFinalization, Vec<CaseNoteValidationError>>,
) -> Result<SaveAndFinalize, sqlx::Error> {
    let mut tx = pool().begin().await?;
    let (case_id, version) = save_in(&mut tx, note_id, author, draft, expected_version).await?;
    let finalization = match finalization {
        Ok(finalization) => finalization,
        Err(errors) => {
            tx.commit().await?;
            return Ok(SaveAndFinalize::Invalid { errors, version });
        }
    };
    let mut assigned = Vec::new();
    let mut errors = Vec::new();
    for (index, follow_up) in finalization.input.follow_ups.iter().enumerate() {
        if follow_up.is_blank() {
            continue;
        }
        match case_assignee_in(&mut tx, &case_id, &follow_up.assignee_id).await? {
            Some(assignee) => assigned.push((follow_up.clone(), assignee)),
            None => errors.push(CaseNoteValidationError {
                field: follow_up_field(index, "assignee_id"),
                message: "Choose someone who is on this case.".to_string(),
            }),
        }
    }
    if !errors.is_empty() {
        tx.commit().await?;
        return Ok(SaveAndFinalize::Invalid { errors, version });
    }
    let now = now_stamp();
    finalize_in(
        &mut tx,
        note_id,
        &case_id,
        author,
        &finalization,
        &assigned,
        &now,
    )
    .await?;
    tx.commit().await?;
    detail(note_id)
        .await?
        .map(|detail| SaveAndFinalize::Finalized(Box::new(detail)))
        .ok_or_else(|| domain_error("Finalized note was not found."))
}

async fn save_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
    author: &User,
    draft: &CaseNoteDraftInput,
    expected_version: &str,
) -> Result<(String, String), sqlx::Error> {
    let case_id = note_case_id_unlocked(tx, note_id).await?;
    lock_writable_case(tx, &case_id).await?;
    let locked = lock_note(tx, note_id).await?;
    require_author_draft(&locked, author)?;
    if locked.version != expected_version {
        return Err(domain_error(DRAFT_CHANGED_ELSEWHERE));
    }
    let now = now_stamp();
    let version = write_update(tx, note_id, draft, &now).await?;
    replace_follow_ups(tx, note_id, &draft.follow_ups).await?;
    let audited_recently: bool = sqlx::query_scalar(
        "SELECT EXISTS(
             SELECT 1 FROM case_note_audit_log
             WHERE note_id = $1 AND action = 'save_draft'
               AND created_at > now() - make_interval(mins => $2)
         )",
    )
    .bind(note_id)
    .bind(SAVE_AUDIT_INTERVAL_MINUTES)
    .fetch_one(&mut **tx)
    .await?;
    if !audited_recently {
        record_audit(
            tx,
            note_id,
            &locked.case_id,
            "",
            author,
            CaseNoteAuditAction::SaveDraft,
            json!({ "state": CaseNoteState::Draft.slug() }).to_string(),
        )
        .await?;
    }
    Ok((locked.case_id, version))
}

pub async fn discard_draft(note_id: &str, author: &User) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    let case_id = note_case_id_unlocked(&mut tx, note_id).await?;
    lock_writable_case(&mut tx, &case_id).await?;
    let locked = lock_note(&mut tx, note_id).await?;
    require_author_draft(&locked, author)?;
    let now = now_stamp();
    sqlx::query("DELETE FROM case_note_follow_ups WHERE note_id = $1")
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE case_notes
         SET state = 'discarded', updated_at = $2, updated_at_utc = now(),
             discarded_at = $2, discarded_at_utc = now(), body = '',
             activity_date = NULL, start_time = NULL, end_time = NULL,
             total_minutes = NULL, location = '', delayed_entry_reason = '',
             primary_interaction = '', contact_category = '', contact_direction = '',
             completion_outcome = '', participant_summary = '', service_areas = '{}',
             purpose = '', client_reported_info = '', verified_observed_info = '',
             information_sources = '{}', actions_taken = '', outcome_response = '',
             progress_barriers = '', urgency = '', urgency_details = '', next_steps = '',
             next_steps_not_applicable = false, narrative = '',
             contact_status = '', participants = '{}'
         WHERE id = $1",
    )
    .bind(note_id)
    .bind(&now)
    .execute(&mut *tx)
    .await?;
    record_audit(
        &mut tx,
        note_id,
        &locked.case_id,
        "",
        author,
        CaseNoteAuditAction::DiscardDraft,
        json!({ "state": CaseNoteState::Discarded.slug() }).to_string(),
    )
    .await?;
    tx.commit().await
}

pub async fn admin_inspect_draft(
    note_id: &str,
    admin: &User,
) -> Result<CaseNoteDetail, sqlx::Error> {
    let mut tx = pool().begin().await?;
    let locked = lock_note(&mut tx, note_id).await?;
    if CaseNoteState::from_slug(&locked.state) != Some(CaseNoteState::Draft) {
        return Err(domain_error(
            "Only drafts can be administratively inspected.",
        ));
    }
    if !admin.role.has_operations_admin_permissions() {
        return Err(domain_error("Operations-admin permissions required."));
    }
    record_audit(
        &mut tx,
        note_id,
        &locked.case_id,
        "",
        admin,
        CaseNoteAuditAction::AdminInspectDraft,
        json!({ "state": CaseNoteState::Draft.slug() }).to_string(),
    )
    .await?;
    tx.commit().await?;
    detail(note_id)
        .await?
        .ok_or_else(|| domain_error("Inspected note was not found."))
}

pub async fn add_addendum(
    note_id: &str,
    author: &User,
    input: &CaseNoteAddendumInput,
) -> Result<CaseNoteAddendum, sqlx::Error> {
    let mut tx = pool().begin().await?;
    let case_id = note_case_id_unlocked(&mut tx, note_id).await?;
    lock_writable_case(&mut tx, &case_id).await?;
    let locked = lock_note(&mut tx, note_id).await?;
    let state = CaseNoteState::from_slug(&locked.state).unwrap_or(CaseNoteState::Draft);
    if !matches!(state, CaseNoteState::Finalized | CaseNoteState::Legacy) {
        return Err(domain_error(
            "Addenda can be attached only to finalized or legacy notes.",
        ));
    }
    let id = ids::next(&mut *tx, "na").await?;
    let signed_at = now_stamp();
    let affected = addendum_category_slugs(&input.affected_categories);
    sqlx::query(
        "INSERT INTO case_note_addenda
            (id, note_id, case_id, audience, author_user_id, author,
             author_role_snapshot, reason, information, affected_categories,
             follow_up, signature_name, signed_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(&id)
    .bind(note_id)
    .bind(&locked.case_id)
    .bind(&locked.audience)
    .bind(&author.id)
    .bind(author.full_name())
    .bind(author.role.slug())
    .bind(&input.reason)
    .bind(&input.information)
    .bind(&affected)
    .bind(&input.follow_up)
    .bind(&input.signature_name)
    .bind(&signed_at)
    .execute(&mut *tx)
    .await?;
    record_audit(
        &mut tx,
        note_id,
        &locked.case_id,
        &id,
        author,
        CaseNoteAuditAction::AddAddendum,
        json!({ "state": state.slug(), "addendum_id": id }).to_string(),
    )
    .await?;
    tx.commit().await?;
    addendum(&id)
        .await?
        .ok_or_else(|| domain_error("Created addendum was not found."))
}

pub async fn audit_page(
    case_id: &str,
    note_id: &str,
    offset: i64,
    limit: i64,
    viewer: &User,
) -> Result<Page<CaseNoteAuditEntry>, sqlx::Error> {
    if !viewer.role.has_operations_admin_permissions()
        || !viewer
            .capabilities_for(case_id)
            .contains(&crate::server_fns::capabilities::CaseCapability::ViewCase)
    {
        return Err(domain_error("Case note audit access required."));
    }
    if !note_id.is_empty() {
        let belongs: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM case_notes WHERE id = $1 AND case_id = $2)",
        )
        .bind(note_id)
        .bind(case_id)
        .fetch_one(pool())
        .await?;
        if !belongs {
            return Err(domain_error("Note not found."));
        }
    }
    let limit = limit.clamp(1, 100);
    let offset = offset.max(0);
    let total: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM case_note_audit_log
         WHERE case_id = $1 AND ($2 = '' OR note_id = $2)",
    )
    .bind(case_id)
    .bind(note_id)
    .fetch_one(pool())
    .await?;
    let rows = sqlx::query_as::<_, AuditRow>(
        "SELECT id, note_id, case_id, addendum_id, actor_user_id, actor,
                actor_role_snapshot, action, at, metadata
         FROM case_note_audit_log
         WHERE case_id = $1 AND ($2 = '' OR note_id = $2)
         ORDER BY seq DESC
         LIMIT $3 OFFSET $4",
    )
    .bind(case_id)
    .bind(note_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool())
    .await?;
    Ok(Page {
        total,
        items: rows.into_iter().map(AuditRow::into_entry).collect(),
    })
}

/// The full note, for filing it as a document.
///
/// Deliberately unfiltered by viewer: filing is not somebody reading the note,
/// it is the record being written to the place the record lives. The audience
/// gate is on the folder it lands in, and the caller checks the note's state
/// before filing anything at all.
pub async fn detail_for_filing(note_id: &str) -> Result<Option<CaseNoteDetail>, sqlx::Error> {
    detail(note_id).await
}

/// Record that a note's document was written to the library.
///
/// Uses the `export_note` action, which the note audit schema already defines:
/// a filed document is a copy of the record leaving the app. Content-free like
/// every other entry in this log — the metadata names the file, never anything
/// inside it.
pub async fn record_filing_audit(
    detail: &CaseNoteDetail,
    file_name: &str,
) -> Result<(), sqlx::Error> {
    let id = ids::next(pool(), "cna").await?;
    sqlx::query(
        "INSERT INTO case_note_audit_log
            (id, note_id, case_id, addendum_id, actor_user_id, actor,
             actor_role_snapshot, action, at, metadata)
         VALUES ($1, $2, $3, '', $4, $5, $6, $7, $8, $9::jsonb)",
    )
    .bind(&id)
    .bind(&detail.id)
    .bind(&detail.case_id)
    // The note's author, not a request's user: filing runs after the request
    // that caused it has returned, and may run from the startup backfill with
    // no user at all. Attributing it to the note's author is the only honest
    // answer, and the role snapshot column only admits staff roles.
    .bind(&detail.author_user_id)
    .bind(&detail.author)
    .bind(
        detail
            .author_role_snapshot
            .filter(|role| role.has_volunteer_privileges())
            .unwrap_or(AccountRole::Volunteer)
            .slug(),
    )
    .bind(CaseNoteAuditAction::ExportNote.slug())
    .bind(now_stamp())
    .bind(
        json!({
            "state": detail.state.slug(),
            "file_name": file_name,
            "addenda_included": detail.addenda.len(),
        })
        .to_string(),
    )
    .execute(pool())
    .await?;
    Ok(())
}

async fn detail(note_id: &str) -> Result<Option<CaseNoteDetail>, sqlx::Error> {
    let row = sqlx::query_as::<_, CaseNoteDetailRow>(&format!("{DETAIL_SELECT} WHERE id = $1"))
        .bind(note_id)
        .fetch_optional(pool())
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let addenda = addenda_for_note(note_id).await?;
    let follow_ups = follow_ups_for_note(note_id).await?;
    Ok(Some(row.into_detail(addenda, follow_ups)))
}

async fn follow_ups_for_note(note_id: &str) -> Result<Vec<CaseNoteFollowUp>, sqlx::Error> {
    sqlx::query_as::<_, (String, String, String, String, String)>(
        "SELECT title, assignee_id, assignee_name,
                COALESCE(due_on::text, ''), COALESCE(case_plan_action_id, '')
         FROM case_note_follow_ups
         WHERE note_id = $1
         ORDER BY ord",
    )
    .bind(note_id)
    .fetch_all(pool())
    .await
    .map(|rows| {
        rows.into_iter()
            .map(
                |(title, assignee_id, assignee_name, due_on, case_plan_action_id)| {
                    CaseNoteFollowUp {
                        title,
                        assignee_id,
                        assignee_name,
                        due_on,
                        case_plan_action_id,
                    }
                },
            )
            .collect()
    })
}

async fn addenda_for_note(note_id: &str) -> Result<Vec<CaseNoteAddendum>, sqlx::Error> {
    let rows = sqlx::query_as::<_, AddendumRow>(
        "SELECT id, note_id, case_id, audience, author_user_id, author,
                author_role_snapshot, reason, information, affected_categories,
                follow_up, signature_name, signed_at
         FROM case_note_addenda
         WHERE note_id = $1
         ORDER BY seq ASC",
    )
    .bind(note_id)
    .fetch_all(pool())
    .await?;
    Ok(rows.into_iter().map(AddendumRow::into_addendum).collect())
}

async fn addendum(id: &str) -> Result<Option<CaseNoteAddendum>, sqlx::Error> {
    let row = sqlx::query_as::<_, AddendumRow>(
        "SELECT id, note_id, case_id, audience, author_user_id, author,
                author_role_snapshot, reason, information, affected_categories,
                follow_up, signature_name, signed_at
         FROM case_note_addenda
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool())
    .await?;
    Ok(row.map(AddendumRow::into_addendum))
}

async fn lock_writable_case(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
) -> Result<(), sqlx::Error> {
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM cases WHERE id = $1 FOR UPDATE")
            .bind(case_id)
            .fetch_optional(&mut **tx)
            .await?;
    match status.and_then(|value| crate::server_fns::cases::CaseStatus::from_slug(&value)) {
        Some(status) if status.accepts_changes() => Ok(()),
        Some(_) => Err(domain_error("This case no longer accepts changes.")),
        None => Err(domain_error("Case not found.")),
    }
}

async fn note_case_id_unlocked(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT case_id FROM case_notes WHERE id = $1")
        .bind(note_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| domain_error("Note not found."))
}

async fn lock_note(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
) -> Result<LockedNoteRow, sqlx::Error> {
    sqlx::query_as::<_, LockedNoteRow>(
        "SELECT updated_at_utc::text AS version, case_id, state, author_user_id, audience
         FROM case_notes
         WHERE id = $1
         FOR UPDATE",
    )
    .bind(note_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| domain_error("Note not found."))
}

fn require_author_draft(locked: &LockedNoteRow, author: &User) -> Result<(), sqlx::Error> {
    match CaseNoteState::from_slug(&locked.state) {
        Some(CaseNoteState::Draft) => {}
        Some(CaseNoteState::Finalized) => {
            return Err(domain_error(
                "This note is already finalized. To correct it, add an addendum.",
            ))
        }
        Some(CaseNoteState::Discarded) => {
            return Err(domain_error("This draft was discarded."))
        }
        _ => return Err(domain_error("Only drafts can be changed.")),
    }
    if locked.author_user_id != author.id {
        return Err(domain_error("Only the draft author may change this note."));
    }
    Ok(())
}

async fn finalize_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
    case_id: &str,
    author: &User,
    finalization: &ValidatedCaseNoteFinalization,
    assigned: &[(CaseNoteFollowUp, PlanAssignee)],
    now: &str,
) -> Result<(), sqlx::Error> {
    let mut input = finalization.input.clone();
    input.total_minutes = finalization.total_minutes;
    input.follow_ups = assigned.iter().map(|(follow_up, _)| follow_up.clone()).collect();
    write_update(tx, note_id, &input, now).await?;
    replace_follow_ups(tx, note_id, &input.follow_ups).await?;
    let source_label = format!(
        "From {}'s case note, {}",
        author.full_name(),
        month_day(&input.activity_date)
    );
    for (ord, (follow_up, assignee)) in assigned.iter().enumerate() {
        let action_id = case_plan::add_action_in(
            tx,
            NewPlanAction {
                case_id,
                title: &follow_up.title,
                source: PlanSource::Note,
                source_id: Some(note_id),
                source_label: &source_label,
                tasks: vec![NewPlanTask {
                    assignee: assignee.clone(),
                    follow_up_on: follow_up.due_on.clone(),
                }],
                audit_text: format!(
                    "added a follow-up task from a case note, assigned to {}",
                    assignee.name
                ),
                actor_user_id: &author.id,
                actor: &author.full_name(),
            },
        )
        .await?;
        sqlx::query(
            "UPDATE case_note_follow_ups
             SET case_plan_action_id = $3, assignee_name = $4
             WHERE note_id = $1 AND ord = $2",
        )
        .bind(note_id)
        .bind(ord as i32)
        .bind(&action_id)
        .bind(&assignee.name)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query(
        "UPDATE case_notes
         SET state = 'finalized', finalized_at = $2, finalized_at_utc = now(),
             signature_name = $3, accuracy_confirmed = $4,
             signature_signed_at = $2, signature_signed_at_utc = now(),
             updated_at = $2, updated_at_utc = now()
         WHERE id = $1",
    )
    .bind(note_id)
    .bind(now)
    .bind(&finalization.signature_name)
    .bind(finalization.accuracy_confirmed)
    .execute(&mut **tx)
    .await?;
    record_audit(
        tx,
        note_id,
        case_id,
        "",
        author,
        CaseNoteAuditAction::FinalizeNote,
        json!({
            "state": CaseNoteState::Finalized.slug(),
            "follow_ups": input.follow_ups.len(),
        })
        .to_string(),
    )
    .await
}

async fn case_assignee_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
    user_id: &str,
) -> Result<Option<PlanAssignee>, sqlx::Error> {
    sqlx::query_scalar::<_, String>(
        "SELECT btrim(u.first_name || ' ' || u.last_name)
         FROM users u
         JOIN case_assignments v
           ON v.case_id = $1 AND v.user_id = u.id AND v.capability = 'view_case'
         JOIN case_assignments n
           ON n.case_id = $1 AND n.user_id = u.id AND n.capability = 'add_notes'
         WHERE u.id = $2
           AND u.role IN ('volunteer', 'operations_admin', 'site_admin')
         LIMIT 1
         FOR SHARE OF u, v, n",
    )
    .bind(case_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map(|name| {
        name.map(|name| PlanAssignee {
            id: user_id.to_string(),
            name,
        })
    })
}

async fn replace_follow_ups(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
    follow_ups: &[CaseNoteFollowUp],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM case_note_follow_ups WHERE note_id = $1")
        .bind(note_id)
        .execute(&mut **tx)
        .await?;
    for (ord, follow_up) in follow_ups.iter().enumerate() {
        let id = ids::next(&mut **tx, "nf").await?;
        sqlx::query(
            "INSERT INTO case_note_follow_ups
                 (id, note_id, ord, title, assignee_id, assignee_name, due_on)
             VALUES ($1, $2, $3, $4, $5,
                 COALESCE((
                     SELECT btrim(u.first_name || ' ' || u.last_name)
                     FROM users u JOIN case_notes n ON n.id = $2
                     WHERE u.id = $5
                       AND (EXISTS (SELECT 1 FROM case_assignments a
                                    WHERE a.user_id = u.id AND a.case_id = n.case_id)
                            OR EXISTS (SELECT 1 FROM audit_log l
                                       WHERE l.entity_type = 'user' AND l.entity_id = u.id
                                         AND l.field = 'case:' || n.case_id))
                 ), ''),
                 NULLIF($6, '')::date)",
        )
        .bind(&id)
        .bind(note_id)
        .bind(ord as i32)
        .bind(&follow_up.title)
        .bind(&follow_up.assignee_id)
        .bind(&follow_up.due_on)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

pub async fn case_accepts_changes(case_id: &str) -> Result<bool, sqlx::Error> {
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM cases WHERE id = $1")
        .bind(case_id)
        .fetch_optional(pool())
        .await?;
    Ok(status
        .and_then(|value| crate::server_fns::cases::CaseStatus::from_slug(&value))
        .is_some_and(|status| status.accepts_changes()))
}

pub async fn context(case_id: &str) -> Result<Option<CaseNoteContext>, sqlx::Error> {
    sqlx::query_as::<_, (String, String, String)>(
        "SELECT c.name, COALESCE(u.first_name, ''), COALESCE(u.last_name, '')
         FROM cases c LEFT JOIN users u ON u.id = c.owner_id
         WHERE c.id = $1",
    )
    .bind(case_id)
    .fetch_optional(pool())
    .await
    .map(|row| {
        row.map(|(case_name, first, last)| CaseNoteContext {
            case_name,
            client_name: format!("{first} {last}").trim().to_string(),
            client_first_name: first,
        })
    })
}

fn month_day(date: &str) -> String {
    match crate::helpers::format::date_parts(date) {
        Some((month, day, _)) => format!("{month} {day}"),
        None => date.to_string(),
    }
}

const SAVE_AUDIT_INTERVAL_MINUTES: i32 = 30;
const EXCERPT_CHARS: usize = 280;

fn excerpt(text: &str) -> String {
    let joined = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !NARRATIVE_PROMPTS.contains(line))
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() <= EXCERPT_CHARS {
        return joined;
    }
    let cut: String = joined.chars().take(EXCERPT_CHARS).collect();
    let cut = cut.rsplit_once(' ').map(|(head, _)| head).unwrap_or(&cut);
    format!("{cut}\u{2026}")
}

async fn write_insert(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
    case_id: &str,
    author: &User,
    draft: &CaseNoteDraftInput,
    now: &str,
) -> Result<(), sqlx::Error> {
    let total_minutes = draft
        .total_minutes
        .or_else(|| draft.calculated_total_minutes());
    let service_areas = service_area_slugs(&draft.service_areas);
    let information_sources = information_source_slugs(&draft.information_sources);
    sqlx::query(
        "INSERT INTO case_notes
            (id, case_id, author, body, created_at, state, audience, author_user_id,
             author_role_snapshot, updated_at, activity_date, start_time, end_time,
             total_minutes, location, delayed_entry_reason, primary_interaction,
             contact_category, contact_direction, completion_outcome, participant_summary,
             service_areas, purpose, client_reported_info, verified_observed_info,
             information_sources, actions_taken, outcome_response, progress_barriers, urgency,
             urgency_details, next_steps, next_steps_not_applicable, narrative,
             contact_status, participants, form_version)
         VALUES ($1, $2, $3, '', $4, 'draft', 'volunteer_only', $5, $6, $4,
             NULLIF($7, '')::date, NULLIF($8, '')::time, NULLIF($9, '')::time,
             $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21,
             $22, $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, 2)",
    )
    .bind(note_id)
    .bind(case_id)
    .bind(author.full_name())
    .bind(now)
    .bind(&author.id)
    .bind(author.role.slug())
    .bind(&draft.activity_date)
    .bind(&draft.start_time)
    .bind(&draft.end_time)
    .bind(total_minutes)
    .bind(&draft.location)
    .bind(&draft.delayed_entry_reason)
    .bind(
        draft
            .primary_interaction
            .map(|v| v.slug())
            .unwrap_or_default(),
    )
    .bind(draft.contact_category.map(|v| v.slug()).unwrap_or_default())
    .bind(
        draft
            .contact_direction
            .map(|v| v.slug())
            .unwrap_or_default(),
    )
    .bind(
        draft
            .completion_outcome
            .map(|v| v.slug())
            .unwrap_or_default(),
    )
    .bind(&draft.participant_summary)
    .bind(&service_areas)
    .bind(&draft.purpose)
    .bind(&draft.client_reported_info)
    .bind(&draft.verified_observed_info)
    .bind(&information_sources)
    .bind(&draft.actions_taken)
    .bind(&draft.outcome_response)
    .bind(&draft.progress_barriers)
    .bind(draft.urgency.map(|v| v.slug()).unwrap_or_default())
    .bind(&draft.urgency_details)
    .bind(&draft.next_steps)
    .bind(draft.next_steps_not_applicable)
    .bind(&draft.narrative)
    .bind(draft.contact_status.map(|v| v.slug()).unwrap_or_default())
    .bind(participant_slugs(&draft.participants))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn write_update(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
    draft: &CaseNoteDraftInput,
    now: &str,
) -> Result<String, sqlx::Error> {
    let total_minutes = draft
        .total_minutes
        .or_else(|| draft.calculated_total_minutes());
    let service_areas = service_area_slugs(&draft.service_areas);
    let information_sources = information_source_slugs(&draft.information_sources);
    sqlx::query_scalar(
        "UPDATE case_notes
         SET updated_at = $2, updated_at_utc = now(),
             activity_date = NULLIF($3, '')::date,
             start_time = NULLIF($4, '')::time,
             end_time = NULLIF($5, '')::time,
             total_minutes = $6,
             location = $7,
             delayed_entry_reason = $8,
             primary_interaction = $9,
             contact_category = $10,
             contact_direction = $11,
             completion_outcome = $12,
             participant_summary = $13,
             service_areas = $14,
             purpose = $15,
             client_reported_info = $16,
             verified_observed_info = $17,
             information_sources = $18,
             actions_taken = $19,
             outcome_response = $20,
             progress_barriers = $21,
             urgency = $22,
             urgency_details = $23,
             next_steps = $24,
             next_steps_not_applicable = $25,
             narrative = $26,
             contact_status = $27,
             participants = $28,
             form_version = 2
         WHERE id = $1
         RETURNING updated_at_utc::text",
    )
    .bind(note_id)
    .bind(now)
    .bind(&draft.activity_date)
    .bind(&draft.start_time)
    .bind(&draft.end_time)
    .bind(total_minutes)
    .bind(&draft.location)
    .bind(&draft.delayed_entry_reason)
    .bind(
        draft
            .primary_interaction
            .map(|v| v.slug())
            .unwrap_or_default(),
    )
    .bind(draft.contact_category.map(|v| v.slug()).unwrap_or_default())
    .bind(
        draft
            .contact_direction
            .map(|v| v.slug())
            .unwrap_or_default(),
    )
    .bind(
        draft
            .completion_outcome
            .map(|v| v.slug())
            .unwrap_or_default(),
    )
    .bind(&draft.participant_summary)
    .bind(&service_areas)
    .bind(&draft.purpose)
    .bind(&draft.client_reported_info)
    .bind(&draft.verified_observed_info)
    .bind(&information_sources)
    .bind(&draft.actions_taken)
    .bind(&draft.outcome_response)
    .bind(&draft.progress_barriers)
    .bind(draft.urgency.map(|v| v.slug()).unwrap_or_default())
    .bind(&draft.urgency_details)
    .bind(&draft.next_steps)
    .bind(draft.next_steps_not_applicable)
    .bind(&draft.narrative)
    .bind(draft.contact_status.map(|v| v.slug()).unwrap_or_default())
    .bind(participant_slugs(&draft.participants))
    .fetch_one(&mut **tx)
    .await
}

async fn record_audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    note_id: &str,
    case_id: &str,
    addendum_id: &str,
    actor: &User,
    action: CaseNoteAuditAction,
    metadata: String,
) -> Result<(), sqlx::Error> {
    let id = ids::next(&mut **tx, "cna").await?;
    sqlx::query(
        "INSERT INTO case_note_audit_log
            (id, note_id, case_id, addendum_id, actor_user_id, actor,
             actor_role_snapshot, action, at, metadata)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::jsonb)",
    )
    .bind(&id)
    .bind(note_id)
    .bind(case_id)
    .bind(addendum_id)
    .bind(&actor.id)
    .bind(actor.full_name())
    .bind(actor.role.slug())
    .bind(action.slug())
    .bind(now_stamp())
    .bind(metadata)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn service_area_slugs(values: &[ServiceArea]) -> Vec<String> {
    values.iter().map(|v| v.slug().to_string()).collect()
}

fn participant_slugs(values: &[NoteParticipant]) -> Vec<String> {
    values.iter().map(|v| v.slug().to_string()).collect()
}

fn information_source_slugs(values: &[InformationSource]) -> Vec<String> {
    values.iter().map(|v| v.slug().to_string()).collect()
}

fn addendum_category_slugs(values: &[AddendumCategory]) -> Vec<String> {
    values.iter().map(|v| v.slug().to_string()).collect()
}

fn domain_error(message: &str) -> sqlx::Error {
    sqlx::Error::Protocol(message.to_string())
}
