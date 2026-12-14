//! The state a case's recommended next steps are written for: set by staff, or
//! read from the intake answers.

use crate::helpers::case_questionnaires::GENERAL_QUESTIONNAIRE;
use crate::helpers::us_states::{state_code, state_in_text, state_name};
use crate::server::db::ai_inputs::{self, AiProperty};
use crate::server::db::{ai_case, pool};
use crate::server_fns::ai_case::SET_BY_STAFF;

const NEW_YORK_KEY: &str = "Is the client located in New York State";
const COUNTY_KEY: &str = "Out-of-state county";
const ADDRESS_KEYS: &[&str] = &["Residential street address", "Safe mailing address"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaseState {
    /// Two-letter code, or empty when unknown.
    pub code: String,
    /// Where the state came from, e.g. "Set by staff" or "from the intake address".
    pub how: String,
    /// What the intake says, kept so staff can go back to it after setting one by hand.
    pub detected: String,
}

impl CaseState {
    pub fn name(&self) -> &'static str {
        state_name(&self.code).unwrap_or("")
    }
}

fn answer<'a>(properties: &'a [AiProperty], key: &str) -> Option<&'a str> {
    properties
        .iter()
        .find(|p| p.section == GENERAL_QUESTIONNAIRE.section && p.key == key)
        .map(|p| p.value.trim())
        .filter(|v| !v.is_empty())
}

/// The state the intake answers point to, with where it came from.
pub fn detect(properties: &[AiProperty]) -> Option<(&'static str, &'static str)> {
    match answer(properties, NEW_YORK_KEY) {
        Some(v) if v.eq_ignore_ascii_case("yes") => {
            return Some(("NY", "from the intake (located in New York State)"));
        }
        Some(v) if v.eq_ignore_ascii_case("no") => {
            if let Some(code) = answer(properties, COUNTY_KEY).and_then(state_in_text) {
                return Some((code, "from the intake (out-of-state county)"));
            }
        }
        _ => {}
    }
    for key in ADDRESS_KEYS {
        if let Some(code) = answer(properties, key).and_then(state_in_text) {
            // An out-of-state answer outranks an address that says New York.
            if code == "NY"
                && answer(properties, NEW_YORK_KEY).is_some_and(|v| v.eq_ignore_ascii_case("no"))
            {
                continue;
            }
            return Some((code, "from the intake address"));
        }
    }
    None
}

/// The case's state: the one staff set, else the one the intake points to.
pub async fn for_case(case_id: &str) -> Result<CaseState, sqlx::Error> {
    let chosen = ai_case::chosen_state(case_id).await?;
    let mut conn = pool().acquire().await?;
    let properties = ai_inputs::properties(&mut conn, case_id).await?;
    Ok(resolve(&chosen, &properties))
}

pub fn resolve(chosen: &str, properties: &[AiProperty]) -> CaseState {
    let detected = detect(properties);
    let detected_code = detected
        .map(|(code, _)| code.to_string())
        .unwrap_or_default();
    if let Some(code) = state_code(chosen) {
        return CaseState {
            code: code.to_string(),
            how: SET_BY_STAFF.to_string(),
            detected: detected_code,
        };
    }
    match detected {
        Some((code, how)) => CaseState {
            code: code.to_string(),
            how: how.to_string(),
            detected: detected_code,
        },
        None => CaseState::default(),
    }
}
