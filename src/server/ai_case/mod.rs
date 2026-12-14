pub mod documents;
pub mod generate;
pub mod guides;
pub mod inputs;
pub mod jurisdiction;
pub mod prompts;
pub mod redact;

/// AI case summaries stay off until `AI_CASE_SUMMARY_ENABLED` is set, so no
/// client records reach the AI service before its data settings are signed off.
pub fn enabled() -> bool {
    matches!(
        std::env::var("AI_CASE_SUMMARY_ENABLED")
            .unwrap_or_default()
            .trim()
            .to_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Turned on and pointed at an AI service.
pub fn available(cfg: &crate::server::config::AzureConfig) -> bool {
    enabled() && cfg.is_configured()
}

pub use generate::{
    start_auto_refresh_sweep, start_generation, start_stale_generation_sweep, Starter,
};
