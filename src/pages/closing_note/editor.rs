use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;

use super::{
    back_href, back_label, problems_box, section_card, state_pills, FinalizeControls, SECTIONS,
};
use crate::components::autosave::Autosaver;
use crate::components::design::{
    icon, DarkBanner, Icon, PageHeader, BTN, BTN_SM, ERRMSG, FIELD, HINT, INPUT, KICKER, LBL,
    MUTED, SAVED, SERIF_H1,
};
use crate::components::legal_memos::ERRTEXT;
use crate::helpers::dates::today;
use crate::pages::legal_memo::clock;
use crate::server_fns::closing_notes::{
    delete_closing_note_draft, finalize_closing_note, needs_reload, problems_before_finalize,
    save_closing_note_draft, validate_draft, CloseOutcome, ClosingNote, ClosingNoteContent,
    ClosingProblem, ContactMethod, LegalScope, PendingItem, Responsible, ServiceKind,
    ServiceStatus, CASE_CHANGED_ERROR, FINAL_NOTE_ERRORS, MAX_CLIENT_REASON, MAX_ROWS,
    STALE_NOTE_ERROR,
};
use crate::server_fns::crm::{MAX_LONG_TEXT, MAX_SHORT_TEXT};
use crate::server_fns::err_text;

type Content = RwSignal<ClosingNoteContent>;

const NOTE_GONE_MESSAGE: &str =
    "This note was finalized or can't be changed anymore. Reload to see it.";

fn text_field(
    content: Content,
    touch: Callback<()>,
    id: &'static str,
    label: &'static str,
    max: usize,
    get: fn(&ClosingNoteContent) -> &String,
    get_mut: fn(&mut ClosingNoteContent) -> &mut String,
) -> AnyView {
    let value = move || content.with(|c| get(c).clone());
    let on_input = move |ev| {
        let v = event_target_value(&ev);
        content.update(|c| *get_mut(c) = v);
        touch.run(());
    };
    let input = if max > MAX_SHORT_TEXT {
        view! { <textarea id=id class=INPUT rows="3" maxlength=max prop:value=value on:input=on_input></textarea> }.into_any()
    } else {
        view! { <input id=id class=INPUT maxlength=max prop:value=value on:input=on_input /> }
            .into_any()
    };
    view! {
        <div class=FIELD>
            <label class=LBL for=id>{label}</label>
            {input}
        </div>
    }
    .into_any()
}

fn choice_select<T: Copy + PartialEq + Send + Sync + 'static>(
    id: String,
    label: &'static str,
    all: &'static [T],
    text: fn(T) -> &'static str,
    slug: fn(T) -> &'static str,
    current: impl Fn() -> Option<T> + Copy + Send + Sync + 'static,
    set: impl Fn(Option<T>) + Copy + 'static,
) -> AnyView {
    view! {
        <div class=FIELD>
            <label class=LBL for=id.clone()>{label}</label>
            <select
                id=id
                class=INPUT
                prop:value=move || current().map(slug).unwrap_or_default()
                on:change=move |ev| {
                    let v = event_target_value(&ev);
                    set(all.iter().copied().find(|x| slug(*x) == v));
                }
            >
                <option value="" selected=move || current().is_none()>"Choose one"</option>
                {all
                    .iter()
                    .copied()
                    .map(|x| view! { <option value=slug(x) selected=move || current() == Some(x)>{text(x)}</option> })
                    .collect_view()}
            </select>
        </div>
    }
    .into_any()
}

