use crate::helpers::visibility::Visibility;
use crate::server::db::{audit, ids, local_stamp, now_stamp, pool};
use crate::server_fns::cases::CaseStatus;
use crate::server_fns::closing_notes::{
    problems_before_finalize, CloseOutcome, ClosingNote, ClosingNoteContent, ClosingNoteSummary,
    NoteState, ServiceKind, CASE_CHANGED_ERROR, CASE_FROZEN_ERROR, NOTE_FINALIZED_ERROR,
    NOTE_NOT_FOUND, STALE_NOTE_ERROR,
};

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
type Stamp = chrono::DateTime<chrono::Utc>;

fn parse_content(raw: &str) -> Result<ClosingNoteContent, sqlx::Error> {
    serde_json::from_str(raw)
        .map_err(|_| sqlx::Error::Protocol("This closing note couldn't be read.".to_string()))
}

fn to_json(content: &ClosingNoteContent) -> Result<String, sqlx::Error> {
    serde_json::to_string(content)
        .map_err(|_| sqlx::Error::Protocol("This closing note couldn't be saved.".to_string()))
}

fn outcome_of(raw: Option<String>) -> Option<CloseOutcome> {
    raw.as_deref().and_then(CloseOutcome::from_slug)
}

fn state_of(raw: &str) -> NoteState {
    NoteState::from_slug(raw).unwrap_or(NoteState::Draft)
}

pub struct NoteHeader {
    pub case_id: String,
    pub author_id: String,
}

pub struct Finalized {
    pub outcome: CloseOutcome,
    pub client_reason: String,
}

pub async fn header(note_id: &str) -> Result<Option<NoteHeader>, sqlx::Error> {
    sqlx::query_as::<_, (String, String)>(
        "SELECT case_id, author_id FROM closing_notes WHERE id = $1",
    )
    .bind(note_id)
    .fetch_optional(pool())
    .await
    .map(|row| row.map(|(case_id, author_id)| NoteHeader { case_id, author_id }))
}

#[derive(sqlx::FromRow)]
struct SummaryRow {
    id: String,
    state: String,
    outcome: Option<String>,
    author_name: String,
    finalized_by_name: String,
    finalized_at: Option<Stamp>,
    updated_at: Stamp,
}

pub async fn list(case_id: &str) -> Result<Vec<ClosingNoteSummary>, sqlx::Error> {
    let rows = sqlx::query_as::<_, SummaryRow>(
        "SELECT id, state, outcome, author_name, finalized_by_name, finalized_at, updated_at
         FROM closing_notes WHERE case_id = $1 ORDER BY seq DESC",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| ClosingNoteSummary {
            id: r.id,
            state: state_of(&r.state),
            outcome: outcome_of(r.outcome),
            author_name: r.author_name,
            finalized_by_name: r.finalized_by_name,
            finalized_at: r.finalized_at.map(local_stamp).unwrap_or_default(),
            updated_at: local_stamp(r.updated_at),
        })
        .collect())
}

#[derive(sqlx::FromRow)]
struct NoteRow {
    id: String,
    case_id: String,
    case_name: String,
    case_status: String,
    state: String,
    outcome: Option<String>,
    content: String,
    author_id: String,
    author_name: String,
    finalized_by_name: String,
    finalized_at: Option<Stamp>,
    revision: String,
}

pub async fn get(note_id: &str) -> Result<Option<ClosingNote>, sqlx::Error> {
    let row = sqlx::query_as::<_, NoteRow>(
        "SELECT n.id, n.case_id, c.name AS case_name, c.status AS case_status, n.state,
                n.outcome, n.content::text AS content, n.author_id, n.author_name,
                n.finalized_by_name, n.finalized_at, n.updated_at::text AS revision
         FROM closing_notes n JOIN cases c ON c.id = n.case_id
         WHERE n.id = $1",
    )
    .bind(note_id)
    .fetch_optional(pool())
    .await?;
    let Some(r) = row else {
        return Ok(None);
    };
    Ok(Some(ClosingNote {
        content: parse_content(&r.content)?.with_all_services(),
        id: r.id,
        case_id: r.case_id,
        case_name: r.case_name,
        case_status: CaseStatus::from_slug(&r.case_status).unwrap_or(CaseStatus::Open),
        state: state_of(&r.state),
        outcome: outcome_of(r.outcome),
        author_id: r.author_id,
        author_name: r.author_name,
        finalized_by_name: r.finalized_by_name,
        finalized_at: r.finalized_at.map(local_stamp).unwrap_or_default(),
        revision: r.revision,
        is_author: false,
        can_edit: false,
        can_finalize: false,
        can_delete: false,
    }))
}

