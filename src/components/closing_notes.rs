use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;

use crate::components::case_overview::month_day;
use crate::components::design::{
    icon, EdgeTable, Icon, StatusPill, Tone, VolunteersOnlyBadge, BTN_PRIMARY, CARD, CARD_HEAD,
    HINT, MUTED, SERIF_PAGE_H2, TD,
};
use crate::components::legal_memos::ERRTEXT;
use crate::helpers::format::date_long;
use crate::server_fns::closing_notes::{
    list_closing_notes, start_closing_note, takes_closing_notes, CaseClosingNotes, NoteState,
};
use crate::server_fns::err_text;

pub fn closing_note_href(case_id: &str, note_id: &str) -> String {
    format!("/cases/{case_id}/closing-notes/{note_id}")
}

#[component]
pub fn ClosingTab(case_id: String) -> impl IntoView {
    let case_sv = StoredValue::new(case_id);
    let loaded = RwSignal::new(None::<CaseClosingNotes>);
    let load_error = RwSignal::new(String::new());
    let starting = RwSignal::new(false);
    let start_error = RwSignal::new(String::new());
    let navigate = StoredValue::new_local(use_navigate());

    let load_case = case_sv.get_value();
    spawn_local(async move {
        match list_closing_notes(load_case).await {
            Ok(found) => {
                let _ = loaded.try_set(Some(found));
            }
            Err(e) => {
                let _ = load_error.try_set(err_text(e));
            }
        }
    });

    let start = move |_| {
        if starting.get_untracked() {
            return;
        }
        starting.set(true);
        start_error.set(String::new());
        let case_id = case_sv.get_value();
        spawn_local(async move {
            match start_closing_note(case_id.clone()).await {
                Ok(id) => {
                    let href = closing_note_href(&case_id, &id);
                    navigate.try_with_value(|go| go(&href, Default::default()));
                }
                Err(e) => {
                    let _ = starting.try_set(false);
                    let _ = start_error.try_set(err_text(e));
                }
            }
        });
    };

    let can_start = move || loaded.with(|l| l.as_ref().is_some_and(|l| l.can_start));
    let body = move || {
        if !load_error.get().is_empty() {
            return view! {
                <p class=format!("{ERRTEXT} mt-3") role="alert">
                    {move || format!("Could not load closing notes: {}", load_error.get())}
                </p>
            }
            .into_any();
        }
        let Some(found) = loaded.get() else {
            return view! { <p class=format!("{HINT} mt-3")>"Loading\u{2026}"</p> }.into_any();
        };
        let frozen = (!takes_closing_notes(found.case_status)).then(|| {
            view! {
                <p class=format!("{MUTED} mt-2.5 text-[13.5px]")>
                    {format!(
                        "This case is {}, so closing notes can't be started or edited.",
                        found.case_status.label().to_lowercase()
                    )}
                </p>
            }
        });
        if found.notes.is_empty() {
            return view! {
                {frozen}
                <p class=format!("{MUTED} mt-3 text-[13.5px]")>"No closing notes on this case yet."</p>
            }
            .into_any();
        }
        view! {
            {frozen}
            <div class="mt-2.5">
                <EdgeTable headers=vec![("Note", None), ("Outcome", None), ("Author", None), ("Finalized by", None), ("Date", None)]>
                    {found
                        .notes
                        .into_iter()
                        .map(|note| {
                            let href = closing_note_href(&case_sv.get_value(), &note.id);
                            let finalized = note.state == NoteState::Finalized;
                            let outcome = note.outcome.map(|o| format!(", {}", o.label())).unwrap_or_default();
                            let label = if finalized {
                                format!(
                                    "Finalized closing note{outcome}, finalized by {} on {}",
                                    note.finalized_by_name,
                                    date_long(&note.finalized_at)
                                )
                            } else {
                                format!(
                                    "Draft closing note{outcome}, by {}, updated {}",
                                    note.author_name,
                                    month_day(&note.updated_at)
                                )
                            };
                            let (pill, date, by) = if finalized {
                                (
                                    view! { <StatusPill label="Finalized" tone=Tone::Green icon_kind=Icon::Check /> }.into_any(),
                                    date_long(&note.finalized_at),
                                    note.finalized_by_name,
                                )
                            } else {
                                (
                                    view! { <StatusPill label="Draft" tone=Tone::Sand /> }.into_any(),
                                    format!("Updated {}", month_day(&note.updated_at)),
                                    String::new(),
                                )
                            };
                            view! {
                                <tr>
                                    <td class=TD>
                                        <A href=href attr:aria-label=label attr:class="inline-flex items-center gap-2 font-bold text-slate-200 underline underline-offset-2 hover:text-primary-300">
                                            "Closing note"
                                        </A>
                                        <div class="mt-1">{pill}</div>
                                    </td>
                                    <td class=TD>{note.outcome.map(|o| o.label()).unwrap_or("Not chosen yet")}</td>
                                    <td class=TD>{note.author_name}</td>
                                    <td class=TD>{by}</td>
                                    <td class=format!("{TD} whitespace-nowrap")>{date}</td>
                                </tr>
                            }
                        })
                        .collect_view()}
                </EdgeTable>
            </div>
        }
        .into_any()
    };

    view! {
        <div class="space-y-[18px]">
            <h2 class=SERIF_PAGE_H2>"Closing"</h2>
            <section class=format!("{CARD} px-[22px] pt-5 pb-[18px]") aria-labelledby="closing-notes-heading">
                <div class=CARD_HEAD>
                    <div class="flex flex-wrap items-center gap-2.5">
                        <h3 id="closing-notes-heading" class="font-serif text-[20px] font-semibold">"Closing notes"</h3>
                        <VolunteersOnlyBadge />
                    </div>
                    <Show when=can_start>
                        <button type="button" class=BTN_PRIMARY on:click=start prop:disabled=move || starting.get()>
                            {icon(Icon::Plus, "h-4 w-4 flex-none")}
                            {move || if starting.get() { "Starting\u{2026}" } else { "Start closing note" }}
                        </button>
                    </Show>
                </div>
                <p class=format!("{MUTED} mt-2.5 text-[13.5px]")>
                    "Finalizing a closing note closes the case, or declines the case if it is awaiting review. When declining, the client sees the reason given."
                </p>
                <Show when=move || !start_error.get().is_empty()>
                    <p class=format!("{ERRTEXT} mt-2") role="alert">{move || start_error.get()}</p>
                </Show>
                {body}
            </section>
        </div>
    }
}
