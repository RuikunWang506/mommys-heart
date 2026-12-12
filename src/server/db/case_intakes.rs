use std::collections::BTreeMap;

use crate::helpers::case_questionnaires::ANSWER_MARKERS;
use crate::server::db::pool;

pub struct IntakeRow {
    pub mode: String,
    pub started_by_name: String,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub sent_to_triage_at: Option<chrono::DateTime<chrono::Utc>>,
    pub sent_to_triage_by_name: String,
    pub markers: BTreeMap<String, String>,
}

type RawRow = (
    String,
    String,
    chrono::DateTime<chrono::Utc>,
    Option<chrono::DateTime<chrono::Utc>>,
    String,
    serde_json::Value,
);

fn from_raw(row: RawRow) -> IntakeRow {
    let (mode, started_by_name, started_at, sent_to_triage_at, sent_to_triage_by_name, markers) =
        row;
    IntakeRow {
        mode,
        started_by_name,
        started_at,
        sent_to_triage_at,
        sent_to_triage_by_name,
        markers: parse_markers(markers),
    }
}

fn parse_markers(value: serde_json::Value) -> BTreeMap<String, String> {
    let serde_json::Value::Object(entries) = value else {
        return BTreeMap::new();
    };
    entries
        .into_iter()
        .filter_map(|(key, value)| match value {
            serde_json::Value::String(marker) if ANSWER_MARKERS.contains(&marker.as_str()) => {
                Some((key, marker))
            }
            _ => None,
        })
        .collect()
}

const COLUMNS: &str = "mode, started_by_name, started_at, sent_to_triage_at, sent_to_triage_by_name, markers";

pub async fn last_saved_at(
    case_id: &str,
) -> Result<Option<chrono::DateTime<chrono::Utc>>, sqlx::Error> {
    sqlx::query_scalar("SELECT updated_at FROM case_intakes WHERE case_id = $1")
        .bind(case_id)
        .fetch_optional(pool())
        .await
}

pub async fn touch_unsent(case_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE case_intakes SET updated_at = now()
         WHERE case_id = $1 AND sent_to_triage_at IS NULL",
    )
    .bind(case_id)
    .execute(pool())
    .await?;
    Ok(())
}

pub async fn get(case_id: &str) -> Result<Option<IntakeRow>, sqlx::Error> {
    get_with(pool(), case_id).await
}

pub async fn get_with<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    case_id: &str,
) -> Result<Option<IntakeRow>, sqlx::Error> {
    let row = sqlx::query_as::<_, RawRow>(&format!(
        "SELECT {COLUMNS} FROM case_intakes WHERE case_id = $1"
    ))
    .bind(case_id)
    .fetch_optional(executor)
    .await?;
    Ok(row.map(from_raw))
}

pub async fn start(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
    mode: &str,
    user_id: &str,
    user_name: &str,
) -> Result<IntakeRow, sqlx::Error> {
    sqlx::query(
        "INSERT INTO case_intakes (case_id, mode, started_by_id, started_by_name)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (case_id) DO NOTHING",
    )
    .bind(case_id)
    .bind(mode)
    .bind(user_id)
    .bind(user_name)
    .execute(&mut **tx)
    .await?;
    let row = sqlx::query_as::<_, RawRow>(&format!(
        "SELECT {COLUMNS} FROM case_intakes WHERE case_id = $1"
    ))
    .bind(case_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(from_raw(row))
}

pub async fn set_marker(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
    key: &str,
    marker: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let result = match marker {
        Some(marker) => {
            sqlx::query(
                "UPDATE case_intakes SET markers = markers || jsonb_build_object($2::text, $3::text)
                 WHERE case_id = $1 AND sent_to_triage_at IS NULL",
            )
            .bind(case_id)
            .bind(key)
            .bind(marker)
            .execute(&mut **tx)
            .await?
        }
        None => {
            sqlx::query(
                "UPDATE case_intakes SET markers = markers - $2::text
                 WHERE case_id = $1 AND sent_to_triage_at IS NULL",
            )
            .bind(case_id)
            .bind(key)
            .execute(&mut **tx)
            .await?
        }
    };
    Ok(result.rows_affected() == 1)
}

pub struct ClaimedSend {
    pub markers: BTreeMap<String, String>,
    pub started_by_name: String,
}

pub async fn claim_send(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
    user_id: &str,
    user_name: &str,
) -> Result<Option<ClaimedSend>, sqlx::Error> {
    let row: Option<(serde_json::Value, String)> = sqlx::query_as(
        "UPDATE case_intakes
         SET sent_to_triage_at = now(), sent_to_triage_by_id = $2, sent_to_triage_by_name = $3
         WHERE case_id = $1 AND sent_to_triage_at IS NULL
         RETURNING markers, started_by_name",
    )
    .bind(case_id)
    .bind(user_id)
    .bind(user_name)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|(markers, started_by_name)| ClaimedSend {
        markers: parse_markers(markers),
        started_by_name,
    }))
}

pub async fn replace_markers(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
    markers: &BTreeMap<String, String>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE case_intakes SET markers = $2 WHERE case_id = $1")
        .bind(case_id)
        .bind(serde_json::to_value(markers).unwrap_or_else(|_| serde_json::json!({})))
        .execute(&mut **tx)
        .await?;
    Ok(())
}
