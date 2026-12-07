//! An offline stand-in for the model, used in development, in tests, and
//! anywhere Azure OpenAI is not switched on for case summaries.
//!
//! It writes a summary from the structured note fields by fixed rules: no text
//! leaves the server and nothing is inferred. It exists so the whole flow
//! (versions, sources, review, approving into the case plan) can be built and
//! clicked through on demo data. Every version it writes is labelled as such.

use super::parse::{default_reviewer, Generated};
use super::sources::{Gathered, NoteFacts};
use crate::server_fns::case_ai_summary::{
    AiActionDetail, AiArea, AiBasis, AiPoint, AiPriority, AiSection, AiSectionKind,
};
use crate::server_fns::case_notes::{ServiceArea, UrgencyLevel};

const PER_SECTION: usize = 5;

pub fn generate(g: &Gathered) -> Generated {
    let mut sections: Vec<AiSection> = AiSectionKind::ALL
        .iter()
        .map(|kind| AiSection {
            kind: *kind,
            points: Vec::new(),
        })
        .collect();
    let mut push = |kind: AiSectionKind, p: AiPoint| {
        if let Some(s) = sections.iter_mut().find(|s| s.kind == kind) {
            if s.points.len() < PER_SECTION {
                s.points.push(p);
            }
        }
    };

    for note in g.notes.iter().rev() {
        if let Some(text) = first_sentence(&note.client_reported) {
            push(
                AiSectionKind::NeedsAndGoals,
                point(client_says(&text), AiBasis::ClientReport, note),
            );
        }
        if let Some(text) = first_sentence(&note.actions_taken) {
            push(
                AiSectionKind::DoneSoFar,
                point(format!("Staff recorded: {text}"), AiBasis::StaffObservation, note),
            );
        }
        if let Some(text) = first_sentence(&note.barriers) {
            push(
                AiSectionKind::OutstandingNeeds,
                point(format!("A note records this barrier: {text}"), AiBasis::StaffObservation, note),
            );
        }
        if matches!(note.urgency, Some(UrgencyLevel::Urgent | UrgencyLevel::Elevated)) {
            let detail = first_sentence(&note.urgency_details)
                .unwrap_or_else(|| "No details were recorded.".into());
            push(
                AiSectionKind::ProfessionalReview,
                point(
                    format!(
                        "A note was marked {} urgency: {detail}",
                        note.urgency.map(|u| u.label().to_lowercase()).unwrap_or_default()
                    ),
                    AiBasis::StaffObservation,
                    note,
                ),
            );
        }
    }
    // Recent developments: the latest notes, oldest first.
    let recent: Vec<&NoteFacts> = g.notes.iter().rev().take(PER_SECTION).collect();
    for note in recent.into_iter().rev() {
        let what = first_sentence(&note.purpose)
            .or_else(|| first_sentence(&note.outcome))
            .or_else(|| first_sentence(&note.legacy_body));
        if let Some(text) = what {
            push(
                AiSectionKind::RecentDevelopments,
                point(text, AiBasis::StaffObservation, note),
            );
        }
    }
    for (source, question, answer) in g.intake.iter().take(PER_SECTION) {
        push(
            AiSectionKind::Background,
            AiPoint {
                text: format!("Intake answer, \"{question}\": {answer}"),
                basis: AiBasis::ClientReport,
                sources: vec![source.clone()],
                date: String::new(),
            },
        );
    }
    if !g.blank_fields.is_empty() {
        push(
            AiSectionKind::MissingOrConflicting,
            AiPoint {
                text: format!("These case fields are blank: {}.", g.blank_fields.join(", ")),
                basis: AiBasis::CaseRecord,
                sources: vec![g.case_info_source.clone()],
                date: String::new(),
            },
        );
    }
    if g.notes.is_empty() {
        push(
            AiSectionKind::MissingOrConflicting,
            AiPoint {
                text: "No finalized case notes are recorded yet.".into(),
                basis: AiBasis::CaseRecord,
                sources: vec![g.case_info_source.clone()],
                date: String::new(),
            },
        );
    }
    push(
        AiSectionKind::CurrentStatus,
        AiPoint {
            text: "See the case information for the current case status.".into(),
            basis: AiBasis::CaseRecord,
            sources: vec![g.case_info_source.clone()],
            date: String::new(),
        },
    );

    // Proposed actions: the next steps recorded in the latest notes.
    let mut actions = Vec::new();
    for note in g.notes.iter().rev() {
        if actions.len() >= 4 {
            break;
        }
        let Some(step) = first_sentence(&note.next_steps) else {
            continue;
        };
        // Like the model, never re-propose what staff set aside or already
        // have in the approved plan.
        let key = normalize(&step);
        if g.set_aside.iter().any(|(title, _, _)| normalize(title) == key)
            || g.plan_titles.iter().any(|title| normalize(title) == key)
        {
            continue;
        }
        let need = first_sentence(&note.client_reported)
            .map(|t| point(client_says(&t), AiBasis::ClientReport, note))
            .unwrap_or_else(|| {
                point(
                    first_sentence(&note.purpose).unwrap_or_else(|| step.clone()),
                    AiBasis::StaffObservation,
                    note,
                )
            });
        let area = area_for(&note.service_areas);
        let priority = match note.urgency {
            Some(UrgencyLevel::Urgent) => AiPriority::High,
            Some(UrgencyLevel::Elevated) => AiPriority::Medium,
            _ => AiPriority::Low,
        };
        let title = title_case_first(&step);
        actions.push((
            title,
            AiActionDetail {
                responds_to: need,
                step: format!("{step} This was recorded as a next step; confirm it is still needed."),
                rationale: vec![point(
                    format!("Recorded as a next step on {}.", if note.date.is_empty() { "an undated note" } else { &note.date }),
                    AiBasis::StaffObservation,
                    note,
                )],
                area,
                priority,
                priority_reason: "Set from the urgency recorded on the note.".into(),
                reviewer_role: default_reviewer(area).into(),
                suggested_follow_up: "Within 2 weeks of approval".into(),
                documented_deadline: None,
                staff_to_clarify: vec!["Whether this step is still needed".into()],
            },
        ));
    }

    Generated {
        sections,
        actions,
        dropped: 0,
    }
}

