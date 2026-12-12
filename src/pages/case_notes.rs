use std::sync::{Arc, Mutex};
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};

use crate::components::design::{
    icon, Icon, StatusPill, Tone, VolunteersOnlyBadge, BTN, BTN_PRIMARY, BTN_SM, CARD, CARD_HEAD, ERRMSG, FIELD, HINT, INPUT, LBL,
    MUTED, SAVED, SERIF_H1, SERIF_H2, SERIF_PAGE_H2,
};
use crate::components::guard::require_login;
use crate::components::layout::Layout;
use crate::components::loading::Loading;
use crate::components::case_tabs::CaseTab;
use crate::helpers::format::{clock_label, date_parts, encode_query, long_date};
use crate::server_fns::case_notes::{
    add_case_note_addendum, admin_inspect_case_note_draft, case_note_access,
    create_case_note_draft, discard_case_note_draft, file_case_note_document,
    finalize_case_note_draft, fold_v1_fields, follow_up_field, has_prompts, strip_unanswered_prompts, list_case_notes, load_case_note,
    load_case_note_context, load_case_note_document, save_case_note_draft, AddendumCategory,
    CaseNoteAddendumInput, CaseNoteAudience, CaseNoteContext, CaseNoteDetail, CaseNoteDocument, CaseNoteDraftInput,
    CaseNoteFollowUp, CaseNoteInteractionType, CaseNoteListFilters, CaseNoteListItem,
    CaseNoteState, CaseNoteValidationError, CompletionOutcome, ContactCategory, ContactDirection,
    ContactStatus, FinalizeOutcome, InformationSource, NoteParticipant, ServiceArea, UrgencyFilter,
    UrgencyLevel, CONTACT_METHODS, LISTED_INTERACTIONS, MAX_DURATION_MINUTES, MAX_FOLLOW_UPS, MAX_LONG_TEXT_CHARS,
    MAX_MEDIUM_TEXT_CHARS, MAX_MULTISELECT_CHOICES, MAX_NARRATIVE_CHARS, MAX_SHORT_TEXT_CHARS,
    NARRATIVE_PROMPTS, NOTE_PURPOSES, DRAFT_CHANGED_ELSEWHERE, SavedDraft, normalize_multiline,
};
use crate::server_fns::case_plan::{list_note_follow_up_assignees, PlanAssignee};
use crate::server_fns::err_text;
use crate::state::{now_stamp, today, AppState};

const PAGE_SIZE: i64 = 10;
const INPUT_CLASS: &str = "w-full rounded-xl border border-sand-500 bg-white px-3.5 py-2 text-[14.5px] text-slate-200 focus:border-primary-600 focus:outline-none disabled:cursor-not-allowed disabled:opacity-60";
const LABEL_CLASS: &str = "block text-[13.5px] font-bold text-ink-600";
const PANEL_CLASS: &str = "rounded-card border border-slate-800 bg-white shadow-card px-[22px] pt-[18px] pb-5";

trait ChoiceLabel: Copy {
    fn choice_label(self) -> &'static str;
}

macro_rules! impl_choice_label {
    ($($ty:ty),+ $(,)?) => {
        $(impl ChoiceLabel for $ty {
            fn choice_label(self) -> &'static str { self.label() }
        })+
    };
}

impl_choice_label!(
    ServiceArea,
    InformationSource,
    AddendumCategory,
    CaseNoteInteractionType,
    ContactCategory,
    ContactDirection,
    CompletionOutcome,
    UrgencyLevel,
    CaseNoteState,
);

fn push_error(errors: &mut Vec<CaseNoteValidationError>, field: &str, message: &str) {
    errors.push(CaseNoteValidationError {
        field: field.to_string(),
        message: message.to_string(),
    });
}

fn duration_label(minutes: Option<i32>) -> String {
    match minutes {
        Some(minutes) if minutes > 0 => {
            let hours = minutes / 60;
            let mins = minutes % 60;
            if hours > 0 && mins > 0 {
                format!("{hours}h {mins}m")
            } else if hours > 0 {
                format!("{hours}h")
            } else {
                format!("{mins}m")
            }
        }
        _ => "Not calculated".to_string(),
    }
}

fn char_count(value: &str, max: usize) -> String {
    format!("{} / {max} characters", value.chars().count())
}

fn empty_addendum(signature_name: String) -> CaseNoteAddendumInput {
    CaseNoteAddendumInput {
        reason: String::new(),
        information: String::new(),
        affected_categories: Vec::new(),
        follow_up: String::new(),
        signature_name,
    }
}

fn toggle_choice<T: Copy + Eq>(choices: &mut Vec<T>, choice: T, enabled: bool) {
    if enabled {
        if !choices.contains(&choice) && choices.len() < MAX_MULTISELECT_CHOICES {
            choices.push(choice);
        }
    } else {
        choices.retain(|item| *item != choice);
    }
}

