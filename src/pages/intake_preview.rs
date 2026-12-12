//! A read-only view of every intake question, so volunteers can learn the
//! intake before an interview without filling it in.

use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos_router::components::A;

use crate::components::guard::require_login;
use crate::components::layout::Layout;
use crate::helpers::case_questionnaires::{
    followup_trigger, CaseQuestionnaire, QuestionnaireBlock, QuestionnaireInput,
    QuestionnaireQuestion, ShowWhen, GENERAL_QUESTIONNAIRE, QUESTIONNAIRES,
};
use crate::state::AppState;

const CARD: &str = "rounded-card border border-slate-800 bg-slate-900 shadow-card p-5";

#[component]
pub fn IntakePreviewPage() -> impl IntoView {
    let state = expect_context::<AppState>();

    require_login(state, move || {
        view! {
            <Layout title="Intake questions".to_string()>
                <div class="mx-auto max-w-4xl space-y-6">
                    {move || {
                        if !state.is_volunteer_or_admin() {
                            return view! {
                                <div class="rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-sm text-rose-200">
                                    "Volunteer access is required to view the intake questions."
                                </div>
                            }
                                .into_any();
                        }
                        preview().into_any()
                    }}
                </div>
            </Layout>
        }
        .into_any()
    })
}

fn preview() -> impl IntoView {
    let contents = QUESTIONNAIRES
        .iter()
        .map(|questionnaire| {
            view! {
                <li>
                    <a
                        href=format!("#{}", questionnaire.slug)
                        class="text-primary-400 hover:text-primary-300"
                    >
                        {questionnaire.title}
                    </a>
                </li>
            }
        })
        .collect_view();

    view! {
        <header class=CARD>
            <p class="text-xs font-semibold uppercase tracking-wide text-primary-400">
                "Preview \u{00b7} nothing here is saved"
            </p>
            <h1 class="mt-1 text-2xl font-semibold text-slate-100">"Intake questions"</h1>
            <p class="mt-2 text-sm text-slate-400">
                "Every question in the client intake, including the ones that only appear after certain answers. "
                "Every client gets the general intake; its last section decides which follow-up intakes are also needed."
            </p>
            <ul class="mt-3 grid gap-1 text-sm sm:grid-cols-2">{contents}</ul>
            <p class="mt-3 text-xs text-slate-500">
                <A href="/cases" attr:class="hover:text-slate-300">"\u{2190} Back to cases"</A>
            </p>
        </header>
        {QUESTIONNAIRES.iter().copied().map(questionnaire_view).collect_view()}
    }
}

fn questionnaire_view(questionnaire: &'static CaseQuestionnaire) -> impl IntoView {
    let labels = labels(questionnaire);
    let required_when = if questionnaire.slug == GENERAL_QUESTIONNAIRE.slug {
        "Every new client.".to_string()
    } else {
        followup_trigger(questionnaire).to_string()
    };
    let blocks = questionnaire
        .blocks
        .iter()
        .map(|block| block_view(block, &labels))
        .collect_view();

    view! {
        <section id=questionnaire.slug class=format!("{CARD} scroll-mt-20 space-y-5")>
            <div>
                <h2 class="text-xl font-semibold text-slate-100">{questionnaire.title}</h2>
                <p class="mt-1 text-sm text-slate-400">{questionnaire.description}</p>
                <p class="mt-2 text-sm text-slate-300">
                    <span class="font-semibold">"When it's needed: "</span>
                    {required_when}
                </p>
            </div>
            {blocks}
        </section>
    }
}

fn block_view(block: &'static QuestionnaireBlock, labels: &BTreeMap<&str, &str>) -> impl IntoView {
    let shown = describe(&block.show_when, labels);
    let questions = block
        .questions
        .iter()
        .map(|question| question_view(question, labels))
        .collect_view();
    let repeats = block
        .repeats
        .iter()
        .map(|repeat| {
            let count_label = labels.get(repeat.count_key).copied().unwrap_or(repeat.count_key);
            let fields = repeat
                .fields
                .iter()
                .map(|field| question_view(field, labels))
                .collect_view();
            view! {
                <div class="rounded-lg border border-slate-800 bg-slate-950/40 p-3">
                    <p class="text-sm font-semibold text-slate-200">
                        {format!("Asked for each {}", repeat.noun.to_lowercase())}
                    </p>
                    <p class="text-xs text-slate-500">
                        {format!("Once per number given in \u{201c}{count_label}\u{201d}, up to {}.", repeat.max)}
                    </p>
                    <ol class="mt-2 space-y-3">{fields}</ol>
                </div>
            }
        })
        .collect_view();

    view! {
        <div class="space-y-3 border-t border-slate-800 pt-4">
            <div>
                <h3 class="text-base font-semibold text-slate-100">{block.title}</h3>
                <p class="text-xs text-slate-500">{block.description}</p>
                {shown.map(|text| view! { <p class="mt-1 text-xs text-amber-300">{format!("This part appears only when {text}.")}</p> })}
            </div>
            <ol class="space-y-3">{questions}</ol>
            {repeats}
        </div>
    }
}

