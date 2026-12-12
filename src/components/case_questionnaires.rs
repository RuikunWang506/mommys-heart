use std::collections::BTreeMap;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;

use crate::components::design::{icon, Icon, StatusPill, Tone};
use crate::components::questionnaire_draft::DraftSaver;
use crate::helpers::case_questionnaires::{
    american_separator, answered_but_not_required, answers_for, followups_for_answers, is_complete,
    required_followups, first_answer_error, open_markers, CaseQuestionnaire, OptionHelp, QuestionnaireBlock,
    QuestionnaireInput, QuestionnaireQuestion, GENERAL_QUESTIONNAIRE,
};
use crate::server_fns::case_properties::{self, CaseProperty};
use crate::server_fns::contacts::search_active_contacts;
use crate::server_fns::err_text;
use crate::server_fns::organizations::search_active_organizations;

const INPUT_CLASS: &str = "mt-1 w-full rounded-xl border border-slate-700 bg-slate-900 px-3 py-2.5 text-sm text-slate-100 placeholder:text-slate-500 focus:border-primary-500 focus:outline-none focus:ring-2 focus:ring-primary-500/30";

#[component]
pub fn CaseQuestionnaires(
    case_id: String,
    properties: Vec<CaseProperty>,
    can_complete: bool,
    on_saved: Callback<()>,
    #[prop(optional)] markers: BTreeMap<String, String>,
) -> impl IntoView {
    let markers = StoredValue::new(markers);
    let general_complete = is_complete(&properties, &GENERAL_QUESTIONNAIRE);
    let followups = required_followups(&properties);
    let active_followups = followups
        .iter()
        .filter(|required| !is_complete(&properties, required.questionnaire))
        .copied()
        .collect::<Vec<_>>();
    let completed_followups = followups
        .iter()
        .filter(|required| is_complete(&properties, required.questionnaire))
        .copied()
        .collect::<Vec<_>>();

    let active_views = active_followups
        .into_iter()
        .map(|required| {
            questionnaire_card(
                case_id.clone(),
                required.questionnaire,
                Some(required.reason),
                &properties,
                can_complete,
                on_saved,
                markers,
            )
        })
        .collect_view();

    let active_count = if general_complete {
        followups
            .iter()
            .filter(|required| !is_complete(&properties, required.questionnaire))
            .count()
    } else {
        1
    };

    let active_tasks = if general_complete {
        if active_count == 0 {
            view! {
                <div class="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-4 py-3">
                    <p class="text-sm font-medium text-emerald-300">"No active intake tasks"</p>
                    <p class="mt-1 text-xs text-emerald-200/70">
                        "The currently required questionnaires are complete."
                    </p>
                </div>
            }
            .into_any()
        } else {
            view! { <div class="space-y-4">{active_views}</div> }.into_any()
        }
    } else {
        questionnaire_card(
            case_id.clone(),
            &GENERAL_QUESTIONNAIRE,
            None,
            &properties,
            can_complete,
            on_saved,
            markers,
        )
    };

    let mut completed_views = Vec::new();
    if general_complete {
        completed_views.push(questionnaire_card(
            case_id.clone(),
            &GENERAL_QUESTIONNAIRE,
            None,
            &properties,
            can_complete,
            on_saved,
            markers,
        ));
    }
    completed_views.extend(completed_followups.into_iter().map(|required| {
        questionnaire_card(
            case_id.clone(),
            required.questionnaire,
            Some(required.reason),
            &properties,
            can_complete,
            on_saved,
            markers,
        )
    }));
    // Answers whose trigger was later retracted. Shown read-only so the work
    // stays visible and auditable instead of disappearing from every screen;
    // the server refuses to save a follow-up the intake no longer requires.
    completed_views.extend(answered_but_not_required(&properties).into_iter().map(
        |questionnaire| {
            questionnaire_card(
                case_id.clone(),
                questionnaire,
                Some("No longer required by the current general intake answers."),
                &properties,
                false,
                on_saved,
                markers,
            )
        },
    ));
    let has_completed = !completed_views.is_empty();
    let completed_section = if has_completed {
        view! {
            <section>
                <div class="mb-3">
                    <h2 class="text-lg font-semibold text-slate-100">"Completed questionnaires"</h2>
                    <p class="mt-1 text-sm text-slate-500">
                        "Review or update previously submitted intake answers."
                    </p>
                </div>
                <div class="space-y-4 rounded-card border border-slate-800 bg-slate-900 shadow-card p-4">
                    {completed_views}
                </div>
            </section>
        }
        .into_any()
    } else {
        ().into_any()
    };

    view! {
        <div class="space-y-6">
            <section>
                <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <h2 class="text-lg font-semibold text-slate-100">"Active intake tasks"</h2>
                        <p class="mt-1 text-sm text-slate-500">
                            "Complete these forms to move the intake forward."
                        </p>
                    </div>
                    <A
                        href="/intake-preview"
                        attr:class="ml-auto text-sm font-medium text-primary-400 hover:text-primary-300"
                    >
                        "Preview all questions"
                    </A>
                    <span class=if active_count == 0 {
                        "rounded-full bg-emerald-500/15 px-2.5 py-1 text-xs font-medium text-emerald-300 ring-1 ring-emerald-500/30"
                    } else {
                        "rounded-full bg-amber-500/15 px-2.5 py-1 text-xs font-medium text-amber-300 ring-1 ring-amber-500/30"
                    }>
                        {format!("{active_count} active")}
                    </span>
                </div>
                <div class="rounded-card border border-amber-500/30 bg-slate-900 shadow-card p-4">
                    {active_tasks}
                </div>
            </section>

            {completed_section}
        </div>
    }
}

