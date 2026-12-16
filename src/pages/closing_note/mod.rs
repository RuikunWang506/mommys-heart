mod editor;
mod read;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::{use_navigate, use_params_map};

use crate::components::case_tabs::CaseTab;
use crate::components::design::{
    icon, DarkBanner, Icon, PageHeader, SectionCard, StatusPill, Tone, VolunteersOnlyBadge, BTN,
    BTN_PRIMARY, BTN_SM, MUTED, SERIF_H1,
};
use crate::components::guard::require_login;
use crate::components::layout::Layout;
use crate::components::loading::Loading;
use crate::pages::legal_memo::date_long;
use crate::server_fns::closing_notes::{
    delete_closing_note_draft, finalize_closing_note, load_closing_note, needs_reload,
    problems_before_finalize, takes_closing_notes, CloseOutcome, ClosingNote, ClosingProblem,
    NoteState,
};
use crate::server_fns::err_text;
use crate::state::AppState;

use editor::ClosingEditor;
use read::content_cards;

pub(super) struct Section {
    pub anchor: &'static str,
    pub number: &'static str,
    pub title: &'static str,
    pub required: bool,
}

pub(super) const SECTIONS: &[Section] = &[
    Section {
        anchor: "outcome",
        number: "1",
        title: "Outcome and reason",
        required: true,
    },
    Section {
        anchor: "services",
        number: "2",
        title: "Services provided",
        required: true,
    },
    Section {
        anchor: "safety",
        number: "3",
        title: "Safety check",
        required: true,
    },
    Section {
        anchor: "contact",
        number: "4",
        title: "Last contact",
        required: true,
    },
    Section {
        anchor: "pending",
        number: "5",
        title: "Pending items",
        required: false,
    },
];

pub(super) fn section_card(anchor: &str, body: AnyView) -> AnyView {
    let s = SECTIONS
        .iter()
        .find(|s| s.anchor == anchor)
        .unwrap_or(&SECTIONS[0]);
    view! {
        <SectionCard title=s.title anchor=s.anchor number=s.number required=s.required>{body}</SectionCard>
    }
    .into_any()
}

pub(super) fn back_href(case_id: &str) -> String {
    CaseTab::Closing.href(case_id)
}

fn back_label(note: &ClosingNote) -> String {
    format!("{} \u{b7} Closing", note.case_name)
}

const ALERT: &str = "rounded-2xl border-2 border-danger-600 bg-danger-50 px-5 py-3 text-[14.5px] font-semibold text-danger-700";

pub(super) fn problems_box(problems: RwSignal<Vec<ClosingProblem>>) -> impl IntoView {
    view! {
        <Show when=move || !problems.with(Vec::is_empty)>
            <div class="rounded-2xl border-2 border-danger-600 bg-danger-50 px-5 py-4" role="alert">
                <p class="flex items-center gap-2 font-bold text-danger-700">
                    {icon(Icon::Warning, "h-4 w-4 flex-none")}
                    "Can't finalize yet"
                </p>
                <ul class="mt-2 flex list-disc flex-col gap-1 pl-[26px] text-danger-700">
                    {move || problems.get().into_iter().map(|p| {
                        let title = SECTIONS.iter().find(|s| s.anchor == p.anchor).map(|s| s.title).unwrap_or_default();
                        view! {
                            <li>
                                <a href=format!("#{}", p.anchor) class="font-semibold underline underline-offset-2">{title}</a>
                                {format!(": {}", p.message)}
                            </li>
                        }
                    }).collect_view()}
                </ul>
            </div>
        </Show>
    }
}

#[component]
pub(super) fn FinalizeControls(
    declining: bool,
    #[prop(into)] outcome: Signal<Option<CloseOutcome>>,
    #[prop(into)] busy: Signal<bool>,
    #[prop(into)] finalizing: Signal<bool>,
    check: Callback<(), bool>,
    on_confirm: Callback<()>,
) -> impl IntoView {
    let confirming = RwSignal::new(false);
    let label = if declining {
        "Finalize and decline case"
    } else {
        "Finalize and close case"
    };
    let question = move || {
        let chosen = outcome.get().map(CloseOutcome::label).unwrap_or_default();
        if declining {
            format!("Decline this case as \"{chosen}\"? The note is locked and the client sees the reason in this note.")
        } else {
            format!("Close this case as \"{chosen}\"? The note is locked and the case is set to Closed.")
        }
    };
    let ask = move |_| {
        if busy.get_untracked() {
            return;
        }
        confirming.set(check.run(()));
    };
    let confirm = move |_| {
        if busy.get_untracked() {
            return;
        }
        on_confirm.run(());
    };
    view! {
        {move || if confirming.get() {
            view! {
                <div role="alertdialog" aria-labelledby="finalize-question" class="flex flex-wrap items-center justify-end gap-2">
                    <p id="finalize-question" class="text-[14.5px] font-semibold">{question}</p>
                    <button type="button" class=BTN prop:disabled=move || finalizing.get() on:click=move |_| confirming.set(false)>"Cancel"</button>
                    <button type="button" class=BTN_PRIMARY prop:disabled=move || busy.get() on:click=confirm>
                        {icon(Icon::Check, "h-4 w-4 flex-none")}
                        {move || if finalizing.get() { "Finalizing\u{2026}" } else { label }}
                    </button>
                </div>
            }
            .into_any()
        } else {
            view! {
                <button type="button" class=BTN_PRIMARY prop:disabled=move || busy.get() on:click=ask>
                    {icon(Icon::Check, "h-4 w-4 flex-none")}
                    {label}
                </button>
            }
            .into_any()
        }}
    }
}

