//! Volunteer-only case questionnaires and the rules that connect them.
//!
//! These definitions are intentionally code-backed for the first iteration.
//! They can later be replaced by administrator-managed templates without
//! changing how answers are stored on a case.
//!
//! Every answer is an ordinary [`CaseProperty`]: one property per question, keyed
//! by the question's `key` and grouped under the questionnaire's `section`. A
//! repeat group flattens the same way, one property per field per entry, with the
//! entry number in the key ("Child 2 date of birth"), so nothing here needs its
//! own table or a blob column.

use std::collections::BTreeMap;

use crate::helpers::visibility::Visibility;
use crate::server_fns::case_properties::CaseProperty;

mod general;
mod specialized;

pub use general::{
    COURT_CASE_COUNTY, COURT_CASE_STATE, GENERAL_QUESTIONNAIRE, GUIDED_REVIEW_MINUTES, GUIDED_STEPS, NOT_SURE_YET, REFERRAL_SOURCE_KEY,
    SUPERVISED_VISITATION, SUPPORT_NEEDED_KEY,
};
pub use specialized::{
    EMPLOYMENT_QUESTIONNAIRE, FAMILY_QUESTIONNAIRE, IMMIGRATION_QUESTIONNAIRE,
    LEGAL_CONFLICT_QUESTIONNAIRE, MENTAL_HEALTH_QUESTIONNAIRE, RESOURCE_QUESTIONNAIRE,
    SUPERVISED_VISITATION_QUESTIONNAIRE,
};

pub const COMPLETED_KEY: &str = "Questionnaire completed";
pub const COMPLETED_VALUE: &str = "Yes";

pub const ANSWER_MARKERS: &[&str] = &["Unknown", "Declined", "Not yet assessed"];

/// How one question is answered. The variants map to form controls; every one of
/// them still stores a single string value per question.
#[derive(Clone, Copy, Debug)]
pub enum QuestionnaireInput {
    /// One choice from a fixed list.
    Select(&'static [&'static str]),
    /// One choice from a fixed list, or free text when "Other" is picked.
    SelectOther(&'static [&'static str]),
    /// Any number of choices, stored comma-separated.
    MultiSelect(&'static [&'static str]),
    Checkbox(&'static str),
    Text,
    TextArea,
    Date,
    /// A whole number, e.g. household size. Drives repeat-group counts.
    Number,
    Currency,
    Email,
    Phone,
    /// Typeahead against the organization directory, falling back to free text
    /// for a volunteer without the information-management grant.
    OrganizationLookup,
    /// Typeahead against the contact directory, same fallback.
    ContactLookup,
}

/// When a question is shown. Conditions read answers already given *in the same
/// questionnaire*, which is what every trigger in the intake spec does.
#[derive(Clone, Copy, Debug)]
pub enum ShowWhen {
    /// No condition: the question is always shown.
    Always,
    /// Shown when `key`'s answer is one of `values`.
    AnswerIs {
        key: &'static str,
        values: &'static [&'static str],
    },
    /// Shown when `key`'s multi-select answer contains any of `values`.
    AnswerIncludes {
        key: &'static str,
        values: &'static [&'static str],
    },
    /// Shown when `key`'s numeric answer is greater than `than`.
    CountAbove { key: &'static str, than: i64 },
    /// Shown when any of the nested conditions hold.
    Any(&'static [ShowWhen]),
    All(&'static [ShowWhen]),
    AnyAnswered(&'static [&'static str]),
    NoneAnswered(&'static [&'static str]),
}

impl ShowWhen {
    /// Whether this condition holds for the answers given so far.
    pub fn holds(&self, answers: &BTreeMap<String, String>) -> bool {
        let answer = |key: &str| {
            answers
                .get(key)
                .map(|value| value.trim())
                .unwrap_or_default()
                .to_string()
        };
        match self {
            ShowWhen::Always => true,
            ShowWhen::AnswerIs { key, values } => {
                let given = answer(key);
                values.iter().any(|value| given == *value)
            }
            ShowWhen::AnswerIncludes { key, values } => {
                let given = answer(key);
                given
                    .split(american_separator())
                    .map(str::trim)
                    .any(|part| values.iter().any(|value| part == *value))
            }
            ShowWhen::CountAbove { key, than } => {
                answer(key).parse::<i64>().map(|n| n > *than).unwrap_or(false)
            }
            ShowWhen::Any(conditions) => {
                conditions.iter().any(|condition| condition.holds(answers))
            }
            ShowWhen::All(conditions) => {
                conditions.iter().all(|condition| condition.holds(answers))
            }
            ShowWhen::AnyAnswered(keys) => keys.iter().any(|key| !answer(key).is_empty()),
            ShowWhen::NoneAnswered(keys) => keys.iter().all(|key| answer(key).is_empty()),
        }
    }
}