fn service_block(
    content: Content,
    touch: Callback<()>,
    index: usize,
    kind: ServiceKind,
) -> AnyView {
    let provided = move || content.with(|c| c.services.get(index).is_some_and(|s| s.provided));
    let edit = move |f: Box<dyn FnOnce(&mut crate::server_fns::closing_notes::ServiceBlock)>| {
        content.update(|c| {
            if let Some(s) = c.services.get_mut(index) {
                f(s);
            }
        });
        touch.run(());
    };
    let id = kind.slug();
    let scope = move || {
        (kind == ServiceKind::Legal).then(|| view! {
            <fieldset class="mt-3 min-w-0">
                <legend class=LBL>"Scope of legal services"</legend>
                <div class="mt-1.5 flex flex-wrap gap-x-4 gap-y-1">
                    {LegalScope::ALL.iter().copied().map(|scope| view! {
                        <label class="flex min-h-9 items-center gap-2">
                            <input
                                type="radio"
                                name="cn-scope"
                                class="h-4 w-4 accent-primary-600"
                                prop:checked=move || content.with(|c| c.legal_scope == Some(scope))
                                on:change=move |_| { content.update(|c| c.legal_scope = Some(scope)); touch.run(()); }
                            />
                            {scope.label()}
                        </label>
                    }).collect_view()}
                </div>
            </fieldset>
        })
    };
    view! {
        <div class="rounded-[14px] border border-slate-800 px-4 py-3.5">
            <label class="flex min-h-8 items-center gap-2.5 font-bold">
                <input
                    type="checkbox"
                    class="h-5 w-5 accent-primary-600"
                    prop:checked=provided
                    on:change=move |ev| {
                        let on = event_target_checked(&ev);
                        edit(Box::new(move |s| s.provided = on));
                    }
                />
                {kind.label()}
            </label>
            <Show when=provided>
                <div class="mt-2.5 grid gap-x-4 gap-y-3 sm:grid-cols-2">
                    <div class=format!("{FIELD} sm:col-span-2")>
                        <label class=LBL for=format!("svc-what-{id}")>"What was provided"</label>
                        <textarea
                            id=format!("svc-what-{id}")
                            class=INPUT
                            rows="2"
                            maxlength=MAX_LONG_TEXT
                            prop:value=move || content.with(|c| c.services.get(index).map(|s| s.what.clone()).unwrap_or_default())
                            on:input=move |ev| { let v = event_target_value(&ev); edit(Box::new(move |s| s.what = v)); }
                        ></textarea>
                    </div>
                    <div class=FIELD>
                        <label class=LBL for=format!("svc-dates-{id}")>"Dates"</label>
                        <input
                            id=format!("svc-dates-{id}")
                            class=INPUT
                            maxlength=MAX_SHORT_TEXT
                            placeholder="Oct 13 to Oct 27"
                            prop:value=move || content.with(|c| c.services.get(index).map(|s| s.dates.clone()).unwrap_or_default())
                            on:input=move |ev| { let v = event_target_value(&ev); edit(Box::new(move |s| s.dates = v)); }
                        />
                    </div>
                    {choice_select(
                        format!("svc-status-{id}"),
                        "Status at closure",
                        ServiceStatus::ALL,
                        ServiceStatus::label,
                        ServiceStatus::slug,
                        move || content.with(|c| c.services.get(index).and_then(|s| s.status)),
                        move |v| edit(Box::new(move |s| s.status = v)),
                    )}
                </div>
                {scope}
                {(kind == ServiceKind::MentalHealth).then(|| view! {
                    <p class=format!("{HINT} mt-2")>"Record only which services were given and when. Don't record what was discussed."</p>
                })}
            </Show>
        </div>
    }
    .into_any()
}