fn labels<T: ChoiceLabel>(choices: &[T]) -> String {
    if choices.is_empty() {
        "Not provided".to_string()
    } else {
        choices
            .iter()
            .map(|choice| choice.choice_label())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn value_or_placeholder(value: String) -> String {
    if value.trim().is_empty() {
        "Not provided".to_string()
    } else {
        value
    }
}

#[component]
fn FieldError(
    errors: RwSignal<Vec<CaseNoteValidationError>>,
    field: &'static str,
) -> impl IntoView {
    view! {
        <Show when=move || errors.get().iter().any(|err| err.field.as_str() == field)>
            <ul class="mt-1 space-y-0.5 text-[13.5px] font-semibold text-danger-700" aria-live="polite">
                {move || {
                    errors
                        .get()
                        .into_iter()
                        .filter(move |err| err.field.as_str() == field)
                        .map(|err| view! { <li>{err.message}</li> })
                        .collect_view()
                }}
            </ul>
        </Show>
    }
}

#[component]
fn DetailRow(label: &'static str, value: String) -> impl IntoView {
    let empty = value == "Not provided" || value.trim().is_empty();
    view! {
        <div class="border-b border-sand-300 py-2 last:border-b-0">
            <dt class="text-[13.5px] text-slate-500">{label}</dt>
            <dd class=move || if empty { "mt-0.5 whitespace-pre-wrap text-[14.5px] italic text-slate-500" } else { "mt-0.5 whitespace-pre-wrap text-[14.5px] text-slate-200" }>
                {if empty { "Not provided".to_string() } else { value }}
            </dd>
        </div>
    }
}

#[component]
fn StructuredNoteReadOnly(draft: CaseNoteDraftInput, total_minutes: Option<i32>) -> impl IntoView {
    view! {
        <div class="grid gap-4 lg:grid-cols-2">
            <section class=PANEL_CLASS>
                <h2 class=SERIF_H2>"Activity"</h2>
                <dl class="mt-3">
                    <DetailRow label="Activity date" value=value_or_placeholder(draft.activity_date.clone()) />
                    <DetailRow label="Start time" value=value_or_placeholder(draft.start_time.clone()) />
                    <DetailRow label="End time" value=value_or_placeholder(draft.end_time.clone()) />
                    <DetailRow label="Duration" value=duration_label(total_minutes.or_else(|| draft.calculated_total_minutes())) />
                    <DetailRow label="Location" value=value_or_placeholder(draft.location.clone()) />
                    <DetailRow label="Delayed entry reason" value=value_or_placeholder(draft.delayed_entry_reason.clone()) />
                </dl>
            </section>
            <section class=PANEL_CLASS>
                <h2 class=SERIF_H2>"Interaction"</h2>
                <dl class="mt-3">
                    <DetailRow label="Primary interaction" value=draft.primary_interaction.map(|v| v.label().to_string()).unwrap_or_else(|| "Not provided".to_string()) />
                    <DetailRow label="Contact category" value=draft.contact_category.map(|v| v.label().to_string()).unwrap_or_else(|| "Not provided".to_string()) />
                    <DetailRow label="Contact direction" value=draft.contact_direction.map(|v| v.label().to_string()).unwrap_or_else(|| "Not provided".to_string()) />
                    <DetailRow label="Completion outcome" value=draft.completion_outcome.map(|v| v.label().to_string()).unwrap_or_else(|| "Not provided".to_string()) />
                    <DetailRow label="Participants" value=value_or_placeholder(draft.participant_summary.clone()) />
                    <DetailRow label="Service areas" value=labels(&draft.service_areas) />
                </dl>
            </section>
            <section class=PANEL_CLASS>
                <h2 class=SERIF_H2>"Facts and actions"</h2>
                <dl class="mt-3">
                    <DetailRow label="Purpose/objective" value=value_or_placeholder(draft.purpose.clone()) />
                    <DetailRow label="Client-reported information" value=value_or_placeholder(draft.client_reported_info.clone()) />
                    <DetailRow label="Verified/observed information" value=value_or_placeholder(draft.verified_observed_info.clone()) />
                    <DetailRow label="Information sources" value=labels(&draft.information_sources) />
                    <DetailRow label="Actions taken" value=value_or_placeholder(draft.actions_taken.clone()) />
                    <DetailRow label="Outcome/client response" value=value_or_placeholder(draft.outcome_response.clone()) />
                    <DetailRow label="Progress/barriers" value=value_or_placeholder(draft.progress_barriers.clone()) />
                </dl>
            </section>
            <section class=PANEL_CLASS>
                <h2 class=SERIF_H2>"Urgency and follow-up"</h2>
                <dl class="mt-3">
                    <DetailRow label="Urgency" value=draft.urgency.map(|v| v.label().to_string()).unwrap_or_else(|| "Not provided".to_string()) />
                    <DetailRow label="Urgency details" value=value_or_placeholder(draft.urgency_details.clone()) />
                    <DetailRow label="Next steps" value=if draft.next_steps_not_applicable { "Not applicable".to_string() } else { value_or_placeholder(draft.next_steps.clone()) } />
                    <DetailRow label="Narrative" value=value_or_placeholder(draft.narrative.clone()) />
                </dl>
            </section>
        </div>
    }
}

#[component]
pub fn CaseNotesPanel(case_id: String, can_add: bool) -> impl IntoView {
    let state = expect_context::<AppState>();
    let case_id_sv = StoredValue::new(case_id);
    let filters = RwSignal::new(CaseNoteListFilters::default());
    let applied_filters = RwSignal::new(CaseNoteListFilters::default());
    let filter_errors = RwSignal::new(Vec::<CaseNoteValidationError>::new());
    let items = RwSignal::new(Vec::<CaseNoteListItem>::new());
    let total = RwSignal::new(0i64);
    let window = RwSignal::new(PAGE_SIZE);
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(None::<String>);
    let client_first_name = RwSignal::new(String::new());

    Effect::new(move |_| {
        if !state.is_authenticated() {
            return;
        }
        let case_id = case_id_sv.get_value();
        spawn_local(async move {
            if let Ok(found) = load_case_note_context(case_id).await {
                let _ = client_first_name.try_set(found.client_first_name);
            }
        });
    });

    Effect::new(move |_| {
        if !state.is_authenticated() {
            return;
        }
        let case_id = case_id_sv.get_value();
        let applied = applied_filters.get();
        let limit = window.get();
        loading.set(true);
        spawn_local(async move {
            match list_case_notes(case_id, applied, 0, limit).await {
                Ok(page) => {
                    items.set(page.items);
                    total.set(page.total);
                    load_error.set(None);
                }
                Err(err) => load_error.set(Some(err_text(err))),
            }
            loading.set(false);
        });
    });

    let apply_filters = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match filters.get_untracked().validate() {
            Ok(valid) => {
                filter_errors.set(Vec::new());
                window.set(PAGE_SIZE);
                applied_filters.set(valid);
            }
            Err(errors) => filter_errors.set(errors),
        }
    };

    let clear_filters = move |_| {
        let empty = CaseNoteListFilters::default();
        filters.set(empty.clone());
        applied_filters.set(empty);
        filter_errors.set(Vec::new());
        window.set(PAGE_SIZE);
    };

    let audience_name = move || {
        let first = client_first_name.get();
        if first.is_empty() {
            "The client".to_string()
        } else {
            first
        }
    };

    let list_view = move || {
        if let Some(message) = load_error.get() {
            return view! { <p class=ERRMSG>"Could not load case notes: " {message}</p> }.into_any();
        }
        let rows = items.get();
        if rows.is_empty() {
            let message = if loading.get() {
                "Loading case notes\u{2026}"
            } else {
                "No case notes match these filters."
            };
            return view! { <p class=format!("text-[14.5px] {MUTED}")>{message}</p> }.into_any();
        }
        let current_user_id = state.current_user_summary.get().map(|user| user.id);
        let who = audience_name();
        let items_view = rows
            .into_iter()
            .map(|note| {
                let own = current_user_id.as_deref() == Some(note.author_user_id.as_str());
                let own_draft = own && note.state == CaseNoteState::Draft;
                let href = format!("/cases/{}/notes/{}", note.case_id, note.id);
                let interaction = note
                    .primary_interaction
                    .map(|v| v.label())
                    .unwrap_or("Unspecified");
                let state_pill = match note.state {
                    CaseNoteState::Draft if own => view! {
                        <StatusPill label="Draft, yours" tone=Tone::Sand icon_kind=Icon::Pencil />
                    }
                    .into_any(),
                    CaseNoteState::Finalized => view! {
                        <StatusPill label="Finalized" tone=Tone::Green icon_kind=Icon::Check />
                    }
                    .into_any(),
                    other => view! { <StatusPill label=other.label() tone=Tone::Sand /> }.into_any(),
                };
                let urgency_pill = match note.urgency {
                    _ if note.state == CaseNoteState::Discarded => ().into_any(),
                    None => view! { <StatusPill label="No urgency" tone=Tone::Sand /> }.into_any(),
                    Some(UrgencyLevel::Urgent) => {
                        view! { <StatusPill label="Urgent" tone=Tone::Red icon_kind=Icon::Warning /> }.into_any()
                    }
                    Some(UrgencyLevel::Routine) => {
                        view! { <StatusPill label=UrgencyLevel::Routine.label() tone=Tone::Yellow icon_kind=Icon::Bars /> }.into_any()
                    }
                    Some(level) => view! { <StatusPill label=level.label() tone=Tone::Yellow /> }.into_any(),
                };
                let audience_pill = match note.audience {
                    CaseNoteAudience::VolunteerOnly => view! { <VolunteersOnlyBadge /> }.into_any(),
                    CaseNoteAudience::SharedLegacy => view! {
                        <span class="inline-flex items-center gap-[5px] whitespace-nowrap rounded-full border border-slate-700 bg-sand-300 px-2.5 py-0.5 text-[12.5px] font-bold text-slate-400">
                            <svg class="h-3.5 w-3.5 flex-none" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"></path><circle cx="12" cy="12" r="3"></circle></svg>
                            {format!("{who} can see this")}
                        </span>
                    }
                    .into_any(),
                };
                let mut byline = match note.state {
                    CaseNoteState::Draft => {
                        format!("By {} · last edited {}", note.author, short_stamp(&note.updated_at))
                    }
                    CaseNoteState::Finalized => {
                        format!("By {} · finalized {}", note.author, short_stamp(&note.finalized_at))
                    }
                    CaseNoteState::Discarded => {
                        format!("By {} · discarded {}", note.author, short_stamp(&note.discarded_at))
                    }
                    _ => format!(
                        "By {} · created {}, {} · urgency not calculated",
                        note.author,
                        long_date(&note.created_at),
                        clock_label(&note.created_at)
                    ),
                };
                if note.addendum_count > 0 {
                    let plural = if note.addendum_count == 1 { "addendum" } else { "addenda" };
                    byline.push_str(&format!(" · {} {plural}", note.addendum_count));
                }
                let action = match note.state {
                    CaseNoteState::Draft if own => "Continue draft",
                    CaseNoteState::Draft => "Inspect draft",
                    _ => "Open note",
                };
                let excerpt = (!note.excerpt.is_empty()).then(|| note.excerpt.clone());
                let row_class = if own_draft {
                    "grid grid-cols-1 items-start gap-x-5 gap-y-2 border-t border-sand-300 bg-sand-50 px-[22px] py-[18px] first:border-t-0 sm:grid-cols-[130px_minmax(0,1fr)_auto]"
                } else {
                    "grid grid-cols-1 items-start gap-x-5 gap-y-2 border-t border-sand-300 px-[22px] py-[18px] first:border-t-0 sm:grid-cols-[130px_minmax(0,1fr)_auto]"
                };
                view! {
                    <li class=row_class>
                        <div>
                            <p class="text-[15px] font-bold">{long_date(&note.activity_date)}</p>
                            <p class=format!("text-[13.5px] {MUTED}")>{interaction}</p>
                        </div>
                        <div class="min-w-0">
                            <div class="mb-2 flex flex-wrap gap-1.5">{state_pill}{urgency_pill}{audience_pill}</div>
                            {excerpt.map(|text| view! { <p class="text-[14.5px]">{text}</p> })}
                            <p class=format!("mt-1 text-[13.5px] {MUTED}")>{byline}</p>
                        </div>
                        <A href=href attr:class=BTN_SM>{action}</A>
                    </li>
                }
            })
            .collect_view();
        view! { <ol class=format!("{CARD} overflow-hidden")>{items_view}</ol> }.into_any()
    };

    let summary = move || {
        let shown = items.get().len() as i64;
        let total_count = total.get();
        view! {
            <div class="flex flex-wrap items-baseline justify-between gap-2">
                <p class=format!("text-[13.5px] {MUTED}") aria-live="polite">
                    {format!("Showing {shown} of {total_count} staff-visible notes, newest first")}
                </p>
                <p class=format!("text-[13.5px] {MUTED}")>
                    "Notes marked " <strong>{move || format!("{} can see this", audience_name())}</strong> " appear on the client's page."
                </p>
            </div>
        }
    };

    let load_more = move || {
        (items.with(|all| all.len() as i64) < total.get()).then(|| view! {
            <div>
                <button
                    type="button"
                    class=BTN
                    prop:disabled=move || loading.get()
                    on:click=move |_| window.update(|count| *count += PAGE_SIZE)
                >
                    {move || if loading.get() { "Loading\u{2026}" } else { "Show more notes" }}
                </button>
            </div>
        })
    };

    let new_href = format!("/cases/{}/notes/new", case_id_sv.get_value());
    let select_class = INPUT;

    view! {
        <section class="flex flex-col gap-4">
            <div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-4">
                <div class="min-w-0 max-w-[680px] flex-[1_1_320px]">
                    <h2 class=SERIF_PAGE_H2>"Case notes"</h2>
                    <p class=format!("mt-0.5 {MUTED}")>"Structured staff notes, finalized legacy notes, drafts you own, and administratively visible draft rows."</p>
                </div>
                <Show when=move || can_add>
                    <A href=new_href.clone() attr:class=format!("{BTN_PRIMARY} min-h-11 px-5")>
                        {icon(Icon::Plus, "h-4 w-4 flex-none")}
                        "New structured note"
                    </A>
                </Show>
            </div>

            <div role="note" class="flex items-start gap-3 rounded-2xl border border-caution-300 bg-caution-50 px-[18px] py-4 text-caution-800">
                {icon(Icon::Warning, "mt-px h-5 w-5 flex-none")}
                <p class="text-[14.5px]">
                    <strong>"Recording an urgent concern here does not contact emergency services"</strong>
                    " and does not replace Mommy's Heart escalation procedures. If someone is in immediate danger, follow the escalation steps first."
                </p>
            </div>

            <form class=format!("{CARD} flex flex-col gap-3.5 px-[22px] py-5") role="search" aria-label="Filter case notes" on:submit=apply_filters>
                <div class="grid grid-cols-[repeat(auto-fit,minmax(min(170px,100%),1fr))] gap-x-4 gap-y-3">
                    <div class=FIELD>
                        <label class=LBL for="f-from">"From date"</label>
                        <input id="f-from" type="date" class=INPUT
                            prop:value=move || filters.get().start_date
                            on:input=move |ev| filters.update(|f| f.start_date = event_target_value(&ev)) />
                        <FieldMessage errors=filter_errors field="start_date" />
                    </div>
                    <div class=FIELD>
                        <label class=LBL for="f-to">"To date"</label>
                        <input id="f-to" type="date" class=INPUT
                            prop:value=move || filters.get().end_date
                            on:input=move |ev| filters.update(|f| f.end_date = event_target_value(&ev)) />
                        <FieldMessage errors=filter_errors field="end_date" />
                    </div>
                    <div class=FIELD>
                        <label class=LBL for="f-author">"Author name"</label>
                        <input id="f-author" class=INPUT maxlength=MAX_SHORT_TEXT_CHARS placeholder="Name contains"
                            prop:value=move || filters.get().author
                            on:input=move |ev| filters.update(|f| f.author = event_target_value(&ev)) />
                        <FieldMessage errors=filter_errors field="author" />
                    </div>
                    <div class=FIELD>
                        <label class=LBL for="f-kw">"Keyword"</label>
                        <input id="f-kw" type="search" class=INPUT maxlength=MAX_SHORT_TEXT_CHARS placeholder="Note text or author"
                            prop:value=move || filters.get().keyword
                            on:input=move |ev| filters.update(|f| f.keyword = event_target_value(&ev)) />
                        <FieldMessage errors=filter_errors field="keyword" />
                    </div>
                </div>
                <div class="flex flex-wrap items-end gap-x-4 gap-y-3">
                    <div class=format!("{FIELD} flex-[1_1_170px]")>
                        <label class=LBL for="f-int">"Interaction"</label>
                        <select id="f-int" class=select_class on:change=move |ev| {
                            let value = event_target_value(&ev);
                            filters.update(|f| f.primary_interaction = CaseNoteInteractionType::from_slug(&value));
                        }>
                            <option value="" selected=move || filters.get().primary_interaction.is_none()>"All interactions"</option>
                            {LISTED_INTERACTIONS.iter().copied().map(|choice| view! {
                                <option value=choice.slug() selected=move || filters.get().primary_interaction == Some(choice)>{choice.label()}</option>
                            }).collect_view()}
                        </select>
                    </div>
                    <div class=format!("{FIELD} flex-[1_1_170px]")>
                        <label class=LBL for="f-state">"State"</label>
                        <select id="f-state" class=select_class on:change=move |ev| {
                            let value = event_target_value(&ev);
                            filters.update(|f| f.state = CaseNoteState::from_slug(&value));
                        }>
                            <option value="" selected=move || filters.get().state.is_none()>"All states"</option>
                            {[CaseNoteState::Draft, CaseNoteState::Finalized, CaseNoteState::Legacy]
                                .into_iter()
                                .chain((can_add || state.has_operations_admin_permissions()).then_some(CaseNoteState::Discarded))
                                .map(|choice| view! {
                                <option value=choice.slug() selected=move || filters.get().state == Some(choice)>{choice.label()}</option>
                            }).collect_view()}
                        </select>
                    </div>
                    <div class=format!("{FIELD} flex-[1_1_170px]")>
                        <label class=LBL for="f-urg">"Urgency"</label>
                        <select id="f-urg" class=select_class on:change=move |ev| {
                            let value = event_target_value(&ev);
                            filters.update(|f| f.urgency = UrgencyFilter::from_slug(&value));
                        }>
                            <option value="" selected=move || filters.get().urgency.is_none()>"All urgency levels"</option>
                            {UrgencyFilter::ALL.iter().copied().map(|choice| view! {
                                <option value=choice.slug() selected=move || filters.get().urgency == Some(choice)>{choice.label()}</option>
                            }).collect_view()}
                        </select>
                    </div>
                    <div class="flex gap-2">
                        <button type="submit" class=BTN_PRIMARY>"Apply"</button>
                        <button type="button" class=BTN on:click=clear_filters>"Clear"</button>
                    </div>
                </div>
            </form>

            {summary}
            {list_view}
            {load_more}
        </section>
    }
}

#[component]
fn AddendumForm(
    note_id: String,
    input: RwSignal<CaseNoteAddendumInput>,
    errors: RwSignal<Vec<CaseNoteValidationError>>,
    busy: RwSignal<bool>,
    message: RwSignal<Option<String>>,
    on_added: Callback<()>,
) -> impl IntoView {
    let note_id = StoredValue::new(note_id);
    let submit = move |_| {
        let input_value = input.get_untracked();
        let mut client_errors = Vec::new();
        if input_value.reason.trim().is_empty() {
            push_error(&mut client_errors, "reason", "Addendum reason is required.");
        }
        if input_value.information.trim().is_empty() {
            push_error(
                &mut client_errors,
                "information",
                "Supplemental or corrected information is required.",
            );
        }
        if input_value.affected_categories.is_empty() {
            push_error(
                &mut client_errors,
                "affected_categories",
                "Choose at least one affected category.",
            );
        }
        if input_value.signature_name.trim().is_empty() {
            push_error(
                &mut client_errors,
                "signature_name",
                "Type your full name to sign the addendum.",
            );
        }
        if !client_errors.is_empty() {
            errors.set(client_errors);
            return;
        }
        errors.set(Vec::new());
        message.set(None);
        busy.set(true);
        let id = note_id.get_value();
        spawn_local(async move {
            match add_case_note_addendum(id, input_value).await {
                Ok(_) => {
                    message.set(Some("Addendum added.".to_string()));
                    on_added.run(());
                }
                Err(err) => message.set(Some(err_text(err))),
            }
            busy.set(false);
        });
    };

    view! {
        <section class=PANEL_CLASS>
            <h2 class=SERIF_H2>"Add an addendum"</h2>
            <p class=format!("mt-1 text-[13.5px] {MUTED}")>
                "Use an addendum for corrections or supplemental facts. Existing finalized or legacy note text is never edited."
            </p>
            <div class="mt-4 space-y-4">
                <div>
                    <label class=LABEL_CLASS for="addendum-reason">"Reason"</label>
                    <textarea
                        id="addendum-reason"
                        class=INPUT_CLASS
                        rows="3"
                        maxlength=MAX_MEDIUM_TEXT_CHARS
                        prop:value=move || input.get().reason
                        on:input=move |ev| input.update(|i| i.reason = event_target_value(&ev))
                    ></textarea>
                    <p class=format!("mt-1 {HINT}")>{move || char_count(&input.get().reason, MAX_MEDIUM_TEXT_CHARS)}</p>
                    <FieldError errors=errors field="reason" />
                </div>
                <div>
                    <label class=LABEL_CLASS for="addendum-information">"Supplemental or corrected information"</label>
                    <textarea
                        id="addendum-information"
                        class=INPUT_CLASS
                        rows="5"
                        maxlength=MAX_LONG_TEXT_CHARS
                        prop:value=move || input.get().information
                        on:input=move |ev| input.update(|i| i.information = event_target_value(&ev))
                    ></textarea>
                    <p class=format!("mt-1 {HINT}")>{move || char_count(&input.get().information, MAX_LONG_TEXT_CHARS)}</p>
                    <FieldError errors=errors field="information" />
                </div>
                <div>
                    <span class=LABEL_CLASS>"Affected categories"</span>
                    <div class="mt-2 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                        {AddendumCategory::ALL.iter().copied().map(|choice| view! {
                            <label class="flex items-center gap-2 rounded-xl border border-sand-500 bg-white px-3 py-2 text-[14px] text-ink-600">
                                <input
                                    type="checkbox"
                                    class="h-4 w-4 accent-primary-600"
                                    prop:checked=move || input.get().affected_categories.contains(&choice)
                                    on:change=move |ev| {
                                        input.update(|i| toggle_choice(&mut i.affected_categories, choice, event_target_checked(&ev)));
                                    }
                                />
                                {choice.label()}
                            </label>
                        }).collect_view()}
                    </div>
                    <FieldError errors=errors field="affected_categories" />
                </div>
                <div>
                    <label class=LABEL_CLASS for="addendum-follow-up">"Follow-up"</label>
                    <textarea
                        id="addendum-follow-up"
                        class=INPUT_CLASS
                        rows="3"
                        maxlength=MAX_LONG_TEXT_CHARS
                        prop:value=move || input.get().follow_up
                        on:input=move |ev| input.update(|i| i.follow_up = event_target_value(&ev))
                    ></textarea>
                    <p class=format!("mt-1 {HINT}")>{move || char_count(&input.get().follow_up, MAX_LONG_TEXT_CHARS)}</p>
                    <FieldError errors=errors field="follow_up" />
                </div>
                <div>
                    <label class=LABEL_CLASS for="addendum-signature">"Typed signature"</label>
                    <input
                        id="addendum-signature"
                        class=INPUT_CLASS
                        maxlength=MAX_SHORT_TEXT_CHARS
                        prop:value=move || input.get().signature_name
                        on:input=move |ev| input.update(|i| i.signature_name = event_target_value(&ev))
                    />
                    <FieldError errors=errors field="signature_name" />
                </div>
                <Show when=move || message.get().is_some()>
                    <p class=SAVED role="status">{move || message.get().unwrap_or_default()}</p>
                </Show>
                <button
                    type="button"
                    prop:disabled=move || busy.get()
                    on:click=submit
                    class=BTN_PRIMARY
                >
                    {move || if busy.get() { "Adding…" } else { "Add addendum" }}
                </button>
            </div>
        </section>
    }
}