pub fn intake_status(properties: &[CaseProperty]) -> (usize, String) {
    let general_complete = is_complete(properties, &GENERAL_QUESTIONNAIRE);
    let active_count = if general_complete {
        required_followups(properties)
            .iter()
            .filter(|required| !is_complete(properties, required.questionnaire))
            .count()
    } else {
        1
    };
    let summary = if !general_complete {
        "Complete the general intake questionnaire to identify any follow-up work.".to_string()
    } else if active_count == 0 {
        "All currently required intake questionnaires are complete.".to_string()
    } else if active_count == 1 {
        "One follow-up questionnaire needs attention.".to_string()
    } else {
        format!("{active_count} follow-up questionnaires need attention.")
    };
    (active_count, summary)
}

#[component]
pub fn CaseIntakeTaskSummary(case_id: String, properties: Vec<CaseProperty>) -> impl IntoView {
    let (active_count, summary) = intake_status(&properties);
    let href = format!("/cases/{case_id}/intake");

    view! {
        <section>
            <div class="mb-3">
                <h2 class="text-lg font-semibold text-slate-100">"Active tasks"</h2>
                <p class="mt-1 text-sm text-slate-500">"Work that needs attention on this case."</p>
            </div>
            <div class="rounded-card border border-amber-500/30 bg-slate-900 shadow-card p-4">
                <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                    <div>
                        <div class="flex flex-wrap items-center gap-2">
                            <h3 class="text-sm font-semibold text-slate-100">"Case intake"</h3>
                            <span class=if active_count == 0 {
                                "rounded-full bg-emerald-500/15 px-2 py-0.5 text-xs font-medium text-emerald-300"
                            } else {
                                "rounded-full bg-amber-500/15 px-2 py-0.5 text-xs font-medium text-amber-300"
                            }>
                                {if active_count == 0 {
                                    "Complete".to_string()
                                } else {
                                    format!("{active_count} active")
                                }}
                            </span>
                        </div>
                        <p class="mt-1 text-sm text-slate-400">{summary}</p>
                    </div>
                    <A
                        href=href
                        attr:class="shrink-0 rounded-full bg-primary-500 px-4 py-2 text-center text-sm font-semibold text-white hover:bg-primary-600"
                    >
                        "Open intake"
                    </A>
                </div>
            </div>
        </section>
    }
}

pub(crate) fn prefill_from_signup(
    case_sv: StoredValue<String>,
    answers: RwSignal<BTreeMap<String, String>>,
    ignore_next_change: RwSignal<bool>,
    prefill_note: RwSignal<String>,
) {
    spawn_local(async move {
        let signup = match case_properties::general_intake_prefill(case_sv.get_value()).await {
            Ok(signup) => signup,
            Err(e) => {
                let _ = prefill_note.try_set(format!(
                    "Could not load the client's signup details: {}",
                    err_text(e)
                ));
                return;
            }
        };
        let Some(mut values) = answers.try_get_untracked() else {
            return;
        };
        let mut filled_any = false;
        for (key, value) in signup {
            let entry = values.entry(key).or_default();
            if entry.trim().is_empty() {
                *entry = value;
                filled_any = true;
            }
        }
        if filled_any {
            ignore_next_change.set(true);
            prefill_note.set(
                "Some answers were filled in from the client's signup. Check them before submitting."
                    .to_string(),
            );
            answers.set(values);
        }
    });
}

