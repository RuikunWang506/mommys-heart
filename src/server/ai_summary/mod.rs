//! AI case summaries and proposed action plans (SSR only).
//!
//! The pipeline is: gather the case's records and reduce identifying details
//! ([`sources`]), send them to the model with the organization's rules
//! ([`prompt`]), check the reply ([`parse`]), and store it as a new version.
//!
//! Which generator runs is set by `AI_CASE_SUMMARY`:
//! - `live`: Azure OpenAI, using `AZURE_OPENAI_SUMMARY_DEPLOYMENT` (else the
//!   chat deployment). Only when credentials are configured.
//! - `demo`: the offline rule-based generator in [`demo`]. Never in production.
//! - `off`: the feature shows a notice and generates nothing.
//!
//! Unset means `off` in production and `demo` everywhere else, so real case
//! records are never sent to a model until the organization turns it on.

pub mod demo;
pub mod parse;
pub mod prompt;
pub mod sources;

use crate::server::config::{is_production, AzureConfig};
use crate::server::db::case_ai_summary;
use crate::server::rag::azure::{chat_json, ChatTurn};
use crate::server_fns::case_ai_summary::{AiMode, CaseAiSummaryView};

const MAX_OUTPUT_TOKENS: u32 = 6_000;

pub fn mode() -> AiMode {
    let setting = std::env::var("AI_CASE_SUMMARY")
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    match setting.as_str() {
        "live" if AzureConfig::from_env().is_configured() => AiMode::Live,
        "live" | "off" => AiMode::Off,
        "demo" if !is_production() => AiMode::Demo,
        _ if is_production() => AiMode::Off,
        _ => AiMode::Demo,
    }
}

fn deployment(cfg: &AzureConfig) -> String {
    std::env::var("AZURE_OPENAI_SUMMARY_DEPLOYMENT")
        .ok()
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| cfg.chat_deployment.clone())
}

/// What the Overview shows: one version plus enough state to label it.
pub async fn view(
    case_id: &str,
    version: Option<i32>,
    can_edit: bool,
) -> Result<CaseAiSummaryView, String> {
    let db = |e: sqlx::Error| e.to_string();
    let summary = case_ai_summary::load(case_id, version).await.map_err(db)?;
    let history = case_ai_summary::history(case_id).await.map_err(db)?;
    let latest = case_ai_summary::latest_attempt(case_id).await.map_err(db)?;
    let newer_information_waiting = match case_ai_summary::latest_ready_fingerprint(case_id)
        .await
        .map_err(db)?
    {
        Some(stored) => sources::gather(case_id, prompt::PROMPT_VERSION).await?.fingerprint != stored,
        None => false,
    };
    let (generating, last_attempt_failed) = match &latest {
        Some(l) if l.status == "generating" => (true, String::new()),
        Some(l) if l.status == "failed" => (false, l.error.clone()),
        _ => (false, String::new()),
    };
    let mode = mode();
    Ok(CaseAiSummaryView {
        summary,
        latest_version: history.first().map(|h| h.version).unwrap_or(0),
        history,
        newer_information_waiting,
        last_attempt_failed,
        generating,
        notice: String::new(),
        mode,
        can_refresh: can_edit && mode != AiMode::Off,
        can_review: can_edit,
    })
}

/// Generate and store a new version. On failure the previous version stays the
/// one shown, and the failure is recorded on the attempt. `Ok(Some(notice))`
/// means nothing was generated because nothing had changed.
pub async fn refresh(case_id: &str, actor_id: &str, actor: &str) -> Result<Option<String>, String> {
    let mode = mode();
    if mode == AiMode::Off {
        return Err("AI case summaries are turned off on this server.".into());
    }
    let gathered = sources::gather(case_id, prompt::PROMPT_VERSION).await?;
    if gathered.blocks.len() <= 1 && gathered.notes.is_empty() && gathered.intake.is_empty() {
        return Err("There are no case notes or intake answers to summarize yet.".into());
    }
    if case_ai_summary::latest_ready_fingerprint(case_id)
        .await
        .map_err(|e| e.to_string())?
        .as_deref()
        == Some(gathered.fingerprint.as_str())
    {
        return Ok(Some(
            "Nothing has changed since the latest version, so it was not regenerated.".into(),
        ));
    }

    let cfg = AzureConfig::from_env();
    let generator = match mode {
        AiMode::Live => deployment(&cfg),
        _ => "demo".to_string(),
    };
    let (summary_id, version) = case_ai_summary::start_generation(
        case_id,
        &generator,
        prompt::PROMPT_VERSION,
        &gathered.fingerprint,
        actor_id,
        actor,
    )
    .await
    .map_err(|e| match e {
        sqlx::Error::Protocol(message) => message,
        other => other.to_string(),
    })?;

    tracing::info!(
        actor = actor_id,
        case = case_id,
        version,
        records = gathered.sources.len(),
        generator = generator.as_str(),
        "generating AI case summary"
    );

    let generated = match mode {
        AiMode::Live => {
            let today = crate::server::db::now_stamp()[..10].to_string();
            let turns = [
                ChatTurn::system(prompt::SYSTEM),
                ChatTurn::user(prompt::user_message(&gathered, &today)),
            ];
            let known: Vec<String> = gathered.sources.iter().map(|s| s.id.clone()).collect();
            match chat_json(&cfg, &generator, &turns, MAX_OUTPUT_TOKENS).await {
                Ok(raw) => parse::parse(&raw, &known),
                Err(e) => Err(e),
            }
        }
        _ => Ok(demo::generate(&gathered)),
    };

    match generated {
        Ok(generated) => {
            if generated.dropped > 0 {
                tracing::info!(
                    case = case_id,
                    version,
                    dropped = generated.dropped,
                    "dropped unsupported AI summary points"
                );
            }
            let stored = case_ai_summary::finish_generation(
                &summary_id,
                case_id,
                version,
                &gathered.sources,
                &generated.sections,
                &generated.actions,
                actor_id,
                actor,
            )
            .await;
            if let Err(e) = &stored {
                let _ = case_ai_summary::fail_generation(&summary_id, &e.to_string()).await;
            }
            stored.map(|()| None).map_err(|e| e.to_string())
        }
        Err(error) => {
            tracing::warn!(case = case_id, version, "AI case summary failed: {error}");
            let _ = case_ai_summary::fail_generation(&summary_id, &error).await;
            Err(format!(
                "The summary could not be generated, so the previous version is still shown. {error}"
            ))
        }
    }
}