/// Multi-select answers are stored as one string; this is the separator.
pub const fn american_separator() -> char {
    ','
}

#[derive(Clone, Copy, Debug)]
pub struct QuestionnaireQuestion {
    pub key: &'static str,
    pub label: &'static str,
    pub input: QuestionnaireInput,
    /// Whether an answer is needed *when the question is shown*. A question that
    /// is hidden is never required, which is how the spec's "Yes, but only after
    /// a specific answer" rows behave.
    pub required: bool,
    pub show_when: ShowWhen,
    /// Optional clarifying text shown under the label.
    pub help: Option<&'static str>,
    pub script: Option<&'static str>,
    pub deeper: &'static [&'static str],
    pub added_because: Option<&'static str>,
    pub option_help: &'static [OptionHelp],
    pub inline: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct OptionHelp {
    pub option: &'static str,
    pub description: &'static str,
    pub note: Option<&'static str>,
}

impl QuestionnaireQuestion {
    /// A required, always-shown question — the common case.
    pub const fn new(
        key: &'static str,
        label: &'static str,
        input: QuestionnaireInput,
    ) -> Self {
        Self {
            key,
            label,
            input,
            required: true,
            show_when: ShowWhen::Always,
            help: None,
            script: None,
            deeper: &[],
            added_because: None,
            option_help: &[],
            inline: false,
        }
    }

    pub const fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    pub const fn when(mut self, show_when: ShowWhen) -> Self {
        self.show_when = show_when;
        self
    }

    pub const fn help(mut self, help: &'static str) -> Self {
        self.help = Some(help);
        self
    }

    pub const fn say(mut self, script: &'static str) -> Self {
        self.script = Some(script);
        self
    }

    pub const fn deeper(mut self, prompts: &'static [&'static str]) -> Self {
        self.deeper = prompts;
        self
    }

    pub const fn added_because(mut self, reason: &'static str) -> Self {
        self.added_because = Some(reason);
        self
    }

    pub const fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    pub const fn option_help(mut self, help: &'static [OptionHelp]) -> Self {
        self.option_help = help;
        self
    }
}

/// A set of fields captured once per entry, e.g. one block per child. The number
/// of entries comes from `count_key`'s numeric answer, capped by `max`.
#[derive(Clone, Copy, Debug)]
pub struct RepeatGroup {
    /// Question key whose number drives how many entries are shown.
    pub count_key: &'static str,
    /// Singular noun used to label each entry, e.g. "Child".
    pub noun: &'static str,
    pub fields: &'static [QuestionnaireQuestion],
    pub max: usize,
}

impl RepeatGroup {
    /// How many entries to render for the answers given so far.
    pub fn entries(&self, answers: &BTreeMap<String, String>) -> usize {
        answers
            .get(self.count_key)
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(0)
            .min(self.max)
    }

    /// The stored property key for one field of one entry, e.g.
    /// "Child 2 date of birth". One-based to match how people count.
    pub fn field_key(&self, index: usize, field: &QuestionnaireQuestion) -> String {
        format!("{} {} {}", self.noun, index + 1, field.key)
    }

    /// The label shown for one field of one entry.
    pub fn field_label(&self, index: usize, field: &QuestionnaireQuestion) -> String {
        format!("{} {} \u{2014} {}", self.noun, index + 1, field.label)
    }
}

/// One display grouping within a questionnaire. Purely presentational: every
/// question in every block still stores into the questionnaire's one section.
#[derive(Clone, Copy, Debug)]
pub struct QuestionnaireBlock {
    pub title: &'static str,
    pub description: &'static str,
    pub questions: &'static [QuestionnaireQuestion],
    /// Repeat groups rendered after this block's questions.
    pub repeats: &'static [RepeatGroup],
    pub show_when: ShowWhen,
    pub step: u8,
    pub minutes: u8,
}

impl QuestionnaireBlock {
    pub const fn new(
        title: &'static str,
        description: &'static str,
        questions: &'static [QuestionnaireQuestion],
    ) -> Self {
        Self {
            title,
            description,
            questions,
            repeats: &[],
            show_when: ShowWhen::Always,
            step: 0,
            minutes: 0,
        }
    }