pub async fn create(
    case_id: &str,
    content: &ClosingNoteContent,
    author_id: &str,
    author_name: &str,
) -> Result<String, sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, author_id).await?;
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM cases WHERE id = $1 FOR UPDATE")
            .bind(case_id)
            .fetch_optional(&mut *tx)
            .await?;
    require_open(status.as_deref())?;
    let has_draft: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM closing_notes WHERE case_id = $1 AND state = 'draft')",
    )
    .bind(case_id)
    .fetch_one(&mut *tx)
    .await?;
    if has_draft {
        return Err(sqlx::Error::Protocol(
            "This case already has a closing note draft. Open it from the Closing tab.".into(),
        ));
    }
    let id = ids::opaque("cn");
    sqlx::query(
        "INSERT INTO closing_notes (id, case_id, content, author_id, author_name)
         VALUES ($1, $2, $3::jsonb, $4, $5)",
    )
    .bind(&id)
    .bind(case_id)
    .bind(to_json(content)?)
    .bind(author_id)
    .bind(author_name)
    .execute(&mut *tx)
    .await?;
    record(&mut tx, case_id, author_name, "", "draft started").await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn save_draft(
    note_id: &str,
    author_id: &str,
    revision: &str,
    outcome: Option<CloseOutcome>,
    content: &ClosingNoteContent,
) -> Result<String, sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, author_id).await?;
    let locked = lock(&mut tx, note_id).await?;
    require_open(Some(&locked.case_status))?;
    require_author(&locked, author_id)?;
    require_revision(&locked, revision)?;
    let next = write_draft(&mut tx, note_id, outcome, content).await?;
    tx.commit().await?;
    Ok(next)
}

pub async fn delete_draft(
    note_id: &str,
    case_id: &str,
    actor_id: &str,
    actor: &str,
    closer_status: Option<CaseStatus>,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_id).await?;
    let locked = lock(&mut tx, note_id).await?;
    require_open(Some(&locked.case_status))?;
    match closer_status {
        None => require_author(&locked, actor_id)?,
        Some(expected) if locked.case_status != expected.slug() => {
            return Err(sqlx::Error::Protocol(CASE_CHANGED_ERROR.into()));
        }
        Some(_) => {}
    }
    sqlx::query("DELETE FROM closing_notes WHERE id = $1")
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
    let change = if locked.author_id == actor_id {
        "draft deleted".to_string()
    } else {
        format!("draft by {} deleted", locked.author_name)
    };
    record(&mut tx, case_id, actor, "draft", &change).await?;
    tx.commit().await
}

pub async fn delete_draft_on_decline(
    tx: &mut Tx<'_>,
    case_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let author: Option<String> = sqlx::query_scalar(
        "DELETE FROM closing_notes WHERE case_id = $1 AND state = 'draft' RETURNING author_name",
    )
    .bind(case_id)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(author) = author {
        record(
            tx,
            case_id,
            actor,
            "draft",
            &format!("draft by {author} deleted when the case was declined"),
        )
        .await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn finalize(
    note_id: &str,
    case_id: &str,
    expected: CaseStatus,
    outcome: Option<CloseOutcome>,
    content: &ClosingNoteContent,
    revision: &str,
    actor_id: &str,
    actor: &str,
) -> Result<Finalized, sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_id).await?;
    let locked = lock(&mut tx, note_id).await?;
    if locked.case_status != expected.slug() {
        return Err(sqlx::Error::Protocol(CASE_CHANGED_ERROR.into()));
    }
    require_revision(&locked, revision)?;
    let mut content = content.clone().with_all_services();
    if locked.author_id != actor_id {
        let stored = parse_content(&locked.content)?.with_all_services();
        if outcome_of(locked.outcome.clone()) != outcome || stored != content {
            return Err(sqlx::Error::Protocol(STALE_NOTE_ERROR.into()));
        }
    }
    let declining = expected == CaseStatus::PendingReview;
    let problems = problems_before_finalize(outcome, &content, declining);
    let Some(outcome) = outcome.filter(|_| problems.is_empty()) else {
        return Err(sqlx::Error::Protocol(
            problems
                .into_iter()
                .map(|p| p.message)
                .collect::<Vec<_>>()
                .join("\n"),
        ));
    };
    if !declining {
        content.client_reason.clear();
    }
    for service in content.services.iter_mut().filter(|s| !s.provided) {
        service.what.clear();
        service.dates.clear();
        service.status = None;
    }
    if content.safety_concern != Some(true) {
        content.safety_action.clear();
    }
    if !content
        .services
        .iter()
        .any(|s| s.kind == ServiceKind::Legal && s.provided)
    {
        content.legal_scope = None;
    }
    let client_reason = content.client_reason.trim().to_string();
    let next = if declining {
        CaseStatus::Declined
    } else {
        CaseStatus::Closed
    };
    if declining {
        sqlx::query(
            "UPDATE cases SET status = $2, review_reason = $3, reviewed_by = $4, reviewed_at = $5
             WHERE id = $1",
        )
        .bind(case_id)
        .bind(next.slug())
        .bind(&client_reason)
        .bind(actor)
        .bind(now_stamp())
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query("UPDATE cases SET status = $2 WHERE id = $1")
            .bind(case_id)
            .bind(next.slug())
            .execute(&mut *tx)
            .await?;
    }
    audit::record_in_transaction(
        &mut tx,
        audit::Entity::Case,
        case_id,
        actor,
        "status",
        &locked.case_status,
        next.slug(),
    )
    .await?;
    sqlx::query(
        "UPDATE closing_notes
         SET state = 'finalized', outcome = $2, content = $3::jsonb, finalized_by_id = $4,
             finalized_by_name = $5, finalized_at = now(), updated_at = clock_timestamp()
         WHERE id = $1",
    )
    .bind(note_id)
    .bind(outcome.slug())
    .bind(to_json(&content)?)
    .bind(actor_id)
    .bind(actor)
    .execute(&mut *tx)
    .await?;
    record(
        &mut tx,
        case_id,
        actor,
        "draft",
        &format!("finalized ({})", outcome.label()),
    )
    .await?;
    tx.commit().await?;
    Ok(Finalized {
        outcome,
        client_reason,
    })
}