/// "The client reports ..." without doubling a note that already says so.
fn client_says(text: &str) -> String {
    let lower = text.to_lowercase();
    if lower.starts_with("the client") || lower.starts_with("client ") {
        let mut chars = text.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => String::new(),
        }
    } else {
        format!("The client reports: {text}")
    }
}

fn normalize(text: &str) -> String {
    text.trim()
        .trim_end_matches('.')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn point(text: String, basis: AiBasis, note: &NoteFacts) -> AiPoint {
    AiPoint {
        text,
        basis,
        sources: vec![note.source_id.clone()],
        date: note.date.clone(),
    }
}

fn first_sentence(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return None;
    }
    let end = text
        .char_indices()
        .find(|(i, c)| {
            let ends_word = text[*i + 1..].chars().next().is_none_or(char::is_whitespace);
            matches!(c, '.' | '!' | '?')
                && *i >= 20
                && ends_word
                && !(*c == '.' && ends_with_abbreviation(&text[..*i]))
        })
        .map(|(i, _)| i + 1)
        .unwrap_or(text.len());
    let sentence: String = text[..end].chars().take(300).collect();
    Some(sentence)
}

/// Whether the word before a full stop is an abbreviation ("No.", "St.",
/// "P.O."), so the stop doesn't end the sentence. A stop inside a word
/// ("P.O.", "U.S.") never ends one either.
fn ends_with_abbreviation(before: &str) -> bool {
    const ABBREVIATIONS: &[&str] = &[
        "no", "nos", "st", "ave", "rd", "apt", "dr", "mr", "mrs", "ms", "jr", "sr", "inc", "vs",
        "dept", "approx", "ft", "mt", "e.g", "i.e", "u.s", "p.o",
    ];
    let word = before.rsplit(' ').next().unwrap_or("").trim_start_matches(['(', '"']);
    ABBREVIATIONS.contains(&word.to_lowercase().as_str())
}

fn title_case_first(text: &str) -> String {
    let text = text.trim_end_matches('.');
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).take(200).collect(),
        None => String::new(),
    }
}

/// The reviewing team for a note's next step. When a note covers several
/// areas, the one needing the most senior review wins (legal, then mental
/// health), whatever order the areas were ticked in.
fn area_for(areas: &[ServiceArea]) -> AiArea {
    use ServiceArea::*;
    let has = |wanted: &[ServiceArea]| areas.iter().any(|a| wanted.contains(a));
    if has(&[Legal, Advocacy, Immigration]) {
        AiArea::Legal
    } else if has(&[MentalHealth]) {
        AiArea::MentalHealth
    } else if has(&[
        SocialServices, Housing, BenefitsPublicAssistance, FinancialAssistance,
        ChildFamilyServices, DisabilityServices, DomesticViolenceSupport, SafetyPlanning,
    ]) {
        AiArea::SocialServices
    } else if has(&[CareerBuilding, Employment, EducationTraining]) {
        AiArea::CareerBuilding
    } else {
        AiArea::CaseManagement
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_stops_at_its_first_full_stop_after_a_few_words() {
        assert_eq!(
            first_sentence("Wants weekly visits again. Also asked about food.").as_deref(),
            Some("Wants weekly visits again.")
        );
        assert_eq!(first_sentence("   ").as_deref(), None);
        assert_eq!(
            first_sentence("Send the new address to the clerk for Index No. 12 today. Then call.").as_deref(),
            Some("Send the new address to the clerk for Index No. 12 today.")
        );
        assert_eq!(
            first_sentence("Mail goes to P.O. Box 200 until the move. Then home.").as_deref(),
            Some("Mail goes to P.O. Box 200 until the move.")
        );
        assert_eq!(
            first_sentence("The order names only Agency A. She wants weekly visits.").as_deref(),
            Some("The order names only Agency A.")
        );
    }

    #[test]
    fn a_client_statement_is_not_introduced_twice() {
        assert_eq!(client_says("the client said she moved."), "The client said she moved.");
        assert_eq!(client_says("Wants weekly visits."), "The client reports: Wants weekly visits.");
    }

    #[test]
    fn service_areas_map_to_reviewing_teams() {
        assert_eq!(area_for(&[ServiceArea::Housing]), AiArea::SocialServices);
        assert_eq!(area_for(&[ServiceArea::Other, ServiceArea::Legal]), AiArea::Legal);
        assert_eq!(area_for(&[]), AiArea::CaseManagement);
        // The most senior review wins, whatever order the areas were ticked in.
        assert_eq!(area_for(&[ServiceArea::Housing, ServiceArea::Legal]), AiArea::Legal);
        assert_eq!(area_for(&[ServiceArea::Employment, ServiceArea::Housing]), AiArea::SocialServices);
    }
}