#[component]
pub fn ClosingNotePage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let params = use_params_map();
    let note = RwSignal::new(None::<(u32, ClosingNote)>);
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(String::new());
    let reload = RwSignal::new(0u32);
    let generation = RwSignal::new(0u32);
    let refreshing = RwSignal::new(false);

    Effect::new(move |_| {
        reload.track();
        let (case_id, note_id) = params.with(|p| {
            (
                p.get("case_id").unwrap_or_default(),
                p.get("note_id").unwrap_or_default(),
            )
        });
        if !state.is_authenticated() {
            return;
        }
        generation.update(|g| *g += 1);
        let mine = generation.get_untracked();
        spawn_local(async move {
            let result = load_closing_note(note_id).await;
            if generation.try_get_untracked() != Some(mine) {
                return;
            }
            let _ = loading.try_set(false);
            let _ = refreshing.try_set(false);
            match result {
                Ok(found) if found.case_id == case_id => {
                    let _ = load_error.try_set(String::new());
                    let _ = note.try_set(Some((mine, found)));
                }
                Ok(_) => {
                    let _ = load_error.try_set("Closing note not found.".to_string());
                }
                Err(e) => {
                    let _ = load_error.try_set(err_text(e));
                }
            }
        });
    });

    let on_changed = Callback::new(move |_: ()| {
        refreshing.set(true);
        reload.update(|r| *r += 1);
    });
    let current = Memo::new(move |_| note.get());

    require_login(state, move || {
        view! {
            <Layout title="Closing note".to_string() hide_heading=true>
                <div class="flex flex-col gap-4">
                    <Show when=move || current.with(Option::is_some) && !load_error.get().is_empty()>
                        <p class=ALERT role="alert">
                            {move || format!("Couldn't refresh this note: {}", load_error.get())}
                        </p>
                    </Show>
                    {move || {
                        if let Some((_, found)) = current.get() {
                            return if found.can_edit {
                                view! { <ClosingEditor note=found on_changed=on_changed refreshing=refreshing /> }.into_any()
                            } else {
                                view! { <NoteView note=found on_changed=on_changed refreshing=refreshing /> }.into_any()
                            };
                        }
                        if loading.get() {
                            return view! { <Loading label="Loading closing note\u{2026}" /> }.into_any();
                        }
                        view! { <p class=ALERT role="alert">{move || load_error.get()}</p> }.into_any()
                    }}
                </div>
            </Layout>
        }
        .into_any()
    })
}

pub(super) fn state_pills(note: &ClosingNote) -> AnyView {
    if note.state == NoteState::Finalized {
        let line = format!(
            "Finalized by {}, {}",
            note.finalized_by_name,
            date_long(&note.finalized_at)
        );
        view! { <StatusPill label=line tone=Tone::Green icon_kind=Icon::Check /> <VolunteersOnlyBadge /> }
            .into_any()
    } else {
        let line = format!("Draft by {}", note.author_name);
        view! { <StatusPill label=line tone=Tone::Sand /> <VolunteersOnlyBadge /> }.into_any()
    }
}