struct Locked {
    case_status: String,
    outcome: Option<String>,
    content: String,
    author_id: String,
    author_name: String,
    revision: String,
}

async fn lock(tx: &mut Tx<'_>, note_id: &str) -> Result<Locked, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct Row {
        state: String,
        outcome: Option<String>,
        content: String,
        author_id: String,
        author_name: String,
        revision: String,
        case_status: String,
    }
    let row = sqlx::query_as::<_, Row>(
        "SELECT n.state, n.outcome, n.content::text AS content, n.author_id, n.author_name,
                n.updated_at::text AS revision, c.status AS case_status
         FROM closing_notes n JOIN cases c ON c.id = n.case_id
         WHERE n.id = $1
         FOR UPDATE OF n, c",
    )
    .bind(note_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| sqlx::Error::Protocol(NOTE_NOT_FOUND.into()))?;
    if state_of(&row.state) == NoteState::Finalized {
        return Err(sqlx::Error::Protocol(NOTE_FINALIZED_ERROR.into()));
    }
    Ok(Locked {
        case_status: row.case_status,
        outcome: row.outcome,
        content: row.content,
        author_id: row.author_id,
        author_name: row.author_name,
        revision: row.revision,
    })
}

fn require_open(case_status: Option<&str>) -> Result<(), sqlx::Error> {
    let status = case_status
        .and_then(CaseStatus::from_slug)
        .ok_or_else(|| sqlx::Error::Protocol("Case not found.".into()))?;
    if crate::server_fns::closing_notes::takes_closing_notes(status) {
        Ok(())
    } else {
        Err(sqlx::Error::Protocol(CASE_FROZEN_ERROR.into()))
    }
}

fn require_author(locked: &Locked, actor_id: &str) -> Result<(), sqlx::Error> {
    if locked.author_id == actor_id {
        Ok(())
    } else {
        Err(sqlx::Error::Protocol(
            crate::server_fns::closing_notes::NOT_AUTHOR_ERROR.into(),
        ))
    }
}

fn require_revision(locked: &Locked, revision: &str) -> Result<(), sqlx::Error> {
    if locked.revision == revision {
        Ok(())
    } else {
        Err(sqlx::Error::Protocol(STALE_NOTE_ERROR.into()))
    }
}

async fn write_draft(
    tx: &mut Tx<'_>,
    note_id: &str,
    outcome: Option<CloseOutcome>,
    content: &ClosingNoteContent,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE closing_notes
         SET outcome = $2, content = $3::jsonb, updated_at = clock_timestamp()
         WHERE id = $1
         RETURNING updated_at::text",
    )
    .bind(note_id)
    .bind(outcome.map(CloseOutcome::slug))
    .bind(to_json(content)?)
    .fetch_one(&mut **tx)
    .await
}

async fn record(
    tx: &mut Tx<'_>,
    case_id: &str,
    actor: &str,
    old: &str,
    new: &str,
) -> Result<(), sqlx::Error> {
    audit::record_in_transaction_with_visibility(
        tx,
        audit::Entity::Case,
        case_id,
        actor,
        "closing note",
        old,
        new,
        Visibility::VolunteerOnly,
    )
    .await
}