fn question_view(question: &'static QuestionnaireQuestion, labels: &BTreeMap<&str, &str>) -> impl IntoView {
    let shown = describe(&question.show_when, labels);
    view! {
        <li class="text-sm">
            <p class="text-slate-100">
                {question.label}
                <span class=if question.required { "ml-2 text-xs text-rose-300" } else { "ml-2 text-xs text-slate-500" }>
                    {if question.required { "Required" } else { "Optional" }}
                </span>
            </p>
            {question.help.map(|help| view! { <p class="text-xs text-slate-500">{help}</p> })}
            <p class="text-xs text-slate-400">{answer_kind(&question.input)}</p>
            {shown.map(|text| view! { <p class="text-xs text-amber-300">{format!("Shown when {text}")}</p> })}
        </li>
    }
}

/// Question key to label, so conditions read the way the form does.
fn labels(questionnaire: &CaseQuestionnaire) -> BTreeMap<&'static str, &'static str> {
    let mut labels = BTreeMap::new();
    for block in questionnaire.blocks {
        for question in block.questions {
            labels.insert(question.key, question.label);
        }
        for repeat in block.repeats {
            for field in repeat.fields {
                labels.insert(field.key, field.label);
            }
        }
    }
    labels
}

/// A condition in words, or `None` when the question is always shown.
fn describe(when: &ShowWhen, labels: &BTreeMap<&str, &str>) -> Option<String> {
    let name = |key: &str| format!("\u{201c}{}\u{201d}", labels.get(key).copied().unwrap_or(key));
    let choices = |values: &[&str]| match values {
        [one] => one.to_string(),
        [a, b] => format!("{a} or {b}"),
        many => format!("one of: {}", many.join(", ")),
    };
    match when {
        ShowWhen::Always => None,
        ShowWhen::AnswerIs { key, values } => Some(format!("{} is {}", name(*key), choices(*values))),
        ShowWhen::AnswerIncludes { key, values } => {
            Some(format!("{} includes {}", name(*key), choices(*values)))
        }
        ShowWhen::CountAbove { key, than } => Some(format!("{} is more than {than}", name(*key))),
        ShowWhen::Any(conditions) => Some(
            conditions
                .iter()
                .filter_map(|condition| describe(condition, labels))
                .collect::<Vec<_>>()
                .join(", or "),
        ),
        ShowWhen::All(conditions) => Some(
            conditions
                .iter()
                .filter_map(|condition| describe(condition, labels))
                .collect::<Vec<_>>()
                .join(", and "),
        ),
        ShowWhen::AnyAnswered(keys) => Some(format!(
            "any of {} is answered",
            keys.iter().map(|key| name(key)).collect::<Vec<_>>().join(", ")
        )),
        ShowWhen::NoneAnswered(keys) => Some(format!(
            "none of {} is answered",
            keys.iter().map(|key| name(key)).collect::<Vec<_>>().join(", ")
        )),
    }
}

fn answer_kind(input: &QuestionnaireInput) -> String {
    match input {
        QuestionnaireInput::Select(options) => format!("Pick one: {}", options.join(" \u{00b7} ")),
        QuestionnaireInput::SelectOther(options) => {
            format!("Pick one (Other lets you type): {}", options.join(" \u{00b7} "))
        }
        QuestionnaireInput::MultiSelect(options) => format!("Pick any: {}", options.join(" \u{00b7} ")),
        QuestionnaireInput::Checkbox(label) => format!("Checkbox: {label}"),
        QuestionnaireInput::Text => "Short text".into(),
        QuestionnaireInput::TextArea => "Long text".into(),
        QuestionnaireInput::Date => "Date".into(),
        QuestionnaireInput::Number => "Number".into(),
        QuestionnaireInput::Currency => "Dollar amount".into(),
        QuestionnaireInput::Email => "Email".into(),
        QuestionnaireInput::Phone => "Phone".into(),
        QuestionnaireInput::OrganizationLookup => "Organization (searches the directory)".into(),
        QuestionnaireInput::ContactLookup => "Contact (searches the directory)".into(),
    }
}
