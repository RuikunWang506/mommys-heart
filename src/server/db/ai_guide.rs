//! Guides the organization uploads for the AI plan to draw on.

use crate::server::db::{audit, ids, local_stamp, pool};
use crate::server_fns::ai_guide::GuideDocument;

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    title: String,
    file_name: String,
    state: String,
    chars: i32,
    archived: bool,
    uploaded_by_name: String,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<Row> for GuideDocument {
    fn from(row: Row) -> Self {
        GuideDocument {
            id: row.id,
            title: row.title,
            file_name: row.file_name,
            state: row.state,
            chars: row.chars.max(0) as usize,
            archived: row.archived,
            uploaded_by_name: row.uploaded_by_name,
            updated_at: local_stamp(row.updated_at),
        }
    }
}

const COLUMNS: &str = "id, title, file_name, state, length(body) AS chars, archived, \
                       uploaded_by_name, updated_at";

/// A guide's text, for the AI.
pub struct GuideText {
    pub id: String,
    pub title: String,
    pub state: String,
    pub body: String,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

pub async fn list() -> Result<Vec<GuideDocument>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM ai_guide_documents ORDER BY archived, seq"
    ))
    .fetch_all(pool())
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// The guides in use for a case in `state`: those for that state and those for
/// every state. With no state known, only the guides for every state.
pub async fn in_use_for(state: &str) -> Result<Vec<GuideText>, sqlx::Error> {
    let rows: Vec<(
        String,
        String,
        String,
        String,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(
        "SELECT id, title, state, body, updated_at FROM ai_guide_documents
             WHERE NOT archived AND (state = '' OR state = $1)
             ORDER BY seq",
    )
    .bind(state)
    .fetch_all(pool())
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, title, state, body, updated_at)| GuideText {
            id,
            title,
            state,
            body,
            updated_at,
        })
        .collect())
}

/// Whether any guide in use is written for `state` itself.
pub async fn has_state_guide(state: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM ai_guide_documents WHERE NOT archived AND state = $1)",
    )
    .bind(state)
    .fetch_one(pool())
    .await
}

pub async fn add(
    title: &str,
    file_name: &str,
    state: &str,
    body: &str,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    let id = ids::opaque("aig");
    sqlx::query(
        "INSERT INTO ai_guide_documents
            (id, title, file_name, state, body, uploaded_by_id, uploaded_by_name)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(&id)
    .bind(title)
    .bind(file_name)
    .bind(state)
    .bind(body)
    .bind(actor_user_id)
    .bind(actor)
    .execute(&mut *tx)
    .await?;
    audit::record_in_transaction_by(
        &mut tx,
        audit::Entity::AiGuide,
        &id,
        actor_user_id,
        actor,
        "AI guide",
        "",
        &format!("uploaded {title}"),
    )
    .await?;
    tx.commit().await
}

/// Change a guide's title, state or whether it's archived.
pub async fn update(
    id: &str,
    title: &str,
    state: &str,
    archived: bool,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    let old: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT title, state, archived FROM ai_guide_documents WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((old_title, old_state, old_archived)) = old else {
        return Err(sqlx::Error::Protocol("That guide no longer exists.".into()));
    };
    sqlx::query(
        "UPDATE ai_guide_documents SET title = $2, state = $3, archived = $4, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(title)
    .bind(state)
    .bind(archived)
    .execute(&mut *tx)
    .await?;
    let mut changes = Vec::new();
    if old_title != title {
        changes.push(format!("renamed to {title}"));
    }
    if old_state != state {
        changes.push(format!(
            "state set to {}",
            if state.is_empty() {
                "all states"
            } else {
                state
            }
        ));
    }
    if old_archived != archived {
        changes.push(if archived { "archived" } else { "restored" }.to_string());
    }
    if !changes.is_empty() {
        audit::record_in_transaction_by(
            &mut tx,
            audit::Entity::AiGuide,
            id,
            actor_user_id,
            actor,
            "AI guide",
            &old_title,
            &changes.join("; "),
        )
        .await?;
    }
    tx.commit().await
}