#[component]
fn NoteView(
    note: ClosingNote,
    on_changed: Callback<()>,
    #[prop(into)] refreshing: Signal<bool>,
) -> impl IntoView {
    let finalized = note.state == NoteState::Finalized;
    let finalizing = RwSignal::new(false);
    let deleting = RwSignal::new(false);
    let confirm_delete = RwSignal::new(false);
    let navigate = StoredValue::new_local(use_navigate());
    let problems = RwSignal::new(Vec::<ClosingProblem>::new());
    let message = RwSignal::new(String::new());
    let declining = note.declining();
    let pending = StoredValue::new(note.clone());
    let check = Callback::new(move |_: ()| {
        let found =
            pending.with_value(|n| problems_before_finalize(n.outcome, &n.content, declining));
        let ok = found.is_empty();
        problems.set(found);
        ok
    });
    let busy = Signal::derive(move || finalizing.get() || deleting.get());
    let on_confirm = Callback::new(move |_: ()| {
        if busy.get_untracked() {
            return;
        }
        let n = pending.get_value();
        finalizing.set(true);
        message.set(String::new());
        spawn_local(async move {
            match finalize_closing_note(n.id, n.outcome, n.content, n.revision).await {
                Ok(()) => {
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
        if !refreshing.get_untracked() {
            on_changed.run(());
        }
    };
    let delete = move |_| {
        if busy.get_untracked() {
            return;
        }
        let (id, case_id) = pending.with_value(|n| (n.id.clone(), n.case_id.clone()));
        deleting.set(true);
        message.set(String::new());
        spawn_local(async move {
            match delete_closing_note_draft(id).await {
                Ok(()) => {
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
    let banner = if finalized {
        "Finalized and locked. Not for client distribution.".to_string()
    } else if !note.is_author {
        "Draft. Only the person who started it can edit it. Not for client distribution."
            .to_string()
    } else if !takes_closing_notes(note.case_status) {
        format!(
            "Draft. This case is {}, so this draft can't be edited. Not for client distribution.",
            note.case_status.label().to_lowercase()
        )
    } else {
        "Draft. You no longer have permission to add notes on this case, so you can't edit this draft. Not for client distribution."
            .to_string()
    };
    let deletable = !finalized && note.can_delete;
    let reload_pending =
        Signal::derive(move || refreshing.get() || message.with(|m| needs_reload(m)));
    let author_only_hint = (!note.is_author)
        .then_some("You can finalize this draft, but only its author can edit it.");
    let finalize = (!finalized && note.can_finalize).then(|| {
        view! {
            <FinalizeControls
                declining=declining
                outcome=Signal::derive(move || pending.with_value(|n| n.outcome))
                busy=busy
                finalizing=finalizing
                check=check
                on_confirm=on_confirm
            />
        }
    });

    let pills = state_pills(&note);
    let cards = content_cards(&note);
    view! {
        <PageHeader back_href=back_href(&note.case_id) back_label=back_label(&note)>
            <h1 class=SERIF_H1>"Closing note"</h1>
            <div class="mt-2 flex flex-wrap gap-2">{pills}</div>
        </PageHeader>
        <DarkBanner>{banner}</DarkBanner>
        {problems_box(problems)}
        <Show when=move || !problems.with(Vec::is_empty)>
            <div class="flex flex-wrap items-center gap-3">
                <p class=format!("{MUTED} text-[13.5px]")>"The author may have fixed these since you opened the note."</p>
                <button type="button" class=BTN_SM prop:disabled=move || refreshing.get() on:click=reload>"Reload"</button>
            </div>
        </Show>
        <Show when=move || !message.get().is_empty()>
            <div class="flex flex-wrap items-center gap-3" role="alert">
                <p class="whitespace-pre-line text-[14.5px] font-semibold text-danger-700">{move || message.get()}</p>
                <Show when=move || message.with(|m| needs_reload(m))>
                    <button type="button" class=BTN_SM prop:disabled=move || refreshing.get() on:click=reload>"Reload"</button>
                </Show>
            </div>
        </Show>
        <div class="flex min-w-0 flex-col gap-4">
            {cards}
            {(deletable || finalize.is_some()).then(|| view! {
                <div class="flex flex-wrap items-start justify-end gap-2">
                    {deletable.then(|| view! {
                        <div class="mr-auto flex flex-wrap items-center gap-2">
                            {move || if confirm_delete.get() {
                                view! {
                                    <span class=format!("{MUTED} text-[13.5px]")>"Delete this draft for good?"</span>
                                    <button type="button" class=BTN_SM on:click=delete prop:disabled=move || busy.get() || reload_pending.get()>"Yes, delete it"</button>
                                    <button type="button" class=BTN_SM prop:disabled=move || deleting.get() on:click=move |_| confirm_delete.set(false)>"Cancel"</button>
                                }
                                .into_any()
                            } else {
                                view! { <button type="button" class=BTN_SM prop:disabled=move || busy.get() || reload_pending.get() on:click=move |_| confirm_delete.set(true)>"Delete draft"</button> }.into_any()
                            }}
                        </div>
                    })}
                    {finalize.map(|controls| view! {
                        <div class="flex flex-col items-end gap-1.5">
                            {controls}
                            {author_only_hint.map(|hint| view! { <p class=format!("{MUTED} text-[13.5px]")>{hint}</p> })}
                        </div>
                    })}
                </div>
            })}
        </div>
    }
}
