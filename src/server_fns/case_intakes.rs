use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CaseIntake {
    pub mode: String,
    pub started_by_name: String,
    pub started_on: String,
    pub minutes_taken: Option<i64>,
    pub markers: BTreeMap<String, String>,
    pub sent_to_triage_on: Option<String>,
    pub sent_to_triage_by_name: String,
    pub saved_at: Option<String>,
}

#[cfg(feature = "ssr")]
const MAX_REPORTED_MINUTES: i64 = 4 * 60;

#[cfg(feature = "ssr")]
impl From<crate::server::db::case_intakes::IntakeRow> for CaseIntake {
    fn from(row: crate::server::db::case_intakes::IntakeRow) -> Self {
        use chrono::TimeZone;
        let local = |at: chrono::DateTime<chrono::Utc>| {
            chrono::Local.from_utc_datetime(&at.naive_utc())
        };
        let minutes_taken = row
            .sent_to_triage_at
            .map(|sent| (sent - row.started_at).num_minutes().max(0))
            .filter(|minutes| *minutes < MAX_REPORTED_MINUTES);
        Self {
            mode: row.mode,
            started_by_name: row.started_by_name,
            started_on: local(row.started_at).format("%b %-d").to_string(),
            minutes_taken,
            markers: row.markers,
            sent_to_triage_on: row
                .sent_to_triage_at
                .map(|at| local(at).format("%b %-d, %Y at %-I:%M %p").to_string()),
            sent_to_triage_by_name: row.sent_to_triage_by_name,
            saved_at: None,
        }
    }
}

#[cfg(feature = "ssr")]
async fn require_intake_access(
    case_id: &str,
) -> Result<crate::server_fns::users::User, ServerFnError> {
    use crate::helpers::visibility::Visibility;
    use crate::server::permissions::{require_cap, require_user, require_visibility};
    use crate::server_fns::capabilities::CaseCapability;

    let user = require_user().await?;
    require_cap(&user, case_id, CaseCapability::AddNotes).await?;
    require_visibility(&user, Visibility::VolunteerOnly)?;
    Ok(user)
}

#[cfg(feature = "ssr")]
fn sender_name(user: &crate::server_fns::users::User) -> String {
    let name = user.full_name();
    if name.trim().is_empty() {
        user.email.clone()
    } else {
        name
    }
}

#[cfg(feature = "ssr")]
async fn lock_case(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    case_id: &str,
) -> Result<(), ServerFnError> {
    sqlx::query("SELECT id FROM cases WHERE id = $1 FOR UPDATE")
        .bind(case_id)
        .execute(&mut **tx)
        .await
        .map_err(ServerFnError::new)?;
    Ok(())
}

#[server(prefix = "/api")]
pub async fn load_case_intake(case_id: String) -> Result<Option<CaseIntake>, ServerFnError> {
    use crate::server::db::case_intakes;

    require_intake_access(&case_id).await?;
    let Some(row) = case_intakes::get(&case_id).await.map_err(ServerFnError::new)? else {
        return Ok(None);
    };
    let saved_at = case_intakes::last_saved_at(&case_id)
        .await
        .map_err(ServerFnError::new)?;
    Ok(Some(CaseIntake {
        saved_at: saved_at.map(|at| at.to_rfc3339()),
        ..CaseIntake::from(row)
    }))
}

#[server(prefix = "/api")]
pub async fn start_phone_intake(case_id: String) -> Result<CaseIntake, ServerFnError> {
    use crate::helpers::case_questionnaires::{is_complete, GENERAL_QUESTIONNAIRE};
    use crate::server::db::{case_intakes, case_properties, pool};

    let user = require_intake_access(&case_id).await?;
    let mut tx = pool().begin().await.map_err(ServerFnError::new)?;
    lock_case(&mut tx, &case_id).await?;
    let properties = case_properties::get_case_properties_with(&mut *tx, &case_id, true)
        .await
        .map_err(ServerFnError::new)?;
    if is_complete(&properties, &GENERAL_QUESTIONNAIRE) {
        return Err(ServerFnError::new("The general intake is already complete."));
    }
    let row = case_intakes::start(&mut tx, &case_id, "phone", &user.id, &sender_name(&user))
        .await
        .map_err(ServerFnError::new)?;
    tx.commit().await.map_err(ServerFnError::new)?;
    Ok(row.into())
}