fn pending_rows(content: Content, touch: Callback<()>) -> AnyView {
    let full = move || content.with(|c| c.pending.len() >= MAX_ROWS);
    view! {
        <ul class="flex flex-col gap-3">
            <For each=move || 0..content.with(|c| c.pending.len()) key=|i| *i let:i>
                <li class="grid items-end gap-2 sm:grid-cols-[minmax(0,1fr)_170px_190px_auto]">
                    <div class=FIELD>
                        <label class=LBL for=format!("pending-item-{i}")>{format!("Item {}", i + 1)}</label>
                        <input
                            id=format!("pending-item-{i}")
                            class=INPUT
                            maxlength=MAX_SHORT_TEXT
                            prop:value=move || content.with(|c| c.pending.get(i).map(|p| p.item.clone()).unwrap_or_default())
                            on:input=move |ev| { let v = event_target_value(&ev); content.update(|c| if let Some(p) = c.pending.get_mut(i) { p.item = v; }); touch.run(()); }
                        />
                    </div>
                    <div class=FIELD>
                        <label class=LBL for=format!("pending-date-{i}")>"Date"</label>
                        <input
                            id=format!("pending-date-{i}")
                            type="date"
                            class=INPUT
                            prop:value=move || content.with(|c| c.pending.get(i).map(|p| p.date.clone()).unwrap_or_default())
                            on:input=move |ev| { let v = event_target_value(&ev); content.update(|c| if let Some(p) = c.pending.get_mut(i) { p.date = v; }); touch.run(()); }
                        />
                    </div>
                    {choice_select(
                        format!("pending-who-{i}"),
                        "Who is responsible",
                        Responsible::ALL,
                        Responsible::label,
                        Responsible::slug,
                        move || content.with(|c| c.pending.get(i).and_then(|p| p.responsible)),
                        move |v| { content.update(|c| if let Some(p) = c.pending.get_mut(i) { p.responsible = v; }); touch.run(()); },
                    )}
                    <button
                        type="button"
                        class=format!("{BTN_SM} mb-1 px-2.5")
                        aria-label=format!("Remove item {}", i + 1)
                        on:click=move |_| { content.update(|c| if i < c.pending.len() { c.pending.remove(i); }); touch.run(()); }
                    >
                        {icon(Icon::Cross, "h-4 w-4")}
                    </button>
                </li>
            </For>
        </ul>
        <div class="mt-3 flex flex-wrap items-center gap-2">
            <button
                type="button"
                class=BTN_SM
                prop:disabled=full
                on:click=move |_| { content.update(|c| if c.pending.len() < MAX_ROWS { c.pending.push(PendingItem::default()); }); touch.run(()); }
            >
                {icon(Icon::Plus, "h-4 w-4 flex-none")}
                "Add an item"
            </button>
            <Show when=full>
                <span class=HINT>{format!("{MAX_ROWS} items is the limit.")}</span>
            </Show>
        </div>
    }
    .into_any()
}