fn questionnaire_card(
    case_id: String,
    questionnaire: &'static CaseQuestionnaire,
    reason: Option<&'static str>,
    properties: &[CaseProperty],
    can_complete: bool,
    on_saved: Callback<()>,
    markers: StoredValue<BTreeMap<String, String>>,
) -> AnyView {
    let complete = is_complete(properties, questionnaire);
    let answers = RwSignal::new(answers_for(properties, questionnaire));
    let card_markers = StoredValue::new(if questionnaire.slug == GENERAL_QUESTIONNAIRE.slug {
        answers.with_untracked(|values| {
            markers.with_value(|marked| open_markers(questionnaire, values, marked))
        })
    } else {
        BTreeMap::new()
    });
    let marked_summary = (complete && card_markers.with_value(|marked| !marked.is_empty())).then(|| {
        let labels = answers.with_untracked(|values| questionnaire.visible_fields(values));
        view! {
            <div class="mt-2">
                <p class="text-xs font-semibold text-slate-400">"Marked answers"</p>
                <ul class="mt-1 flex flex-wrap gap-1.5">
                    {labels
                        .into_iter()
                        .filter_map(|field| {
                            card_markers
                                .with_value(|marked| marked.get(&field.key).cloned())
                                .map(|marker| view! {
                                    <li class="max-w-full">
                                        <span class=format!(
                                            "inline-block max-w-full rounded-xl px-2 text-[12px] font-semibold leading-5 {}",
                                            Tone::Sand.classes(),
                                        )>
                                            {format!("{}: {marker}", field.label)}
                                        </span>
                                    </li>
                                })
                        })
                        .collect_view()}
                </ul>
            </div>
        }
    });
    let expanded = RwSignal::new(!complete);
    let pending = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let case_sv = StoredValue::new(case_id);

    let autosaves = !complete && can_complete;
    let draft = DraftSaver::new(case_sv, questionnaire.slug, answers, pending);
    let ignore_next_change = RwSignal::new(false);
    let prefill_note = RwSignal::new(String::new());
    let nothing_saved_yet = answers.with_untracked(|values| values.is_empty());

    if autosaves && nothing_saved_yet && questionnaire.slug == GENERAL_QUESTIONNAIRE.slug {
        prefill_from_signup(case_sv, answers, ignore_next_change, prefill_note);
    }

    if autosaves {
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
    }

    Effect::new(move |previous: Option<()>| {
        answers.track();
        if previous.is_none() || !autosaves {
            return;
        }
        if ignore_next_change.get_untracked() {
            ignore_next_change.set(false);
            return;
        }
        draft.schedule();
    });

    let save = move || {
        if pending.get_untracked() || draft.saving.get_untracked() {
            return;
        }
        let submitted = answers.get_untracked();
        if let Err(message) = markers.with_value(|marked| {
            let none = BTreeMap::new();
            let marked = if questionnaire.slug == GENERAL_QUESTIONNAIRE.slug { marked } else { &none };
            first_answer_error(questionnaire, &submitted, marked)
        }) {
            error.set(message);
            return;
        }

        draft.generation.update(|value| *value += 1);
        pending.set(true);
        error.set(String::new());
        spawn_local(async move {
            match case_properties::save_case_questionnaire(
                case_sv.get_value(),
                questionnaire.slug.to_string(),
                submitted,
            )
            .await
            {
                Ok(()) => {
                    let _ = draft.dirty.try_set(false);
                    let _ = pending.try_set(false);
                    let _ = expanded.try_set(false);
                    on_saved.run(());
                }
                Err(server_error) => {
                    let _ = pending.try_set(false);
                    let _ = error.try_set(err_text(server_error));
                }
            }
        });
    };

    // Built once; each block shows or hides itself reactively. Rebuilding the
    // list on every answer change would recreate the inputs while they are
    // being typed into.
    let questions = questionnaire
        .blocks
        .iter()
        .map(|block| {
            let block = *block;
            let rendered = block_view(block, answers, card_markers);
            let hidden = move || {
                if answers.with(|values| block.show_when.holds(values)) {
                    ""
                } else {
                    "hidden"
                }
            };
            view! { <div class=hidden>{rendered}</div> }.into_any()
        })
        .collect::<Vec<_>>();

    let trigger_preview = (questionnaire.slug == GENERAL_QUESTIONNAIRE.slug).then(|| {
        view! {
            <div class="rounded-lg border border-sky-500/30 bg-sky-500/10 p-3">
                <h4 class="text-sm font-semibold text-sky-200">"This intake will create"</h4>
                {move || {
                    let triggered = followups_for_answers(&answers.get());
                    if triggered.is_empty() {
                        return view! {
                            <p class="mt-1 text-xs text-sky-200/70">
                                "No additional forms based on the answers selected so far."
                            </p>
                        }
                            .into_any();
                    }
                    view! {
                        <ul class="mt-2 space-y-2">
                            {triggered
                                .into_iter()
                                .map(|required| view! {
                                    <li class="text-xs text-sky-100">
                                        <span class="font-semibold">{required.questionnaire.title}</span>
                                        <span class="block text-sky-200/70">{required.reason}</span>
                                    </li>
                                })
                                .collect_view()}
                        </ul>
                    }
                        .into_any()
                }}
            </div>
        }
    });

    view! {
        <article class="rounded-lg border border-slate-800 bg-slate-950 p-4">
            <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                    <div class="flex flex-wrap items-center gap-2">
                        <h3 class="text-sm font-semibold text-slate-100">{questionnaire.title}</h3>
                        <span class=if complete {
                            "rounded-full bg-emerald-500/15 px-2 py-0.5 text-xs font-medium text-emerald-300"
                        } else {
                            "rounded-full bg-amber-500/15 px-2 py-0.5 text-xs font-medium text-amber-300"
                        }>
                            {if complete { "Complete" } else { "Needed" }}
                        </span>
                    </div>
                    <p class="mt-1 text-xs text-slate-400">{questionnaire.description}</p>
                    {marked_summary}
                    {reason.map(|text| view! {
                        <p class="mt-2 text-xs font-medium text-amber-300">{text}</p>
                    })}
                </div>
                {if complete && can_complete {
                    view! {
                        <button
                            type="button"
                            on:click=move |_| expanded.update(|open| *open = !*open)
                            class="shrink-0 rounded-full border border-slate-700 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800"
                        >
                            {move || if expanded.get() { "Close" } else { "Edit answers" }}
                        </button>
                    }
                        .into_any()
                } else {
                    ().into_any()
                }}
            </div>

            <form
                novalidate=questionnaire.slug == GENERAL_QUESTIONNAIRE.slug
                    && markers.with_value(|marked| !marked.is_empty())
                class=move || {
                    if expanded.get() && can_complete {
                        "mt-4 space-y-4 border-t border-slate-800 pt-4"
                    } else {
                        "hidden"
                    }
                }
                on:submit=move |event| {
                    event.prevent_default();
                    save();
                }
            >
                <Show when=move || !prefill_note.get().is_empty()>
                    <p class="text-xs text-slate-500">{move || prefill_note.get()}</p>
                </Show>
                {questions}
                {trigger_preview}
                <Show when=move || !error.get().is_empty()>
                    <p class="text-sm text-rose-300" role="alert">{move || error.get()}</p>
                </Show>
                <div class="flex flex-wrap items-center gap-3">
                    <button
                        type="submit"
                        prop:disabled=move || pending.get() || draft.saving.get()
                        class="rounded-full bg-primary-500 px-4 py-2 text-sm font-semibold text-white hover:bg-primary-600 disabled:cursor-not-allowed disabled:opacity-60"
                    >
                        {move || if pending.get() { "Saving\u{2026}" } else { "Submit questionnaire" }}
                    </button>
                    <span role="status" class="text-xs text-slate-500">{move || draft.status.get()}</span>
                </div>
            </form>

            <Show when=move || !can_complete && !complete>
                <p class="mt-3 text-xs text-slate-500">
                    "Add notes access is required to complete this questionnaire."
                </p>
            </Show>
        </article>
    }
    .into_any()
}