    pub const fn step(mut self, step: u8, minutes: u8) -> Self {
        self.step = step;
        self.minutes = minutes;
        self
    }

    pub const fn repeating(mut self, repeats: &'static [RepeatGroup]) -> Self {
        self.repeats = repeats;
        self
    }

    pub const fn when(mut self, show_when: ShowWhen) -> Self {
        self.show_when = show_when;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CaseQuestionnaire {
    pub slug: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub section: &'static str,
    pub blocks: &'static [QuestionnaireBlock],
}

impl CaseQuestionnaire {
    /// Every question in every block, ignoring conditions. Used where the shape
    /// of the form matters but the answers do not.
    pub fn all_questions(&self) -> impl Iterator<Item = &'static QuestionnaireQuestion> {
        self.blocks
            .iter()
            .flat_map(|block| block.questions.iter())
    }

    /// The questions currently shown, given the answers so far.
    pub fn visible_questions(
        &self,
        answers: &BTreeMap<String, String>,
    ) -> Vec<&'static QuestionnaireQuestion> {
        self.blocks
            .iter()
            .filter(|block| block.show_when.holds(answers))
            .flat_map(|block| {
                block
                    .questions
                    .iter()
                    .filter(|question| question.show_when.holds(answers))
            })
            .collect()
    }

    /// The repeat-group fields currently shown, as `(stored key, field)` pairs.
    pub fn visible_repeat_fields(
        &self,
        answers: &BTreeMap<String, String>,
    ) -> Vec<(String, &'static QuestionnaireQuestion)> {
        let mut fields = Vec::new();
        for block in self.blocks.iter().filter(|b| b.show_when.holds(answers)) {
            for repeat in block.repeats {
                for index in 0..repeat.entries(answers) {
                    for field in repeat.fields {
                        if field.show_when.holds(answers) {
                            fields.push((repeat.field_key(index, field), field));
                        }
                    }
                }
            }
        }
        fields
    }
}

#[derive(Clone, Debug)]
pub struct VisibleField {
    pub key: String,
    pub label: String,
    pub step: u8,
    pub question: &'static QuestionnaireQuestion,
}

impl CaseQuestionnaire {
    pub fn visible_fields(&self, answers: &BTreeMap<String, String>) -> Vec<VisibleField> {
        let mut fields = Vec::new();
        for block in self.blocks.iter().filter(|b| b.show_when.holds(answers)) {
            for question in block.questions.iter().filter(|q| q.show_when.holds(answers)) {
                fields.push(VisibleField {
                    key: question.key.to_string(),
                    label: question.label.to_string(),
                    step: block.step,
                    question,
                });
            }
            for repeat in block.repeats {
                for index in 0..repeat.entries(answers) {
                    for field in repeat.fields.iter().filter(|f| f.show_when.holds(answers)) {
                        fields.push(VisibleField {
                            key: repeat.field_key(index, field),
                            label: repeat.field_label(index, field),
                            step: block.step,
                            question: field,
                        });
                    }
                }
            }
        }
        fields
    }
}

const URGENT_SAFETY_ANSWERS: &[(&str, &[&str])] = &[
    ("Feels safe where staying today", &["No"]),
    ("Most recent incident", &["Within 24 hours", "Ongoing"]),
];