#[server(prefix = "/api")]
pub async fn set_intake_marker(
    case_id: String,
    key: String,
    marker: Option<String>,
) -> Result<(), ServerFnError> {
    use crate::helpers::case_questionnaires::{
        answers_for, is_field_key, ANSWER_MARKERS, GENERAL_QUESTIONNAIRE,
    };
    use crate::server::db::{case_intakes, case_properties, pool};

    require_intake_access(&case_id).await?;
    if !is_field_key(&GENERAL_QUESTIONNAIRE, &key) {
        return Err(ServerFnError::new("That question is not part of the general intake."));
    }
    if let Some(marker) = &marker {
        if !ANSWER_MARKERS.contains(&marker.as_str()) {
            return Err(ServerFnError::new("Choose Unknown, Declined or Not yet assessed."));
        }
    }
    let mut tx = pool().begin().await.map_err(ServerFnError::new)?;
    lock_case(&mut tx, &case_id).await?;
    if marker.is_some() {
        let properties = case_properties::get_case_properties_with(&mut *tx, &case_id, true)
            .await
            .map_err(ServerFnError::new)?;
        let answered = answers_for(&properties, &GENERAL_QUESTIONNAIRE)
            .get(&key)
            .is_some_and(|value| !value.trim().is_empty());
        if answered {
            return Err(ServerFnError::new(
                "This question has an answer. Clear it before marking it.",
            ));
        }
    }
    let saved = case_intakes::set_marker(&mut tx, &case_id, &key, marker.as_deref())
        .await
        .map_err(ServerFnError::new)?;
    tx.commit().await.map_err(ServerFnError::new)?;
    if saved {
        Ok(())
    } else {
        Err(ServerFnError::new(
            "This intake has not been started or was already sent to triage.",
        ))
    }
}

#[server(prefix = "/api")]
pub async fn send_intake_to_triage(
    case_id: String,
    answers: BTreeMap<String, String>,
) -> Result<(), ServerFnError> {
    use crate::helpers::case_questionnaires::{
        is_complete, open_markers, IntakeFlags, GENERAL_QUESTIONNAIRE,
        REFERRAL_SOURCE_KEY,
    };
    use crate::helpers::sections;
    use crate::helpers::visibility::Visibility;
    use crate::server::db::{case_intakes, case_properties, pool};
    use crate::server::notifications;
    use crate::server_fns::case_properties::{record_submission, submit_questionnaire_in};

    let user = require_intake_access(&case_id).await?;
    let actor = sender_name(&user);
    let mut tx = pool().begin().await.map_err(ServerFnError::new)?;
    lock_case(&mut tx, &case_id).await?;
    let properties = case_properties::get_case_properties_with(&mut *tx, &case_id, true)
        .await
        .map_err(ServerFnError::new)?;
    if is_complete(&properties, &GENERAL_QUESTIONNAIRE) {
        return Err(ServerFnError::new("The general intake is already complete."));
    }
    let Some(claimed) = case_intakes::claim_send(&mut tx, &case_id, &user.id, &actor)
        .await
        .map_err(ServerFnError::new)?
    else {
        drop(tx);
        let started = case_intakes::get(&case_id)
            .await
            .map_err(ServerFnError::new)?
            .is_some();
        return Err(ServerFnError::new(if started {
            "This intake was already sent to triage."
        } else {
            "Start the intake before sending it."
        }));
    };
    let markers = claimed.markers;
    let outcome =
        submit_questionnaire_in(&mut tx, &case_id, &GENERAL_QUESTIONNAIRE, &answers, &markers)
            .await?;
    let kept = open_markers(&GENERAL_QUESTIONNAIRE, &answers, &markers);
    case_intakes::replace_markers(&mut tx, &case_id, &kept)
        .await
        .map_err(ServerFnError::new)?;
    let referral = answers
        .get(REFERRAL_SOURCE_KEY)
        .filter(|_| {
            GENERAL_QUESTIONNAIRE
                .visible_fields(&answers)
                .iter()
                .any(|field| field.key == REFERRAL_SOURCE_KEY)
        })
        .cloned()
        .unwrap_or_default();
    let filled = case_properties::fill_blank_in(
        &mut tx,
        &case_id,
        Visibility::VolunteerOnly,
        sections::INTAKE,
        &[
            ("Referral source", referral),
            ("Intake completed on", chrono::Local::now().format("%Y-%m-%d").to_string()),
            ("Intake volunteer", claimed.started_by_name),
        ],
    )
    .await
    .map_err(ServerFnError::new)?;
    tx.commit().await.map_err(ServerFnError::new)?;
    if let Err(error) = record_submission(&case_id, &GENERAL_QUESTIONNAIRE, &actor, outcome).await {
        tracing::error!("intake submission audit failed for {case_id}: {error}");
    }
    if let Err(error) =
        case_properties::record_filled(&case_id, Visibility::VolunteerOnly, &actor, &filled).await
    {
        tracing::error!("intake field fill audit failed for {case_id}: {error}");
    }

    let flags = IntakeFlags::of(&answers);
    notifications::notify_intake_sent(case_id, user.id.clone(), actor, flags.sent_detail(), flags);
    Ok(())
}