#[component]
fn AddendaList(note: CaseNoteDetail) -> impl IntoView {
    if note.addenda.is_empty() {
        return view! { <p class=format!("text-[14.5px] {MUTED}")>"No addenda yet."</p> }.into_any();
    }
    note.addenda
        .into_iter()
        .map(|addendum| {
            view! {
                <article class="rounded-[14px] border border-sand-300 bg-sand-50 px-4 py-3">
                    <div class="flex flex-wrap items-baseline justify-between gap-2">
                        <h3 class="text-[15px] font-bold">{format!("Addendum, {}", long_date(&addendum.signed_at))}</h3>
                        <span class=format!("text-[13.5px] {MUTED}")>{format!("By {} · {}", addendum.author, clock_label(&addendum.signed_at))}</span>
                    </div>
                    <dl class="mt-2 space-y-2">
                        <DetailRow label="Reason" value=value_or_placeholder(addendum.reason.clone()) />
                        <DetailRow label="Information" value=value_or_placeholder(addendum.information.clone()) />
                        <DetailRow label="Affected categories" value=labels(&addendum.affected_categories) />
                        <DetailRow label="Follow-up" value=value_or_placeholder(addendum.follow_up.clone()) />
                        <DetailRow label="Signature" value=value_or_placeholder(addendum.signature_name.clone()) />
                    </dl>
                </article>
            }
        })
        .collect_view()
        .into_any()
}

/// The note's filed document in the case's SharePoint `Case Notes` folder.
///
/// The document is the record as a person reads it, and the library is where it
/// lives — so this panel only ever *links* to it. Download goes through the same
/// case-documents route as every other case file, and "Open in SharePoint" goes
/// straight to the library.
#[component]
fn FiledRecordPanel(note_id: String, case_id: String, can_file: bool) -> impl IntoView {
    let note_sv = StoredValue::new(note_id);
    let case_sv = StoredValue::new(case_id);
    let document = RwSignal::new(None::<CaseNoteDocument>);
    let loading = RwSignal::new(true);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());

    Effect::new(move |_| {
        let id = note_sv.get_value();
        if id.is_empty() {
            return;
        }
        loading.set(true);
        spawn_local(async move {
            match load_case_note_document(id).await {
                Ok(found) => {
                    document.set(Some(found));
                    error.set(String::new());
                }
                Err(e) => error.set(err_text(e)),
            }
            loading.set(false);
        });
    });

    let file_now = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let id = note_sv.get_value();
        spawn_local(async move {
            match file_case_note_document(id).await {
                Ok(found) => document.set(Some(found)),
                Err(e) => error.set(err_text(e)),
            }
            busy.set(false);
        });
    };

    let body = move || {
        if loading.get() {
            return view! { <Loading label="Checking the filed record\u{2026}" /> }.into_any();
        }
        let Some(doc) = document.get() else {
            return ().into_any();
        };
        if !doc.is_filed() {
            return view! {
                <div class="flex flex-col gap-3">
                    <p class=format!("text-[14.5px] {MUTED}")>
                        "This note has not been written to the case's Case Notes folder yet. \
                         Filing runs in the background just after a note is finalized, so this \
                         usually clears on its own within a few seconds."
                    </p>
                    <Show when=move || can_file>
                        <button
                            type="button"
                            prop:disabled=move || busy.get()
                            on:click=file_now
                            class=BTN_SM
                        >
                            {move || if busy.get() { "Filing\u{2026}" } else { "File it now" }}
                        </button>
                    </Show>
                </div>
            }
            .into_any();
        }

        let download_href = format!(
            "/api/cases/{}/documents/download?path={}",
            case_sv.get_value(),
            encode_query(&doc.path)
        );
        let web_url = doc.web_url.clone();
        let has_web_url = !web_url.is_empty();
        let stale = !doc.is_current;
        view! {
            <div class="space-y-3">
                <div>
                    <p class="text-[14.5px] font-bold">{doc.file_name.clone()}</p>
                    <p class=format!("mt-0.5 text-[13.5px] {MUTED}")>
                        "In this case's Case Notes folder · filed " {short_stamp(&doc.filed_at)}
                    </p>
                </div>
                <Show when=move || stale>
                    <p class="rounded-xl border border-caution-300 bg-caution-50 px-3 py-2 text-[13.5px] text-caution-800">
                        "An addendum was added after this document was written. The document is \
                         being written again; reload in a moment to get the complete record."
                    </p>
                </Show>
                <div class="flex flex-wrap gap-2">
                    <a
                        href=download_href
                        class=BTN_SM
                    >
                        "Download"
                    </a>
                    <Show when=move || has_web_url>
                        <a
                            href=web_url.clone()
                            target="_blank"
                            rel="noreferrer"
                            class=BTN_SM
                        >
                            "Open in SharePoint"
                        </a>
                    </Show>
                    <Show when=move || can_file && stale>
                        <button
                            type="button"
                            prop:disabled=move || busy.get()
                            on:click=file_now
                            class=BTN_SM
                        >
                            {move || if busy.get() { "Filing\u{2026}" } else { "Write it again now" }}
                        </button>
                    </Show>
                </div>
            </div>
        }
        .into_any()
    };

    view! {
        <section class=PANEL_CLASS>
            <div class=CARD_HEAD>
                <h2 class=SERIF_H2>"Filed record"</h2>
                <span class=format!("text-[13.5px] {MUTED}")>"Case Notes folder · SharePoint"</span>
            </div>
            <div class="mt-3.5">{body}</div>
            <Show when=move || !error.get().is_empty()>
                <p class=format!("mt-3 {ERRMSG}")>{move || error.get()}</p>
            </Show>
        </section>
    }
}

pub const CASE_PLAN_ANCHOR: &str = "case-plan-heading";
const UNSAVABLE_DRAFT: &str = "fix the highlighted field to keep saving.";
const NARRATIVE_COUNTER_FROM: usize = MAX_NARRATIVE_CHARS * 9 / 10;
const AUTOSAVE_DELAY: Duration = Duration::from_millis(1500);
const RETRY_DELAY: Duration = Duration::from_secs(5);
const IDLE_POLL: Duration = Duration::from_millis(150);
const REQUIRED_MARK: &str = "text-danger-700";
const CHIP: &str = "inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-full border px-3.5 text-[14px] font-semibold focus-within:ring-2 focus-within:ring-info-600";
const CHIP_OFF: &str = "border-sand-500 bg-white text-ink-600 hover:bg-sand-100";
const CHIP_ON: &str = "border-peach-300 bg-peach-100 text-peach-900";
const SEG_ITEM: &str = "relative inline-flex min-h-10 cursor-pointer items-center border-l border-slate-800 px-3.5 text-[14px] font-semibold first:border-l-0 focus-within:z-10 focus-within:ring-2 focus-within:ring-inset focus-within:ring-info-600";
const SEG_OFF: &str = "bg-white text-ink-600 hover:bg-sand-100";
const SEG_ON: &str = "bg-peach-100 text-peach-900 shadow-[inset_0_0_0_1px_var(--color-peach-300)]";
const BTN_DANGER: &str = "inline-flex min-h-10 items-center justify-center gap-[7px] whitespace-nowrap rounded-full border border-slate-700 bg-white px-[18px] text-[14.5px] font-semibold leading-none text-danger-700 hover:bg-sand-100 disabled:cursor-not-allowed disabled:opacity-55";
const INPUT_ERR: &str = "border-2 border-danger-600 bg-danger-50";

#[derive(Clone, Debug, PartialEq)]
enum SaveStatus {
    NotSaved,
    Saving,
    Saved(String),
    Failed(String),
}

#[derive(Clone)]
enum Phase {
    Loading,
    Missing,
    Closed,
    Edit(Option<CaseNoteDetail>),
    Record,
    Confirmed(CaseNoteDetail),
}

fn short_stamp(stamp: &str) -> String {
    match date_parts(stamp) {
        Some((month, day, _)) if stamp.len() >= 16 => {
            format!("{month} {day}, {}", clock_label(stamp))
        }
        Some((month, day, _)) => format!("{month} {day}"),
        None => stamp.to_string(),
    }
}

fn saved_label(stamp: &str) -> String {
    if stamp.get(..10) == Some(today().as_str()) {
        clock_label(stamp)
    } else {
        short_stamp(stamp)
    }
}

fn method_phrase(method: CaseNoteInteractionType) -> &'static str {
    match method {
        CaseNoteInteractionType::TelephoneCall => "phone call",
        CaseNoteInteractionType::Email => "email",
        CaseNoteInteractionType::TextMessage => "text messages",
        CaseNoteInteractionType::Videoconference => "video call",
        CaseNoteInteractionType::InPersonMeeting => "in-person meeting",
        _ => "contact",
    }
}

fn note_title(draft: &CaseNoteDraftInput, client_name: &str) -> Option<String> {
    let phrase = method_phrase(draft.primary_interaction?);
    Some(if client_name.is_empty() {
        phrase.to_string()
    } else {
        format!("{phrase} with {client_name}")
    })
}