pub fn urgent_safety_concern(answers: &BTreeMap<String, String>) -> bool {
    let visible = GENERAL_QUESTIONNAIRE.visible_fields(answers);
    URGENT_SAFETY_ANSWERS.iter().any(|(key, values)| {
        visible.iter().any(|field| field.key == *key)
            && answers
                .get(*key)
                .is_some_and(|answer| values.contains(&answer.trim()))
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntakeFlags {
    pub urgent_safety: bool,
    pub other: bool,
}

impl IntakeFlags {
    pub fn of(answers: &BTreeMap<String, String>) -> Self {
        Self {
            urgent_safety: urgent_safety_concern(answers),
            other: supervised_visitation_conflict(answers),
        }
    }

    pub fn sent_detail(self) -> String {
        let flag = match (self.urgent_safety, self.other) {
            (true, true) => " with an urgent safety flag and another flag",
            (true, false) => " with an urgent safety flag",
            (false, true) => " with a flag for the reviewer",
            (false, false) => "",
        };
        format!("sent the general intake summary{flag} to triage")
    }

    pub fn note(self) -> Option<&'static str> {
        match (self.urgent_safety, self.other) {
            (true, true) => Some("It has an urgent safety flag and another flag for the reviewer."),
            (true, false) => Some("It has an urgent safety flag for the reviewer."),
            (false, true) => Some("It has a flag for the reviewer."),
            (false, false) => None,
        }
    }
}

pub fn supervised_visitation_conflict(answers: &BTreeMap<String, String>) -> bool {
    let chosen = answers
        .get(SUPPORT_NEEDED_KEY)
        .map(|value| {
            value
                .split(american_separator())
                .map(str::trim)
                .filter(|part| !part.is_empty() && *part != NOT_SURE_YET)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    chosen.contains(&SUPERVISED_VISITATION) && chosen.len() > 1
}

pub fn is_field_key(questionnaire: &CaseQuestionnaire, key: &str) -> bool {
    questionnaire.blocks.iter().any(|block| {
        block.questions.iter().any(|question| question.key == key)
            || block.repeats.iter().any(|repeat| {
                (0..repeat.max).any(|index| {
                    repeat
                        .fields
                        .iter()
                        .any(|field| repeat.field_key(index, field) == key)
                })
            })
    })
}

#[derive(Clone, Copy, Debug)]
pub struct RequiredQuestionnaire {
    pub questionnaire: &'static CaseQuestionnaire,
    pub reason: &'static str,
}

/// Every questionnaire, general first.
pub const QUESTIONNAIRES: &[&CaseQuestionnaire] = &[
    &GENERAL_QUESTIONNAIRE,
    &LEGAL_CONFLICT_QUESTIONNAIRE,
    &FAMILY_QUESTIONNAIRE,
    &IMMIGRATION_QUESTIONNAIRE,
    &MENTAL_HEALTH_QUESTIONNAIRE,
    &EMPLOYMENT_QUESTIONNAIRE,
    &SUPERVISED_VISITATION_QUESTIONNAIRE,
    &RESOURCE_QUESTIONNAIRE,
];

pub fn questionnaire(slug: &str) -> Option<&'static CaseQuestionnaire> {
    QUESTIONNAIRES
        .iter()
        .copied()
        .find(|questionnaire| questionnaire.slug == slug)
}

pub fn is_questionnaire_section(section: &str) -> bool {
    QUESTIONNAIRES
        .iter()
        .any(|questionnaire| questionnaire.section == section)
}

pub fn answers_for(
    properties: &[CaseProperty],
    questionnaire: &CaseQuestionnaire,
) -> BTreeMap<String, String> {
    properties
        .iter()
        .filter(|property| {
            property.visibility == Visibility::VolunteerOnly
                && property.section == questionnaire.section
                && property.key != COMPLETED_KEY
        })
        .map(|property| (property.key.clone(), property.value.clone()))
        .collect()
}

pub fn is_complete(properties: &[CaseProperty], questionnaire: &CaseQuestionnaire) -> bool {
    properties.iter().any(|property| {
        property.visibility == Visibility::VolunteerOnly
            && property.section == questionnaire.section
            && property.key == COMPLETED_KEY
            && property.value == COMPLETED_VALUE
    })
}

pub fn required_followups(properties: &[CaseProperty]) -> Vec<RequiredQuestionnaire> {
    if !is_complete(properties, &GENERAL_QUESTIONNAIRE) {
        return Vec::new();
    }

    let answers = answers_for(properties, &GENERAL_QUESTIONNAIRE);
    followups_for_answers(&answers)
}

/// The specialized intakes required by the routing section of the general
/// intake. Mirrors "General Intake Section 10 Specialized Intake Routing".
pub fn followups_for_answers(answers: &BTreeMap<String, String>) -> Vec<RequiredQuestionnaire> {
    let answer_is = |key: &str, expected: &[&str]| {
        answers
            .get(key)
            .map(|answer| answer.trim())
            .is_some_and(|answer| expected.iter().any(|value| answer == *value))
    };
    let answer_includes = |key: &str, expected: &[&str]| {
        answers.get(key).is_some_and(|answer| {
            answer
                .split(american_separator())
                .map(str::trim)
                .any(|part| expected.iter().any(|value| part == *value))
        })
    };

    let needs = |expected: &[&str]| answer_includes(SUPPORT_NEEDED_KEY, expected);
    let family = answer_is("Family or matrimonial legal help needed", &["Yes"])
        || needs(&["Legal", "Post-judgment enforcement"]);
    let immigration = answer_is("Immigration help needed", &["Yes"]) || needs(&["Immigration"]);

    let mut required = Vec::new();

    // The conflict check gates the legal work, so it comes first.
    if family || immigration {
        required.push(RequiredQuestionnaire {
            questionnaire: &LEGAL_CONFLICT_QUESTIONNAIRE,
            reason: "Required before legal services begin, because legal help was requested.",
        });
    }
    if family {
        required.push(RequiredQuestionnaire {
            questionnaire: &FAMILY_QUESTIONNAIRE,
            reason: "Required because family or matrimonial legal help was requested.",
        });
    }
    if immigration {
        required.push(RequiredQuestionnaire {
            questionnaire: &IMMIGRATION_QUESTIONNAIRE,
            reason: "Required because immigration help was requested.",
        });
    }
    if answer_is("Mental health support wanted", &["Yes"]) || needs(&["Mental health support"]) {
        required.push(RequiredQuestionnaire {
            questionnaire: &MENTAL_HEALTH_QUESTIONNAIRE,
            reason: "Required because counseling support was requested or functioning is affected.",
        });
    }
    if answer_is("Employment help wanted", &["Yes"]) || needs(&["Career development"]) {
        required.push(RequiredQuestionnaire {
            questionnaire: &EMPLOYMENT_QUESTIONNAIRE,
            reason: "Required because employment, career, or training help was requested.",
        });
    }
    if answer_is("Supervised visitation needed", &["Yes"]) || needs(&[SUPERVISED_VISITATION]) {
        required.push(RequiredQuestionnaire {
            questionnaire: &SUPERVISED_VISITATION_QUESTIONNAIRE,
            reason: "Required because supervised visitation or safe exchange is involved.",
        });
    }
    // Resource navigation is also required for anyone outside the service area,
    // which is where the out-of-state referral questions lead.
    let wants_resources = answer_includes(
        "Resource or stabilization help needed",
        &[
            "Housing",
            "Food",
            "Benefits",
            "Childcare",
            "Transportation",
            "Healthcare",
            "Technology",
            "Documents",
            "Other",
        ],
    ) || needs(&["Social services", "Community referrals"]);
    let out_of_state = answer_is("Is the client located in New York State", &["No"]);
    if wants_resources || out_of_state {
        required.push(RequiredQuestionnaire {
            questionnaire: &RESOURCE_QUESTIONNAIRE,
            reason: if out_of_state && !wants_resources {
                "Required because the client is outside New York State."
            } else {
                "Required because stabilization or resource help was requested."
            },
        });
    }
    required
}

/// When a follow-up intake is required, in words, for the intake preview. Keep
/// in step with [`followups_for_answers`].
pub fn followup_trigger(questionnaire: &CaseQuestionnaire) -> &'static str {
    match questionnaire.slug {
        slug if slug == LEGAL_CONFLICT_QUESTIONNAIRE.slug => {
            "Family / matrimonial or immigration legal help is Yes. Done before any legal work starts."
        }
        slug if slug == FAMILY_QUESTIONNAIRE.slug => "Family / matrimonial legal help needed is Yes.",
        slug if slug == IMMIGRATION_QUESTIONNAIRE.slug => "Immigration help needed is Yes.",
        slug if slug == MENTAL_HEALTH_QUESTIONNAIRE.slug => "Mental health / counseling support wanted is Yes.",
        slug if slug == EMPLOYMENT_QUESTIONNAIRE.slug => "Employment / career / training help wanted is Yes.",
        slug if slug == SUPERVISED_VISITATION_QUESTIONNAIRE.slug => "Supervised visitation is Yes.",
        slug if slug == RESOURCE_QUESTIONNAIRE.slug => {
            "Resource / stabilization help has any choice except None, or the client is outside New York State."
        }
        _ => "Every new client.",
    }
}

/// Questionnaires that hold stored answers but are no longer required by the
/// current general intake — e.g. "needs housing" was answered Yes, the housing
/// form was filled in, and the answer was later changed to No.
///
/// Returned so the page can still show that work rather than letting it vanish
/// from every screen while remaining in the database.
pub fn answered_but_not_required(properties: &[CaseProperty]) -> Vec<&'static CaseQuestionnaire> {
    let required = required_followups(properties);
    QUESTIONNAIRES
        .iter()
        .copied()
        .filter(|questionnaire| questionnaire.slug != GENERAL_QUESTIONNAIRE.slug)
        .filter(|questionnaire| is_complete(properties, questionnaire))
        .filter(|questionnaire| {
            !required
                .iter()
                .any(|entry| entry.questionnaire.slug == questionnaire.slug)
        })
        .collect()
}

pub fn validate_answers(
    questionnaire: &CaseQuestionnaire,
    answers: &BTreeMap<String, String>,
    markers: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    ordered_errors(questionnaire, answers, markers)
        .into_iter()
        .collect()
}

pub fn first_answer_error(
    questionnaire: &CaseQuestionnaire,
    answers: &BTreeMap<String, String>,
    markers: &BTreeMap<String, String>,
) -> Result<(), String> {
    match ordered_errors(questionnaire, answers, markers).into_iter().next() {
        Some((_, message)) => Err(message),
        None => Ok(()),
    }
}

fn ordered_errors(
    questionnaire: &CaseQuestionnaire,
    answers: &BTreeMap<String, String>,
    markers: &BTreeMap<String, String>,
) -> Vec<(String, String)> {
    questionnaire
        .visible_fields(answers)
        .into_iter()
        .filter_map(|field| {
            let answer = answer_of(answers, &field.key);
            if answer.is_empty() && markers.contains_key(&field.key) {
                return None;
            }
            answer_error(field.question, answer).map(|message| (field.key, message))
        })
        .collect()
}

fn answer_of<'a>(answers: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    answers.get(key).map(String::as_str).unwrap_or_default().trim()
}