#[component]
pub(super) fn ClosingEditor(
    note: ClosingNote,
    on_changed: Callback<()>,
    #[prop(into)] refreshing: Signal<bool>,
) -> impl IntoView {
    let note_id = StoredValue::new(note.id.clone());
    let case_sv = StoredValue::new(note.case_id.clone());
    let declining = note.declining();
    let can_finalize = note.can_finalize;
    let can_delete = note.can_delete;
    let outcome = RwSignal::new(note.outcome);
    let content = RwSignal::new(note.content.clone());
    let latest_revision = Rc::new(RefCell::new(note.revision.clone()));
    let revision = StoredValue::new_local(latest_revision.clone());
    let finalizing = RwSignal::new(false);
    let deleting = RwSignal::new(false);
    let confirm_delete = RwSignal::new(false);
    let problems = RwSignal::new(Vec::<ClosingProblem>::new());
    let message = RwSignal::new(String::new());
    let navigate = StoredValue::new_local(use_navigate());

    let autosave = Autosaver::new(finalizing, move || {
        let (Some(id), Some(o), Some(c)) = (
            note_id.try_get_value(),
            outcome.try_get_untracked(),
            content.try_get_untracked(),
        ) else {
            return None;
        };
        let latest = latest_revision.clone();
        Some(Box::pin(async move {
            validate_draft(&c, &today())?;
            let r = latest.borrow().clone();
            let next = save_closing_note_draft(id, o, c, r)
                .await
                .map_err(err_text)?;
            *latest.borrow_mut() = next;
            Ok(())
        }))
    })
    .no_retry_on_any(FINAL_NOTE_ERRORS);
    let final_failure = Memo::new(move |_| {
        autosave
            .failed
            .with(|f| f.as_deref().is_some_and(needs_reload))
    });
    Effect::new(move |_| {
        if final_failure.get() {
            autosave.discard();
        }
    });
    let reload_pending = Signal::derive(move || {
        refreshing.get() || final_failure.get() || message.with(|m| needs_reload(m))
    });
    let current_problems = move || {
        let o = outcome.get_untracked();
        content.with_untracked(|c| problems_before_finalize(o, c, declining))
    };
    let touch = Callback::new(move |_: ()| {
        if !problems.with_untracked(Vec::is_empty) {
            problems.set(current_problems());
        }
        autosave.changed();
    });
    let draft_error = Memo::new(move |_| content.with(|c| validate_draft(c, &today()).err()));
    let busy = Signal::derive(move || finalizing.get() || deleting.get() || autosave.saving.get());

    let check = Callback::new(move |_: ()| {
        message.set(String::new());
        if let Some(e) = draft_error.get_untracked() {
            message.set(format!("Not finalized: {e}"));
            return false;
        }
        let found = current_problems();
        let ok = found.is_empty();
        problems.set(found);
        if !ok {
            autosave.save_now();
        }
        ok
    });
    let on_confirm = Callback::new(move |_: ()| {
        if busy.get_untracked() {
            return;
        }
        let Some(id) = note_id.try_get_value() else {
            return;
        };
        let (o, c) = (outcome.get_untracked(), content.get_untracked());
        let r = revision.with_value(|r| r.borrow().clone());
        let snapshot = autosave.snapshot();
        finalizing.set(true);
        message.set(String::new());
        spawn_local(async move {
            match finalize_closing_note(id, o, c, r).await {
                Ok(()) => {
                    autosave.saved_through(snapshot);
                    let _ = on_changed.try_run(());
                }
                Err(e) => {
                    let _ = message.try_set(format!("Not finalized: {}", err_text(e)));
                    let _ = finalizing.try_set(false);
                }
            }
        });
    });
    let reload = move |_| {
        if refreshing.get_untracked() {
            return;
        }
        autosave.discard();
        let _ = on_changed.try_run(());
    };
    let delete = move |_| {
        if busy.get_untracked() || reload_pending.get_untracked() {
            return;
        }
        let (Some(id), Some(case_id)) = (note_id.try_get_value(), case_sv.try_get_value()) else {
            return;
        };
        deleting.set(true);
        message.set(String::new());
        spawn_local(async move {
            match delete_closing_note_draft(id).await {
                Ok(()) => {
                    let _ = autosave.dirty.try_set(false);
                    let href = back_href(&case_id);
                    navigate.try_with_value(|go| go(&href, Default::default()));
                }
                Err(e) => {
                    let _ = message.try_set(format!("Not deleted: {}", err_text(e)));
                    let _ = deleting.try_set(false);
                    let _ = confirm_delete.try_set(false);
                }
            }
        });
    };

    let saved = move || {
        let status = autosave.status.get();
        let class = if status.starts_with("Saved") {
            SAVED.to_string()
        } else if status.starts_with("Not saved") {
            ERRTEXT.to_string()
        } else {
            format!("{MUTED} text-[13.5px]")
        };
        let ok = status.starts_with("Saved");
        let label = match status.strip_prefix("Saved ") {
            Some(t) => format!("Saved {}", clock(t).unwrap_or_else(|| t.to_string())),
            None => status,
        };
        view! { <span class=class role="status">{ok.then(|| icon(Icon::Check, "h-4 w-4 flex-none"))}{label}</span> }
    };

    let problem_anchors = Memo::new(move |_| {
        let o = outcome.get();
        content.with(|c| {
            problems_before_finalize(o, c, declining)
                .into_iter()
                .map(|p| p.anchor)
                .collect::<Vec<_>>()
        })
    });
    let nav = view! {
        <nav aria-label="Closing note sections" class="sticky top-4 hidden rounded-[20px] border border-slate-800 bg-white p-3 lg:block">
            <p class=format!("{KICKER} px-2.5 pt-1 pb-2")>"Sections"</p>
            <ol>
                {SECTIONS.iter().map(|s| {
                    let done = move || !problem_anchors.with(|a| a.contains(&s.anchor));
                    view! {
                        <li>
                            <a href=format!("#{}", s.anchor) class="flex items-center gap-2 rounded-[10px] px-2.5 py-[7px] text-[14px] text-slate-200 no-underline hover:bg-sand-200">
                                {move || if done() {
                                    view! { <span class="text-ok-700">{icon(Icon::Check, "h-4 w-4 flex-none")}</span> }.into_any()
                                } else {
                                    view! { <span class="text-primary-600">{icon(Icon::Warning, "h-4 w-4 flex-none")}</span> }.into_any()
                                }}
                                <span class="flex-1">{format!("{} {}", s.number, s.title)}</span>
                                <span class="sr-only">{move || if done() { "Done" } else { "Not finished" }}</span>
                            </a>
                        </li>
                    }
                }).collect_view()}
            </ol>
        </nav>
    };

    let outcome_section = view! {
        <fieldset class="min-w-0">
            <legend class=LBL>"Outcome"</legend>
            <div class="mt-2 grid gap-2 sm:grid-cols-2">
                {CloseOutcome::ALL.iter().copied().map(|o| view! {
                    <label class="flex items-start gap-2.5 rounded-xl border border-slate-800 px-3 py-2.5">
                        <input
                            type="radio"
                            name="cn-outcome"
                            class="mt-1 h-4 w-4 accent-primary-600"
                            prop:checked=move || outcome.get() == Some(o)
                            on:change=move |_| { outcome.set(Some(o)); touch.run(()); }
                        />
                        <span>
                            <span class="block font-semibold">{o.label()}</span>
                            <span class=HINT>{o.description()}</span>
                        </span>
                    </label>
                }).collect_view()}
            </div>
        </fieldset>
        <div class="mt-4 flex flex-col gap-3">
            {text_field(content, touch, "cn-intake", "Reason for intake", MAX_LONG_TEXT, |c| &c.reason_for_intake, |c| &mut c.reason_for_intake)}
            {declining.then(|| view! {
                {text_field(content, touch, "cn-client-reason", "Reason the client will see", MAX_CLIENT_REASON, |c| &c.client_reason, |c| &mut c.client_reason)}
                <p class=HINT>"This case is awaiting review, so finalizing declines it. The client is shown this reason."</p>
            })}
        </div>
    }
    .into_any();

    let services_section = view! {
        <div class="flex flex-col gap-3">
            {ServiceKind::ALL.iter().copied().enumerate().map(|(i, kind)| service_block(content, touch, i, kind)).collect_view()}
        </div>
    }
    .into_any();

    let safety_section = view! {
        <fieldset class="min-w-0">
            <legend class=LBL>"Did the client report any immediate safety concerns at closure?"</legend>
            <div class="mt-1.5 flex gap-5">
                {[(true, "Yes"), (false, "No")].into_iter().map(|(answer, label)| view! {
                    <label class="flex min-h-9 items-center gap-2">
                        <input
                            type="radio"
                            name="cn-safety"
                            class="h-4 w-4 accent-primary-600"
                            prop:checked=move || content.with(|c| c.safety_concern == Some(answer))
                            on:change=move |_| { content.update(|c| c.safety_concern = Some(answer)); touch.run(()); }
                        />
                        {label}
                    </label>
                }).collect_view()}
            </div>
        </fieldset>
        <Show when=move || content.with(|c| c.safety_concern == Some(true))>
            <div class="mt-3">
                {text_field(content, touch, "cn-safety-action", "What was done", MAX_LONG_TEXT, |c| &c.safety_action, |c| &mut c.safety_action)}
            </div>
        </Show>
    }
    .into_any();

    let contact_section = view! {
        <div class="grid gap-x-4 gap-y-3 sm:grid-cols-3">
            <div class=FIELD>
                <label class=LBL for="cn-contact-date">"Date"</label>
                <input
                    id="cn-contact-date"
                    type="date"
                    class=INPUT
                    max=today()
                    prop:value=move || content.with(|c| c.contact_date.clone())
                    on:input=move |ev| { let v = event_target_value(&ev); content.update(|c| c.contact_date = v); touch.run(()); }
                />
            </div>
            {choice_select(
                "cn-contact-method".to_string(),
                "Method",
                ContactMethod::ALL,
                ContactMethod::label,
                ContactMethod::slug,
                move || content.with(|c| c.contact_method),
                move |v| { content.update(|c| c.contact_method = v); touch.run(()); },
            )}
            {text_field(content, touch, "cn-contact-staff", "Staff member", MAX_SHORT_TEXT, |c| &c.contact_staff, |c| &mut c.contact_staff)}
        </div>
        <fieldset class="mt-3 min-w-0">
            <legend class=LBL>"Was the client told how to contact us again?"</legend>
            <div class="mt-1.5 flex gap-5">
                {[(true, "Yes"), (false, "No")].into_iter().map(|(answer, label)| view! {
                    <label class="flex min-h-9 items-center gap-2">
                        <input
                            type="radio"
                            name="cn-return"
                            class="h-4 w-4 accent-primary-600"
                            prop:checked=move || content.with(|c| c.told_how_to_return == Some(answer))
                            on:change=move |_| { content.update(|c| c.told_how_to_return = Some(answer)); touch.run(()); }
                        />
                        {label}
                    </label>
                }).collect_view()}
            </div>
        </fieldset>
    }
    .into_any();

    view! {
        <PageHeader back_href=back_href(&note.case_id) back_label=back_label(&note) actions=Box::new(move || view! {
            {saved}
            <button type="button" class=BTN prop:disabled=move || busy.get() || reload_pending.get() on:click=move |_| { message.set(String::new()); autosave.save_now(); }>
                "Save draft"
            </button>
        }.into_any())>
            <h1 class=SERIF_H1>"Closing note"</h1>
            <div class="mt-2 flex flex-wrap gap-2">{state_pills(&note)}</div>
        </PageHeader>
        <DarkBanner>"Draft. Not for client distribution."</DarkBanner>
        <Show when=move || autosave.failed.with(Option::is_some)>
            <div class="flex flex-wrap items-center gap-3 rounded-2xl border-2 border-danger-600 bg-danger-50 px-5 py-3 text-danger-700" role="alert">
                <p class="font-semibold">
                    {move || {
                        let failed = autosave.failed.get().unwrap_or_default();
                        let shown = if failed == STALE_NOTE_ERROR || failed == CASE_CHANGED_ERROR || !final_failure.get() {
                            failed.as_str()
                        } else {
                            NOTE_GONE_MESSAGE
                        };
                        format!("Not saved: {shown}")
                    }}
                </p>
                {move || if final_failure.get() {
                    view! { <button type="button" class=BTN_SM prop:disabled=move || refreshing.get() on:click=reload>"Reload"</button> }.into_any()
                } else if draft_error.with(Option::is_none) {
                    view! { <button type="button" class=BTN_SM on:click=move |_| autosave.save_now()>"Try again"</button> }.into_any()
                } else {
                    ().into_any()
                }}
            </div>
        </Show>
        {problems_box(problems)}
        <Show when=move || !message.get().is_empty()>
            <div class="flex flex-wrap items-center gap-3" role="alert">
                <p class="whitespace-pre-line text-[14.5px] font-semibold text-danger-700">{move || message.get()}</p>
                <Show when=move || message.with(|m| needs_reload(m))>
                    <button type="button" class=BTN_SM prop:disabled=move || refreshing.get() on:click=reload>"Reload"</button>
                </Show>
            </div>
        </Show>
        <p class=format!("{MUTED} text-[13.5px]")>"Sections marked Required must be filled in before the note can be finalized."</p>
        <div class="grid items-start gap-6 lg:grid-cols-[250px_minmax(0,1fr)]">
            {nav}
            <fieldset class="flex min-w-0 flex-col gap-4" prop:disabled=move || finalizing.get() || deleting.get() || reload_pending.get()>
                {section_card("outcome", outcome_section)}
                {section_card("services", services_section)}
                {section_card("safety", safety_section)}
                {section_card("contact", contact_section)}
                {section_card("pending", pending_rows(content, touch))}
                <Show when=move || draft_error.with(Option::is_some)>
                    <p class=ERRMSG role="alert">{move || draft_error.get().unwrap_or_default()}</p>
                </Show>
                <div class="flex flex-wrap items-center justify-end gap-2">
                    <div class="mr-auto flex flex-wrap items-center gap-2">
                        {move || if !can_delete {
                            ().into_any()
                        } else if confirm_delete.get() {
                            view! {
                                <span class=format!("{MUTED} text-[13.5px]")>"Delete this draft for good?"</span>
                                <button type="button" class=BTN_SM on:click=delete prop:disabled=move || busy.get() || reload_pending.get()>"Yes, delete it"</button>
                                <button type="button" class=BTN_SM on:click=move |_| confirm_delete.set(false)>"Cancel"</button>
                            }
                            .into_any()
                        } else {
                            view! { <button type="button" class=BTN_SM prop:disabled=move || reload_pending.get() on:click=move |_| confirm_delete.set(true)>"Delete draft"</button> }.into_any()
                        }}
                    </div>
                    {if can_finalize {
                        view! {
                            <FinalizeControls
                                declining=declining
                                outcome=outcome
                                busy=busy
                                finalizing=finalizing
                                check=check
                                on_confirm=on_confirm
                            />
                        }
                        .into_any()
                    } else {
                        let who = if declining {
                            "Only an operations admin can decline this case, so one of them finalizes the note."
                        } else {
                            "Someone who can close this case finalizes the note."
                        };
                        view! { <p class=format!("{MUTED} text-[13.5px]")>{who}</p> }.into_any()
                    }}
                </div>
            </fieldset>
        </div>
    }
}
