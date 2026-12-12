use std::collections::{BTreeMap, BTreeSet};

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_query_map;

use crate::components::case_questionnaires::{
    answer_control, prefill_from_signup, ControlAttrs,
};
use crate::components::case_tabs::CaseTab;
use crate::components::design::{
    icon, Icon, StatusPill, Tone, BTN, BTN_PRIMARY, BTN_SM, CARD, CARD_HEAD, CARD_PAD, ERRMSG,
    HINT, KICKER, LBL, MUTED, SAVED, SERIF_H1, SERIF_H2,
};
use crate::components::questionnaire_draft::DraftSaver;
use crate::helpers::case_questionnaires::{
    american_separator, answers_for, open_markers, supervised_visitation_conflict, urgent_safety_concern,
    validate_answers, COURT_CASE_COUNTY, COURT_CASE_STATE, SUPPORT_NEEDED_KEY, QuestionnaireBlock, QuestionnaireInput,
    QuestionnaireQuestion, ANSWER_MARKERS, GENERAL_QUESTIONNAIRE, GUIDED_REVIEW_MINUTES,
    GUIDED_STEPS,
};
use crate::server_fns::case_intakes::{self, CaseIntake};
use crate::server_fns::case_properties::{self, CaseProperty};
use crate::server_fns::err_text;

pub(crate) const REVIEW_STEP: u8 = 6;
const OPEN_ROWS_SHOWN: usize = 5;
const SV_CONFLICT: &str =
    "Supervised visitation can't be combined with other services. The triage reviewer will decide which fits.";
const CHIP_OPTION_LIMIT: usize = 3;

pub(crate) fn step_title(step: u8) -> &'static str {
    GUIDED_STEPS
        .get(usize::from(step.max(1)) - 1)
        .copied()
        .unwrap_or_default()
}

fn step_minutes(step: u8) -> u32 {
    if step == REVIEW_STEP {
        return u32::from(GUIDED_REVIEW_MINUTES);
    }
    GENERAL_QUESTIONNAIRE
        .blocks
        .iter()
        .filter(|block| block.step == step)
        .map(|block| u32::from(block.minutes))
        .sum()
}

fn minutes_from(step: u8) -> u32 {
    (step..=REVIEW_STEP).map(step_minutes).sum()
}

pub(crate) fn minutes_label(minutes: i64) -> String {
    if minutes < 1 {
        "under a minute".to_string()
    } else if minutes == 1 {
        "1 minute".to_string()
    } else {
        format!("{minutes} minutes")
    }
}

pub(crate) fn intake_href(case_id: &str, step: u8) -> String {
    format!("/cases/{case_id}/intake?step={step}")
}

fn client_name(answers: &BTreeMap<String, String>) -> String {
    let part = |key: &str| answers.get(key).map(|v| v.trim().to_string()).unwrap_or_default();
    format!("{} {}", part("First name"), part("Last name"))
        .trim()
        .to_string()
}