pub fn open_markers(
    questionnaire: &CaseQuestionnaire,
    answers: &BTreeMap<String, String>,
    markers: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    questionnaire
        .visible_fields(answers)
        .into_iter()
        .filter(|field| answer_of(answers, &field.key).is_empty())
        .filter_map(|field| markers.get(&field.key).map(|marker| (field.key, marker.clone())))
        .collect()
}

fn answer_error(question: &QuestionnaireQuestion, answer: &str) -> Option<String> {
    if answer.is_empty() {
        return question
            .required
            .then(|| format!("Please answer \"{}\".", question.label));
    }
    match question.input {
        QuestionnaireInput::Select(options) if !options.contains(&answer) => {
            Some(format!("Choose a valid answer for \"{}\".", question.label))
        }
        QuestionnaireInput::MultiSelect(options) => answer
            .split(american_separator())
            .map(str::trim)
            .find(|part| !part.is_empty() && !options.contains(part))
            .map(|part| format!("\"{part}\" is not a valid choice for \"{}\".", question.label)),
        QuestionnaireInput::Checkbox(_) if answer != "Yes" && answer != "No" => {
            Some(format!("Choose a valid answer for \"{}\".", question.label))
        }
        QuestionnaireInput::Number if answer.parse::<i64>().is_err() => {
            Some(format!("\"{}\" needs a whole number.", question.label))
        }
        QuestionnaireInput::Currency if answer.replace(['$', ','], "").parse::<f64>().is_err() => {
            Some(format!("\"{}\" needs an amount.", question.label))
        }
        QuestionnaireInput::Email if !answer.contains('@') => {
            Some(format!("\"{}\" needs a valid email.", question.label))
        }
        _ => None,
    }
}

