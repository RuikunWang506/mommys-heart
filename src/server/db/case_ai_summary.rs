//! AI case summary persistence. Every generation is a numbered version; audit
//! entries are volunteer-only, like the summary itself.

use crate::helpers::visibility::Visibility;
use crate::server::db::{audit, case_plan, ids, pool};
use crate::server_fns::case_ai_summary::{
    AiAction, AiActionDetail, AiDecision, AiSection, AiSource, AiVersionInfo, CaseAiSummary,
};
use crate::server_fns::case_plan::PlanAssignee;

/// A generation left in `generating` this long is treated as abandoned (the
/// server restarted mid-call), so it no longer blocks the next Refresh.
const STALE_GENERATION_MINUTES: i32 = 15;

pub struct ActionOwner {
    pub case_id: String,
}

/// The newest attempt of any status, for the "last attempt failed" and
/// "newer information waiting" checks.
pub struct LatestAttempt {
    pub version: i32,
    pub status: String,
    pub error: String,
    pub sources_fingerprint: String,
}

#[derive(sqlx::FromRow)]
struct SummaryRow {
    id: String,
    version: i32,
    generator: String,
    requested_by_name: String,
    generated_at: String,
    sources: String,
    sections: String,
    reviewed_by_name: String,
    reviewed_on: String,
}

#[derive(sqlx::FromRow)]
struct ActionRow {
    id: String,
    ord: i32,
    title: String,
    detail: String,
    decision: String,
    decision_reason: String,
    decided_by_name: String,
    decided_on: String,
    in_plan: bool,
}

pub async fn summary_case(summary_id: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT case_id FROM case_ai_summaries WHERE id = $1 AND status = 'ready'")
        .bind(summary_id)
        .fetch_optional(pool())
        .await
}

pub async fn action_owner(action_id: &str) -> Result<Option<ActionOwner>, sqlx::Error> {
    sqlx::query_scalar::<_, String>("SELECT case_id FROM case_ai_actions WHERE id = $1")
        .bind(action_id)
        .fetch_optional(pool())
        .await
        .map(|row| row.map(|case_id| ActionOwner { case_id }))
}

/// Finished versions, newest first.
pub async fn history(case_id: &str) -> Result<Vec<AiVersionInfo>, sqlx::Error> {
    sqlx::query_as::<_, (i32, String, String)>(
        "SELECT version, to_char(completed_at, 'YYYY-MM-DD HH24:MI'), requested_by_name
         FROM case_ai_summaries
         WHERE case_id = $1 AND status = 'ready'
         ORDER BY version DESC",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(version, generated_at, requested_by_name)| AiVersionInfo {
                version,
                generated_at,
                requested_by_name,
            })
            .collect()
    })
}

pub async fn latest_attempt(case_id: &str) -> Result<Option<LatestAttempt>, sqlx::Error> {
    sqlx::query_as::<_, (i32, String, String, String)>(
        "SELECT version, status, error, sources_fingerprint
         FROM case_ai_summaries WHERE case_id = $1
         ORDER BY version DESC LIMIT 1",
    )
    .bind(case_id)
    .fetch_optional(pool())
    .await
    .map(|row| {
        row.map(|(version, status, error, sources_fingerprint)| LatestAttempt {
            version,
            status,
            error,
            sources_fingerprint,
        })
    })
}

/// The fingerprint of the newest finished version, if any.
pub async fn latest_ready_fingerprint(case_id: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT sources_fingerprint FROM case_ai_summaries
         WHERE case_id = $1 AND status = 'ready'
         ORDER BY version DESC LIMIT 1",
    )
    .bind(case_id)
    .fetch_optional(pool())
    .await
}

