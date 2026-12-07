//! Gather the records an AI case summary is built from.
//!
//! Phase 1 reads only structured CRM records: finalized and earlier case notes
//! with their addenda, intake questionnaire answers, the other case fields, and
//! the approved case plan. No SharePoint document is read.
//!
//! Every record is reduced before it leaves this module: identifying fields
//! (names, contact details, dates of birth, ID and docket numbers) are left
//! out, the client's own name is replaced with "the client", the names of
//! other people on the case (household members, the other party, contacts)
//! are replaced with "[name removed]", and email addresses, phone numbers,
//! street addresses, dates of birth and case or ID numbers are masked
//! wherever they appear in free text.

use sha2::{Digest, Sha256};

use crate::server::db::{case_ai_summary, case_plan, pool};
use crate::server_fns::case_ai_summary::{AiSource, AiSourceKind};
use crate::server_fns::case_notes::{
    CaseNoteInteractionType, InformationSource, ServiceArea, UrgencyLevel,
};

/// The most recent notes sent; older ones are listed as left out.
const MAX_NOTES: usize = 60;
/// Per free-text field, so one very long note cannot crowd out the rest.
const MAX_FIELD_CHARS: usize = 1_500;

/// One record as the model sees it.
pub struct Block {
    pub id: String,
    pub heading: String,
    pub text: String,
}

/// The parts of a structured note the demo generator works from.
#[derive(Default)]
pub struct NoteFacts {
    pub source_id: String,
    pub date: String,
    pub service_areas: Vec<ServiceArea>,
    pub purpose: String,
    pub client_reported: String,
    pub verified: String,
    pub actions_taken: String,
    pub outcome: String,
    pub barriers: String,
    pub urgency: Option<UrgencyLevel>,
    pub urgency_details: String,
    pub next_steps: String,
    pub legacy_body: String,
}

pub struct Gathered {
    pub sources: Vec<AiSource>,
    pub blocks: Vec<Block>,
    pub notes: Vec<NoteFacts>,
    /// `(source id, question, answer)` for intake answers.
    pub intake: Vec<(String, String, String)>,
    /// Case fields that are still blank.
    pub blank_fields: Vec<String>,
    pub case_info_source: String,
    pub plan_source: String,
    /// Titles already in the approved case plan.
    pub plan_titles: Vec<String>,
    pub omitted_notes: usize,
    /// Proposals staff set aside earlier: `(title, decision, reason)`.
    pub set_aside: Vec<(String, String, String)>,
    pub fingerprint: String,
}

#[derive(sqlx::FromRow)]
struct NoteRow {
    id: String,
    state: String,
    date: String,
    primary_interaction: String,
    service_areas: Vec<String>,
    purpose: String,
    client_reported_info: String,
    verified_observed_info: String,
    information_sources: Vec<String>,
    actions_taken: String,
    outcome_response: String,
    progress_barriers: String,
    urgency: String,
    urgency_details: String,
    next_steps: String,
    narrative: String,
    body: String,
}