/// One display block: its heading and the questions and repeat groups currently
/// visible within it.
/// One display block: its heading, questions, and repeat groups.
///
/// Every control is built **once** and then shown or hidden by a `Show`, rather
/// than rebuilt from a reactive closure. Rebuilding on each answer change would
/// recreate the DOM nodes mid-typing, so the field being edited would lose focus
/// and drop characters.
fn block_view(
    block: QuestionnaireBlock,
    answers: RwSignal<BTreeMap<String, String>>,
    markers: StoredValue<BTreeMap<String, String>>,
) -> AnyView {
    let questions = block
        .questions
        .iter()
        .map(|question| {
            let question = *question;
            let control =
                question_control(question.key.to_string(), question.label.to_string(), question, answers, markers);
            let hidden = move || {
                if answers.with(|values| question.show_when.holds(values)) {
                    ""
                } else {
                    "hidden"
                }
            };
            view! { <div class=hidden>{control}</div> }.into_any()
        })
        .collect::<Vec<_>>();

    // Keyed on the entry index, so changing the count only adds or removes the
    // entries that actually changed: typing inside "Child 1" never rebuilds it.
    // This also avoids materialising every entry up to `max` on first render.
    let repeats = block
        .repeats
        .iter()
        .map(|repeat| {
            let repeat = *repeat;
            view! {
                <div class="space-y-3">
                    <For
                        each=move || 0..answers.with(|values| repeat.entries(values))
                        key=|index| *index
                        let:index
                    >
                        <fieldset class="rounded-lg border border-slate-800 bg-slate-900/40 p-3">
                            <legend class="px-1 text-xs font-semibold text-slate-300">
                                {format!("{} {}", repeat.noun, index + 1)}
                            </legend>
                            <div class="space-y-3">
                                {repeat
                                    .fields
                                    .iter()
                                    .map(|field| {
                                        let field = *field;
                                        let control = question_control(
                                            repeat.field_key(index, &field),
                                            repeat.field_label(index, &field),
                                            field,
                                            answers,
                                            markers,
                                        );
                                        let hidden = move || {
                                            if answers
                                                .with(|values| field.show_when.holds(values))
                                            {
                                                ""
                                            } else {
                                                "hidden"
                                            }
                                        };
                                        view! { <div class=hidden>{control}</div> }
                                    })
                                    .collect_view()}
                            </div>
                        </fieldset>
                    </For>
                </div>
            }
            .into_any()
        })
        .collect::<Vec<_>>();

    view! {
        <section class="space-y-4 border-t border-slate-800 pt-4 first:border-t-0 first:pt-0">
            <div>
                <h4 class="text-sm font-semibold text-slate-100">{block.title}</h4>
                <p class="mt-0.5 text-xs text-slate-500">{block.description}</p>
            </div>
            <div class="space-y-4">{questions}</div>
            <div class="space-y-3">{repeats}</div>
        </section>
    }
    .into_any()
}

