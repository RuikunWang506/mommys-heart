use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::admin_cases::{short_date, CaseRequests, PendingRequests};
use crate::components::admin_requests::AdminRequestCenter;
use crate::components::design::{CARD, CARD_PAD, SERIF_H1};
use crate::components::possible_duplicates::PossibleDuplicates;
use crate::pages::cases::{CaseScope, CaseWorkspace};
use crate::server_fns::admin_requests::{list_active_admin_requests_by_kind, AdminRequestKind};
use crate::server_fns::cases::{admin_inactive_cases, InactiveCases};
use crate::state::AppState;

const COUNT_BADGE: &str =
    "rounded-full bg-primary-100 px-[7px] text-xs font-bold leading-[19px] text-caution-800";

#[component]
pub fn ManageCases(
    is_site_admin: bool,
    reload: RwSignal<u32>,
    selected_case_id: Option<String>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let selected = RwSignal::new(selected_case_id);
    let requests = PendingRequests::load(reload);
    let permission_requests = move || state.admin_case_request_pending.get();
    let idle_summary = Signal::derive(move || {
        let count = permission_requests();
        format!(
            "{count} permission request{}",
            if count == 1 { "" } else { "s" }
        )
    });
    view! {
        <CaseWorkspace
            scope=CaseScope::All
            selected=selected
            reload=reload
            idle_summary=idle_summary
            sidebar_top=move || view! {
                <section class="rounded-2xl border border-caution-300 bg-caution-50 px-3.5 pt-3 pb-0.5">
                    <h2 class="flex items-center gap-2 font-sans text-[14.5px] font-bold text-slate-200">
                        "Pending case requests"
                        {move || {
                            let pending = requests.items.with(Vec::len);
                            (pending > 0).then(|| view! { <span class=COUNT_BADGE>{pending}</span> })
                        }}
                    </h2>
                    <CaseRequests requests=requests selected=selected />
                </section>
            }
            idle_pane=move || view! {
                <AdminOverview
                    is_site_admin=is_site_admin
                    reload=reload
                    requests=requests
                    selected=selected
                />
            }
        />
    }
}

#[component]
fn AdminOverview(
    is_site_admin: bool,
    reload: RwSignal<u32>,
    requests: PendingRequests,
    selected: RwSignal<Option<String>>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let inactive = RwSignal::new(InactiveCases::default());
    let permission_since = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        generation.update(|current| *current += 1);
        let mine = generation.get_untracked();
        let current = move || generation.try_get_untracked() == Some(mine);
        spawn_local(async move {
            let summary = admin_inactive_cases().await;
            if !current() {
                return;
            }
            if let Ok(summary) = summary {
                let _ = inactive.try_set(summary);
            }
            let active =
                list_active_admin_requests_by_kind(AdminRequestKind::CaseCapabilities).await;
            if !current() {
                return;
            }
            if let Ok(active) = active {
                let oldest = active.into_iter().map(|request| request.created_at).min();
                let _ = permission_since.try_set(oldest);
            }
        });
    });

    let tile = "rounded-card border border-slate-800 bg-white px-[18px] py-4 text-left shadow-card hover:border-slate-700";
    let tile_number = "mt-0.5 font-serif text-[30px] font-semibold text-slate-200";
    let tile_note = "text-[13.5px] font-semibold text-primary-300";

    view! {
        <div class="flex flex-col gap-5">
            <div>
                <h2 class=SERIF_H1>"Admin overview"</h2>
                <p class="mt-1 text-slate-500">
                    "Pick a case or a request on the left. Admin work that isn't tied to one case lives here."
                </p>
            </div>
            <div class="grid grid-cols-1 gap-3.5 sm:grid-cols-3">
                <button
                    type="button"
                    class=tile
                    on:click=move |_| {
                        if let Some(oldest) = requests.oldest() {
                            selected.set(Some(oldest.case.id));
                        }
                    }
                >
                    <p class="text-[13.5px] text-slate-500">"Pending case requests"</p>
                    <p class=tile_number>{move || requests.items.with(Vec::len)}</p>
                    <p class=tile_note>
                        {move || match requests.oldest().and_then(|r| r.requested_at).as_deref().and_then(short_date) {
                            Some(date) => format!("Oldest from {date}"),
                            None if requests.items.with(Vec::is_empty) => "None waiting".to_string(),
                            None => "Waiting for a decision".to_string(),
                        }}
                    </p>
                </button>
                <a href="#case-permission-requests" class=tile>
                    <p class="text-[13.5px] text-slate-500">"Case-permission requests"</p>
                    <p class=tile_number>{move || state.admin_case_request_pending.get()}</p>
                    <p class=tile_note>
                        {move || match permission_since.get().as_deref().and_then(short_date) {
                            Some(date) => format!("Waiting since {date}"),
                            None => "None waiting".to_string(),
                        }}
                    </p>
                </a>
                <button
                    type="button"
                    class=tile
                    on:click=move |_| {
                        if let Some((id, _)) = inactive.get_untracked().oldest {
                            selected.set(Some(id));
                        }
                    }
                >
                    <p class="text-[13.5px] text-slate-500">"No activity 30+ days"</p>
                    <p class=tile_number>{move || inactive.get().count}</p>
                    <p class=format!("truncate {tile_note}")>
                        {move || inactive.get().oldest.map(|(_, name)| name).unwrap_or_else(|| "All cases active".to_string())}
                    </p>
                </button>
            </div>
            <section id="case-permission-requests" class=format!("{CARD} {CARD_PAD}")>
                <AdminRequestCenter
                    kind=AdminRequestKind::CaseCapabilities
                    is_site_admin=is_site_admin
                    reload=reload
                    compact=true
                />
            </section>
            <section class=format!("{CARD} {CARD_PAD}")>
                <PossibleDuplicates />
            </section>
        </div>
    }
}