fn prompts_block() -> String {
    NARRATIVE_PROMPTS
        .iter()
        .map(|prompt| format!("{prompt}\n\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn replace_url(path: &str) {
    #[cfg(feature = "hydrate")]
    {
        if let Ok(history) = window().history() {
            let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(path));
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = path;
}

fn confirm(message: &str) -> bool {
    #[cfg(feature = "hydrate")]
    {
        window().confirm_with_message(message).unwrap_or(false)
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = message;
        false
    }
}

fn client_utc_offset_minutes() -> i32 {
    #[cfg(feature = "hydrate")]
    {
        -(js_sys::Date::new_0().get_timezone_offset() as i32)
    }
    #[cfg(not(feature = "hydrate"))]
    {
        0
    }
}

fn focus_field(id: &str) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let Some(element) = document().get_element_by_id(id) else {
            return;
        };
        let focusable = matches!(element.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA")
            || element.has_attribute("tabindex");
        let target = if focusable {
            Some(element.clone())
        } else {
            element.query_selector("input, select, textarea").ok().flatten()
        };
        element.scroll_into_view();
        if let Some(target) = target.and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = target.focus();
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = id;
}

fn focus_after_render(id: &'static str) {
    set_timeout(move || focus_field(id), Duration::ZERO);
}

fn narrative_chars(draft: RwSignal<CaseNoteDraftInput>) -> usize {
    draft.with(|d| normalize_multiline(&d.narrative).chars().count())
}

fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn changed_fields(old: &CaseNoteDraftInput, new: &CaseNoteDraftInput) -> Vec<String> {
    let mut changed = Vec::new();
    let mut check = |different: bool, fields: &[&str]| {
        if different {
            changed.extend(fields.iter().map(|field| field.to_string()));
        }
    };
    check(
        old.activity_date != new.activity_date || old.start_time != new.start_time,
        &["activity_date", "start_time"],
    );
    check(old.total_minutes != new.total_minutes, &["total_minutes"]);
    check(old.delayed_entry_reason != new.delayed_entry_reason, &["delayed_entry_reason"]);
    check(old.primary_interaction != new.primary_interaction, &["primary_interaction"]);
    check(old.contact_status != new.contact_status, &["contact_status"]);
    check(old.narrative != new.narrative, &["narrative"]);
    for (index, row) in new.follow_ups.iter().enumerate() {
        let before = old.follow_ups.get(index);
        for (field, value) in [
            ("title", &row.title),
            ("assignee_id", &row.assignee_id),
            ("due_on", &row.due_on),
        ] {
            let previous = before.map(|b| match field {
                "title" => &b.title,
                "assignee_id" => &b.assignee_id,
                _ => &b.due_on,
            });
            if previous != Some(value) {
                changed.push(follow_up_field(index, field));
            }
        }
    }
    changed
}

fn error_id(field: &str) -> String {
    format!("n-err-{}", field.replace('.', "-"))
}

fn scroll_to_top() {
    #[cfg(feature = "hydrate")]
    set_timeout(|| window().scroll_to_with_x_and_y(0.0, 0.0), Duration::ZERO);
}

fn scroll_to(id: &str) {
    #[cfg(feature = "hydrate")]
    {
        if let Some(element) = document().get_element_by_id(id) {
            set_timeout(move || element.scroll_into_view(), Duration::ZERO);
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = id;
}

fn field_anchor(field: &str) -> String {
    match field {
        "activity_date" | "start_time" => "n-when".to_string(),
        "total_minutes" => "n-dur".to_string(),
        "delayed_entry_reason" => "n-late".to_string(),
        "primary_interaction" => "n-method".to_string(),
        "contact_status" => "n-status".to_string(),
        "narrative" => "n-text".to_string(),
        "accuracy_confirmed" => "n-accuracy".to_string(),
        "signature_name" => "n-signature".to_string(),
        other => match other.strip_prefix("follow_ups.") {
            Some(rest) => format!("n-fu-{}", rest.replace('.', "-")),
            None => "n-contact".to_string(),
        },
    }
}

fn field_summary(error: &CaseNoteValidationError) -> String {
    let field = error.field.as_str();
    let label = match field {
        "activity_date" | "start_time" => "Date and time",
        "total_minutes" => "Duration",
        "delayed_entry_reason" => "Late entry",
        "primary_interaction" => "Contact method",
        "contact_status" => "Contact status",
        "narrative" => "What happened",
        "accuracy_confirmed" => "Accuracy",
        "signature_name" => "Signature",
        f if f.ends_with(".title") => "Follow-up task",
        f if f.ends_with(".assignee_id") => "Follow-up assignee",
        f if f.ends_with(".due_on") => "Follow-up due date",
        _ => "Note",
    };
    let detail = match field {
        "primary_interaction" | "contact_status" => "choose one".to_string(),
        f if f.ends_with(".due_on") && error.message.contains("has passed") => {
            "pick today or a later date".to_string()
        }
        _ => {
            let message = error.message.trim_end_matches('.');
            let mut chars = message.chars();
            match chars.next() {
                Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    };
    format!("{label}: {detail}")
}

#[derive(Default)]
struct SaveChain {
    note_id: Option<String>,
    version: String,
    in_flight: bool,
    queued_flush: Option<CaseNoteDraftInput>,
    stale: bool,
}

type Chain = Arc<Mutex<SaveChain>>;

fn lock_chain(chain: &Chain) -> std::sync::MutexGuard<'_, SaveChain> {
    chain.lock().unwrap_or_else(|e| e.into_inner())
}

async fn persist(
    chain: &Chain,
    case_id: String,
    draft: CaseNoteDraftInput,
) -> Result<SavedDraft, ServerFnError> {
    let (note_id, version) = {
        let state = lock_chain(chain);
        (state.note_id.clone(), state.version.clone())
    };
    let result = match note_id {
        Some(id) => save_case_note_draft(id, draft, version).await,
        None => create_case_note_draft(case_id, draft).await,
    };
    let mut state = lock_chain(chain);
    match &result {
        Ok(saved) => {
            state.note_id = Some(saved.id.clone());
            state.version = saved.version.clone();
        }
        Err(e) if err_text(e.clone()).contains(DRAFT_CHANGED_ELSEWHERE) => state.stale = true,
        Err(_) => {}
    }
    result
}

fn finish_in_flight(chain: Chain, case_id: String) {
    let queued = {
        let mut state = lock_chain(&chain);
        state.in_flight = false;
        let queued = state.queued_flush.take().filter(|_| !state.stale);
        state.in_flight = queued.is_some();
        queued
    };
    if let Some(draft) = queued {
        spawn_local(async move {
            let _ = persist(&chain, case_id.clone(), draft).await;
            finish_in_flight(chain, case_id);
        });
    }
}

#[derive(Clone, Copy)]
struct NoteSaver {
    chain: StoredValue<Chain>,
    case_id: StoredValue<String>,
    note_id: RwSignal<Option<String>>,
    draft: RwSignal<CaseNoteDraftInput>,
    generation: RwSignal<u32>,
    saving: RwSignal<bool>,
    dirty: RwSignal<bool>,
    busy: RwSignal<bool>,
    status: RwSignal<SaveStatus>,
}

impl NoteSaver {
    fn adopt_id(self, id: &str) {
        if self.note_id.try_get_untracked().flatten().as_deref() == Some(id) {
            return;
        }
        let _ = self.note_id.try_set(Some(id.to_string()));
        if let Some(case_id) = self.case_id.try_get_value() {
            replace_url(&format!("/cases/{case_id}/notes/{id}"));
        }
    }

    fn mark_saved(self) {
        let _ = self
            .status
            .try_set(SaveStatus::Saved(clock_label(&now_stamp())));
    }

    fn schedule(self) {
        self.dirty.set(true);
        self.generation.update(|value| *value += 1);
        let generation = self.generation.get_untracked();
        set_timeout(move || self.save(generation, false), AUTOSAVE_DELAY);
    }

    fn is_stale(self) -> bool {
        self.chain
            .try_get_value()
            .is_none_or(|chain| lock_chain(&chain).stale)
    }

    fn version(self) -> String {
        self.chain
            .try_get_value()
            .map(|chain| lock_chain(&chain).version.clone())
            .unwrap_or_default()
    }

    fn set_version(self, version: String) {
        if let Some(chain) = self.chain.try_get_value() {
            lock_chain(&chain).version = version;
        }
    }

    fn save(self, generation: u32, is_retry: bool) {
        if self.generation.try_get_untracked() != Some(generation)
            || self.saving.try_get_untracked() != Some(false)
            || self.busy.try_get_untracked() != Some(false)
            || self.is_stale()
        {
            return;
        }
        let (Some(current), Some(chain), Some(case_id)) = (
            self.draft.try_get_untracked(),
            self.chain.try_get_value(),
            self.case_id.try_get_value(),
        ) else {
            return;
        };
        if current.normalized().validate_draft().is_err() {
            self.status.set(SaveStatus::Failed(UNSAVABLE_DRAFT.to_string()));
            return;
        }
        {
            let mut state = lock_chain(&chain);
            if state.in_flight {
                return;
            }
            state.in_flight = true;
        }
        self.saving.set(true);
        self.status.set(SaveStatus::Saving);
        spawn_local(async move {
            let result = persist(&chain, case_id.clone(), current).await;
            let stale = lock_chain(&chain).stale;
            finish_in_flight(chain, case_id);
            let _ = self.saving.try_set(false);
            let latest = self.generation.try_get_untracked();
            match result {
                Ok(saved) => {
                    self.adopt_id(&saved.id);
                    if latest == Some(generation) {
                        let _ = self.dirty.try_set(false);
                    }
                    self.mark_saved();
                }
                Err(e) => {
                    let _ = self.status.try_set(SaveStatus::Failed(err_text(e)));
                    if !is_retry && !stale && latest == Some(generation) {
                        set_timeout(move || self.save(generation, true), RETRY_DELAY);
                    }
                }
            }
            if let Some(latest) = latest {
                if latest != generation {
                    self.save(latest, false);
                }
            }
        });
    }

    fn when_idle(self, then: impl FnOnce() + 'static) {
        if self.saving.try_get_untracked() == Some(true) {
            set_timeout(move || self.when_idle(then), IDLE_POLL);
        } else {
            then();
        }
    }

    fn resume_after_busy(self) {
        let _ = self.busy.try_set(false);
        if let (Some(latest), Some(true)) = (
            self.generation.try_get_untracked(),
            self.dirty.try_get_untracked(),
        ) {
            self.save(latest, false);
        }
    }

    fn flush_on_leave(self) {
        if self.dirty.try_get_untracked() != Some(true)
            || self.busy.try_get_untracked() != Some(false)
        {
            return;
        }
        let (Some(chain), Some(draft), Some(case_id)) = (
            self.chain.try_get_value(),
            self.draft.try_get_untracked(),
            self.case_id.try_get_value(),
        ) else {
            return;
        };
        {
            let mut state = lock_chain(&chain);
            if state.stale {
                return;
            }
            if state.in_flight {
                state.queued_flush = Some(draft);
                return;
            }
            state.in_flight = true;
        }
        spawn_local(async move {
            let _ = persist(&chain, case_id.clone(), draft).await;
            finish_in_flight(chain, case_id);
        });
    }
}

#[component]
fn FieldMessage(
    errors: RwSignal<Vec<CaseNoteValidationError>>,
    #[prop(into)] field: String,
    #[prop(optional, into)] id: Option<String>,
) -> impl IntoView {
    let field = StoredValue::new(field);
    let message = move || {
        errors.with(|all| {
            field.with_value(|field| {
                all.iter()
                    .find(|err| err.field == *field)
                    .map(|err| err.message.clone())
            })
        })
    };
    view! {
        {move || message().map(|text| view! {
            <p id=id.clone().unwrap_or_else(|| field.with_value(|field| error_id(field))) class=ERRMSG>
                {icon(Icon::Warning, "mt-0.5 h-4 w-4 flex-none")}
                {text}
            </p>
        })}
    }
}

fn input_class(invalid: bool) -> String {
    if invalid {
        INPUT.replace("border border-sand-500 bg-white", INPUT_ERR)
    } else {
        INPUT.to_string()
    }
}

fn described(
    errors: RwSignal<Vec<CaseNoteValidationError>>,
    field: &str,
    hint: Option<&str>,
) -> Option<String> {
    let error = has_error(errors, field).then(|| error_id(field));
    let ids: Vec<String> = hint.map(str::to_string).into_iter().chain(error).collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}

fn has_error(errors: RwSignal<Vec<CaseNoteValidationError>>, field: &str) -> bool {
    errors.with(|all| all.iter().any(|err| err.field == field))
}

#[component]
fn SaveStatusLine(status: RwSignal<SaveStatus>) -> impl IntoView {
    move || match status.get() {
        SaveStatus::NotSaved => view! {
            <span class="inline-flex items-center gap-1.5 text-[13.5px] text-slate-500" role="status">
                <svg class="h-4 w-4 flex-none" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><circle cx="12" cy="12" r="9"></circle><path d="M12 11v5M12 7.5v.01"></path></svg>
                "Not saved yet. Saves automatically as you type."
            </span>
        }
        .into_any(),
        SaveStatus::Saving => view! {
            <span class="inline-flex items-center gap-1.5 text-[13.5px] text-slate-500" role="status">"Saving\u{2026}"</span>
        }
        .into_any(),
        SaveStatus::Saved(at) => view! {
            <span class=SAVED role="status">
                {icon(Icon::Check, "h-4 w-4 flex-none")}
                {format!("Draft saved {at}")}
            </span>
        }
        .into_any(),
        SaveStatus::Failed(message) => view! {
            <span class=ERRMSG role="status">
                {icon(Icon::Warning, "mt-0.5 h-4 w-4 flex-none")}
                {format!("Not saved: {message}")}
            </span>
        }
        .into_any(),
    }
}

#[component]
fn CaseNoteEditor(
    case_id: String,
    initial: Option<CaseNoteDetail>,
    context: CaseNoteContext,
    on_finalized: Callback<CaseNoteDetail>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let user = state.current_user_summary.get_untracked();
    let user_id = StoredValue::new(user.as_ref().map(|u| u.id.clone()).unwrap_or_default());
    let user_name = user.as_ref().map(|u| u.full_name()).unwrap_or_default();
    let author = initial
        .as_ref()
        .map(|detail| detail.author.clone())
        .unwrap_or_else(|| user_name.clone());
    let entry_date = initial
        .as_ref()
        .map(|detail| long_date(&detail.created_at))
        .unwrap_or_else(|| long_date(&today()));
    let needs_fold = initial.as_ref().is_some_and(|detail| detail.form_version < 2);
    let start = initial.as_ref().map(|detail| {
        let mut draft = detail.draft.clone();
        if needs_fold {
            fold_v1_fields(&mut draft);
        }
        draft
    }).unwrap_or_else(|| {
        let now = now_stamp();
        CaseNoteDraftInput {
            activity_date: now.get(..10).unwrap_or_default().to_string(),
            start_time: now.get(11..16).unwrap_or_default().to_string(),
            narrative: prompts_block(),
            ..CaseNoteDraftInput::default()
        }
    });
    let initial_status = match &initial {
        Some(detail) => SaveStatus::Saved(saved_label(&detail.updated_at)),
        None => SaveStatus::NotSaved,
    };
    let row_count = start.follow_ups.len();
    let show_prompts = RwSignal::new(has_prompts(&start.narrative));
    let legacy_areas = StoredValue::new(
        start
            .service_areas
            .iter()
            .copied()
            .filter(|area| !NOTE_PURPOSES.contains(area))
            .collect::<Vec<_>>(),
    );
    let draft = RwSignal::new(start);
    let case_sv = StoredValue::new(case_id);
    let client_name = StoredValue::new(context.client_name.clone());
    let saver = NoteSaver {
        chain: StoredValue::new(Arc::new(Mutex::new(SaveChain {
            note_id: initial.as_ref().map(|detail| detail.id.clone()),
            version: initial.as_ref().map(|detail| detail.version.clone()).unwrap_or_default(),
            ..SaveChain::default()
        }))),
        case_id: case_sv,
        note_id: RwSignal::new(initial.as_ref().map(|detail| detail.id.clone())),
        draft,
        generation: RwSignal::new(0),
        saving: RwSignal::new(false),
        dirty: RwSignal::new(false),
        busy: RwSignal::new(false),
        status: RwSignal::new(initial_status),
    };
    let errors = RwSignal::new(Vec::<CaseNoteValidationError>::new());
    let message = RwSignal::new(None::<String>);
    let attest_open = RwSignal::new(false);
    let accuracy = RwSignal::new(false);
    let signature = RwSignal::new(String::new());
    let assignees = RwSignal::new(Vec::<PlanAssignee>::new());
    let row_keys = RwSignal::new((0..row_count as u32).collect::<Vec<u32>>());
    let next_key = StoredValue::new(row_count as u32);
    let back_href = StoredValue::new(CaseTab::CaseNotes.href(&case_sv.get_value()));
    let navigate = use_navigate();

    let assignees_loaded = RwSignal::new(false);
    spawn_local(async move {
        if let Ok(found) = list_note_follow_up_assignees(case_sv.get_value()).await {
            let _ = assignees.try_set(found);
            let _ = assignees_loaded.try_set(true);
        }
    });

    let unload = window_event_listener(leptos::ev::beforeunload, move |event| {
        if saver.dirty.try_get_untracked() == Some(true) {
            event.prevent_default();
            event.set_return_value("");
        }
    });
    on_cleanup(move || {
        unload.remove();
        saver.flush_on_leave();
    });

    let last_draft = StoredValue::new(draft.get_untracked());
    errors.set(draft.with_untracked(|d| d.live_errors()));
    Effect::new(move |previous: Option<()>| {
        draft.track();
        if previous.is_some() {
            let current = draft.get_untracked();
            let changed = last_draft.with_value(|old| changed_fields(old, &current));
            let live = current.live_errors();
            last_draft.set_value(current);
            if !changed.is_empty() {
                errors.update(|all| {
                    all.retain(|err| !changed.contains(&err.field));
                    all.extend(live.into_iter().filter(|err| changed.contains(&err.field)));
                });
            }
            saver.schedule();
        }
    });

    let title = move || {
        draft
            .with(|d| note_title(d, &client_name.get_value()))
            .map(|t| format!("Case note: {t}"))
            .unwrap_or_else(|| "New case note".to_string())
    };

    let datetime_value = move || {
        draft.with(|d| {
            if d.activity_date.is_empty() {
                String::new()
            } else {
                format!("{}T{}", d.activity_date, d.start_time)
            }
        })
    };
    let late_entry = move || {
        draft.with(|d| !d.activity_date.is_empty() && d.activity_date < today())
            || draft.with(|d| !d.delayed_entry_reason.is_empty())
            || has_error(errors, "delayed_entry_reason")
    };

    let toggle_prompts = move |on: bool| {
        show_prompts.set(on);
        draft.update(|d| {
            if on {
                if !has_prompts(&d.narrative) {
                    d.narrative = if d.narrative.trim().is_empty() {
                        prompts_block()
                    } else {
                        format!("{}\n\n{}", d.narrative.trim_end(), prompts_block())
                    };
                }
            } else {
                d.narrative = strip_unanswered_prompts(&d.narrative);
            }
        });
    };

    let add_follow_up = move |_| {
        let me = user_id.get_value();
        let default_assignee = assignees.with_untracked(|all| {
            all.iter()
                .find(|a| a.id == me)
                .or_else(|| all.first())
                .map(|a| a.id.clone())
                .unwrap_or_default()
        });
        let key = next_key.get_value();
        next_key.set_value(key + 1);
        row_keys.update(|keys| keys.push(key));
        draft.update(|d| {
            d.follow_ups.push(CaseNoteFollowUp {
                assignee_id: default_assignee,
                ..CaseNoteFollowUp::default()
            })
        });
    };

    let close_nav = navigate.clone();
    let save_and_close = move |_| {
        if saver.busy.try_get_untracked() != Some(false) {
            return;
        }
        saver.busy.set(true);
        saver.generation.update(|value| *value += 1);
        let navigate = close_nav.clone();
        saver.when_idle(move || {
            if saver.dirty.try_get_untracked() != Some(true) {
                navigate(&back_href.get_value(), Default::default());
                return;
            }
            let (Some(current), Some(chain), Some(case_id)) = (
                draft.try_get_untracked(),
                saver.chain.try_get_value(),
                case_sv.try_get_value(),
            ) else {
                return;
            };
            spawn_local(async move {
                let result = persist(&chain, case_id, current).await;
                if saver.busy.try_get_untracked().is_none() {
                    return;
                }
                match result {
                    Ok(saved) => {
                        saver.adopt_id(&saved.id);
                        saver.dirty.set(false);
                        navigate(&back_href.get_value(), Default::default());
                    }
                    Err(e) => {
                        saver.status.set(SaveStatus::Failed(err_text(e)));
                        saver.resume_after_busy();
                    }
                }
            });
        });
    };

    let discard_nav = navigate;
    let discard = move |_| {
        if saver.busy.try_get_untracked() != Some(false)
            || !confirm("Discard this draft? Everything in it will be removed.")
        {
            return;
        }
        saver.busy.set(true);
        saver.generation.update(|value| *value += 1);
        let navigate = discard_nav.clone();
        saver.when_idle(move || {
            let Some(note_id) = saver.note_id.try_get_untracked() else {
                return;
            };
            let Some(id) = note_id else {
                saver.dirty.set(false);
                navigate(&back_href.get_value(), Default::default());
                return;
            };
            spawn_local(async move {
                let result = discard_case_note_draft(id).await;
                if saver.busy.try_get_untracked().is_none() {
                    return;
                }
                match result {
                    Ok(()) => {
                        saver.dirty.set(false);
                        navigate(&back_href.get_value(), Default::default());
                    }
                    Err(e) => {
                        message.set(Some(err_text(e)));
                        saver.resume_after_busy();
                    }
                }
            });
        });
    };

    let open_attestation = move |_| {
        let known_ids = assignees_loaded
            .get_untracked()
            .then(|| assignees.with_untracked(|all| all.iter().map(|a| a.id.clone()).collect::<Vec<_>>()));
        let (_, found) = draft.with_untracked(|d| d.finalization_errors(&now_stamp(), known_ids.as_deref()));
        if found.is_empty() {
            errors.set(Vec::new());
            attest_open.set(true);
            scroll_to("n-attest");
        } else {
            attest_open.set(false);
            errors.set(found);
            focus_after_render("n-errors");
        }
    };

    let finalize = move |_| {
        if saver.busy.try_get_untracked() != Some(false) {
            return;
        }
        saver.busy.set(true);
        message.set(None);
        let started_at = saver.generation.get_untracked();
        saver.when_idle(move || {
            let (Some(current), Some(typed), Some(confirmed), Some(chain), Some(case_id)) = (
                draft.try_get_untracked(),
                signature.try_get_untracked(),
                accuracy.try_get_untracked(),
                saver.chain.try_get_value(),
                case_sv.try_get_value(),
            ) else {
                return;
            };
            spawn_local(async move {
                let known_id = lock_chain(&chain).note_id.clone();
                let id = match known_id {
                    Some(id) => id,
                    None => match persist(&chain, case_id, current.clone()).await {
                        Ok(saved) => {
                            if saver.busy.try_get_untracked().is_none() {
                                return;
                            }
                            saver.adopt_id(&saved.id);
                            saved.id
                        }
                        Err(e) => {
                            if saver.busy.try_get_untracked().is_none() {
                                return;
                            }
                            message.set(Some(err_text(e)));
                            saver.resume_after_busy();
                            return;
                        }
                    },
                };
                let version = saver.version();
                let result = finalize_case_note_draft(
                    id,
                    current,
                    typed,
                    confirmed,
                    now_stamp(),
                    client_utc_offset_minutes(),
                    version,
                )
                .await;
                if saver.busy.try_get_untracked().is_none() {
                    return;
                }
                match result {
                    Ok(FinalizeOutcome::Finalized(detail)) => {
                        saver.dirty.set(false);
                        on_finalized.run(*detail);
                    }
                    Ok(FinalizeOutcome::Invalid { errors: found, version, saved }) => {
                        saver.set_version(version);
                        if saved {
                            if saver.generation.get_untracked() == started_at {
                                saver.dirty.set(false);
                            }
                            saver.mark_saved();
                        }
                        errors.set(found);
                        saver.resume_after_busy();
                        focus_after_render("n-errors");
                    }
                    Err(e) => {
                        let text = err_text(e);
                        if text.contains(DRAFT_CHANGED_ELSEWHERE) {
                            lock_chain(&chain).stale = true;
                        }
                        message.set(Some(text));
                        saver.resume_after_busy();
                    }
                }
            });
        });
    };

    let error_summary = move || {
        let all = errors.get();
        if all.is_empty() {
            return ().into_any();
        }
        let count = all.len();
        let heading = if count == 1 {
            "1 thing needs fixing before you can finalize this note".to_string()
        } else {
            format!("{count} things need fixing before you can finalize this note")
        };
        view! {
            <div id="n-errors" role="alert" tabindex="-1" class="scroll-mt-4 outline-none rounded-2xl border-2 border-danger-600 bg-danger-50 px-5 py-4">
                <p class="flex items-center gap-2 font-bold text-danger-700">
                    {icon(Icon::Warning, "h-4 w-4 flex-none")}
                    {heading}
                </p>
                <ul class="mt-2 flex list-disc flex-col gap-1 pl-[26px]">
                    {all.iter().map(|err| {
                        let anchor = field_anchor(&err.field);
                        view! {
                            <li>
                                <button
                                    type="button"
                                    class="text-left text-primary-300 underline underline-offset-[3px] hover:text-primary-800"
                                    on:click=move |_| focus_field(&anchor)
                                >
                                    {field_summary(err)}
                                </button>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <p class=format!("mt-2 text-[13.5px] {MUTED}")>"Your draft is saved. Nothing you typed was lost."</p>
            </div>
        }
        .into_any()
    };

    let method_group = move || {
        CONTACT_METHODS
            .iter()
            .map(|(method, label)| {
                let method = *method;
                let on = move || draft.with(|d| d.primary_interaction == Some(method));
                view! {
                    <label class=move || format!("{SEG_ITEM} {}", if on() { SEG_ON } else { SEG_OFF })>
                        <input
                            type="radio"
                            name="n-method"
                            class="sr-only"
                            prop:checked=on
                            on:change=move |_| draft.update(|d| d.primary_interaction = Some(method))
                        />
                        {*label}
                    </label>
                }
            })
            .collect_view()
    };

    let status_group = move || {
        ContactStatus::ALL
            .iter()
            .copied()
            .map(|status| {
                let on = move || draft.with(|d| d.contact_status == Some(status));
                view! {
                    <label class=move || format!("{SEG_ITEM} {}", if on() { SEG_ON } else { SEG_OFF })>
                        <input
                            type="radio"
                            name="n-status"
                            class="sr-only"
                            prop:checked=on
                            on:change=move |_| draft.update(|d| d.contact_status = Some(status))
                        />
                        {status.label()}
                    </label>
                }
            })
            .collect_view()
    };

    let participant_chips = move || {
        NoteParticipant::ALL
            .iter()
            .copied()
            .map(|who| {
                let on = move || draft.with(|d| d.participants.contains(&who));
                view! {
                    <label class=move || format!("{CHIP} {}", if on() { CHIP_ON } else { CHIP_OFF })>
                        <input
                            type="checkbox"
                            class="h-4 w-4 accent-primary-600"
                            prop:checked=on
                            on:change=move |ev| {
                                let checked = event_target_checked(&ev);
                                draft.update(|d| toggle_choice(&mut d.participants, who, checked));
                            }
                        />
                        {who.label()}
                    </label>
                }
            })
            .collect_view()
    };

    let purpose_chips = move || {
        NOTE_PURPOSES
            .iter()
            .copied()
            .chain(legacy_areas.get_value())
            .map(|area| {
                let on = move || draft.with(|d| d.service_areas.contains(&area));
                view! {
                    <label class=move || format!("{CHIP} {}", if on() { CHIP_ON } else { CHIP_OFF })>
                        <input
                            type="checkbox"
                            class="h-4 w-4 accent-primary-600"
                            prop:checked=on
                            on:change=move |ev| {
                                let checked = event_target_checked(&ev);
                                draft.update(|d| toggle_choice(&mut d.service_areas, area, checked));
                            }
                        />
                        {area.label()}
                    </label>
                }
            })
            .collect_view()
    };

    let me_id = user_id;
    let follow_up_row = move |key: u32| {
        let index = move || row_keys.with(|keys| keys.iter().position(|k| *k == key));
        let read = move |f: fn(&CaseNoteFollowUp) -> String| {
            index()
                .and_then(|i| draft.with(|d| d.follow_ups.get(i).map(f)))
                .unwrap_or_default()
        };
        let write = move |f: Box<dyn FnOnce(&mut CaseNoteFollowUp)>| {
            if let Some(i) = index() {
                draft.update(|d| {
                    if let Some(row) = d.follow_ups.get_mut(i) {
                        f(row);
                    }
                });
            }
        };
        let field = move |name: &str| follow_up_field(index().unwrap_or(0), name);
        let remove = move |_| {
            if let Some(i) = index() {
                row_keys.update(|keys| {
                    keys.remove(i);
                });
                draft.update(|d| {
                    if i < d.follow_ups.len() {
                        d.follow_ups.remove(i);
                    }
                });
                errors.update(|all| all.retain(|err| !err.field.starts_with("follow_ups.")));
            }
        };
        let title_id = move || format!("n-fu-{}-title", index().unwrap_or(0));
        let who_id = move || format!("n-fu-{}-assignee_id", index().unwrap_or(0));
        let due_id = move || format!("n-fu-{}-due_on", index().unwrap_or(0));
        view! {
            <div class="grid grid-cols-1 items-start gap-3 sm:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_auto]">
                <div class=FIELD>
                    <label class=LBL for=title_id>"What needs to happen"</label>
                    <input
                        id=title_id
                        class=move || input_class(has_error(errors, &field("title")))
                        maxlength=MAX_SHORT_TEXT_CHARS
                        aria-invalid=move || has_error(errors, &field("title")).then_some("true")
                        aria-describedby=move || described(errors, &field("title"), None)
                        prop:value=move || read(|f| f.title.clone())
                        on:input=move |ev| {
                            let value = event_target_value(&ev);
                            write(Box::new(move |row| row.title = value));
                        }
                    />
                    {move || view! { <FieldMessage errors=errors field=field("title") /> }}
                </div>
                <div class=FIELD>
                    <label class=LBL for=who_id>"Who"</label>
                    <select
                        id=who_id
                        class=move || input_class(has_error(errors, &field("assignee_id")))
                        aria-invalid=move || has_error(errors, &field("assignee_id")).then_some("true")
                        aria-describedby=move || described(errors, &field("assignee_id"), None)
                        on:change=move |ev| {
                            let value = event_target_value(&ev);
                            write(Box::new(move |row| row.assignee_id = value));
                        }
                    >
                        <option value="" selected=move || read(|f| f.assignee_id.clone()).is_empty()>"Choose someone"</option>
                        {move || assignees.get().into_iter().map(|a| {
                            let id = a.id.clone();
                            let label = if a.id == me_id.get_value() { format!("Me ({})", a.name) } else { a.name.clone() };
                            view! {
                                <option value=a.id.clone() selected=move || read(|f| f.assignee_id.clone()) == id>{label}</option>
                            }
                        }).collect_view()}
                        {move || {
                            let stored = read(|f| f.assignee_id.clone());
                            let listed = assignees.with(|all| all.iter().any(|a| a.id == stored));
                            (!stored.is_empty() && !listed).then(|| {
                                let name = read(|f| f.assignee_name.clone());
                                let name = if name.is_empty() { "Someone".to_string() } else { name };
                                let label = if assignees_loaded.get() {
                                    format!("{name} (no longer on this case)")
                                } else {
                                    name
                                };
                                view! { <option value=stored selected=true>{label}</option> }
                            })
                        }}
                    </select>
                    {move || view! { <FieldMessage errors=errors field=field("assignee_id") /> }}
                </div>
                <div class=FIELD>
                    <label class=LBL for=due_id>"Due date"</label>
                    <input
                        id=due_id
                        type="date"
                        class=move || input_class(has_error(errors, &field("due_on")))
                        aria-invalid=move || has_error(errors, &field("due_on")).then_some("true")
                        aria-describedby=move || described(errors, &field("due_on"), None)
                        prop:value=move || read(|f| f.due_on.clone())
                        on:input=move |ev| {
                            let value = event_target_value(&ev);
                            write(Box::new(move |row| row.due_on = value));
                        }
                    />
                    {move || view! { <FieldMessage errors=errors field=field("due_on") /> }}
                </div>
                <button type="button" class=format!("{BTN_SM} sm:mt-[27px]") aria-label="Remove follow-up task" on:click=remove>
                    {icon(Icon::Cross, "h-4 w-4 flex-none")}
                </button>
            </div>
        }
    };

    let follow_ups = move || {
        let has_rows = row_keys.with(|keys| !keys.is_empty());
        if !has_rows {
            return view! {
                <p class=format!("mt-2 text-[13.5px] {MUTED}")>
                    "Anything you or someone else needs to do next. It becomes a task in the Approved case plan."
                </p>
                <button type="button" class=format!("{BTN} mt-3") on:click=add_follow_up>
                    {icon(Icon::Plus, "h-4 w-4 flex-none")}
                    "Add a follow-up task"
                </button>
            }
            .into_any();
        }
        view! {
            <div class="mt-3 flex flex-col gap-4">
                <For each=move || row_keys.get() key=|key| *key children=follow_up_row />
            </div>
            <p class=format!("mt-2.5 flex items-center gap-1.5 text-[13.5px] {MUTED}")>
                <svg class="h-4 w-4 flex-none" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="4" width="16" height="16" rx="3"></rect><path d="M8 12l3 3 5-6"></path></svg>
                "Added to the Approved case plan as a task when you finalize."
            </p>
            <Show when=move || row_keys.with(|keys| keys.len() < MAX_FOLLOW_UPS)>
                <button type="button" class=format!("{BTN_SM} mt-2.5") on:click=add_follow_up>
                    {icon(Icon::Plus, "h-4 w-4 flex-none")}
                    "Add another follow-up"
                </button>
            </Show>
        }
        .into_any()
    };

    let busy = saver.busy;
    let back_label = context.case_name.clone();
    view! {
        <div class="flex flex-col gap-4">
            <div class="flex flex-wrap items-end justify-between gap-x-5 gap-y-3">
                <div class="min-w-0">
                    <A href=format!("/cases?case={}", case_sv.get_value()) attr:class="inline-flex min-h-8 items-center gap-1.5 text-[13.5px] font-semibold text-slate-400 no-underline hover:text-slate-200">
                        {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                        {back_label}
                    </A>
                    <h1 class=format!("{SERIF_H1} mt-1")>{title}</h1>
                </div>
                <SaveStatusLine status=saver.status />
            </div>

            <dl aria-label="Filled in automatically" class="flex flex-wrap gap-x-6 gap-y-2 rounded-[14px] border border-slate-800 bg-sand-50 px-[18px] py-3 text-[14px]">
                <div class="flex gap-1.5"><dt class=MUTED>"Client"</dt><dd class="font-semibold">{context.client_name.clone()}</dd></div>
                <div class="flex gap-1.5"><dt class=MUTED>"Case"</dt><dd class="font-semibold">{context.case_name.clone()}</dd></div>
                <div class="flex gap-1.5"><dt class=MUTED>"Written by"</dt><dd class="font-semibold">{author}</dd></div>
                <div class="flex gap-1.5"><dt class=MUTED>"Entry date"</dt><dd class="font-semibold">{entry_date}</dd></div>
                <div class=format!("flex items-center gap-1.5 text-[13.5px] sm:ml-auto {MUTED}")>
                    {icon(Icon::Lock, "h-4 w-4 flex-none")}
                    "Filled in automatically"
                </div>
            </dl>

            {error_summary}

            <fieldset class="m-0 min-w-0 border-0 p-0" prop:disabled=move || busy.get()>
            <div class="grid items-start gap-5 lg:grid-cols-[minmax(0,5fr)_minmax(0,6fr)]">
                <section id="n-contact" class=format!("{CARD} flex flex-col gap-[18px] px-[22px] pt-[18px] pb-[22px]") aria-labelledby="n-contact-h">
                    <div class=CARD_HEAD>
                        <h2 id="n-contact-h" class=SERIF_H2>"The contact"</h2>
                        <span class=HINT><span class=REQUIRED_MARK>"*"</span>" Required to finalize"</span>
                    </div>
                    <div class="grid gap-3 sm:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                        <div class=FIELD>
                            <label class=LBL for="n-when">"Date and time "<span class=REQUIRED_MARK>"*"</span></label>
                            <input
                                id="n-when"
                                type="datetime-local"
                                class=move || input_class(has_error(errors, "activity_date"))
                                aria-invalid=move || has_error(errors, "activity_date").then_some("true")
                                aria-describedby=move || described(errors, "activity_date", Some("n-when-hint"))
                                prop:value=datetime_value
                                on:input=move |ev| {
                                    let value = event_target_value(&ev);
                                    let (date, time) = value.split_once('T').unwrap_or(("", ""));
                                    let (date, time) = (date.to_string(), time.get(..5).unwrap_or(time).to_string());
                                    draft.update(|d| {
                                        d.activity_date = date;
                                        d.start_time = time;
                                    });
                                }
                            />
                            <span id="n-when-hint" class=HINT>"Starts as now. Change it if the contact was earlier."</span>
                            <FieldMessage errors=errors field="activity_date" />
                        </div>
                        <div class=FIELD>
                            <label class=LBL for="n-dur">"Duration (minutes)"</label>
                            <input
                                id="n-dur"
                                type="number"
                                inputmode="numeric"
                                min="1"
                                max=MAX_DURATION_MINUTES
                                placeholder="e.g. 15"
                                class=move || input_class(has_error(errors, "total_minutes"))
                                aria-invalid=move || has_error(errors, "total_minutes").then_some("true")
                                aria-describedby=move || described(errors, "total_minutes", None)
                                prop:value=move || draft.with(|d| d.total_minutes.map(|m| m.to_string()).unwrap_or_default())
                                on:input=move |ev| {
                                    let value = event_target_value(&ev).trim().parse::<i32>().ok();
                                    draft.update(|d| d.total_minutes = value);
                                }
                            />
                            <FieldMessage errors=errors field="total_minutes" />
                        </div>
                    </div>
                    <Show when=late_entry>
                        <div class=FIELD>
                            <label class=LBL for="n-late">"Why is this being written after the day of the contact? "<span class=REQUIRED_MARK>"*"</span></label>
                            <input
                                id="n-late"
                                class=move || input_class(has_error(errors, "delayed_entry_reason"))
                                maxlength=MAX_MEDIUM_TEXT_CHARS
                                aria-invalid=move || has_error(errors, "delayed_entry_reason").then_some("true")
                                aria-describedby=move || described(errors, "delayed_entry_reason", None)
                                prop:value=move || draft.with(|d| d.delayed_entry_reason.clone())
                                on:input=move |ev| {
                                    let value = event_target_value(&ev);
                                    draft.update(|d| d.delayed_entry_reason = value);
                                }
                            />
                            <FieldMessage errors=errors field="delayed_entry_reason" />
                        </div>
                    </Show>
                    <fieldset id="n-method" class="min-w-0 scroll-mt-4">
                        <legend class=LBL>"Contact method "<span class=REQUIRED_MARK>"*"</span></legend>
                        <div class="mt-2">
                            <div role="radiogroup" aria-describedby=move || described(errors, "primary_interaction", None) class=move || format!("inline-flex flex-wrap overflow-hidden rounded-xl bg-white {}", if has_error(errors, "primary_interaction") { "border-2 border-danger-600" } else { "border border-sand-500" })>
                                {method_group}
                            </div>
                        </div>
                        <div class="mt-1.5"><FieldMessage errors=errors field="primary_interaction" /></div>
                    </fieldset>
                    <fieldset id="n-status" class="min-w-0 scroll-mt-4">
                        <legend class=LBL>"Contact status "<span class=REQUIRED_MARK>"*"</span></legend>
                        <div class="mt-2">
                            <div role="radiogroup" aria-describedby=move || described(errors, "contact_status", None) class=move || format!("inline-flex flex-wrap overflow-hidden rounded-xl bg-white {}", if has_error(errors, "contact_status") { "border-2 border-danger-600" } else { "border border-sand-500" })>
                                {status_group}
                            </div>
                        </div>
                        <div class="mt-1.5"><FieldMessage errors=errors field="contact_status" /></div>
                    </fieldset>
                    <fieldset class="min-w-0">
                        <legend class=LBL>"Who took part"</legend>
                        <div class="mt-2 flex flex-wrap gap-2">{participant_chips}</div>
                    </fieldset>
                    <fieldset class="min-w-0">
                        <legend class=LBL>"Purpose"</legend>
                        <div class="mt-2 flex flex-wrap gap-2">{purpose_chips}</div>
                    </fieldset>
                </section>

                <div class="flex min-w-0 flex-col gap-5">
                    <section class=format!("{CARD} px-[22px] pt-[18px] pb-[22px]") aria-labelledby="n-narr">
                        <div class=CARD_HEAD>
                            <h2 id="n-narr" class=SERIF_H2>"What happened"</h2>
                            <label class="inline-flex items-center gap-2 text-[13.5px] font-semibold text-ink-600">
                                <input
                                    type="checkbox"
                                    class="h-[18px] w-[18px] accent-primary-600"
                                    prop:checked=move || show_prompts.get()
                                    on:change=move |ev| toggle_prompts(event_target_checked(&ev))
                                />
                                "Show prompts for new interns"
                            </label>
                        </div>
                        <label for="n-text" class=format!("{HINT} mt-3 mb-2 block")>
                            "One box for the whole note. The prompts are optional: answer them, delete them or write your own way."
                        </label>
                        <textarea
                            id="n-text"
                            rows="14"
                            maxlength=MAX_NARRATIVE_CHARS
                            class=move || format!("min-h-[330px] w-full scroll-mt-4 rounded-[14px] px-4 py-3.5 text-[15px] leading-relaxed text-slate-200 focus:border-primary-600 focus:outline-none {}", if has_error(errors, "narrative") { INPUT_ERR } else { "border border-sand-500 bg-white" })
                            aria-invalid=move || has_error(errors, "narrative").then_some("true")
                            aria-describedby=move || {
                                described(
                                    errors,
                                    "narrative",
                                    (narrative_chars(draft) >= NARRATIVE_COUNTER_FROM).then_some("n-text-count"),
                                )
                            }
                            prop:value=move || draft.with(|d| d.narrative.clone())
                            on:input=move |ev| {
                                let value = event_target_value(&ev);
                                draft.update(|d| d.narrative = value);
                            }
                        ></textarea>
                        {move || {
                            let used = narrative_chars(draft);
                            (used >= NARRATIVE_COUNTER_FROM).then(|| {
                                let tone = if used > MAX_NARRATIVE_CHARS { "text-danger-700" } else { MUTED };
                                view! {
                                    <p id="n-text-count" class=format!("mt-1.5 text-right text-[13px] font-semibold {tone}") aria-live="polite">
                                        {format!("{} of {} characters", thousands(used), thousands(MAX_NARRATIVE_CHARS))}
                                    </p>
                                }
                            })
                        }}
                        <FieldMessage errors=errors field="narrative" />
                    </section>

                    <section class=format!("{CARD} px-[22px] pt-[18px] pb-5") aria-labelledby="n-follow">
                        <div class=CARD_HEAD>
                            <h2 id="n-follow" class=SERIF_H2>"Follow-up"</h2>
                            <span class=format!("text-[13.5px] {MUTED}")>"Optional"</span>
                        </div>
                        {follow_ups}
                    </section>
                </div>
            </div>

            </fieldset>

            <div class="flex flex-col gap-3 rounded-2xl border border-slate-800 bg-white px-5 py-3.5 shadow-[0_-2px_12px_rgba(80,60,30,.05)]">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <SaveStatusLine status=saver.status />
                    <div class="flex flex-wrap gap-2">
                        <button type="button" class=BTN_DANGER prop:disabled=move || busy.get() on:click=discard>"Discard draft"</button>
                        <button type="button" class=BTN prop:disabled=move || busy.get() on:click=save_and_close>"Save and close"</button>
                        <button type="button" class=BTN_PRIMARY prop:disabled=move || busy.get() aria-expanded=move || attest_open.get().to_string() aria-controls="n-attest" on:click=open_attestation>
                            {icon(Icon::Check, "h-4 w-4 flex-none")}
                            "Finalize note"
                        </button>
                    </div>
                </div>
                <Show when=move || attest_open.get()>
                    <section id="n-attest" aria-labelledby="n-attest-h" class="scroll-mt-4 flex flex-col gap-3 rounded-[14px] border border-peach-200 bg-peach-50 px-4 py-3.5">
                        <h3 id="n-attest-h" class="text-[15px] font-bold">"Sign and finalize"</h3>
                        <p class=format!("text-[13.5px] {MUTED}")>
                            "Finalized notes can't be edited. To correct one later, add an addendum."
                        </p>
                        <label id="n-accuracy" class="flex items-start gap-2 text-[14px] text-ink-600">
                            <input
                                type="checkbox"
                                class="mt-1 h-4 w-4 accent-primary-600"
                                aria-invalid=move || has_error(errors, "accuracy_confirmed").then_some("true")
                                aria-describedby=move || described(errors, "accuracy_confirmed", None)
                                prop:checked=move || accuracy.get()
                                prop:disabled=move || busy.get()
                                on:change=move |ev| {
                                    accuracy.set(event_target_checked(&ev));
                                    errors.update(|all| all.retain(|err| err.field != "accuracy_confirmed"));
                                }
                            />
                            <span>"I confirm this note is accurate and complete to the best of my knowledge."</span>
                        </label>
                        <FieldMessage errors=errors field="accuracy_confirmed" />
                        <div class=format!("{FIELD} max-w-sm")>
                            <label class=LBL for="n-signature">"Type your full name to sign"</label>
                            <input
                                id="n-signature"
                                class=move || input_class(has_error(errors, "signature_name"))
                                maxlength=MAX_SHORT_TEXT_CHARS
                                autocomplete="name"
                                placeholder=user_name.clone()
                                aria-invalid=move || has_error(errors, "signature_name").then_some("true")
                                aria-describedby=move || described(errors, "signature_name", None)
                                prop:value=move || signature.get()
                                prop:disabled=move || busy.get()
                                on:input=move |ev| {
                                    signature.set(event_target_value(&ev));
                                    errors.update(|all| all.retain(|err| err.field != "signature_name"));
                                }
                            />
                            <FieldMessage errors=errors field="signature_name" />
                        </div>
                        <div class="flex flex-wrap gap-2">
                            <button type="button" class=BTN_PRIMARY prop:disabled=move || busy.get() on:click=finalize>
                                {move || if busy.get() { "Finalizing\u{2026}" } else { "Sign and finalize" }}
                            </button>
                            <button type="button" class=BTN on:click=move |_| attest_open.set(false)>"Not yet"</button>
                        </div>
                    </section>
                </Show>
                {move || message.get().map(|text| view! { <p class=ERRMSG role="alert">{text}</p> })}
            </div>
        </div>
    }
}

fn method_pill(method: CaseNoteInteractionType) -> &'static str {
    CONTACT_METHODS
        .iter()
        .find(|(value, _)| *value == method)
        .map(|(_, label)| *label)
        .unwrap_or_else(|| method.label())
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn sentence_list(labels: Vec<&str>) -> String {
    let joined = labels
        .iter()
        .enumerate()
        .map(|(i, label)| if i == 0 { label.to_string() } else { label.to_lowercase() })
        .collect::<Vec<_>>()
        .join(", ");
    if joined.is_empty() {
        "Not recorded".to_string()
    } else {
        joined
    }
}

fn when_label(draft: &CaseNoteDraftInput, total_minutes: Option<i32>) -> String {
    let day = match date_parts(&draft.activity_date) {
        Some((month, day, _)) => format!("{month} {day}"),
        None => "Date not recorded".to_string(),
    };
    let mut out = if draft.start_time.is_empty() {
        day
    } else {
        format!("{day}, {}", clock_label(&format!("{} {}", draft.activity_date, draft.start_time)))
    };
    if let Some(minutes) = total_minutes
        .or(draft.total_minutes)
        .filter(|minutes| (1..=MAX_DURATION_MINUTES).contains(minutes))
    {
        out.push_str(&format!(" · {minutes} min"));
    }
    out
}

fn narrative_view(text: &str) -> AnyView {
    let mut blocks: Vec<(Option<String>, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if NARRATIVE_PROMPTS.contains(&trimmed) {
            blocks.push((Some(trimmed.to_string()), Vec::new()));
        } else if trimmed.is_empty() {
            if blocks.last().is_some_and(|(_, lines)| !lines.is_empty()) {
                blocks.push((None, Vec::new()));
            }
        } else if let Some((_, lines)) = blocks.last_mut() {
            lines.push(trimmed.to_string());
        } else {
            blocks.push((None, vec![trimmed.to_string()]));
        }
    }
    blocks
        .into_iter()
        .filter(|(heading, lines)| heading.is_some() || !lines.is_empty())
        .map(|(heading, lines)| {
            let answer = if lines.is_empty() && heading.is_some() {
                "Not answered.".to_string()
            } else {
                lines.join("\n")
            };
            view! {
                <p class="whitespace-pre-wrap">
                    {heading.map(|h| view! { <strong>{h}</strong>" " })}
                    {answer}
                </p>
            }
        })
        .collect_view()
        .into_any()
}

#[component]
fn NoteSummary(
    detail: CaseNoteDetail,
    #[prop(into)] client_name: String,
    #[prop(optional)] as_page: bool,
    #[prop(optional)] hide_follow_ups: bool,
) -> impl IntoView {
    let draft = detail.draft.clone();
    let heading = note_title(&draft, &client_name)
        .map(|title| capitalized(&title))
        .unwrap_or_else(|| "Case note".to_string());
    let method_status = match (draft.primary_interaction, draft.contact_status) {
        (Some(method), Some(status)) => format!("{} · {}", method_pill(method), status.label()),
        (Some(method), None) => method_pill(method).to_string(),
        (None, Some(status)) => status.label().to_string(),
        (None, None) => "Not recorded".to_string(),
    };
    let participants = sentence_list(draft.participants.iter().map(|p| p.label()).collect());
    let purposes = sentence_list(draft.service_areas.iter().map(|a| a.label()).collect());
    let pill = match detail.state {
        CaseNoteState::Finalized => view! { <StatusPill label="Finalized" tone=Tone::Green icon_kind=Icon::Check /> }.into_any(),
        other => view! { <StatusPill label=other.label() tone=Tone::Sand /> }.into_any(),
    };
    let late = (!draft.delayed_entry_reason.is_empty()).then(|| draft.delayed_entry_reason.clone());
    let follow_ups = draft.follow_ups.clone();
    let has_follow_ups = !hide_follow_ups && !follow_ups.is_empty();
    let mut byline = format!("By {} · Entered {}.", detail.author, long_date(&detail.created_at));
    if detail.state == CaseNoteState::Finalized {
        byline.push_str(" To correct it, add an addendum.");
    }
    view! {
        <section class=format!("{CARD} px-[22px] pt-[18px] pb-[22px]") aria-labelledby="s-note">
            <div class=CARD_HEAD>
                {if as_page {
                    view! { <h1 id="s-note" class=format!("{SERIF_H2} min-w-0 flex-1")>{heading}</h1> }.into_any()
                } else {
                    view! { <h2 id="s-note" class=format!("{SERIF_H2} min-w-0 flex-1")>{heading}</h2> }.into_any()
                }}
                {pill}
            </div>
            <dl class="mt-3.5 grid grid-cols-[repeat(auto-fit,minmax(160px,1fr))] gap-x-[18px] gap-y-2.5 text-[14.5px]">
                <div><dt class=format!("text-[13.5px] {MUTED}")>"When"</dt><dd class="font-semibold">{when_label(&draft, detail.total_minutes)}</dd></div>
                <div><dt class=format!("text-[13.5px] {MUTED}")>"Method and status"</dt><dd class="font-semibold">{method_status}</dd></div>
                <div><dt class=format!("text-[13.5px] {MUTED}")>"Who took part"</dt><dd class="font-semibold">{participants}</dd></div>
                <div><dt class=format!("text-[13.5px] {MUTED}")>"Purpose"</dt><dd class="font-semibold">{purposes}</dd></div>
            </dl>
            {late.map(|reason| view! {
                <p class=format!("mt-3 text-[13.5px] {MUTED}")>"Written late because: " {reason}</p>
            })}
            <div class="mt-3.5 flex flex-col gap-2.5 border-t border-sand-300 pt-3.5">
                {narrative_view(&draft.narrative)}
            </div>
            <Show when=move || has_follow_ups>
                <div class="mt-3.5 border-t border-sand-300 pt-3.5">
                    <h3 class="text-[15px] font-bold">"Follow-up"</h3>
                    <ul class="mt-1 flex flex-col gap-1 text-[14.5px]">
                        {follow_ups.iter().map(|f| view! {
                            <li>
                                <span class="font-semibold">{f.title.clone()}</span>
                                <span class=MUTED>{format!(" · {} · due {}", f.assignee_name, short_stamp(&f.due_on))}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                </div>
            </Show>
            <p class=format!("mt-3.5 text-[13.5px] {MUTED}")>
                {byline}
            </p>
        </section>
    }
}

#[component]
fn NoteConfirmation(detail: CaseNoteDetail, context: CaseNoteContext) -> impl IntoView {
    let case_href = format!("/cases?case={}", detail.case_id);
    let plan_href = format!("{}#{CASE_PLAN_ANCHOR}", CaseTab::Overview.href(&detail.case_id));
    let new_href = format!("/cases/{}/notes/new", detail.case_id);
    let saved_at = clock_label(&detail.finalized_at);
    let tasks = detail
        .draft
        .follow_ups
        .iter()
        .filter(|f| !f.case_plan_action_id.is_empty())
        .cloned()
        .collect::<Vec<_>>();
    let task_cards = tasks
        .into_iter()
        .map(|task| {
            let plan_href = plan_href.clone();
            view! {
                <section class=format!("{} px-[22px] pt-[18px] pb-5", CARD.replace("border-slate-800", "border-peach-200")) aria-label="Task added to the Approved case plan">
                    <div class=CARD_HEAD>
                        <h2 class=format!("{SERIF_H2} min-w-0 flex-1")>"Task added to the Approved case plan"</h2>
                        <StatusPill label="Created" tone=Tone::Green icon_kind=Icon::Check />
                    </div>
                    <div class="mt-3.5 flex flex-wrap items-center justify-between gap-x-4 gap-y-2.5">
                        <div>
                            <p class="font-bold">{task.title.clone()}</p>
                            <p class=format!("text-[13.5px] {MUTED}")>
                                {format!("Assigned to {} · Due {} · From this note", task.assignee_name, short_stamp(&task.due_on))}
                            </p>
                        </div>
                        <a class=BTN_SM href=plan_href>"View in case plan"</a>
                    </div>
                </section>
            }
        })
        .collect_view();
    view! {
        <div class="mx-auto flex max-w-[980px] flex-col gap-[18px]">
            <A href=case_href.clone() attr:class="inline-flex min-h-8 items-center gap-1.5 text-[13.5px] font-semibold text-slate-400 no-underline hover:text-slate-200">
                {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                {context.case_name.clone()}
            </A>
            <div role="status" class="flex items-start gap-3.5 rounded-card border border-ok-200 bg-ok-25 px-[22px] py-5">
                <span class="inline-flex h-11 w-11 flex-none items-center justify-center rounded-full bg-ok-700 text-white">
                    {icon(Icon::Check, "h-4 w-4 flex-none")}
                </span>
                <div class="min-w-0 flex-1">
                    <h1 class="font-serif text-[26px] font-semibold text-slate-200">"Case note finalized"</h1>
                    <p class="mt-0.5">{format!("Saved to Case notes at {saved_at}. Volunteers on this case can see it now.")}</p>
                </div>
            </div>
            {task_cards}
            <NoteSummary detail=detail.clone() client_name=context.client_name.clone() hide_follow_ups=true />
            <div class="flex flex-wrap gap-2">
                <A href=case_href attr:class=BTN_PRIMARY>"Back to Overview"</A>
                <a class=BTN href=new_href rel="external">
                    {icon(Icon::Plus, "h-4 w-4 flex-none")}
                    "Add another note"
                </a>
            </div>
        </div>
    }
}

#[component]
fn CaseNoteRecord(
    note: RwSignal<Option<CaseNoteDetail>>,
    can_add: bool,
    reload: RwSignal<u32>,
    #[prop(into)] client_name: String,
    #[prop(into)] case_name: String,
    accepts_changes: bool,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let client_name = StoredValue::new(client_name);
    let case_name = StoredValue::new(case_name);
    let busy = RwSignal::new(false);
    let message = RwSignal::new(None::<String>);
    let addendum_errors = RwSignal::new(Vec::<CaseNoteValidationError>::new());
    let addendum_busy = RwSignal::new(false);
    let addendum_message = RwSignal::new(None::<String>);
    let addendum_input = RwSignal::new(empty_addendum(
        state
            .current_user_summary
            .get_untracked()
            .map(|user| user.full_name())
            .unwrap_or_default(),
    ));

    let current_user_id = move || state.current_user_summary.get().map(|user| user.id);
    let is_admin_visible_draft = move || {
        note.get().is_some_and(|detail| {
            detail.state == CaseNoteState::Draft
                && detail.content_revealed
                && current_user_id().as_deref() != Some(detail.author_user_id.as_str())
                && state.has_operations_admin_permissions()
        })
    };
    let is_redacted_admin_draft = move || {
        note.get().is_some_and(|detail| {
            detail.state == CaseNoteState::Draft
                && !detail.content_revealed
                && state.has_operations_admin_permissions()
        })
    };

    let inspect_draft = move |_| {
        if busy.get_untracked() || !is_redacted_admin_draft() {
            return;
        }
        let Some(note_id) = note.get_untracked().map(|detail| detail.id) else {
            return;
        };
        busy.set(true);
        message.set(None);
        spawn_local(async move {
            match admin_inspect_case_note_draft(note_id).await {
                Ok(inspected) => {
                    note.set(Some(inspected));
                    message.set(Some(
                        "Draft inspection recorded in the audit log.".to_string(),
                    ));
                }
                Err(err) => message.set(Some(err_text(err))),
            }
            busy.set(false);
        });
    };

    let on_added = Callback::new(move |_| {
        let signature_name = state
            .current_user_summary
            .get_untracked()
            .map(|user| user.full_name())
            .unwrap_or_default();
        addendum_input.set(empty_addendum(signature_name));
        reload.update(|n| *n += 1);
    });

    let content = move || {
        let Some(detail) = note.get() else {
            return ().into_any();
        };
        let back_href = format!("/cases?case={}", detail.case_id);
        let as_summary = detail.state == CaseNoteState::Finalized && detail.form_version >= 2;
        let byline = match detail.state {
            CaseNoteState::Finalized => format!(
                "By {} · finalized {} · signed {}",
                detail.author,
                short_stamp(&detail.finalized_at),
                detail.signature_name
            ),
            CaseNoteState::Discarded => {
                format!("By {} · discarded {}", detail.author, short_stamp(&detail.discarded_at))
            }
            CaseNoteState::Draft => {
                format!("By {} · last edited {}", detail.author, short_stamp(&detail.updated_at))
            }
            CaseNoteState::Legacy => {
                format!("By {} · created {}", detail.author, short_stamp(&detail.created_at))
            }
        };
        let title = match detail.state {
            CaseNoteState::Discarded => "Discarded draft",
            CaseNoteState::Draft => "Draft case note",
            CaseNoteState::Legacy => "Legacy case note",
            CaseNoteState::Finalized => "Case note",
        };
        let state_label = detail.state.label();
        let header = view! {
            <div class="flex flex-col gap-3">
                <A href=back_href attr:class="inline-flex min-h-8 items-center gap-1.5 self-start text-[13.5px] font-semibold text-slate-400 no-underline hover:text-slate-200">
                    {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                    {case_name.get_value()}
                </A>
                {(!as_summary).then(|| view! {
                    <div>
                        <div class="flex flex-wrap items-center gap-3">
                            <h1 class=SERIF_H1>{title}</h1>
                            <StatusPill label=state_label tone=Tone::Sand />
                        </div>
                        <p class=format!("mt-1 text-[13.5px] {MUTED}")>{byline}</p>
                    </div>
                })}
            </div>
        };

        let body = if is_redacted_admin_draft() {
            view! {
                <div class="rounded-2xl border border-caution-300 bg-caution-50 px-[18px] py-4 text-[14.5px] text-caution-800">
                    <p>"This is another user's draft. Content remains hidden until you explicitly inspect it, which writes an audit event."</p>
                    <button type="button" prop:disabled=move || busy.get() on:click=inspect_draft class=format!("{BTN_SM} mt-3")>"Inspect draft and record audit"</button>
                </div>
            }
            .into_any()
        } else if is_admin_visible_draft() {
            view! {
                <div class="flex flex-col gap-4">
                    <p class="rounded-xl border border-sand-300 bg-sand-50 px-3 py-2 text-[14px] text-ink-600">"Read-only administrative inspection; the author remains the only editor."</p>
                    <NoteContent detail=detail.clone() client_name=client_name.get_value() />
                </div>
            }
            .into_any()
        } else if detail.state == CaseNoteState::Discarded {
            view! {
                <section class=PANEL_CLASS>
                    <p class=format!("text-[14.5px] {MUTED}")>"Draft content was removed. Its identity, author, lifecycle time, and audit history are preserved."</p>
                </section>
            }
            .into_any()
        } else if detail.state == CaseNoteState::Draft
            && detail.content_revealed
            && current_user_id().as_deref() == Some(detail.author_user_id.as_str())
        {
            let reason = if accepts_changes {
                "You can no longer add notes on this case, so this draft can't be finished."
            } else {
                "This case no longer accepts changes, so this draft can't be finished."
            };
            view! {
                <div class="flex flex-col gap-[18px]">
                    <p role="note" class="rounded-2xl border border-caution-300 bg-caution-50 px-[18px] py-3 text-[14.5px] text-caution-800">{reason}</p>
                    <NoteContent detail=detail.clone() client_name=client_name.get_value() />
                </div>
            }
            .into_any()
        } else if detail.state == CaseNoteState::Draft {
            view! {
                <section class=PANEL_CLASS>
                    <p class=format!("text-[14.5px] {MUTED}")>"Only the author can open this draft."</p>
                </section>
            }
            .into_any()
        } else {
            let legacy = detail.state == CaseNoteState::Legacy;
            let addendum_note_id = detail.id.clone();
            view! {
                <div class="flex flex-col gap-[18px]">
                    {if legacy {
                        view! {
                            <section class=PANEL_CLASS>
                                <h2 class=SERIF_H2>"Legacy shared note"</h2>
                                <p class="mt-3 whitespace-pre-wrap text-[14.5px]">{value_or_placeholder(detail.legacy_body.clone())}</p>
                            </section>
                        }
                        .into_any()
                    } else {
                        view! { <NoteContent detail=detail.clone() client_name=client_name.get_value() as_page=true /> }.into_any()
                    }}
                    <section class=PANEL_CLASS aria-labelledby="n-addenda">
                        <div class=CARD_HEAD>
                            <h2 id="n-addenda" class=SERIF_H2>"Addenda"</h2>
                            <span class=format!("text-[13.5px] {MUTED}")>"Corrections and later facts"</span>
                        </div>
                        <div class="mt-3.5 flex flex-col gap-3"><AddendaList note=detail.clone() /></div>
                    </section>
                    <Show when=move || can_add>
                        <AddendumForm note_id=addendum_note_id.clone() input=addendum_input errors=addendum_errors busy=addendum_busy message=addendum_message on_added=on_added />
                    </Show>
                    <FiledRecordPanel note_id=detail.id.clone() case_id=detail.case_id.clone() can_file=can_add />
                </div>
            }
            .into_any()
        };

        view! {
            <div class="mx-auto flex max-w-[980px] flex-col gap-[18px]">
                {header}
                {body}
                <Show when=move || message.get().is_some()>
                    <p class=SAVED role="status">{move || message.get().unwrap_or_default()}</p>
                </Show>
            </div>
        }
        .into_any()
    };

    content
}

#[component]
fn NoteContent(
    detail: CaseNoteDetail,
    client_name: String,
    #[prop(optional)] as_page: bool,
) -> impl IntoView {
    if detail.form_version >= 2 {
        view! { <NoteSummary detail=detail client_name=client_name as_page=as_page /> }.into_any()
    } else {
        view! { <StructuredNoteReadOnly draft=detail.draft.clone() total_minutes=detail.total_minutes /> }
            .into_any()
    }
}

#[component]
pub fn CaseNotePage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let params = use_params_map();
    let case_id = StoredValue::new(params.read_untracked().get("case_id").unwrap_or_default());
    let route_note = StoredValue::new(params.read_untracked().get("note_id"));
    let phase = RwSignal::new(Phase::Loading);
    let note = RwSignal::new(None::<CaseNoteDetail>);
    let context = RwSignal::new(CaseNoteContext::default());
    let can_add = RwSignal::new(false);
    let accepts_changes = RwSignal::new(true);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        if !state.is_authenticated() {
            return;
        }
        reload.track();
        let route_case = case_id.get_value();
        let note_id = route_note.get_value();
        let viewer = state
            .current_user_summary
            .get_untracked()
            .map(|user| user.id)
            .unwrap_or_default();
        spawn_local(async move {
            let access = case_note_access(route_case.clone()).await.unwrap_or_default();
            if !access.can_view {
                phase.set(Phase::Missing);
                return;
            }
            let writable = access.can_add && access.accepts_changes;
            can_add.set(writable);
            accepts_changes.set(access.accepts_changes);
            if let Ok(found) = load_case_note_context(route_case.clone()).await {
                context.set(found);
            }
            let Some(note_id) = note_id else {
                phase.set(if writable {
                    Phase::Edit(None)
                } else if access.can_add {
                    Phase::Closed
                } else {
                    Phase::Missing
                });
                return;
            };
            match load_case_note(note_id).await {
                Ok(Some(detail)) if detail.case_id == route_case => {
                    let own_draft = detail.state == CaseNoteState::Draft
                        && detail.content_revealed
                        && detail.author_user_id == viewer;
                    if own_draft && writable {
                        phase.set(Phase::Edit(Some(detail)));
                    } else {
                        note.set(Some(detail));
                        phase.set(Phase::Record);
                    }
                }
                _ => phase.set(Phase::Missing),
            }
        });
    });

    let on_finalized = Callback::new(move |detail: CaseNoteDetail| {
        phase.set(Phase::Confirmed(detail));
        scroll_to_top();
    });

    let body = move || match phase.get() {
        Phase::Loading => view! { <Loading label="Loading case note\u{2026}" /> }.into_any(),
        Phase::Missing => {
            view! { <p class="text-sm text-slate-400">"Case note not found."</p> }.into_any()
        }
        Phase::Closed => view! {
            <p class="text-sm text-slate-400">"This case no longer accepts changes, so new case notes can't be added."</p>
        }
        .into_any(),
        Phase::Edit(initial) => view! {
            <CaseNoteEditor
                case_id=case_id.get_value()
                initial=initial
                context=context.get_untracked()
                on_finalized=on_finalized
            />
        }
        .into_any(),
        Phase::Record => view! {
            <CaseNoteRecord
                note=note
                can_add=can_add.get_untracked()
                reload=reload
                client_name=context.get_untracked().client_name
                case_name=context.get_untracked().case_name
                accepts_changes=accepts_changes.get_untracked()
            />
        }
        .into_any(),
        Phase::Confirmed(detail) => view! {
            <NoteConfirmation detail=detail context=context.get_untracked() />
        }
        .into_any(),
    };

    require_login(state, move || {
        view! {
            <Layout title="Case note".to_string() hide_heading=true>
                <div class="mx-auto max-w-[1440px]">{body}</div>
            </Layout>
        }
        .into_any()
    })
}