pub async fn gather(case_id: &str, prompt_version: &str) -> Result<Gathered, String> {
    let db = |e: sqlx::Error| e.to_string();

    let (first, last, status): (String, String, String) = sqlx::query_as(
        "SELECT u.first_name, u.last_name, c.status
         FROM cases c JOIN users u ON u.id = c.owner_id WHERE c.id = $1",
    )
    .bind(case_id)
    .fetch_optional(pool())
    .await
    .map_err(db)?
    .ok_or("Case not found.")?;

    // Case information and intake answers.
    let properties: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT section, key, value FROM case_properties
         WHERE case_id = $1 ORDER BY visibility, ord",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await
    .map_err(db)?;

    // People linked to the case, for masking their names in free text.
    let linked: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT cc.role, c.first_name, c.last_name, c.preferred_name
         FROM case_contacts cc JOIN contacts c ON c.id = cc.contact_id
         WHERE cc.case_id = $1",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await
    .map_err(db)?;

    let mut names = Names::default();
    names.add_client(&format!("{} {}", first.trim(), last.trim()));
    for (_, key, value) in &properties {
        if !is_identifying(key) || !key.to_lowercase().contains("name") {
            continue;
        }
        if is_client_name_field(key) {
            names.add_client(value);
        } else if names_an_organization(key) {
            names.add_other_whole(value);
        } else {
            names.add_other(value);
        }
    }
    for (role, first, last, preferred) in linked {
        let full = format!("{} {}", first.trim(), last.trim());
        if role == "client" {
            names.add_client(&full);
            names.add_client(&preferred);
        } else {
            names.add_other(&full);
            names.add_other(&preferred);
        }
    }
    let clean = |text: &str| redact(&truncate(text, MAX_FIELD_CHARS), &names);

    let mut sources = Vec::new();
    let mut blocks = Vec::new();

    let mut info_lines = vec![format!("Case status: {}", status.replace('_', " "))];
    let mut blank_fields = Vec::new();
    let mut questionnaires: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (section, key, value) in properties {
        let key = key.trim().to_string();
        if key.is_empty() || is_identifying(&key) {
            continue;
        }
        if let Some(name) = section.strip_prefix("Questionnaire:") {
            if value.trim().is_empty()
                || key == crate::helpers::case_questionnaires::COMPLETED_KEY
            {
                continue;
            }
            let name = name.trim().to_string();
            match questionnaires.iter_mut().find(|(n, _)| *n == name) {
                Some((_, answers)) => answers.push((key, clean(&value))),
                None => questionnaires.push((name, vec![(key, clean(&value))])),
            }
        } else if value.trim().is_empty() {
            blank_fields.push(key);
        } else {
            info_lines.push(format!("{key}: {}", clean(&value)));
        }
    }
    if !blank_fields.is_empty() {
        info_lines.push(format!("Not filled in: {}", blank_fields.join(", ")));
    }
    let case_info_source = "C1".to_string();
    sources.push(AiSource {
        id: case_info_source.clone(),
        kind: AiSourceKind::CaseInformation,
        label: "Case information".into(),
        date: String::new(),
        note_id: String::new(),
    });
    blocks.push(Block {
        id: case_info_source.clone(),
        heading: "Case information (case record)".into(),
        text: info_lines.join("\n"),
    });

    let mut intake = Vec::new();
    for (i, (name, answers)) in questionnaires.into_iter().enumerate() {
        let id = format!("I{}", i + 1);
        sources.push(AiSource {
            id: id.clone(),
            kind: AiSourceKind::IntakeAnswers,
            label: format!("Intake answers · {name}"),
            date: String::new(),
            note_id: String::new(),
        });
        let text = answers
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join("\n");
        blocks.push(Block {
            id: id.clone(),
            heading: format!("Intake answers, {name} (as the client gave them)"),
            text,
        });
        intake.extend(answers.into_iter().map(|(k, v)| (id.clone(), k, v)));
    }

    // Case notes and their addenda, oldest first, keeping the most recent.
    let mut rows: Vec<NoteRow> = sqlx::query_as(
        "SELECT id, state,
                COALESCE(activity_date::text, left(created_at, 10)) AS date,
                primary_interaction, service_areas, purpose, client_reported_info,
                verified_observed_info, information_sources, actions_taken,
                outcome_response, progress_barriers, urgency, urgency_details,
                next_steps, narrative, body
         FROM case_notes
         WHERE case_id = $1 AND state IN ('finalized', 'legacy')
         ORDER BY COALESCE(activity_date::text, left(created_at, 10)), seq",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await
    .map_err(db)?;
    let omitted_notes = rows.len().saturating_sub(MAX_NOTES);
    rows.drain(..omitted_notes);
    let addenda: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT note_id, reason, information, follow_up, left(signed_at, 10)
         FROM case_note_addenda WHERE case_id = $1 ORDER BY seq",
    )
    .bind(case_id)
    .fetch_all(pool())
    .await
    .map_err(db)?;

    let mut notes = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        let id = format!("N{}", i + 1);
        let date = valid_date(&row.date);
        let legacy = row.state == "legacy";
        let interaction = CaseNoteInteractionType::from_slug(&row.primary_interaction)
            .map(|t| t.label())
            .unwrap_or("");
        let label = match (legacy, interaction.is_empty()) {
            (true, _) => "Earlier case note".to_string(),
            (false, true) => "Case note".to_string(),
            (false, false) => format!("Case note · {interaction}"),
        };
        sources.push(AiSource {
            id: id.clone(),
            kind: if legacy {
                AiSourceKind::LegacyNote
            } else {
                AiSourceKind::CaseNote
            },
            label: label.clone(),
            date: date.clone(),
            note_id: row.id.clone(),
        });

        let areas: Vec<ServiceArea> = row
            .service_areas
            .iter()
            .filter_map(|s| ServiceArea::from_slug(s))
            .collect();
        let urgency = UrgencyLevel::from_slug(&row.urgency);
        let mut lines = Vec::new();
        let mut field = |name: &str, value: &str| {
            let value = clean(value);
            if !value.trim().is_empty() {
                lines.push(format!("{name}: {value}"));
            }
        };
        if legacy {
            field("Note", &row.body);
        } else {
            field(
                "Service areas",
                &areas.iter().map(|a| a.label()).collect::<Vec<_>>().join(", "),
            );
            field(
                "Information came from",
                &row.information_sources
                    .iter()
                    .filter_map(|s| InformationSource::from_slug(s))
                    .map(|s| s.label())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            field("Purpose", &row.purpose);
            field("What the client reported (not verified)", &row.client_reported_info);
            field("What staff verified or observed", &row.verified_observed_info);
            field("Actions taken", &row.actions_taken);
            field("Outcome or response", &row.outcome_response);
            field("Progress and barriers", &row.progress_barriers);
            if let Some(level) = urgency {
                field("Urgency", level.label());
            }
            field("Urgency details", &row.urgency_details);
            field("Next steps", &row.next_steps);
            field("Narrative", &row.narrative);
        }
        for (_, reason, information, follow_up, signed) in
            addenda.iter().filter(|a| a.0 == row.id)
        {
            field(
                &format!("Addendum {}", valid_date(signed)),
                &format!("{reason}. {information} {follow_up}"),
            );
        }
        blocks.push(Block {
            id: id.clone(),
            heading: format!("{label}, {}", if date.is_empty() { "undated" } else { &date }),
            text: lines.join("\n"),
        });
        notes.push(NoteFacts {
            source_id: id,
            date,
            service_areas: areas,
            purpose: clean(&row.purpose),
            client_reported: clean(&row.client_reported_info),
            verified: clean(&row.verified_observed_info),
            actions_taken: clean(&row.actions_taken),
            outcome: clean(&row.outcome_response),
            barriers: clean(&row.progress_barriers),
            urgency,
            urgency_details: clean(&row.urgency_details),
            next_steps: clean(&row.next_steps),
            legacy_body: if legacy { clean(&row.body) } else { String::new() },
        });
    }

    // The approved case plan, so proposals don't repeat what is under way.
    let plan = case_plan::list(case_id).await.map_err(db)?;
    let plan_source = "P1".to_string();
    let plan_titles: Vec<String> = plan.iter().map(|a| clean(&a.title)).collect();
    if !plan.is_empty() {
        let lines = plan
            .iter()
            .map(|action| {
                let status = action
                    .tasks
                    .iter()
                    .map(|t| match t.outcome {
                        Some(outcome) => format!("{} {}", outcome.label(), t.outcome_recorded_on),
                        None if t.follow_up_on.is_empty() => "open".to_string(),
                        None => format!("open, follow up {}", t.follow_up_on),
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                format!("- {} (added {}): {status}", clean(&action.title), action.added_on)
            })
            .collect::<Vec<_>>()
            .join("\n");
        sources.push(AiSource {
            id: plan_source.clone(),
            kind: AiSourceKind::ApprovedPlan,
            label: "Approved case plan".into(),
            date: String::new(),
            note_id: String::new(),
        });
        blocks.push(Block {
            id: plan_source.clone(),
            heading: "Approved case plan: actions staff agreed on and their status".into(),
            text: lines,
        });
    }

    // Reasons are typed by staff, so they get the same cleaning as the notes.
    let set_aside = case_ai_summary::set_aside(case_id)
        .await
        .map_err(db)?
        .into_iter()
        .map(|(title, decision, reason)| (clean(&title), decision, clean(&reason)))
        .collect();
    let fingerprint = fingerprint(prompt_version, &blocks);

    Ok(Gathered {
        sources,
        blocks,
        notes,
        intake,
        blank_fields,
        case_info_source,
        plan_source,
        plan_titles,
        omitted_notes,
        set_aside,
        fingerprint,
    })
}

/// A stable hash of everything the model would be given.
pub fn fingerprint(prompt_version: &str, blocks: &[Block]) -> String {
    let mut hash = Sha256::new();
    hash.update(prompt_version.as_bytes());
    for block in blocks {
        for part in [&block.id, &block.heading, &block.text] {
            hash.update(part.as_bytes());
            hash.update([0u8]);
        }
    }
    hex::encode(hash.finalize())
}

/// Field names whose answers identify a person, so they are never sent.
pub fn is_identifying(key: &str) -> bool {
    let key = key.to_lowercase();
    if key.contains("court") && !key.contains("number") {
        return false;
    }
    const PATTERNS: &[&str] = &[
        "name", "email", "e-mail", "phone", "mobile", "address", "street", "zip",
        "postal", "birth", "dob", "social security", "ssn", "passport",
        "license number", "a-number", "alien number", "docket", "index number",
        "file number", "case number", "account number", "signature",
    ];
    PATTERNS.iter().any(|p| key.contains(p))
}

/// Intake fields that hold the client's own name, as opposed to someone
/// else's (a child, the other party, an emergency contact).
pub fn is_client_name_field(key: &str) -> bool {
    let key = key.trim().to_lowercase();
    matches!(
        key.as_str(),
        "first name" | "last name" | "middle name" | "preferred name" | "full name"
            | "legal name" | "full legal name" | "maiden name" | "other names used"
    ) || key.starts_with("client")
        || key.starts_with("your ")
}

/// Name fields that hold an organization (a school, employer or shelter)
/// rather than a person. Their answer is masked as a whole, never word by
/// word, so "Legal Aid Society" does not take every "legal" with it.
pub fn names_an_organization(key: &str) -> bool {
    const ORGANIZATIONS: &[&str] = &[
        "school", "employer", "shelter", "agency", "provider", "company", "organization",
        "organisation", "program", "court", "firm", "business", "church", "hospital",
        "clinic", "office", "landlord",
    ];
    let key = key.to_lowercase();
    ORGANIZATIONS.iter().any(|word| key.contains(word))
}

/// Answers that are not names at all and must never be masked.
const NOT_NAMES: &[&str] = &[
    "n/a", "na", "none", "unknown", "no", "yes", "other", "not applicable", "same", "self",
    "mr", "mrs", "ms", "dr", "jr", "sr", "the", "and", "of",
];

/// The names to take out of free text: the client's, which become "the
/// client", and everyone else's on the case, which become "[name removed]".
#[derive(Default)]
pub struct Names {
    /// `(text, replacement)`, applied longest first.
    entries: Vec<(String, &'static str)>,
}

impl Names {
    const CLIENT: &'static str = "the client";
    const OTHER: &'static str = "[name removed]";

    /// The client's name, whole and word by word.
    pub fn add_client(&mut self, name: &str) {
        self.add(name, true, Self::CLIENT);
    }

    /// Someone else's name, whole and word by word.
    pub fn add_other(&mut self, name: &str) {
        self.add(name, true, Self::OTHER);
    }

    /// An organization's name, only as a whole.
    pub fn add_other_whole(&mut self, name: &str) {
        self.add(name, false, Self::OTHER);
    }

    fn add(&mut self, name: &str, word_by_word: bool, replacement: &'static str) {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut candidates = vec![name.clone()];
        if word_by_word {
            candidates.extend(name.split([' ', ',']).map(str::to_string));
        }
        for candidate in candidates {
            let candidate = candidate
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_string();
            let lower = candidate.to_lowercase();
            if candidate.chars().count() < 2 || NOT_NAMES.contains(&lower.as_str()) {
                continue;
            }
            match self
                .entries
                .iter_mut()
                .find(|(existing, _)| existing.eq_ignore_ascii_case(&candidate))
            {
                // A word that is also part of the client's name (a relative
                // sharing their surname) is masked as the client.
                Some(entry) => {
                    if replacement == Self::CLIENT {
                        entry.1 = Self::CLIENT;
                    }
                }
                None => self.entries.push((candidate, replacement)),
            }
        }
        self.entries
            .sort_by_key(|(text, _)| std::cmp::Reverse(text.chars().count()));
    }
}

/// Mask emails and phone numbers, replace the client's names with "the
/// client" and other people's names with "[name removed]".
pub fn redact(text: &str, names: &Names) -> String {
    let mut out = mask_details(text);
    for (name, replacement) in &names.entries {
        out = replace_word(&out, name, replacement);
    }
    out
}

fn replace_word(text: &str, word: &str, with: &str) -> String {
    let lower = text.to_lowercase();
    let target = word.to_lowercase();
    if target.is_empty() || lower.len() != text.len() {
        // Lower-casing changed the byte length (rare scripts): fall back to an
        // exact-case replacement rather than risk slicing mid-character.
        return text.replace(word, with);
    }
    let bytes = text.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'\'' || b >= 0x80;
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(found) = lower[i..].find(&target) {
        let start = i + found;
        let end = start + target.len();
        let before_ok = start == 0 || !is_word(bytes[start - 1]);
        // A possessive ("Rivera's", "Rivera\u{2019}s") still counts as the name.
        let after_ok = end == bytes.len()
            || !is_word(bytes[end])
            || bytes[end] == b'\''
            || text[end..].starts_with('\u{2019}');
        out.push_str(&text[i..start]);
        if before_ok && after_ok {
            out.push_str(with);
        } else {
            out.push_str(&text[start..end]);
        }
        i = end;
    }
    out.push_str(&text[i..]);
    out
}

/// Mask email addresses and phone-number-like digit runs (7+ digits, allowing
/// spaces, dashes, dots, parentheses and a leading +).
pub fn mask_contacts(text: &str) -> String {
    let words: Vec<String> = text
        .split_inclusive(char::is_whitespace)
        .map(|w| {
            let core = w.trim_end();
            if core.contains('@') && core.contains('.') && core.len() > 5 {
                format!("[email removed]{}", &w[core.len()..])
            } else {
                w.to_string()
            }
        })
        .collect();
    let joined = words.concat();

    let chars: Vec<char> = joined.chars().collect();
    let mut out = String::with_capacity(joined.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() || (chars[i] == '+' || chars[i] == '(') {
            let mut j = i;
            let mut digits = 0;
            while j < chars.len()
                && (chars[j].is_ascii_digit() || " -.()+".contains(chars[j]))
            {
                if chars[j].is_ascii_digit() {
                    digits += 1;
                }
                j += 1;
            }
            // Leave trailing separators in place.
            while j > i && !chars[j - 1].is_ascii_digit() && chars[j - 1] != ')' {
                j -= 1;
            }
            if j > i {
                let run: String = chars[i..j].iter().collect();
                if digits >= 7 && !is_date_like(&run) && !is_year_span(&run) {
                    out.push_str("[phone removed]");
                } else {
                    out.push_str(&run);
                }
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// "2026-11-12", "11/12/2026" and the like, which are not phone numbers.
/// Everything free text can carry that identifies someone, apart from names:
/// emails, phone numbers, street addresses, dates of birth and case or ID
/// numbers.
pub fn mask_details(text: &str) -> String {
    mask_identifiers(&mask_contacts(text))
}

const STREET_SUFFIXES: &[&str] = &[
    "street", "st", "avenue", "ave", "road", "rd", "boulevard", "blvd", "lane", "ln", "drive",
    "dr", "place", "pl", "ct", "way", "terrace", "ter", "parkway", "pkwy", "highway",
    "hwy", "circle", "cir", "square", "sq", "plaza", "turnpike", "tpke",
];
const UNIT_WORDS: &[&str] = &["apt", "apartment", "unit", "suite", "ste", "fl", "floor", "room"];
const BIRTH_WORDS: &[&str] = &["born", "dob", "d.o.b", "birthday", "birthdate"];
const BIRTH_FILLERS: &[&str] = &["on", "in", "is", "was", "of", ":", "-"];
const ID_WORDS: &[&str] = &[
    "docket", "index", "file", "no", "number", "id", "#", "case", "ssn", "a-number",
];
const MONTHS: &[&str] = &[
    "jan", "january", "feb", "february", "mar", "march", "apr", "april", "may", "jun", "june",
    "jul", "july", "aug", "august", "sep", "sept", "september", "oct", "october", "nov",
    "november", "dec", "december",
];

/// A word with its surrounding punctuation taken off, lower-cased.
fn bare(word: &str) -> String {
    word.trim()
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '#')
        .to_lowercase()
}

fn digit_count(word: &str) -> usize {
    word.chars().filter(char::is_ascii_digit).count()
}

/// A word that looks like a case, docket, index or ID number: four or more
/// digits joined with letters, dashes or slashes ("F-1234-25", "123456/2026",
/// "V12345"), but not a date, an amount or a year on its own.
fn is_id_like(word: &str) -> bool {
    let core = word.trim().trim_matches(|c: char| !c.is_alphanumeric());
    // Amounts, times and lists of numbers are not IDs.
    if word.contains('$') || core.contains([',', ':']) || digit_count(core) < 4 || is_date_like(core) {
        return false;
    }
    if is_year_span(core) {
        return false;
    }
    let joined = core.contains('-') || core.contains('/');
    let has_letter = core.chars().any(|c| c.is_ascii_alphabetic());
    // "10/09" or "9/30" is a date without the year.
    let short_date = core.split('/').count() == 2
        && core.split('/').all(|g| (1..=2).contains(&g.len()) && g.chars().all(|c| c.is_ascii_digit()));
    !short_date && (joined || has_letter)
}

/// Replace `words[start..end]` with `label`, keeping the last word's trailing
/// punctuation and spacing.
fn collapse(words: &mut [String], start: usize, end: usize, label: &str) {
    let last = &words[end - 1];
    let core_end = last.trim_end().trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    let tail = last[core_end..].to_string();
    words[start] = format!("{label}{tail}");
    for word in &mut words[start + 1..end] {
        word.clear();
    }
}

/// Mask street addresses, dates of birth and case or ID numbers in free text.
pub fn mask_identifiers(text: &str) -> String {
    let mut words: Vec<String> = text
        .split_inclusive(char::is_whitespace)
        .map(str::to_string)
        .collect();
    let n = words.len();
    let mut i = 0;
    while i < n {
        let word = bare(&words[i]);

        // "12 Example Street, Apt 3" and "12B N. Main Ave"
        let is_house_number = {
            let w = words[i].trim();
            let digits = w.chars().take_while(char::is_ascii_digit).count();
            digits > 0 && digits <= 6 && w.chars().skip(digits).all(|c| c.is_ascii_alphabetic()) && w.len() - digits <= 1
        };
        if is_house_number {
            let mut j = i + 1;
            let mut name_words = 0;
            while j < n && name_words < 4 {
                let raw = words[j].trim();
                if STREET_SUFFIXES.contains(&bare(raw).as_str()) && name_words > 0 {
                    break;
                }
                if raw.chars().next().is_some_and(char::is_uppercase) {
                    name_words += 1;
                    j += 1;
                } else {
                    break;
                }
            }
            if j < n && name_words > 0 && STREET_SUFFIXES.contains(&bare(&words[j]).as_str()) {
                let mut end = j + 1;
                if end < n && (UNIT_WORDS.contains(&bare(&words[end]).as_str()) || words[end].trim().starts_with('#')) {
                    end += if words[end].trim().len() > 1 && words[end].trim().starts_with('#') { 1 } else { 2 };
                    end = end.min(n);
                }
                collapse(&mut words, i, end, "[address removed]");
                i = end;
                continue;
            }
        }

        // "PO Box 123" / "P.O. Box 123"
        if (word == "po" || word == "p.o") && i + 2 < n && bare(&words[i + 1]) == "box" && digit_count(&words[i + 2]) > 0 {
            collapse(&mut words, i, i + 3, "[address removed]");
            i += 3;
            continue;
        }

        // "born March 3, 1990", "DOB: 03/14/1990", "date of birth is 3/14/90"
        let birth_trigger = BIRTH_WORDS.contains(&word.as_str())
            || (word == "birth" && i >= 1 && bare(&words[i - 1]) == "of");
        if birth_trigger {
            let mut j = i + 1;
            while j < n && BIRTH_FILLERS.contains(&bare(&words[j]).as_str()) {
                j += 1;
            }
            let start = j;
            while j < n && j < start + 3 {
                let w = bare(&words[j]);
                if digit_count(&w) > 0 || MONTHS.contains(&w.as_str()) {
                    j += 1;
                } else {
                    break;
                }
            }
            if j > start {
                collapse(&mut words, start, j, "[date of birth removed]");
                i = j;
                continue;
            }
        }

        // "Docket #F-1234-25", "Index No. 123456/2026", or any ID-like word.
        let after_id_word = i >= 1 && ID_WORDS.contains(&bare(&words[i - 1]).as_str());
        if is_id_like(&words[i]) || (after_id_word && digit_count(&words[i]) >= 3 && !is_date_like(bare(&words[i]).as_str())) {
            collapse(&mut words, i, i + 1, "[number removed]");
        }
        i += 1;
    }
    words.concat()
}

/// A span of years, like a school year "2025-2026".
fn is_year_span(run: &str) -> bool {
    let years = run.trim().split(['-', '/']).map(str::trim).collect::<Vec<_>>();
    years.len() == 2
        && years.iter().all(|y| {
            y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()) && (y.starts_with("19") || y.starts_with("20"))
        })
}

fn is_date_like(run: &str) -> bool {
    let groups: Vec<&str> = run.trim().split(['-', '/', '.']).collect();
    if groups.len() != 3 || !groups.iter().all(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit())) {
        return false;
    }
    let lens: Vec<usize> = groups.iter().map(|g| g.len()).collect();
    (lens[0] == 4 && lens[1] <= 2 && lens[2] <= 2) || (lens[0] <= 2 && lens[1] <= 2 && lens[2] == 4)
}

fn truncate(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max).collect();
    cut.push_str(" [shortened]");
    cut
}

/// `YYYY-MM-DD` or empty.
pub fn valid_date(raw: &str) -> String {
    let raw = raw.trim();
    let ok = raw.len() >= 10
        && raw.as_bytes()[4] == b'-'
        && raw.as_bytes()[7] == b'-'
        && raw[..10].chars().filter(|c| c.is_ascii_digit()).count() == 8;
    if ok {
        raw[..10].to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifying_fields_are_left_out_but_the_court_is_kept() {
        assert!(is_identifying("Client full name"));
        assert!(is_identifying("Child 2 date of birth"));
        assert!(is_identifying("Phone number"));
        assert!(is_identifying("Docket"));
        assert!(is_identifying("Court index number"));
        assert!(!is_identifying("Court location"));
        assert!(!is_identifying("Court type"));
        assert!(!is_identifying("Main legal issue"));
        assert!(!is_identifying("Household size"));
    }

    fn names(client: &[&str], others: &[&str]) -> Names {
        let mut names = Names::default();
        client.iter().for_each(|n| names.add_client(n));
        others.iter().for_each(|n| names.add_other(n));
        names
    }

    #[test]
    fn the_clients_name_becomes_the_client_only_as_a_whole_word() {
        let names = names(&["Jamie Rivera"], &[]);
        assert_eq!(
            redact("Jamie Rivera called; Riverside is not Rivera's.", &names),
            "the client called; Riverside is not the client's."
        );
        assert_eq!(redact("JAMIE said hi", &names), "the client said hi");
        assert_eq!(redact("Rivera\u{2019}s order", &names), "the client\u{2019}s order");
    }

    #[test]
    fn other_peoples_names_are_removed() {
        let names = names(&["Jamie Rivera"], &["Maya Rivera", "Sam O'Neil", "J"]);
        assert_eq!(
            redact("Maya stayed with Sam O'Neil; Maya's school called.", &names),
            "[name removed] stayed with [name removed]; [name removed]'s school called."
        );
        // A relative sharing the client's surname is masked as the client.
        assert_eq!(redact("Ms. Rivera came", &names), "Ms. the client came");
        // Single letters are never masked on their own.
        assert_eq!(redact("Plan J and plan K", &names), "Plan J and plan K");
        // A full name is masked as a whole before its parts.
        assert_eq!(redact("Maya Rivera's teacher", &names), "[name removed]'s teacher");
    }

    #[test]
    fn organizations_are_masked_whole_and_non_answers_never() {
        let mut names = Names::default();
        names.add_other_whole("Legal Aid Society");
        names.add_other("N/A");
        names.add_other("Unknown");
        assert_eq!(
            redact("Legal Aid Society called about legal aid. Unknown caller, n/a.", &names),
            "[name removed] called about legal aid. Unknown caller, n/a."
        );
        assert!(names_an_organization("Child's school name"));
        assert!(names_an_organization("Employer name"));
        assert!(!names_an_organization("Child 1 name"));
    }

    #[test]
    fn client_name_fields_are_told_apart_from_other_peoples() {
        assert!(is_client_name_field("First name"));
        assert!(is_client_name_field("Preferred name"));
        assert!(is_client_name_field("Client full name"));
        assert!(!is_client_name_field("Child 1 name"));
        assert!(!is_client_name_field("Emergency contact name"));
        assert!(!is_client_name_field("Other party's name"));
    }

    #[test]
    fn emails_and_phone_numbers_are_masked_but_dates_and_money_are_not() {
        assert_eq!(
            mask_contacts("Call (555) 010-4400 or jr@example.org."),
            "Call [phone removed] or [email removed]"
        );
        assert_eq!(mask_contacts("+1 555 010 4400"), "[phone removed]");
        assert_eq!(
            mask_contacts("Hearing 2026-11-12, rent $1,250, 3 kids"),
            "Hearing 2026-11-12, rent $1,250, 3 kids"
        );
    }

    #[test]
    fn addresses_birth_dates_and_case_numbers_are_masked() {
        assert_eq!(
            mask_identifiers("She moved to 12 Example Street, Apt 3B last week."),
            "She moved to [address removed] last week."
        );
        assert_eq!(
            mask_identifiers("Mail goes to P.O. Box 100 for now"),
            "Mail goes to [address removed] for now"
        );
        assert_eq!(mask_identifiers("Office at 45 W. Main Ave."), "Office at [address removed].");
        assert_eq!(
            mask_identifiers("DOB: 03/14/1990. The child was born March 3, 2019 in Queens."),
            "DOB: [date of birth removed]. The child was born [date of birth removed] in Queens."
        );
        assert_eq!(
            mask_identifiers("Docket #F-1234-25 and Index No. 123456/2026, case V12345."),
            "Docket [number removed] and Index No. [number removed], case [number removed]."
        );
    }

    #[test]
    fn ordinary_numbers_and_dates_are_kept() {
        assert_eq!(mask_details("the 2025-2026 school year"), "the 2025-2026 school year");
        let text = "Hearing on 2026-11-12 and 10/09, 3 visits to Family Court, rent $1,200-$1,500 in 2026, the 2025-2026 school year, meeting 10:30-11:30, 2 kids aged 4 and 7.";
        assert_eq!(mask_identifiers(text), text);
        assert_eq!(mask_identifiers("Called 5 times about 2 Main concerns"), "Called 5 times about 2 Main concerns");
    }

    #[test]
    fn long_fields_are_shortened_and_marked() {
        let long = "a".repeat(2_000);
        let cut = truncate(&long, 1_500);
        assert!(cut.ends_with("[shortened]"));
        assert_eq!(cut.chars().count(), 1_500 + " [shortened]".len());
    }

    #[test]
    fn the_fingerprint_changes_with_any_record() {
        let block = |text: &str| Block {
            id: "N1".into(),
            heading: "Case note".into(),
            text: text.into(),
        };
        let a = fingerprint("v1", &[block("one")]);
        assert_eq!(a, fingerprint("v1", &[block("one")]));
        assert_ne!(a, fingerprint("v1", &[block("two")]));
        assert_ne!(a, fingerprint("v2", &[block("one")]));
    }

    #[test]
    fn only_real_dates_are_kept() {
        assert_eq!(valid_date("2026-10-09"), "2026-10-09");
        assert_eq!(valid_date("2026-10-09 14:30"), "2026-10-09");
        assert_eq!(valid_date("Oct 9"), "");
    }
}