/// A typeahead over the contact or organization directory that degrades to a
/// plain text box: intake volunteers may not hold the information-management
/// grant those searches require, and that must not block the form.
#[component]
fn DirectoryLookup(
    storage_key: String,
    question: QuestionnaireQuestion,
    answers: RwSignal<BTreeMap<String, String>>,
    organizations: bool,
    #[prop(default = None)] labelled_by: Option<String>,
    #[prop(optional, into)] invalid: MaybeProp<bool>,
) -> impl IntoView {
    let key = StoredValue::new(storage_key);
    let answer = move || answers.with(|values| values.get(&key.get_value()).cloned().unwrap_or_default());
    let set_answer = move |value: String| {
        answers.update(|values| {
            values.insert(key.get_value(), value);
        });
    };

    let required_now =
        move || question.required && answers.with(|values| question.show_when.holds(values));

    let results = RwSignal::new(Vec::<(String, String)>::new());
    let open = RwSignal::new(false);
    // Once a search is refused we stop asking and behave as a text field.
    let unavailable = RwSignal::new(false);
    let generation = RwSignal::new(0u32);

    let search = move |query: String| {
        if unavailable.get_untracked() || query.trim().len() < 2 {
            results.set(Vec::new());
            return;
        }
        generation.update(|value| *value += 1);
        let mine = generation.get_untracked();
        spawn_local(async move {
            let found = if organizations {
                search_active_organizations(query)
                    .await
                    .map(|list| list.into_iter().map(|o| (o.id, o.name)).collect::<Vec<_>>())
            } else {
                search_active_contacts(query)
                    .await
                    .map(|list| list.into_iter().map(|c| (c.id, c.label)).collect::<Vec<_>>())
            };
            match found {
                Ok(list) => {
                    if generation.get_untracked() == mine {
                        results.set(list);
                    }
                }
                // No access, or the lookup failed: fall back to free text.
                Err(_) => unavailable.set(true),
            }
        });
    };

    view! {
        <div class="relative">
            <input
                class=INPUT_CLASS
                required=required_now
                aria-labelledby=labelled_by
                aria-invalid=move || invalid.get().unwrap_or(false).then_some("true")
                prop:value=answer
                on:focus=move |_| open.set(true)
                on:blur=move |_| open.set(false)
                on:input=move |event| {
                    let value = event_target_value(&event);
                    set_answer(value.clone());
                    search(value);
                }
            />
            <Show when=move || open.get() && !results.get().is_empty()>
                <ul
                    data-directory-results
                    tabindex="-1"
                    class="absolute z-10 mt-1 max-h-48 w-full overflow-auto rounded-xl border border-slate-700 bg-slate-900 py-1 shadow-lg"
                >
                    {move || {
                        results
                            .get()
                            .into_iter()
                            .map(|(_, name)| {
                                let chosen = name.clone();
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class="block w-full px-3 py-1.5 text-left text-sm text-slate-200 hover:bg-slate-800"
                                            // mousedown fires before the input's
                                            // blur, so the pick is not lost.
                                            on:mousedown=move |event| {
                                                event.prevent_default();
                                                set_answer(chosen.clone());
                                                results.set(Vec::new());
                                                open.set(false);
                                            }
                                        >
                                            {name.clone()}
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()
                    }}
                </ul>
            </Show>
            <Show when=move || unavailable.get()>
                <p class="mt-1 text-xs text-slate-500">
                    "Directory search unavailable \u{2014} type the name instead."
                </p>
            </Show>
        </div>
    }
}

/// Checkboxes whose ticked values are stored as one comma-separated string.
#[component]
fn MultiSelectControl(
    storage_key: String,
    options: &'static [&'static str],
    answers: RwSignal<BTreeMap<String, String>>,
    #[prop(default = None)] labelled_by: Option<String>,
    #[prop(default = None)] error_id: Option<String>,
    #[prop(optional, into)] invalid: MaybeProp<bool>,
    #[prop(default = &[])] option_help: &'static [OptionHelp],
) -> impl IntoView {
    let key = StoredValue::new(storage_key);
    let error_id = StoredValue::new(error_id);
    let is_invalid = move || invalid.get().unwrap_or(false);
    let selected = move || {
        answers.with(|values| {
            values
                .get(&key.get_value())
                .map(|value| {
                    value
                        .split(american_separator())
                        .map(|part| part.trim().to_string())
                        .filter(|part| !part.is_empty())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    };
    let toggle = move |option: &'static str, on: bool| {
        let mut current = selected();
        current.retain(|value| value != option);
        if on {
            current.push(option.to_string());
        }
        answers.update(|values| {
            values.insert(key.get_value(), current.join(", "));
        });
    };

    let checkbox = move |option: &'static str, class: &'static str| {
        view! {
            <input
                type="checkbox"
                class=class
                aria-invalid=move || is_invalid().then_some("true")
                aria-describedby=move || is_invalid().then(|| error_id.get_value()).flatten()
                prop:checked=move || selected().iter().any(|value| value == option)
                on:change=move |event| toggle(option, event_target_checked(&event))
            />
        }
    };

    if !option_help.is_empty() {
        let helped = |option: &str| option_help.iter().find(|help| help.option == option);
        return view! {
            <div class="mt-1 flex flex-col gap-2.5" role="group" aria-labelledby=labelled_by>
                <ul class="grid gap-2.5 sm:grid-cols-2">
                    {options
                        .iter()
                        .filter_map(|option| helped(option))
                        .map(|help| {
                            let option = help.option;
                            let on = move || selected().iter().any(|value| value == option);
                            view! {
                                <li>
                                    <label class=move || {
                                        if on() {
                                            "flex min-h-11 items-start gap-3 rounded-[14px] border border-peach-300 bg-peach-100 px-4 py-3.5"
                                        } else {
                                            "flex min-h-11 items-start gap-3 rounded-[14px] border border-slate-700 bg-white px-4 py-3.5"
                                        }
                                    }>
                                        {checkbox(option, "mt-px h-[22px] w-[22px] flex-none accent-primary-600")}
                                        <span>
                                            <span class="block font-bold">{option}</span>
                                            <span class="block text-[13.5px] text-slate-500">{help.description}</span>
                                            {help.note.map(|note| view! {
                                                <span class="mt-1.5 flex items-start gap-1.5 rounded-lg border border-caution-300 bg-caution-50 px-2.5 py-2 text-[13.5px] text-caution-700">
                                                    {icon(Icon::Info, "mt-0.5 h-4 w-4 flex-none")}
                                                    <span>{note}</span>
                                                </span>
                                            })}
                                        </span>
                                    </label>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
                {options
                    .iter()
                    .filter(|option| helped(option).is_none())
                    .map(|option| {
                        let option = *option;
                        view! {
                            <label class="flex items-center gap-2.5">
                                {checkbox(option, "h-5 w-5 flex-none accent-primary-600")}
                                {option}
                            </label>
                        }
                    })
                    .collect_view()}
            </div>
        }
        .into_any();
    }

    view! {
        <div class="mt-1 grid gap-1.5 sm:grid-cols-2" role="group" aria-labelledby=labelled_by>
            {options
                .iter()
                .map(|option| {
                    let option = *option;
                    view! {
                        <label class="flex items-center gap-2 text-sm text-slate-300">
                            {checkbox(option, "h-4 w-4 rounded border-slate-700 bg-slate-950 text-primary-500")}
                            {option}
                        </label>
                    }
                })
                .collect_view()}
        </div>
    }
    .into_any()
}

/// A dropdown that reveals a free-text box when "Other" (or an unlisted stored
/// value) is in play.
#[component]
fn SelectOtherControl(
    storage_key: String,
    options: &'static [&'static str],
    question: QuestionnaireQuestion,
    answers: RwSignal<BTreeMap<String, String>>,
    #[prop(default = None)] labelled_by: Option<String>,
    #[prop(optional, into)] invalid: MaybeProp<bool>,
) -> impl IntoView {
    let key = StoredValue::new(storage_key);
    let answer = move || answers.with(|values| values.get(&key.get_value()).cloned().unwrap_or_default());
    let set_answer = move |value: String| {
        answers.update(|values| {
            values.insert(key.get_value(), value);
        });
    };
    let required_now =
        move || question.required && answers.with(|values| question.show_when.holds(values));

    // A stored value that is not one of the options is free text already.
    let is_other = move || {
        let current = answer();
        !current.is_empty() && !options.contains(&current.as_str())
    };
    let show_other = RwSignal::new(false);

    view! {
        <>
            <select
                class=INPUT_CLASS
                required=required_now
                aria-labelledby=labelled_by
                aria-invalid=move || invalid.get().unwrap_or(false).then_some("true")
                on:change=move |event| {
                    let value = event_target_value(&event);
                    if value == "Other" {
                        show_other.set(true);
                        set_answer(String::new());
                    } else {
                        show_other.set(false);
                        set_answer(value);
                    }
                }
            >
                <option value="">"Select an answer"</option>
                {options
                    .iter()
                    .map(|option| {
                        let option = *option;
                        view! {
                            <option value=option selected=move || answer() == option>{option}</option>
                        }
                    })
                    .collect_view()}
            </select>
            <Show when=move || show_other.get() || is_other()>
                <input
                    class=format!("{INPUT_CLASS} mt-2")
                    placeholder="Please specify"
                    prop:value=move || if is_other() { answer() } else { String::new() }
                    on:input=move |event| set_answer(event_target_value(&event))
                />
            </Show>
        </>
    }
}

#[derive(Clone)]
pub(crate) struct ControlAttrs {
    pub labelled_by: Option<String>,
    pub error_id: Option<String>,
    pub invalid: Signal<bool>,
    pub chips: bool,
    pub placeholder: &'static str,
}

impl ControlAttrs {
    fn plain() -> Self {
        Self {
            labelled_by: None,
            error_id: None,
            invalid: Signal::stored(false),
            chips: false,
            placeholder: "Select an answer",
        }
    }
}

/// One labelled question. `storage_key` is the question's key, or the indexed
/// key when the question is a field of a repeat group.
fn question_control(
    storage_key: String,
    label: String,
    question: QuestionnaireQuestion,
    answers: RwSignal<BTreeMap<String, String>>,
    markers: StoredValue<BTreeMap<String, String>>,
) -> AnyView {
    let key = StoredValue::new(storage_key.clone());
    let marker = move || {
        let blank = answers.with(|values| {
            values
                .get(&key.get_value())
                .is_none_or(|value| value.trim().is_empty())
        });
        markers
            .with_value(|marked| marked.get(&key.get_value()).cloned())
            .filter(|_| blank)
    };
    let control = answer_control(storage_key, question, answers, ControlAttrs::plain());
    view! {
        <div>
            <label class="block text-sm font-medium text-slate-300">
                {label}
                {if question.required {
                    view! { <span class="text-rose-400" aria-hidden="true">" *"</span> }.into_any()
                } else {
                    view! { <span class="font-normal text-slate-500">" (optional)"</span> }.into_any()
                }}
                {move || marker().map(|marker| view! {
                    " "
                    <StatusPill label=marker tone=Tone::Sand small=true />
                })}
            </label>
            {question.help.map(|text| view! {
                <p class="mt-0.5 text-xs text-slate-500">{text}</p>
            })}
            {control}
        </div>
    }
    .into_any()
}

pub(crate) fn answer_control(
    storage_key: String,
    question: QuestionnaireQuestion,
    answers: RwSignal<BTreeMap<String, String>>,
    attrs: ControlAttrs,
) -> AnyView {
    let key = StoredValue::new(storage_key.clone());
    let answer = move || answers.with(|values| values.get(&key.get_value()).cloned().unwrap_or_default());
    let set_answer = move |value: String| {
        answers.update(|values| {
            values.insert(key.get_value(), value);
        });
    };
    // Only require what is visible: the browser refuses to submit a form with an
    // invalid `required` field, and cannot focus one inside a hidden container,
    // so a hidden-but-required field silently blocks the whole questionnaire.
    let required_now =
        move || question.required && answers.with(|values| question.show_when.holds(values));
    let ControlAttrs {
        labelled_by,
        error_id,
        invalid,
        chips,
        placeholder,
    } = attrs;
    let aria_invalid = move || invalid.get().then_some("true");
    let described_by = StoredValue::new(error_id);
    let aria_described = move || {
        if invalid.get() {
            described_by.get_value()
        } else {
            None
        }
    };

    let text_input = {
        let labelled_by = labelled_by.clone();
        move |kind: &'static str| {
            view! {
                <input
                    type=kind
                    class=INPUT_CLASS
                    required=required_now
                    aria-labelledby=labelled_by.clone()
                    aria-invalid=aria_invalid
                    aria-describedby=aria_described
                    prop:value=answer
                    on:input=move |event| set_answer(event_target_value(&event))
                />
            }
            .into_any()
        }
    };

    match question.input {
        QuestionnaireInput::Select(options) if chips => view! {
            <div class="flex flex-wrap gap-2">
                {options
                    .iter()
                    .map(|option| {
                        let option = *option;
                        let name = key.get_value();
                        let on = move || answer() == option;
                        view! {
                            <label class=move || {
                                if on() {
                                    "inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-full border border-peach-300 bg-peach-100 px-3.5 text-sm font-semibold text-peach-900"
                                } else {
                                    "inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-full border border-sand-500 bg-white px-3.5 text-sm font-semibold text-ink-600 hover:bg-sand-100"
                                }
                            }>
                                <input
                                    type="radio"
                                    name=name
                                    value=option
                                    class="h-4 w-4 accent-primary-600"
                                    aria-invalid=aria_invalid
                                    aria-describedby=aria_described
                                    prop:checked=on
                                    on:change=move |_| set_answer(option.to_string())
                                />
                                {option}
                            </label>
                        }
                    })
                    .collect_view()}
                <Show when=move || !answer().is_empty()>
                    <button
                        type="button"
                        class="min-h-10 px-1.5 text-[13.5px] font-semibold text-primary-700 underline underline-offset-2 hover:text-primary-800"
                        aria-label=format!("Clear the answer to {}", question.label)
                        on:click=move |event| {
                            use leptos::wasm_bindgen::JsCast;
                            let first_radio = event
                                .current_target()
                                .and_then(|target| target.dyn_into::<leptos::web_sys::Element>().ok())
                                .and_then(|button| button.parent_element())
                                .and_then(|group| group.query_selector("input[type=radio]").ok().flatten())
                                .and_then(|radio| radio.dyn_into::<leptos::web_sys::HtmlElement>().ok());
                            set_answer(String::new());
                            if let Some(radio) = first_radio {
                                let _ = radio.focus();
                            }
                        }
                    >
                        "Clear"
                    </button>
                </Show>
            </div>
        }
        .into_any(),
        QuestionnaireInput::Select(options) => view! {
            <select
                class=INPUT_CLASS
                required=required_now
                aria-labelledby=labelled_by.clone()
                aria-invalid=aria_invalid
                aria-describedby=aria_described
                on:change=move |event| set_answer(event_target_value(&event))
            >
                <option value="">{placeholder}</option>
                {options
                    .iter()
                    .map(|option| {
                        let option = *option;
                        view! {
                            <option value=option selected=move || answer() == option>{option}</option>
                        }
                    })
                    .collect_view()}
            </select>
        }
        .into_any(),
        QuestionnaireInput::SelectOther(options) => view! {
            <SelectOtherControl
                storage_key=storage_key.clone()
                options=options
                question=question
                answers=answers
                labelled_by=labelled_by.clone()
                invalid=invalid
            />
        }
        .into_any(),
        QuestionnaireInput::MultiSelect(options) => view! {
            <MultiSelectControl
                storage_key=storage_key.clone()
                options=options
                answers=answers
                labelled_by=labelled_by.clone()
                error_id=described_by.get_value()
                invalid=invalid
                option_help=question.option_help
            />
        }
        .into_any(),
        QuestionnaireInput::Checkbox(text) => view! {
            <label class="flex items-center gap-2 text-sm">
                <input
                    type="checkbox"
                    class="h-[18px] w-[18px] accent-primary-600"
                    aria-describedby=aria_described
                    prop:checked=move || answer() == "Yes"
                    on:change=move |event| {
                        set_answer(if event_target_checked(&event) { "Yes" } else { "No" }.to_string())
                    }
                />
                {text}
            </label>
        }
        .into_any(),
        QuestionnaireInput::Text => text_input("text"),
        QuestionnaireInput::Date => text_input("date"),
        QuestionnaireInput::Email => text_input("email"),
        QuestionnaireInput::Phone => text_input("tel"),
        QuestionnaireInput::Number => view! {
            <input
                type="number"
                min="0"
                class=INPUT_CLASS
                required=required_now
                aria-labelledby=labelled_by.clone()
                aria-invalid=aria_invalid
                aria-describedby=aria_described
                prop:value=answer
                on:input=move |event| set_answer(event_target_value(&event))
            />
        }
        .into_any(),
        QuestionnaireInput::Currency => view! {
            <input
                type="text"
                inputmode="decimal"
                placeholder="0.00"
                class=INPUT_CLASS
                required=required_now
                aria-labelledby=labelled_by.clone()
                aria-invalid=aria_invalid
                aria-describedby=aria_described
                prop:value=answer
                on:input=move |event| set_answer(event_target_value(&event))
            />
        }
        .into_any(),
        QuestionnaireInput::OrganizationLookup => view! {
            <DirectoryLookup
                storage_key=storage_key.clone()
                question=question
                answers=answers
                organizations=true
                labelled_by=labelled_by.clone()
                invalid=invalid
            />
        }
        .into_any(),
        QuestionnaireInput::ContactLookup => view! {
            <DirectoryLookup
                storage_key=storage_key.clone()
                question=question
                answers=answers
                organizations=false
                labelled_by=labelled_by.clone()
                invalid=invalid
            />
        }
        .into_any(),
        QuestionnaireInput::TextArea => view! {
            <textarea
                class=INPUT_CLASS
                rows="3"
                required=required_now
                aria-labelledby=labelled_by.clone()
                aria-invalid=aria_invalid
                aria-describedby=aria_described
                prop:value=answer
                on:input=move |event| set_answer(event_target_value(&event))
            ></textarea>
        }
        .into_any(),
    }
}