/// The properties to store for a completed questionnaire: one per visible
/// question, one per visible repeat-group field, plus the completion marker.
///
/// Only visible questions are stored, so answers to questions the client was
/// never asked do not linger when a branch is changed.
pub fn answer_properties(
    questionnaire: &CaseQuestionnaire,
    answers: &BTreeMap<String, String>,
) -> Vec<CaseProperty> {
    let property = |key: String, value: String| CaseProperty {
        key,
        value,
        section: questionnaire.section.to_string(),
        visibility: Visibility::VolunteerOnly,
    };
    let value_of = |key: &str| {
        answers
            .get(key)
            .map(|answer| answer.trim().to_string())
            .unwrap_or_default()
    };

    let mut properties = questionnaire
        .visible_questions(answers)
        .into_iter()
        .map(|question| property(question.key.to_string(), value_of(question.key)))
        .collect::<Vec<_>>();
    properties.extend(
        questionnaire
            .visible_repeat_fields(answers)
            .into_iter()
            .map(|(key, _)| {
                let value = value_of(&key);
                property(key, value)
            }),
    );
    properties.push(property(COMPLETED_KEY.to_string(), COMPLETED_VALUE.to_string()));
    properties
}

pub fn draft_properties(
    questionnaire: &CaseQuestionnaire,
    answers: &BTreeMap<String, String>,
) -> Vec<CaseProperty> {
    let mut properties = answer_properties(questionnaire, answers);
    properties.retain(|property| property.key != COMPLETED_KEY && !property.value.is_empty());
    properties
}
