//! Check the model's reply before anything is stored.
//!
//! The reply is untrusted text. A point is kept only if it cites at least one
//! record that was actually sent; anything citing nothing, or only records that
//! don't exist, is dropped rather than shown as if it were supported. Contact
//! details the model may have produced are masked, legal and clinical actions
//! always go to the right reviewer, and every field is length-capped.

use serde::Deserialize;

use super::sources::{mask_details, valid_date};
use crate::server_fns::case_ai_summary::{
    AiActionDetail, AiArea, AiBasis, AiPoint, AiPriority, AiSection, AiSectionKind,
};

const MAX_POINTS_PER_SECTION: usize = 8;
const MAX_ACTIONS: usize = 6;
const MAX_POINT_CHARS: usize = 500;
const MAX_TITLE_CHARS: usize = 200;
const MAX_STEP_CHARS: usize = 700;
const MAX_SHORT_CHARS: usize = 200;

pub struct Generated {
    pub sections: Vec<AiSection>,
    pub actions: Vec<(String, AiActionDetail)>,
    /// How many points or actions were dropped as unsupported.
    pub dropped: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPoint {
    text: String,
    basis: String,
    sources: Vec<String>,
    date: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawAction {
    title: String,
    responds_to: Option<RawPoint>,
    step: String,
    rationale: Vec<RawPoint>,
    area: String,
    priority: String,
    priority_reason: String,
    reviewer_role: String,
    suggested_follow_up: String,
    documented_deadline: Option<RawPoint>,
    staff_to_clarify: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawReply {
    sections: serde_json::Map<String, serde_json::Value>,
    actions: Vec<RawAction>,
}

pub fn parse(raw: &str, known_ids: &[String]) -> Result<Generated, String> {
    let raw = raw.trim();
    // JSON mode should return bare JSON, but tolerate a ```json fence.
    let raw = raw
        .strip_prefix("```json")
        .or_else(|| raw.strip_prefix("```"))
        .and_then(|r| r.trim_end().strip_suffix("```"))
        .unwrap_or(raw);
    let reply: RawReply = serde_json::from_str(raw.trim())
        .map_err(|e| format!("The AI reply was not in the expected format ({e})."))?;
    let mut dropped = 0;

    let mut sections = Vec::new();
    for kind in AiSectionKind::ALL {
        let raw_points: Vec<RawPoint> = reply
            .sections
            .get(kind.slug())
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let mut points = Vec::new();
        for raw_point in raw_points {
            match point(raw_point, known_ids) {
                Some(p) if points.len() < MAX_POINTS_PER_SECTION => points.push(p),
                Some(_) => {}
                None => dropped += 1,
            }
        }
        if *kind == AiSectionKind::RecentDevelopments {
            points.sort_by(|a: &AiPoint, b| a.date.cmp(&b.date));
        }
        sections.push(AiSection { kind: *kind, points });
    }

    let mut actions = Vec::new();
    for raw_action in reply.actions {
        if actions.len() >= MAX_ACTIONS {
            break;
        }
        match action(raw_action, known_ids) {
            Some(a) => actions.push(a),
            None => dropped += 1,
        }
    }

    if sections.iter().all(|s| s.points.is_empty()) && actions.is_empty() {
        return Err(
            "The AI reply had no statements tied to the case records, so nothing was saved."
                .into(),
        );
    }
    Ok(Generated {
        sections,
        actions,
        dropped,
    })
}

fn point(raw: RawPoint, known_ids: &[String]) -> Option<AiPoint> {
    let text = clean(&raw.text, MAX_POINT_CHARS);
    let basis = AiBasis::from_slug(raw.basis.trim())?;
    let mut sources: Vec<String> = raw
        .sources
        .iter()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| known_ids.contains(s))
        .collect();
    sources.dedup();
    if text.is_empty() || sources.is_empty() {
        return None;
    }
    Some(AiPoint {
        text,
        basis,
        sources,
        date: valid_date(&raw.date),
    })
}

fn action(raw: RawAction, known_ids: &[String]) -> Option<(String, AiActionDetail)> {
    let title = clean(&raw.title, MAX_TITLE_CHARS);
    let responds_to = point(raw.responds_to?, known_ids)?;
    if title.is_empty() {
        return None;
    }
    let area = AiArea::from_slug(raw.area.trim()).unwrap_or(AiArea::CaseManagement);
    let reviewer_role = match area {
        // Not left to the model: these reviews are required.
        AiArea::Legal => "Supervising attorney".to_string(),
        AiArea::MentalHealth => "Clinical supervisor".to_string(),
        _ => {
            let role = clean(&raw.reviewer_role, 80);
            if role.is_empty() {
                default_reviewer(area).to_string()
            } else {
                role
            }
        }
    };
    let step = clean(&raw.step, MAX_STEP_CHARS);
    Some((
        title.clone(),
        AiActionDetail {
            responds_to,
            step: if step.is_empty() { title } else { step },
            rationale: raw
                .rationale
                .into_iter()
                .filter_map(|p| point(p, known_ids))
                .take(MAX_POINTS_PER_SECTION)
                .collect(),
            area,
            priority: AiPriority::from_slug(raw.priority.trim()).unwrap_or(AiPriority::Medium),
            priority_reason: clean(&raw.priority_reason, MAX_SHORT_CHARS),
            reviewer_role,
            suggested_follow_up: clean(&raw.suggested_follow_up, MAX_SHORT_CHARS),
            documented_deadline: raw.documented_deadline.and_then(|p| point(p, known_ids)),
            staff_to_clarify: raw
                .staff_to_clarify
                .iter()
                .map(|s| clean(s, MAX_SHORT_CHARS))
                .filter(|s| !s.is_empty())
                .take(6)
                .collect(),
        },
    ))
}

pub fn default_reviewer(area: AiArea) -> &'static str {
    match area {
        AiArea::Legal => "Supervising attorney",
        AiArea::MentalHealth => "Clinical supervisor",
        AiArea::SocialServices => "Social services coordinator",
        AiArea::CareerBuilding => "Career building coordinator",
        AiArea::CaseManagement => "Case lead",
    }
}

/// Trim, collapse whitespace, mask contact details and cap the length.
fn clean(text: &str, max: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let masked = mask_details(&collapsed);
    if masked.chars().count() <= max {
        masked
    } else {
        let mut cut: String = masked.chars().take(max - 1).collect();
        cut.push('\u{2026}');
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> Vec<String> {
        ["C1", "I1", "N1", "N2"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn points_without_a_real_source_are_dropped() {
        let raw = r#"{"sections": {"needs_and_goals": [
            {"text": "The client reports she wants weekly visits.", "basis": "client_report", "sources": ["N1"]},
            {"text": "Unsupported claim.", "basis": "client_report", "sources": []},
            {"text": "Cites a record that was never sent.", "basis": "case_record", "sources": ["N9"]},
            {"text": "Unknown basis.", "basis": "rumor", "sources": ["N1"]}
        ]}, "actions": []}"#;
        let g = parse(raw, &ids()).unwrap();
        let needs = &g.sections[0];
        assert_eq!(needs.kind, AiSectionKind::NeedsAndGoals);
        assert_eq!(needs.points.len(), 1);
        assert_eq!(needs.points[0].sources, vec!["N1"]);
        assert_eq!(g.dropped, 3);
        // Every section is present, in order, even when empty.
        assert_eq!(g.sections.len(), AiSectionKind::ALL.len());
    }

    #[test]
    fn source_ids_are_matched_ignoring_case_and_unknown_ones_removed() {
        let raw = r#"{"sections": {"background": [
            {"text": "Filed in Family Court.", "basis": "case_record", "sources": ["c1", "X7", "C1"]}
        ]}}"#;
        let g = parse(raw, &ids()).unwrap();
        assert_eq!(g.sections[1].points[0].sources, vec!["C1"]);
    }

    #[test]
    fn legal_actions_always_go_to_the_supervising_attorney() {
        let raw = r#"{"sections": {}, "actions": [{
            "title": "Prepare a modification petition for attorney review",
            "responds_to": {"text": "The client reports she wants to see her children weekly.", "basis": "client_report", "sources": ["N2"]},
            "step": "Draft the petition outline.",
            "area": "legal", "priority": "urgent!!", "reviewer_role": "Paralegal"
        }]}"#;
        let g = parse(raw, &ids()).unwrap();
        let (title, detail) = &g.actions[0];
        assert_eq!(title, "Prepare a modification petition for attorney review");
        assert_eq!(detail.reviewer_role, "Supervising attorney");
        assert_eq!(detail.priority, AiPriority::Medium);
        assert_eq!(detail.area, AiArea::Legal);
    }

    #[test]
    fn an_action_that_answers_no_recorded_need_is_dropped() {
        let raw = r#"{"sections": {"needs_and_goals": [
            {"text": "The client reports she needs childcare help.", "basis": "client_report", "sources": ["N1"]}
        ]}, "actions": [
            {"title": "Do something", "responds_to": {"text": "Made up.", "basis": "client_report", "sources": ["Z1"]}},
            {"title": "Do something else"}
        ]}"#;
        let g = parse(raw, &ids()).unwrap();
        assert!(g.actions.is_empty());
        assert_eq!(g.dropped, 2);
    }

    #[test]
    fn contact_details_the_model_writes_are_masked() {
        let raw = r#"{"sections": {}, "actions": [{
            "title": "Call the HRA office at 212-555-0199",
            "responds_to": {"text": "The client reports she has no health insurance.", "basis": "client_report", "sources": ["N1"]},
            "step": "Email intake@hra.example.gov to book.", "area": "social_services"
        }]}"#;
        let g = parse(raw, &ids()).unwrap();
        let (title, detail) = &g.actions[0];
        assert_eq!(title, "Call the HRA office at [phone removed]");
        assert_eq!(detail.step, "Email [email removed] to book.");
        assert_eq!(detail.reviewer_role, "Social services coordinator");
    }

    #[test]
    fn a_reply_with_nothing_supported_is_refused() {
        assert!(parse(r#"{"sections": {}, "actions": []}"#, &ids()).is_err());
        assert!(parse("not json", &ids()).is_err());
    }

    #[test]
    fn recent_developments_are_kept_in_date_order() {
        let raw = r#"{"sections": {"recent_developments": [
            {"text": "Later.", "basis": "staff_observation", "sources": ["N2"], "date": "2026-10-20"},
            {"text": "Earlier.", "basis": "staff_observation", "sources": ["N1"], "date": "2026-10-09"}
        ]}}"#;
        let g = parse(raw, &ids()).unwrap();
        let recent = &g.sections[4].points;
        assert_eq!(recent[0].text, "Earlier.");
        assert_eq!(recent[1].date, "2026-10-20");
    }
}