pub(crate) fn sent_heading(
    case_id: &str,
    case_name: String,
    answers: &BTreeMap<String, String>,
) -> AnyView {
    view! {
        <div class="min-w-0">
            <a
                href=CaseTab::Overview.href(case_id)
                class="inline-flex min-h-8 items-center gap-1.5 text-[13.5px] font-semibold text-slate-400 no-underline hover:text-slate-200"
            >
                {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                {case_name}
            </a>
            <h1 class=format!("{SERIF_H1} mt-1")>{intake_heading(&client_name(answers))}</h1>
        </div>
    }
    .into_any()
}

fn intake_heading(client: &str) -> String {
    if client.is_empty() {
        "General intake".to_string()
    } else {
        format!("General intake: {client}")
    }
}

fn field_id(key: &str) -> String {
    let slug = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>();
    format!("q-{slug}")
}

fn clock_time() -> String {
    time_of(None)
}

fn time_of(iso: Option<&str>) -> String {
    #[cfg(feature = "hydrate")]
    {
        let now = match iso {
            Some(iso) => js_sys::Date::new(&leptos::wasm_bindgen::JsValue::from_str(iso)),
            None => js_sys::Date::new_0(),
        };
        if now.get_time().is_nan() {
            return String::new();
        }
        const MONTHS: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        if now.to_date_string() != js_sys::Date::new_0().to_date_string() {
            return format!("{} {}", MONTHS[now.get_month() as usize % 12], now.get_date());
        }
        let hours = now.get_hours();
        let suffix = if hours < 12 { "AM" } else { "PM" };
        let hour = match hours % 12 {
            0 => 12,
            other => other,
        };
        format!("{hour}:{:02} {suffix}", now.get_minutes())
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = iso;
        String::new()
    }
}

fn step_circle(label: AnyView, style: &'static str) -> AnyView {
    view! {
        <span class=format!(
            "inline-flex h-7 w-7 flex-none items-center justify-center rounded-full text-[13px] font-bold {style}"
        )>{label}</span>
    }
    .into_any()
}

const CIRCLE_TODO: &str = "border-2 border-sand-500/50 text-slate-500";
const CIRCLE_CURRENT: &str = "bg-primary-600 text-white";
const CIRCLE_DONE: &str = "bg-ok-700 text-white";

#[component]
pub fn GuidedIntakeStart(
    case_id: String,
    case_name: String,
    case_status: &'static str,
    on_started: Callback<CaseIntake>,
) -> impl IntoView {
    let case_sv = StoredValue::new(case_id);
    let client = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let error = RwSignal::new(String::new());

    spawn_local(async move {
        if let Ok(signup) = case_properties::general_intake_prefill(case_sv.get_value()).await {
            let _ = client.try_set(client_name(&signup));
        }
    });

    let start = move |_| {
        if pending.get_untracked() {
            return;
        }
        pending.set(true);
        error.set(String::new());
        spawn_local(async move {
            match case_intakes::start_phone_intake(case_sv.get_value()).await {
                Ok(intake) => on_started.run(intake),
                Err(e) => {
                    let _ = pending.try_set(false);
                    let _ = error.try_set(err_text(e));
                }
            }
        });
    };

    let check = || icon(Icon::Check, "mt-0.5 h-4 w-4 flex-none text-ok-700");
    let total_minutes = minutes_from(1);
    let case_label = case_name.clone();

    view! {
        <div class="flex flex-col gap-[18px]">
            <div class="flex flex-wrap items-end justify-between gap-x-5 gap-y-3">
                <div class="min-w-0">
                    <a
                        href=CaseTab::Overview.href(&case_sv.get_value())
                        class="inline-flex min-h-8 items-center gap-1.5 text-[13.5px] font-semibold text-slate-400 no-underline hover:text-slate-200"
                    >
                        {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                        {case_name.clone()}
                    </a>
                    <h1 class=format!("{SERIF_H1} mt-1")>{move || intake_heading(&client.get())}</h1>
                    <p class=format!("{MUTED} mt-0.5")>{format!("{case_status} \u{00B7} Not started")}</p>
                </div>
                <StatusPill label="Not started" tone=Tone::Sand />
            </div>

            <section class=format!("{CARD} px-6 pt-5 pb-[22px]") aria-labelledby="intake-mode-h">
                <div class="-mx-6 flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 px-6 pb-3.5">
                    <h2 id="intake-mode-h" class="font-serif text-[20px] font-semibold text-slate-200">
                        "Who's filling it in?"
                    </h2>
                    <span class=format!("{MUTED} text-[13.5px]")>"Both ways make the same intake record"</span>
                </div>
                <div class="mt-4 grid gap-3.5 md:grid-cols-2">
                    <label class="flex cursor-pointer items-start gap-3 rounded-2xl border-2 border-primary-600 bg-peach-100 px-[18px] py-4">
                        <input
                            type="radio"
                            name="intake-mode"
                            checked
                            class="mt-1 h-5 w-5 flex-none accent-primary-600"
                        />
                        <span class="flex-1">
                            <span class="block text-base font-bold">"I'm on a phone call with the client"</span>
                            <span class=format!("{MUTED} block text-[13.5px]")>
                                "You read the questions and type the answers for them."
                            </span>
                            <ul class="mt-2 flex flex-col gap-1 text-[13.5px]">
                                <li class="flex gap-2">{check()}<span>"Each question has a short script to read aloud"</span></li>
                                <li class="flex gap-2">{check()}<span>"Mark answers Unknown, Declined or Not yet assessed"</span></li>
                                <li class="flex gap-2">{check()}<span>"Optional prompts to ask deeper"</span></li>
                            </ul>
                        </span>
                    </label>
                    <label class="flex cursor-not-allowed items-start gap-3 rounded-2xl border border-slate-700 bg-sand-200 px-[18px] py-4 opacity-80">
                        <input
                            type="radio"
                            name="intake-mode"
                            disabled
                            aria-describedby="online-soon"
                            class="mt-1 h-5 w-5 flex-none"
                        />
                        <span class="flex-1">
                            <span class="flex flex-wrap items-center gap-2">
                                <span class="text-base font-bold">"The client fills it in online"</span>
                                <span id="online-soon"><StatusPill label="Coming soon" tone=Tone::Sand small=true /></span>
                            </span>
                            <span class=format!("{MUTED} block text-[13.5px]")>
                                "We text or email them a private link. They can do it on their phone."
                            </span>
                            <ul class="mt-2 flex flex-col gap-1 text-[13.5px]">
                                <li class="flex gap-2">{check()}<span>"Plain-language questions, no staff notes"</span></li>
                                <li class="flex gap-2">{check()}<span>"They can stop and come back with the same link"</span></li>
                                <li class="flex gap-2">{check()}<span>"You get a message when they send it"</span></li>
                            </ul>
                        </span>
                    </label>
                </div>

                <div class="mt-5 grid items-start gap-5 md:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                    <div>
                        <p class=LBL>{format!("{} short sections, about {total_minutes} minutes", GUIDED_STEPS.len())}</p>
                        <ol class="mt-1">
                            {(1..=REVIEW_STEP)
                                .map(|step| view! {
                                    <li class="flex items-center gap-3 border-t border-sand-300 py-3 first:border-t-0">
                                        {step_circle(step.to_string().into_any(), CIRCLE_TODO)}
                                        <span class="flex-1 font-semibold">{step_title(step)}</span>
                                        <span class=format!("{MUTED} text-[13.5px]")>
                                            {format!("about {} min", step_minutes(step))}
                                        </span>
                                    </li>
                                })
                                .collect_view()}
                        </ol>
                    </div>
                    <div class="rounded-2xl border border-slate-800 bg-sand-50 px-[18px] py-4">
                        <p class="font-bold">"What happens at the end"</p>
                        <p class="mt-1 text-[13.5px]">
                            "The last step makes an intake summary and sends it to an operations admin for review. They decide where the case goes. Intake staff don't assign cases."
                        </p>
                    </div>
                </div>

                <Show when=move || !error.get().is_empty()>
                    <p class=format!("{ERRMSG} mt-4") role="alert">{move || error.get()}</p>
                </Show>
                <div class="mt-[18px] flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        class=BTN_PRIMARY
                        prop:disabled=move || pending.get()
                        on:click=start
                    >
                        {move || if pending.get() { "Starting\u{2026}" } else { "Start phone intake" }}
                        {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
                    </button>
                    <button type="button" class=BTN disabled aria-describedby="online-soon">
                        {move || {
                            let first = client.get().split_whitespace().next().map(str::to_string);
                            match first {
                                Some(first) => format!("Send {first} a link instead"),
                                None => "Send a link instead".to_string(),
                            }
                        }}
                    </button>
                </div>
            </section>
            <p class=format!("{MUTED} text-[13.5px]")>
                {move || {
                    let name = client.get();
                    if name.is_empty() {
                        format!("Case: {case_label}")
                    } else {
                        format!("Client: {name} \u{00B7} Case: {case_label} \u{00B7} Filled in automatically")
                    }
                }}
            </p>
        </div>
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Guided {
    pub case_id: StoredValue<String>,
    pub answers: RwSignal<BTreeMap<String, String>>,
    pub markers: RwSignal<BTreeMap<String, String>>,
    pub errors: Memo<BTreeMap<String, String>>,
    pub show_errors: Signal<bool>,
    pub marker_error: RwSignal<String>,
    pub pending_markers: RwSignal<BTreeSet<String>>,
    pub failed_clears: RwSignal<BTreeMap<String, String>>,
    pub draft: DraftSaver,
}

impl Guided {
    fn toggle_marker(self, key: String, marker: &'static str) {
        let previous = self.markers.with_untracked(|marked| marked.get(&key).cloned());
        let next = (previous.as_deref() != Some(marker)).then(|| marker.to_string());
        self.set_marker(key, next);
    }

    fn set_marker(self, key: String, next: Option<String>) {
        if self.pending_markers.with_untracked(|pending| pending.contains(&key)) {
            return;
        }
        let previous = self.markers.with_untracked(|marked| marked.get(&key).cloned());
        let markers = self.markers;
        let marked_key = key.clone();
        let apply = move |value: &Option<String>| {
            markers.update(|marked| match value {
                Some(value) => {
                    marked.insert(marked_key.clone(), value.clone());
                }
                None => {
                    marked.remove(&marked_key);
                }
            });
        };
        let clearing = next.is_none();
        apply(&next);
        self.pending_markers.update(|pending| {
            pending.insert(key.clone());
        });
        if !clearing {
            self.marker_error.set(String::new());
        }
        let flush = (next.is_some() && self.draft.dirty.get_untracked())
            .then(|| self.answers.get_untracked());
        spawn_local(async move {
            let flushed = match flush {
                Some(answers) => {
                    case_properties::save_questionnaire_draft(
                        self.case_id.get_value(),
                        GENERAL_QUESTIONNAIRE.slug.to_string(),
                        answers,
                    )
                    .await
                }
                None => Ok(()),
            };
            let result = match flushed {
                Ok(()) => {
                    case_intakes::set_intake_marker(self.case_id.get_value(), key.clone(), next)
                        .await
                }
                Err(error) => Err(error),
            };
            let _ = self.pending_markers.try_update(|pending| pending.remove(&key));
            let Err(e) = result else {
                if clearing {
                    let _ = self.failed_clears.try_update(|failed| failed.remove(&key));
                    let _ = self.marker_error.try_set(String::new());
                }
                return;
            };
            if clearing {
                let answer = self
                    .answers
                    .try_with_untracked(|answers| answers.get(&key).cloned().unwrap_or_default())
                    .unwrap_or_default();
                let _ = self.failed_clears.try_update(|failed| {
                    failed.insert(key.clone(), answer);
                });
            }
            apply(&previous);
            let message = err_text(e);
            if self.marker_error.try_get_untracked().as_ref() != Some(&message) {
                let _ = self.marker_error.try_set(message);
            }
        });
    }
}

fn guided_question(
    guided: Guided,
    storage_key: String,
    label: String,
    question: QuestionnaireQuestion,
    companions: &'static [QuestionnaireQuestion],
) -> AnyView {
    let id = field_id(&storage_key);
    let legend_id = format!("{id}-label");
    let error_id = format!("{id}-error");
    let mark_id = format!("{id}-mark");
    let key = StoredValue::new(storage_key.clone());
    let error = Memo::new(move |_| {
        if !guided.show_errors.get() {
            return None;
        }
        guided.errors.with(|errors| errors.get(&key.get_value()).cloned())
    });
    let invalid = Signal::derive(move || error.with(Option::is_some));
    let chips = matches!(question.input, QuestionnaireInput::Select(options) if options.len() <= CHIP_OPTION_LIMIT);
    let control = answer_control(
        storage_key,
        question,
        guided.answers,
        ControlAttrs {
            labelled_by: Some(legend_id.clone()),
            error_id: Some(error_id.clone()),
            invalid,
            chips,
            placeholder: "Choose one",
        },
    );
    let paired = companions.len() > 1;
    let companion_views = companions
        .iter()
        .map(|companion| {
            let companion = *companion;
            let companion_label = format!("{}-label", field_id(companion.key));
            let control = answer_control(
                companion.key.to_string(),
                companion,
                guided.answers,
                ControlAttrs {
                    labelled_by: Some(companion_label.clone()),
                    error_id: None,
                    invalid: Signal::stored(false),
                    chips: false,
                    placeholder: if paired { "Choose a state" } else { "Choose one" },
                },
            );
            let class = move || {
                if guided.answers.with(|answers| companion.show_when.holds(answers)) {
                    "min-w-0"
                } else {
                    "hidden"
                }
            };
            view! {
                <div class=class>
                    <p id=companion_label class=if paired { LBL } else { HINT }>{companion.label}</p>
                    <div class="mt-1">{control}</div>
                </div>
            }
        })
        .collect_view();
    let companion = (!companions.is_empty()).then(|| {
        view! {
            <div class=if paired { "mt-2.5 grid gap-3 sm:grid-cols-2" } else { "mt-2.5" }>
                {companion_views}
            </div>
        }
    });
    let marked = move || guided.markers.with(|marked| marked.get(&key.get_value()).cloned());
    let answered = move || {
        guided
            .answers
            .with(|answers| answers.get(&key.get_value()).is_some_and(|value| !value.trim().is_empty()))
    };
    let marker_pending =
        move || guided.pending_markers.with(|pending| pending.contains(&key.get_value()));

    view! {
        <fieldset class=move || {
            if invalid.get() {
                "min-w-0 rounded-2xl border-2 border-danger-600 bg-white px-[18px] py-4"
            } else {
                "min-w-0 rounded-2xl border border-slate-800 bg-white px-[18px] py-4"
            }
        }>
            <legend id=legend_id.clone() class="float-left w-full text-[15px] font-bold text-ink-600">
                {label}
            </legend>
            <div class="clear-left">
                {question.script.map(|script| view! {
                    <p class="mt-1 rounded-lg bg-info-25 px-2.5 py-1.5 text-[13.5px] text-info-700">
                        <strong>"Say: "</strong>
                        {format!("\"{script}\"")}
                    </p>
                })}
                {question.help.map(|text| view! { <p class=format!("{HINT} mt-1")>{text}</p> })}
                <div class="mt-2.5">{control}{companion}</div>
                {(question.key == SUPPORT_NEEDED_KEY).then(|| view! {
                    <Show when=move || guided.answers.with(supervised_visitation_conflict)>
                        <p class="mt-2.5 flex items-start gap-2 rounded-xl border border-caution-300 bg-caution-50 px-3.5 py-2.5 text-[14px] font-semibold text-caution-700" role="note">
                            {icon(Icon::Warning, "mt-0.5 h-4 w-4 flex-none")}
                            {SV_CONFLICT}
                        </p>
                    </Show>
                })}
                <Show when=move || invalid.get()>
                    <p id=error_id.clone() class=format!("{ERRMSG} mt-1.5")>
                        {icon(Icon::Warning, "mt-0.5 h-4 w-4 flex-none")}
                        {move || error.get().unwrap_or_default()}
                    </p>
                </Show>
                {(!question.deeper.is_empty()).then(|| view! {
                    <details open class="mt-3 rounded-xl border border-dashed border-slate-700 bg-sand-50 px-3.5 py-3">
                        <summary class="flex cursor-pointer items-center gap-1.5 text-[13.5px] font-bold text-primary-700">
                            {icon(Icon::Info, "h-4 w-4 flex-none")}
                            "Ask deeper (optional)"
                        </summary>
                        <ul class="mt-1.5 flex list-disc flex-col gap-1 pl-5 text-[13.5px]">
                            {question.deeper.iter().map(|prompt| view! { <li>{*prompt}</li> }).collect_view()}
                        </ul>
                    </details>
                })}
                <span id=mark_id.clone() class="sr-only">"Mark this answer:"</span>
                <div
                    class="mt-2.5 flex flex-wrap gap-1.5"
                    role="group"
                    aria-labelledby=format!("{mark_id} {legend_id}")
                >
                    {ANSWER_MARKERS
                        .iter()
                        .map(|marker| {
                            let marker = *marker;
                            let pressed = move || marked().as_deref() == Some(marker);
                            view! {
                                <button
                                    type="button"
                                    aria-pressed=move || if pressed() { "true" } else { "false" }
                                    prop:disabled=answered
                                    aria-disabled=move || marker_pending().then_some("true")
                                    class=move || {
                                        if pressed() {
                                            "inline-flex min-h-[30px] items-center rounded-full border border-peach-300 bg-peach-100 px-3 text-[13px] font-semibold text-peach-900 aria-disabled:opacity-55"
                                        } else {
                                            "inline-flex min-h-[30px] items-center rounded-full border border-slate-700 bg-white px-3 text-[13px] font-semibold text-slate-400 hover:bg-sand-100 disabled:opacity-55 aria-disabled:opacity-55"
                                        }
                                    }
                                    on:click=move |_| {
                                        if !marker_pending() {
                                            guided.toggle_marker(key.get_value(), marker);
                                        }
                                    }
                                >
                                    {marker}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
        </fieldset>
    }
    .into_any()
}

fn shown_question(
    guided: Guided,
    question: QuestionnaireQuestion,
    companions: &'static [QuestionnaireQuestion],
) -> AnyView {
    let rendered = guided_question(
        guided,
        question.key.to_string(),
        question.label.to_string(),
        question,
        companions,
    );
    let class = move || {
        if guided.answers.with(|answers| question.show_when.holds(answers)) {
            ""
        } else {
            "hidden"
        }
    };
    view! { <div class=class>{rendered}</div> }.into_any()
}

fn companions_after(
    questions: &'static [QuestionnaireQuestion],
    index: usize,
) -> &'static [QuestionnaireQuestion] {
    let rest = &questions[index + 1..];
    let count = rest.iter().take_while(|question| question.inline).count();
    &rest[..count]
}

fn scroll_current_step_into_view() {
    use leptos::wasm_bindgen::JsCast;
    let Some(list) = document().get_element_by_id("intake-stepper") else {
        return;
    };
    let Some(item) = list
        .query_selector("[aria-current=step]")
        .ok()
        .flatten()
        .and_then(|link| link.parent_element())
        .and_then(|item| item.dyn_into::<leptos::web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let (start, end) = (item.offset_left(), item.offset_left() + item.offset_width());
    let (left, width) = (list.scroll_left(), list.client_width());
    if start < left {
        list.set_scroll_left(start);
    } else if end > left + width {
        list.set_scroll_left(end - width);
    }
}

fn block_view(guided: Guided, block: QuestionnaireBlock) -> AnyView {
    let questions = block.questions;
    let mut rendered = Vec::new();
    let mut index = 0;
    while index < questions.len() {
        let Some(reason) = questions[index].added_because else {
            if !questions[index].inline {
                rendered.push(shown_question(guided, questions[index], companions_after(questions, index)));
            }
            index += 1;
            continue;
        };
        let end = questions[index..]
            .iter()
            .position(|question| question.added_because != Some(reason))
            .map_or(questions.len(), |offset| index + offset);
        let group: &'static [QuestionnaireQuestion] = &questions[index..end];
        let class = move || {
            if guided
                .answers
                .with(|answers| group.iter().any(|question| question.show_when.holds(answers)))
            {
                "flex flex-col gap-3 border-l-4 border-peach-300 pl-4"
            } else {
                "hidden"
            }
        };
        rendered.push(
            view! {
                <div class=class>
                    <p class="flex items-center gap-1.5 text-[13.5px] font-bold text-primary-700">
                        {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
                        {reason}
                    </p>
                    {group
                        .iter()
                        .enumerate()
                        .filter(|(_, question)| !question.inline)
                        .map(|(at, question)| shown_question(guided, *question, companions_after(group, at)))
                        .collect_view()}
                </div>
            }
            .into_any(),
        );
        index = end;
    }

    let repeats = block
        .repeats
        .iter()
        .map(|repeat| {
            let repeat = *repeat;
            view! {
                <For
                    each=move || 0..guided.answers.with(|answers| repeat.entries(answers))
                    key=|index| *index
                    let:index
                >
                    <div class="flex flex-col gap-3">
                        <p class=KICKER>{format!("{} {}", repeat.noun, index + 1)}</p>
                        {repeat
                            .fields
                            .iter()
                            .map(|field| {
                                let field = *field;
                                let rendered = guided_question(
                                    guided,
                                    repeat.field_key(index, &field),
                                    repeat.field_label(index, &field),
                                    field,
                                    &[],
                                );
                                let class = move || {
                                    if guided.answers.with(|answers| field.show_when.holds(answers)) {
                                        ""
                                    } else {
                                        "hidden"
                                    }
                                };
                                view! { <div class=class>{rendered}</div> }
                            })
                            .collect_view()}
                    </div>
                </For>
            }
            .into_any()
        })
        .collect::<Vec<_>>();

    let class = move || {
        if guided.answers.with(|answers| block.show_when.holds(answers)) {
            "flex flex-col gap-3.5"
        } else {
            "hidden"
        }
    };
    view! { <div class=class>{rendered}{repeats}</div> }.into_any()
}

fn step_view(guided: Guided, step: u8) -> AnyView {
    GENERAL_QUESTIONNAIRE
        .blocks
        .iter()
        .filter(|block| block.step == step)
        .map(|block| block_view(guided, *block))
        .collect_view()
        .into_any()
}

#[derive(Clone, Copy)]
struct ReviewContext {
    guided: Guided,
    intake: StoredValue<CaseIntake>,
    draft: DraftSaver,
    submitting: RwSignal<bool>,
    on_sent: Callback<()>,
}

fn answer_or_marker(
    answers: &BTreeMap<String, String>,
    markers: &BTreeMap<String, String>,
    key: &str,
) -> String {
    let answer = answers.get(key).map(|value| value.trim()).unwrap_or_default();
    if !answer.is_empty() {
        return answer.to_string();
    }
    markers.get(key).cloned().unwrap_or_default()
}

fn or_not_answered(value: String) -> String {
    if value.is_empty() {
        "Not answered".to_string()
    } else {
        value
    }
}

fn lives_in(answers: &BTreeMap<String, String>, markers: &BTreeMap<String, String>) -> String {
    match answers
        .get("Is the client located in New York State")
        .map(|value| value.trim())
    {
        Some("Yes") => "New York State".to_string(),
        Some("No") => {
            let county = answer_or_marker(answers, markers, "Out-of-state county");
            if county.is_empty() {
                "Outside New York State".to_string()
            } else {
                format!("{county} (outside New York State)")
            }
        }
        _ => or_not_answered(answer_or_marker(
            answers,
            markers,
            "Is the client located in New York State",
        )),
    }
}

fn court_case_filed_in(
    answers: &BTreeMap<String, String>,
    markers: &BTreeMap<String, String>,
) -> Option<String> {
    let answer = |key: &str| answers.get(key).map(|value| value.trim()).unwrap_or_default();
    if answer("Involves a legal matter") != "Yes" {
        return None;
    }
    Some(match answer("Court case filed") {
        "Yes" => match answer("Court case filed where the client lives") {
            "Yes" => lives_in(answers, markers),
            _ => {
                let place = [answer(COURT_CASE_COUNTY), answer(COURT_CASE_STATE)]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                if place.is_empty() {
                    or_not_answered(answer_or_marker(
                        answers,
                        markers,
                        "Court case filed where the client lives",
                    ))
                } else {
                    place
                }
            }
        },
        "No" => "No court case filed".to_string(),
        "Not sure" => "Not sure if a court case was filed".to_string(),
        _ => or_not_answered(answer_or_marker(answers, markers, "Court case filed")),
    })
}

fn support_needs(answers: &BTreeMap<String, String>) -> Vec<String> {
    let chosen = answers
        .get(SUPPORT_NEEDED_KEY)
        .map(|value| {
            value
                .split(american_separator())
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if !chosen.is_empty() {
        return chosen;
    }
    let yes = |key: &str| answers.get(key).is_some_and(|value| value.trim() == "Yes");
    let mut needs = Vec::new();
    for (key, label) in [
        ("Family or matrimonial legal help needed", "Family or matrimonial legal"),
        ("Immigration help needed", "Immigration"),
        ("Mental health support wanted", "Mental health support"),
        ("Employment help wanted", "Employment"),
        ("Supervised visitation needed", "Supervised visitation"),
    ] {
        if yes(key) {
            needs.push(label.to_string());
        }
    }
    if let Some(resources) = answers.get("Resource or stabilization help needed") {
        needs.extend(
            resources
                .split(american_separator())
                .map(str::trim)
                .filter(|part| !part.is_empty() && *part != "None")
                .map(str::to_string),
        );
    }
    needs
}

fn summary_item(term: &'static str, wide: bool, details: AnyView) -> AnyView {
    view! {
        <div class=if wide { "col-span-2 min-w-0" } else { "min-w-0" }>
            <dt class=HINT>{term}</dt>
            {details}
        </div>
    }
    .into_any()
}

fn review_view(ctx: ReviewContext) -> AnyView {
    let ReviewContext {
        guided,
        intake,
        draft,
        submitting,
        on_sent,
    } = ctx;
    let answers = guided.answers;
    let markers = guided.markers;
    let send_error = RwSignal::new(String::new());
    let case_id = guided.case_id.get_value();
    let case_href = CaseTab::Overview.href(&case_id);
    let (started_by, started_on) = intake.with_value(|intake| {
        (intake.started_by_name.clone(), intake.started_on.clone())
    });

    let summary = move || {
        answers.with(|answers| {
            markers.with(|markers| {
                let name = client_name(answers);
                let phone = match answers.get("Phone").map(|value| value.trim()) {
                    Some(value) if !value.is_empty() => value.to_string(),
                    _ => markers
                        .get("Phone")
                        .map(|marker| format!("Phone: {}", marker.to_lowercase()))
                        .unwrap_or_default(),
                };
                let contact = answers
                    .get("Safe contact methods")
                    .map(|value| {
                        value
                            .split(american_separator())
                            .map(|part| part.trim().to_lowercase())
                            .filter(|part| !part.is_empty())
                            .collect::<Vec<_>>()
                            .join(" or ")
                    })
                    .unwrap_or_default();
                let client_detail = [
                    phone,
                    if contact.is_empty() {
                        String::new()
                    } else {
                        format!("prefers {contact}")
                    },
                ]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" \u{00B7} ");
                let topic = or_not_answered(answer_or_marker(answers, markers, "Inquiry topic"));
                let legal = or_not_answered(answer_or_marker(answers, markers, "Involves a legal matter"));
                let own_words = answer_or_marker(answers, markers, "Inquiry in the client's own words");
                let needs = support_needs(answers);
                let court = court_case_filed_in(answers, markers);
                view! {
                    {summary_item("Client", false, view! {
                        <dd class="font-bold">{or_not_answered(name)}</dd>
                        <dd class=format!("{MUTED} text-[13.5px]")>{client_detail}</dd>
                    }.into_any())}
                    {summary_item("Intake", false, view! {
                        <dd class="font-bold">{format!("{started_by}, by phone")}</dd>
                        <dd class=format!("{MUTED} text-[13.5px]")>{format!("started {started_on}")}</dd>
                    }.into_any())}
                    {summary_item("Inquiry", true, view! {
                        <dd class="font-bold">{format!("{topic} \u{00B7} Legal matter: {legal}")}</dd>
                        {(!own_words.is_empty()).then(|| view! {
                            <dd class="text-[13.5px]">{format!("\"{own_words}\"")}</dd>
                        })}
                    }.into_any())}
                    {summary_item("Lives in", false, view! {
                        <dd class="font-bold">{lives_in(answers, markers)}</dd>
                    }.into_any())}
                    {court.map(|court| summary_item("Court case filed in", false, view! {
                        <dd class="font-bold">{court}</dd>
                    }.into_any()))}
                    {summary_item("Support needs", true, if needs.is_empty() {
                        view! { <dd class=MUTED>"None recorded"</dd> }.into_any()
                    } else {
                        view! {
                            <dd class="mt-1 flex flex-wrap gap-1.5">
                                {needs
                                    .into_iter()
                                    .map(|need| view! {
                                        <span class="inline-flex items-center whitespace-nowrap rounded-full bg-info-50 px-[11px] py-[3px] text-[13px] font-semibold leading-5 text-info-700">
                                            {need}
                                        </span>
                                    })
                                    .collect_view()}
                            </dd>
                        }
                        .into_any()
                    })}
                }
                .into_any()
            })
        })
    };

    let open_items = Memo::new(move |_| {
        answers.with(|answers| {
            markers.with(|markers| {
                let open = open_markers(&GENERAL_QUESTIONNAIRE, answers, markers);
                GENERAL_QUESTIONNAIRE
                    .visible_fields(answers)
                    .into_iter()
                    .filter_map(|field| {
                        open.get(&field.key)
                            .map(|marker| (field.label, field.step, marker.clone()))
                    })
                    .collect::<Vec<_>>()
            })
        })
    });
    let fix_items = Memo::new(move |_| {
        let fields = answers.with(|answers| GENERAL_QUESTIONNAIRE.visible_fields(answers));
        guided.errors.with(|errors| {
            fields
                .into_iter()
                .filter_map(|field| {
                    errors
                        .get(&field.key)
                        .map(|message| (field.label, field.step, message.clone()))
                })
                .collect::<Vec<_>>()
        })
    });

    let open_case_id = case_id.clone();
    let show_all_open = RwSignal::new(false);
    let open_list = move || {
        let items = open_items.get();
        let items = if show_all_open.get() {
            items
        } else {
            items.into_iter().take(OPEN_ROWS_SHOWN).collect()
        };
        if items.is_empty() {
            return view! { <p class=format!("{MUTED} mt-3 text-[14.5px]")>"Nothing is marked Unknown, Declined or Not yet assessed."</p> }.into_any();
        }
        view! {
            <ul class="mt-1">
                {items
                    .into_iter()
                    .map(|(label, step, marker)| {
                        let tone = if marker == "Not yet assessed" { Tone::Yellow } else { Tone::Sand };
                        view! {
                            <li class="flex flex-wrap items-center gap-3 border-t border-sand-300 py-3 first:border-t-0">
                                <span class="min-w-0 flex-[1_1_260px]">
                                    <span class="block font-semibold">{label}</span>
                                    <span class=HINT>{step_title(step)}</span>
                                </span>
                                <StatusPill label=marker tone=tone />
                                <a class=BTN_SM href=intake_href(&open_case_id, step)>"Answer now"</a>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };
    let open_total = move || open_items.with(Vec::len);

    let fix_case_id = case_id.clone();
    let fix_list = move || {
        let items = fix_items.get();
        if items.is_empty() {
            return ().into_any();
        }
        let count = items.len();
        view! {
            <section class=format!("{CARD} {CARD_PAD} border-2 border-danger-600") aria-labelledby="fix-h">
                <div class=CARD_HEAD>
                    <h2 id="fix-h" class=SERIF_H2>"To fix"</h2>
                    <span class="text-[13.5px] font-semibold text-danger-700">
                        {if count == 1 {
                            "1 answer is needed before you can send".to_string()
                        } else {
                            format!("{count} answers are needed before you can send")
                        }}
                    </span>
                </div>
                <ul class="mt-1">
                    {items
                        .into_iter()
                        .map(|(label, step, message)| view! {
                            <li class="flex flex-wrap items-center gap-3 border-t border-sand-300 py-3 first:border-t-0">
                                <span class="min-w-0 flex-[1_1_260px]">
                                    <span class="block font-semibold">{label}</span>
                                    <span class=HINT>{format!("{} \u{00B7} {message}", step_title(step))}</span>
                                </span>
                                <a class=BTN_SM href=intake_href(&fix_case_id, step)>"Fix now"</a>
                            </li>
                        })
                        .collect_view()}
                </ul>
            </section>
        }
        .into_any()
    };

    let send = move |_| {
        if submitting.get_untracked()
            || !fix_items.with_untracked(Vec::is_empty)
            || !guided.pending_markers.with_untracked(BTreeSet::is_empty)
        {
            return;
        }
        draft.generation.update(|value| *value += 1);
        submitting.set(true);
        send_error.set(String::new());
        let submitted = answers.get_untracked();
        spawn_local(async move {
            match case_intakes::send_intake_to_triage(guided.case_id.get_value(), submitted).await {
                Ok(()) => {
                    let _ = draft.dirty.try_set(false);
                    on_sent.run(());
                }
                Err(e) => {
                    let _ = submitting.try_set(false);
                    let _ = send_error.try_set(err_text(e));
                }
            }
        });
    };

    view! {
        <h2 id="intake-step-h" tabindex="-1" class="sr-only">"Review and send"</h2>
        <section class="rounded-card border-2 border-peach-200 bg-white px-6 pt-5 pb-[22px] shadow-card" aria-labelledby="summary-h">
            <div class="-mx-6 flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 px-6 pb-3.5">
                <h2 id="summary-h" class="font-serif text-[20px] font-semibold text-slate-200">"Intake summary"</h2>
                <span class=format!("{MUTED} text-[13.5px]")>"This is what the triage reviewer sees"</span>
            </div>
            <Show when=move || answers.with(urgent_safety_concern)>
                <p class="mt-4 flex items-start gap-2 rounded-xl border-2 border-danger-600 bg-danger-50 px-3.5 py-2.5 text-[14.5px] font-bold text-danger-700" role="note">
                    {icon(Icon::Warning, "mt-0.5 h-5 w-5 flex-none")}
                    "Safety concern: someone may be unsafe right now. Flag this to the triage reviewer immediately."
                </p>
            </Show>
            <Show when=move || answers.with(supervised_visitation_conflict)>
                <p class="mt-4 flex items-start gap-2 rounded-xl border border-caution-300 bg-caution-50 px-3.5 py-2.5 text-[14px] font-semibold text-caution-700" role="note">
                    {icon(Icon::Warning, "mt-0.5 h-4 w-4 flex-none")}
                    {SV_CONFLICT}
                </p>
            </Show>
            <dl class="mt-4 grid grid-cols-2 gap-x-6 gap-y-3.5 text-[15px]">{summary}</dl>
        </section>
        {fix_list}
        <section class=format!("{CARD} {CARD_PAD}") aria-labelledby="open-h">
            <div class=CARD_HEAD>
                <h2 id="open-h" class=SERIF_H2>"Still open"</h2>
                <span class=format!("{MUTED} text-[13.5px]")>"None of these stop you from sending"</span>
            </div>
            {open_list}
            <button
                type="button"
                class=move || {
                    if open_total() > OPEN_ROWS_SHOWN {
                        format!("{BTN_SM} mt-2")
                    } else {
                        "hidden".to_string()
                    }
                }
                aria-expanded=move || if show_all_open.get() { "true" } else { "false" }
                on:click=move |_| show_all_open.update(|value| *value = !*value)
            >
                {move || {
                    if show_all_open.get() {
                        "Show fewer".to_string()
                    } else {
                        format!("Show all {}", open_total())
                    }
                }}
            </button>
        </section>
        <section class="flex items-start gap-3.5 rounded-card border border-info-200 bg-info-25 px-5 py-[18px]">
            {icon(Icon::ArrowRight, "mt-1 h-5 w-5 flex-none text-info-700")}
            <div class="flex-1">
                <p class="font-bold">"Next: an operations admin reviews it"</p>
                <p class="mt-0.5 text-[13.5px]">
                    "They decide which service the case goes to, or refer it out. You don't assign the case. You'll see the decision on the case once it's made."
                </p>
            </div>
        </section>
        <Show when=move || !send_error.get().is_empty()>
            <p class=ERRMSG role="alert">{move || send_error.get()}</p>
        </Show>
        <div class="flex flex-col items-start gap-2 sm:flex-row sm:flex-wrap sm:items-center">
            <button
                type="button"
                class=BTN_PRIMARY
                prop:disabled=move || {
                    submitting.get()
                        || !fix_items.with(Vec::is_empty)
                        || !guided.pending_markers.with(BTreeSet::is_empty)
                }
                on:click=send
            >
                {move || if submitting.get() { "Sending\u{2026}" } else { "Send summary to triage" }}
                {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
            </button>
            <a class=BTN href=intake_href(&case_id, REVIEW_STEP - 1)>"Go back and edit"</a>
            <a class=BTN href=case_href>"Save and finish later"</a>
        </div>
    }
    .into_any()
}

#[component]
pub fn GuidedIntake(
    case_id: String,
    case_name: String,
    properties: Vec<CaseProperty>,
    intake: CaseIntake,
    on_sent: Callback<()>,
) -> impl IntoView {
    let case_sv = StoredValue::new(case_id);
    let answers = RwSignal::new(answers_for(&properties, &GENERAL_QUESTIONNAIRE));
    let markers = RwSignal::new(intake.markers.clone());
    let intake = StoredValue::new(intake);
    let submitting = RwSignal::new(false);
    let draft = DraftSaver::new(case_sv, GENERAL_QUESTIONNAIRE.slug, answers, submitting);
    let ignore_next_change = RwSignal::new(false);
    let prefill_note = RwSignal::new(String::new());
    let marker_error = RwSignal::new(String::new());
    let pending_markers = RwSignal::new(BTreeSet::<String>::new());
    let failed_clears = RwSignal::new(BTreeMap::<String, String>::new());
    let saved_label = RwSignal::new(String::new());

    if answers.with_untracked(BTreeMap::is_empty) {
        prefill_from_signup(case_sv, answers, ignore_next_change, prefill_note);
    }

    let unload = window_event_listener(leptos::ev::beforeunload, move |event| {
        if draft.dirty.try_get_untracked() == Some(true) {
            event.prevent_default();
            event.set_return_value("");
        }
    });
    on_cleanup(move || {
        unload.remove();
        draft.flush_on_leave();
    });

    Effect::new(move |previous: Option<()>| {
        answers.track();
        if previous.is_none() {
            return;
        }
        if ignore_next_change.get_untracked() {
            ignore_next_change.set(false);
            return;
        }
        draft.schedule();
    });

    Effect::new(move |_| {
        let status = draft.status.get();
        if status == "Saved" {
            saved_label.set(format!("Saved {}", clock_time()));
        } else if !status.is_empty() {
            saved_label.set(status);
        } else if let Some(time) = intake
            .with_value(|intake| intake.saved_at.as_deref().map(|iso| time_of(Some(iso))))
            .filter(|time| !time.is_empty())
        {
            saved_label.set(format!("Saved {time}"));
        }
    });

    let query = use_query_map();
    let step = Memo::new(move |_| {
        query
            .read()
            .get("step")
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|value| (1..=REVIEW_STEP).contains(value))
            .unwrap_or(1)
    });
    let furthest = RwSignal::new(step.get_untracked());
    Effect::new(move |_| {
        let current = step.get();
        if current > furthest.get_untracked() {
            furthest.set(current);
        }
    });

    let errors = Memo::new(move |_| {
        answers.with(|answers| {
            markers.with(|markers| validate_answers(&GENERAL_QUESTIONNAIRE, answers, markers))
        })
    });
    let to_fix = Memo::new(move |_| {
        let mut counts = [0usize; REVIEW_STEP as usize];
        let fields = answers.with(|answers| GENERAL_QUESTIONNAIRE.visible_fields(answers));
        errors.with(|errors| {
            for field in fields.iter().filter(|field| errors.contains_key(&field.key)) {
                if let Some(count) = counts.get_mut(usize::from(field.step.max(1)) - 1) {
                    *count += 1;
                }
            }
        });
        counts
    });
    let checked = move |n: u8| n < furthest.get();

    let guided = Guided {
        case_id: case_sv,
        answers,
        markers,
        errors,
        show_errors: Signal::derive(move || checked(step.get())),
        marker_error,
        pending_markers,
        failed_clears,
        draft,
    };

    Effect::new(move |_| {
        pending_markers.track();
        let answered = answers.with(|answers| {
            failed_clears.update_untracked(|failed| {
                failed.retain(|key, at| answers.get(key).cloned().unwrap_or_default() == *at);
            });
            markers.with(|marked| {
                failed_clears.with_untracked(|failed| {
                    marked
                        .keys()
                        .filter(|key| answers.get(*key).is_some_and(|value| !value.trim().is_empty()))
                        .filter(|key| !failed.contains_key(*key))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        for key in answered {
            guided.set_marker(key, None);
        }
    });

    Effect::new(move |previous: Option<u8>| {
        let current = step.get();
        request_animation_frame(scroll_current_step_into_view);
        if previous.is_some_and(|previous| previous != current) {
            request_animation_frame(|| {
                use leptos::wasm_bindgen::JsCast;
                if let Some(heading) = document()
                    .get_element_by_id("intake-step-h")
                    .and_then(|element| element.dyn_into::<leptos::web_sys::HtmlElement>().ok())
                {
                    let _ = heading.focus();
                }
            });
        }
        current
    });

    let started_by = intake.with_value(|intake| intake.started_by_name.clone());
    let subline = move || {
        let n = step.get();
        if n == REVIEW_STEP {
            format!("Phone intake by {started_by} \u{00B7} Step {n} of {REVIEW_STEP}: {}", step_title(n))
        } else {
            format!(
                "Phone intake by {started_by} \u{00B7} Section {n} of {REVIEW_STEP} \u{00B7} about {} minutes left",
                minutes_from(n)
            )
        }
    };
    let progress = move || (2 * u32::from(step.get()) - 1) * 100 / (2 * u32::from(REVIEW_STEP));
    let case_href = CaseTab::Overview.href(&case_sv.get_value());
    let case_href_header = case_href.clone();
    let on_review = move || step.get() == REVIEW_STEP;
    let status_text = move || {
        let label = saved_label.get();
        if !on_review() {
            return label;
        }
        if let Some(time) = label.strip_prefix("Saved ") {
            format!("All answers saved {time}")
        } else if label.is_empty() && !draft.dirty.get() {
            "All answers saved".to_string()
        } else {
            label
        }
    };

    let announced = Memo::new(move |previous: Option<&String>| {
        let status = draft.status.get();
        if status.starts_with("Not saved") {
            status
        } else if status == "Saved" {
            "All changes saved".to_string()
        } else {
            previous.cloned().unwrap_or_default()
        }
    });

    let nav = (1..=REVIEW_STEP)
        .map(|n| {
            let current = move || step.get() == n;
            let fix_count = move || if checked(n) { to_fix.get()[usize::from(n) - 1] } else { 0 };
            let circle = move || {
                if current() {
                    step_circle(n.to_string().into_any(), CIRCLE_CURRENT)
                } else if checked(n) && fix_count() == 0 && n != REVIEW_STEP {
                    step_circle(icon(Icon::Check, "h-4 w-4"), CIRCLE_DONE)
                } else {
                    step_circle(n.to_string().into_any(), CIRCLE_TODO)
                }
            };
            view! {
                <li class="shrink-0">
                    <a
                        href=intake_href(&case_sv.get_value(), n)
                        aria-current=move || current().then_some("step")
                        class=move || {
                            if current() {
                                "flex items-center gap-2.5 rounded-xl bg-peach-100 px-2.5 py-2 text-slate-200 no-underline ring-1 ring-inset ring-peach-200"
                            } else {
                                "flex items-center gap-2.5 rounded-xl px-2.5 py-2 text-slate-200 no-underline hover:bg-sand-100"
                            }
                        }
                    >
                        {circle}
                        <span class="min-w-0 flex-1">
                            <span class=move || {
                                if current() {
                                    "block text-[14.5px] font-bold"
                                } else {
                                    "block text-[14.5px] font-semibold"
                                }
                            }>{step_title(n)}</span>
                            <Show when=move || fix_count() != 0>
                                <span class=HINT>
                                    {move || format!("{} to fix", fix_count())}
                                </span>
                            </Show>
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();

    let section = move || {
        let n = step.get();
        untrack(|| {
            if n == REVIEW_STEP {
                return review_view(ReviewContext {
                    guided,
                    intake,
                    draft,
                    submitting,
                    on_sent,
                });
            }
            let case_id = case_sv.get_value();
            let back = (n > 1).then(|| {
                view! {
                    <a class=BTN href=intake_href(&case_id, n - 1)>
                        {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                        {step_title(n - 1)}
                    </a>
                }
            });
            view! {
                <div>
                    <p class=KICKER>{format!("Section {n}")}</p>
                    <h2 id="intake-step-h" tabindex="-1" class="font-serif text-[24px] font-semibold text-slate-200 focus:outline-none">
                        {step_title(n)}
                    </h2>
                </div>
                <Show when=move || !prefill_note.get().is_empty()>
                    <p class=HINT>{move || prefill_note.get()}</p>
                </Show>
                {step_view(guided, n)}
                <div class="flex flex-wrap justify-between gap-2 pt-1.5">
                    <span>{back}</span>
                    <a class=BTN_PRIMARY href=intake_href(&case_id, n + 1)>
                        {format!("Next: {}", step_title(n + 1))}
                        {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
                    </a>
                </div>
            }
            .into_any()
        })
    };

    view! {
        <div class=move || {
            if on_review() {
                "mx-auto flex max-w-[1036px] flex-col gap-4"
            } else {
                "flex flex-col gap-4"
            }
        }>
            <div class="flex flex-wrap items-end justify-between gap-x-5 gap-y-3">
                <div class="min-w-0">
                    <a
                        href=case_href.clone()
                        class="inline-flex min-h-8 items-center gap-1.5 text-[13.5px] font-semibold text-slate-400 no-underline hover:text-slate-200"
                    >
                        {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                        {case_name}
                    </a>
                    <h1 class=format!("{SERIF_H1} mt-1")>
                        {move || intake_heading(&answers.with(client_name))}
                    </h1>
                    <p class=format!("{MUTED} mt-0.5")>{subline}</p>
                </div>
                <div class="flex flex-wrap items-center gap-2.5">
                    <Show when=move || !on_review()>
                        <span class="inline-flex items-center gap-1.5 whitespace-nowrap rounded-full bg-info-50 px-[11px] py-[3px] text-[13px] font-semibold leading-5 text-info-700">
                            {icon(Icon::Info, "h-4 w-4 flex-none")}
                            "On a call with the client"
                        </span>
                    </Show>
                    <span role="status" class="sr-only">{move || announced.get()}</span>
                    <span class=move || if status_text().starts_with("Saving") || status_text().starts_with("Not saved") { HINT } else { SAVED }>
                        <Show when=move || !status_text().is_empty() && !status_text().starts_with("Saving") && !status_text().starts_with("Not saved")>
                            {icon(Icon::Check, "h-4 w-4 flex-none")}
                        </Show>
                        {status_text}
                    </span>
                    <Show when=move || !on_review()>
                        <a class=BTN href=case_href_header.clone()>"Save and finish later"</a>
                    </Show>
                </div>
            </div>
            <Show when=move || !marker_error.get().is_empty()>
                <p class=ERRMSG role="alert">{move || marker_error.get()}</p>
            </Show>
            <div
                class=move || if on_review() { "hidden" } else { "h-2 overflow-hidden rounded-full bg-slate-800" }
                role="progressbar"
                aria-label="Intake progress"
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow=move || progress().to_string()
            >
                <div class="h-full bg-primary-600" style=move || format!("width: {}%", progress())></div>
            </div>
            <div class=move || {
                if on_review() {
                    "grid grid-cols-[minmax(0,1fr)] items-start gap-6"
                } else {
                    "grid grid-cols-[minmax(0,1fr)] items-start gap-6 lg:grid-cols-[270px_minmax(0,1fr)]"
                }
            }>
                <nav
                    aria-label="Intake sections"
                    class=move || if on_review() { "hidden" } else { "min-w-0 rounded-card border border-slate-800 bg-white p-3" }
                >
                    <ol id="intake-stepper" class="relative flex gap-0.5 overflow-x-auto lg:flex-col">{nav}</ol>
                    <p class=format!("{HINT} px-2.5 pt-2.5 pb-1")>
                        "Same questions and same record as the client's online version. Only the scripts and answer markers are staff-only."
                    </p>
                </nav>
                <section aria-labelledby="intake-step-h" class="flex min-w-0 flex-col gap-3.5">
                    {section}
                </section>
            </div>
        </div>
    }
}