/// One finished version with its proposed actions: `version`, or the newest.
pub async fn load(case_id: &str, version: Option<i32>) -> Result<Option<CaseAiSummary>, sqlx::Error> {
    let row = sqlx::query_as::<_, SummaryRow>(
        "SELECT id, version, generator, requested_by_name,
                to_char(completed_at, 'YYYY-MM-DD HH24:MI') AS generated_at,
                sources, sections, reviewed_by_name,
                COALESCE(to_char(reviewed_at, 'YYYY-MM-DD'), '') AS reviewed_on
         FROM case_ai_summaries
         WHERE case_id = $1 AND status = 'ready' AND ($2::int IS NULL OR version = $2)
         ORDER BY version DESC LIMIT 1",
    )
    .bind(case_id)
    .bind(version)
    .fetch_optional(pool())
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let actions = sqlx::query_as::<_, ActionRow>(
        "SELECT id, ord, title, detail, decision, decision_reason, decided_by_name,
                COALESCE(to_char(decided_at, 'YYYY-MM-DD'), '') AS decided_on,
                plan_action_id IS NOT NULL AS in_plan
         FROM case_ai_actions WHERE summary_id = $1 ORDER BY ord",
    )
    .bind(&row.id)
    .fetch_all(pool())
    .await?;
    let actions = actions
        .into_iter()
        .map(|a| {
            Ok(AiAction {
                id: a.id,
                number: a.ord,
                title: a.title,
                detail: from_json(&a.detail)?,
                decision: AiDecision::from_slug(&a.decision).unwrap_or(AiDecision::Proposed),
                decision_reason: a.decision_reason,
                decided_by_name: a.decided_by_name,
                decided_on: a.decided_on,
                in_plan: a.in_plan,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok(Some(CaseAiSummary {
        id: row.id,
        version: row.version,
        generator: row.generator,
        requested_by_name: row.requested_by_name,
        generated_at: row.generated_at,
        sources: from_json(&row.sources)?,
        sections: from_json(&row.sections)?,
        actions,
        reviewed_by_name: row.reviewed_by_name,
        reviewed_on: row.reviewed_on,
    }))
}

/// Proposals staff set aside on earlier versions, so the next version is told
/// not to repeat them: `(title, decision, reason)`.
pub async fn set_aside(case_id: &str) -> Result<Vec<(String, String, String)>, sqlx::Error> {
    sqlx::query_as::<_, (String, String, String)>(
        "SELECT title, decision, decision_reason FROM case_ai_actions
         WHERE case_id = $1 AND decision IN ('deferred', 'rejected')
         ORDER BY decided_at DESC LIMIT 20",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await
}

/// Claim the next version number and mark it as being generated. Fails with a
/// message for the user when a generation for this case is already running.
pub async fn start_generation(
    case_id: &str,
    generator: &str,
    prompt_version: &str,
    fingerprint: &str,
    actor_user_id: &str,
    actor: &str,
) -> Result<(String, i32), sqlx::Error> {
    let mut tx = pool().begin().await?;
    // Serialize version numbering per case.
    sqlx::query("SELECT id FROM cases WHERE id = $1 FOR UPDATE")
        .bind(case_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE case_ai_summaries
         SET status = 'failed', error = 'Generation did not finish.', completed_at = now()
         WHERE case_id = $1 AND status = 'generating'
           AND requested_at < now() - make_interval(mins => $2)",
    )
    .bind(case_id)
    .bind(STALE_GENERATION_MINUTES)
    .execute(&mut *tx)
    .await?;
    let running: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM case_ai_summaries WHERE case_id = $1 AND status = 'generating')",
    )
    .bind(case_id)
    .fetch_one(&mut *tx)
    .await?;
    if running {
        return Err(sqlx::Error::Protocol(
            "A summary for this case is already being generated. Try again in a minute.".into(),
        ));
    }
    let version: i32 = sqlx::query_scalar(
        "SELECT COALESCE(max(version), 0) + 1 FROM case_ai_summaries WHERE case_id = $1",
    )
    .bind(case_id)
    .fetch_one(&mut *tx)
    .await?;
    let id = ids::opaque("ais");
    sqlx::query(
        "INSERT INTO case_ai_summaries
             (id, case_id, version, status, generator, prompt_version,
              requested_by_id, requested_by_name, sources_fingerprint)
         VALUES ($1, $2, $3, 'generating', $4, $5, $6, $7, $8)",
    )
    .bind(&id)
    .bind(case_id)
    .bind(version)
    .bind(generator)
    .bind(prompt_version)
    .bind(actor_user_id)
    .bind(actor)
    .bind(fingerprint)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((id, version))
}

/// Store a finished generation and its proposed actions.
#[allow(clippy::too_many_arguments)]
pub async fn finish_generation(
    summary_id: &str,
    case_id: &str,
    version: i32,
    sources: &[AiSource],
    sections: &[AiSection],
    actions: &[(String, AiActionDetail)],
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    for (ord, (title, detail)) in actions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO case_ai_actions (id, summary_id, case_id, ord, title, detail)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(ids::opaque("aia"))
        .bind(summary_id)
        .bind(case_id)
        .bind(ord as i32 + 1)
        .bind(title)
        .bind(to_json(detail)?)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE case_ai_summaries
         SET status = 'ready', completed_at = now(), sources = $2, sections = $3
         WHERE id = $1 AND status = 'generating'",
    )
    .bind(summary_id)
    .bind(to_json(&sources)?)
    .bind(to_json(&sections)?)
    .execute(&mut *tx)
    .await?;
    audit::record_in_transaction_with_visibility(
        &mut tx,
        audit::Entity::Case,
        case_id,
        actor,
        "AI case summary",
        "",
        &format!(
            "generated version {version} from {} records, with {} proposed actions",
            sources.len(),
            actions.len()
        ),
        Visibility::VolunteerOnly,
    )
    .await?;
    tx.commit().await
}

/// Mark a generation as failed. The previous version stays the one shown.
pub async fn fail_generation(summary_id: &str, error: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE case_ai_summaries SET status = 'failed', error = $2, completed_at = now()
         WHERE id = $1 AND status = 'generating'",
    )
    .bind(summary_id)
    .bind(error.chars().take(500).collect::<String>())
    .execute(pool())
    .await
    .map(|_| ())
}

pub async fn mark_reviewed(
    summary_id: &str,
    case_id: &str,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    let version: Option<i32> = sqlx::query_scalar(
        "UPDATE case_ai_summaries SET reviewed_by_name = $2, reviewed_at = now()
         WHERE id = $1 AND status = 'ready' AND reviewed_at IS NULL
         RETURNING version",
    )
    .bind(summary_id)
    .bind(actor)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(version) = version else {
        return Err(sqlx::Error::Protocol(
            "This summary was already marked as reviewed.".into(),
        ));
    };
    audit::record_in_transaction_with_visibility(
        &mut tx,
        audit::Entity::Case,
        case_id,
        actor,
        "AI case summary",
        "",
        &format!("marked version {version} as reviewed"),
        Visibility::VolunteerOnly,
    )
    .await?;
    tx.commit().await
}

/// Record a decision on a proposed action. Approving also adds it to the
/// approved case plan, in the same transaction.
#[allow(clippy::too_many_arguments)]
pub async fn decide(
    action_id: &str,
    case_id: &str,
    decision: AiDecision,
    reason: &str,
    approve: Option<(&str, &PlanAssignee, &str)>,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    let current: Option<(String, String)> = sqlx::query_as(
        "SELECT title, decision FROM case_ai_actions WHERE id = $1 FOR UPDATE",
    )
    .bind(action_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((proposed_title, current)) = current else {
        return Err(sqlx::Error::RowNotFound);
    };
    if current != AiDecision::Proposed.slug() {
        return Err(sqlx::Error::Protocol(
            "Someone has already decided on this proposal.".into(),
        ));
    }
    let plan_action_id = match approve {
        Some((title, assignee, follow_up_on)) => Some(
            case_plan::add_action_in(
                &mut tx,
                case_id,
                title,
                assignee,
                follow_up_on,
                actor_user_id,
                actor,
            )
            .await?,
        ),
        None => None,
    };
    sqlx::query(
        "UPDATE case_ai_actions
         SET decision = $2, decision_reason = $3, decided_by_id = $4, decided_by_name = $5,
             decided_at = now(), plan_action_id = $6
         WHERE id = $1",
    )
    .bind(action_id)
    .bind(decision.slug())
    .bind(reason)
    .bind(actor_user_id)
    .bind(actor)
    .bind(plan_action_id)
    .execute(&mut *tx)
    .await?;
    let note = if reason.is_empty() {
        String::new()
    } else {
        format!(": {reason}")
    };
    audit::record_in_transaction_with_visibility(
        &mut tx,
        audit::Entity::Case,
        case_id,
        actor,
        "AI proposed action",
        "",
        &format!("{} \"{proposed_title}\"{note}", decision.label().to_lowercase()),
        Visibility::VolunteerOnly,
    )
    .await?;
    tx.commit().await
}

fn to_json<T: serde::Serialize>(value: &T) -> Result<String, sqlx::Error> {
    serde_json::to_string(value).map_err(|e| sqlx::Error::Encode(Box::new(e)))
}

fn from_json<T: serde::de::DeserializeOwned>(raw: &str) -> Result<T, sqlx::Error> {
    serde_json::from_str(raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))
}
