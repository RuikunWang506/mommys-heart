//! The cases waiting for an admin to accept or decline them.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;

use crate::components::design::{
    icon, Icon, BTN, BTN_PRIMARY, BTN_SM, CARD, CARD_HEAD, CARD_PAD, FIELD, HINT, INPUT, LBL,
    SERIF_H2,
};
use crate::helpers::format::date_parts;
use crate::server_fns::cases::{
    accept_case_request, case_request_details, list_caseworkers, list_pending_case_requests,
    set_case_review_decision, CaseRequestInfo, Caseworker, PendingCaseRequest,
};
use crate::server_fns::err_text;
use crate::state::AppState;

pub fn short_date(stamp: &str) -> Option<String> {
    date_parts(stamp).map(|(month, day, _)| format!("{month} {day}"))
}

fn date_time(stamp: &str) -> String {
    let Some(date) = short_date(stamp) else {
        return stamp.to_string();
    };
    let Some((hour, minute)) = stamp
        .get(11..16)
        .and_then(|time| time.split_once(':'))
        .and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m)))
    else {
        return date;
    };
    let (hour12, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{date}, {hour12}:{minute} {half}")
}

fn request_title(request: &PendingCaseRequest) -> String {
    if request.from_signup {
        request.case.owner_full_name()
    } else {
        request.case.name.clone()
    }
}

fn request_source(from_signup: bool, owner: &str) -> String {
    if from_signup {
        "Applied online".to_string()
    } else {
        format!("From {owner}")
    }
}

#[derive(Clone, Copy)]
pub struct PendingRequests {
    pub items: RwSignal<Vec<PendingCaseRequest>>,
    pub loading: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
}

impl PendingRequests {
    pub fn load(reload: RwSignal<u32>) -> Self {
        let state = expect_context::<AppState>();
        let requests = Self {
            items: RwSignal::new(Vec::new()),
            loading: RwSignal::new(true),
            error: RwSignal::new(None),
        };
        let request_generation = RwSignal::new(0u64);
        Effect::new(move |_| {
            reload.track();
            if !state.has_operations_admin_permissions() {
                return;
            }
            requests.loading.set(true);
            request_generation.update(|generation| *generation += 1);
            let generation = request_generation.get_untracked();
            spawn_local(async move {
                let response = list_pending_case_requests().await;
                if request_generation.try_get_untracked() != Some(generation) {
                    return;
                }
                match response {
                    Ok(list) => {
                        // Keep the badge honest against what is on screen.
                        state.cases_pending_review.set(list.len() as i64);
                        let _ = requests.items.try_set(list);
                        let _ = requests.error.try_set(None);
                    }
                    Err(e) => {
                        let _ = requests.error.try_set(Some(err_text(e)));
                    }
                }
                let _ = requests.loading.try_set(false);
            });
        });
        requests
    }

    pub fn oldest(&self) -> Option<PendingCaseRequest> {
        self.items.with(|items| {
            items
                .iter()
                .filter(|request| request.requested_at.is_some())
                .min_by(|a, b| a.requested_at.cmp(&b.requested_at))
                .or(items.first())
                .cloned()
        })
    }
}

#[component]
pub fn CaseRequests(
    requests: PendingRequests,
    selected: RwSignal<Option<String>>,
) -> impl IntoView {
    move || {
        if let Some(msg) = requests.error.get() {
            return view! { <p class="text-sm text-rose-300">"Could not load case requests: " {msg}</p> }
                .into_any();
        }
        if requests.loading.get() && requests.items.with(Vec::is_empty) {
            return view! { <p class="text-sm text-slate-500">"Loading\u{2026}"</p> }.into_any();
        }
        let list = requests.items.get();
        if list.is_empty() {
            return view! {
                <p class="py-2 text-sm text-slate-400">"No case requests are waiting for review."</p>
            }
            .into_any();
        }
        view! {
            <ul class="mt-1.5">
                {list
                    .into_iter()
                    .map(|request| {
                        let title = request_title(&request);
                        let source = request_source(request.from_signup, &request.case.owner_full_name());
                        let date = request.requested_at.as_deref().and_then(short_date);
                        let case_id = request.case.id.clone();
                        let is_selected = {
                            let case_id = case_id.clone();
                            move || selected.get().as_deref() == Some(case_id.as_str())
                        };
                        view! {
                            <li class="border-t border-primary-100 first:border-t-0">
                                <button
                                    type="button"
                                    on:click=move |_| selected.set(Some(case_id.clone()))
                                    aria-current=move || is_selected().then_some("true")
                                    class="group my-0.5 flex min-h-[52px] w-full items-center gap-2.5 rounded-xl px-1 py-2.5 text-left aria-[current=true]:bg-white aria-[current=true]:pl-3.5 aria-[current=true]:shadow-[inset_4px_0_0_var(--color-primary-600),0_4px_14px_rgba(80,60,30,0.06)]"
                                >
                                    <span class="min-w-0 flex-1">
                                        <span class="block line-clamp-2 break-words text-[14.5px] font-semibold text-slate-200 group-aria-[current=true]:font-bold">{title}</span>
                                        <span class="text-[13.5px] text-slate-500">
                                            {source}
                                            {date.map(|date| format!(" \u{b7} {date}"))}
                                        </span>
                                    </span>
                                    {icon(Icon::ChevronRight, "h-4 w-4 shrink-0 text-slate-500")}
                                </button>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    }
}

#[component]
pub fn CaseRequestReview(
    case_id: String,
    reload: RwSignal<u32>,
    on_open_full: Callback<()>,
    on_decided: Callback<String>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let case_id = StoredValue::new(case_id);
    let details = RwSignal::new(None::<Result<Option<CaseRequestInfo>, String>>);
    let caseworkers = RwSignal::new(Vec::<Caseworker>::new());
    let name = RwSignal::new(String::new());
    let assignee = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let decided = RwSignal::new(false);
    let busy = move || saving.get() || decided.get();
    let error = RwSignal::new(None::<String>);
    let declining = RwSignal::new(false);
    let reason = RwSignal::new(String::new());
    let site_admin = state.is_site_admin();

    let details_generation = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        details_generation.update(|generation| *generation += 1);
        let generation = details_generation.get_untracked();
        spawn_local(async move {
            let result = case_request_details(case_id.get_value())
                .await
                .map_err(err_text);
            if details_generation.try_get_untracked() != Some(generation) {
                return;
            }
            if let Ok(Some(info)) = &result {
                if name.try_with_untracked(String::is_empty) == Some(true) {
                    let _ = name.try_set(info.case.name.clone());
                }
            }
            let _ = details.try_set(Some(result));
        });
    });
    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(list) = list_caseworkers().await {
                let _ = caseworkers.try_set(list);
            }
        });
    });

    let finish = move |message: String| {
        let _ = decided.try_set(true);
        let _ = saving.try_set(false);
        on_decided.run(message);
        reload.update(|r| *r += 1);
        state.refresh_badges();
    };

    let accept = move |_| {
        let new_name = name.get_untracked().trim().to_string();
        if new_name.is_empty() {
            error.set(Some("Give the case a name.".to_string()));
            return;
        }
        saving.set(true);
        error.set(None);
        spawn_local(async move {
            match accept_case_request(case_id.get_value(), new_name, assignee.get_untracked()).await
            {
                Ok(message) => finish(message),
                Err(e) => {
                    let _ = error.try_set(Some(err_text(e)));
                    let _ = saving.try_set(false);
                }
            }
        });
    };

    let confirm_decline = move |_| {
        let text = reason.get_untracked().trim().to_string();
        if text.is_empty() {
            error.set(Some(
                "Please give a reason so the client knows why.".to_string(),
            ));
            return;
        }
        saving.set(true);
        error.set(None);
        spawn_local(async move {
            match set_case_review_decision(case_id.get_value(), false, text).await {
                Ok(()) => finish("Case declined. The client was told why.".to_string()),
                Err(e) => {
                    let _ = error.try_set(Some(err_text(e)));
                    let _ = saving.try_set(false);
                }
            }
        });
    };

    let row = |label: &'static str, value: AnyView| {
        view! {
            <div class="grid grid-cols-1 gap-1 border-t border-sand-300 py-2.5 first:border-t-0 sm:grid-cols-[170px_minmax(0,1fr)] sm:gap-3">
                <dt class="text-slate-500">{label}</dt>
                <dd>{value}</dd>
            </div>
        }
    };

    move || {
        let info = match details.get() {
            None => {
                return view! { <p class="text-sm text-slate-500">"Loading request\u{2026}"</p> }
                    .into_any()
            }
            Some(Err(message)) => {
                return view! { <p class="text-sm text-rose-300" role="alert">{message}</p> }
                    .into_any()
            }
            Some(Ok(None)) => {
                return view! { <p class="text-sm text-slate-400">"Case not found."</p> }.into_any()
            }
            Some(Ok(Some(info))) => info,
        };
        let first = if info.client_first_name.trim().is_empty() {
            "the client".to_string()
        } else {
            info.client_first_name.clone()
        };
        let heading = if info.from_signup {
            info.case.owner_full_name()
        } else {
            info.case.name.clone()
        };
        let source = request_source(info.from_signup, &info.case.owner_full_name());
        let when = info.requested_at.as_deref().map(date_time);
        let possible_match = info.possible_match.clone().map(|found| {
            let reasons = found.reasons.join(", ");
            view! {
                <div role="note" class="flex items-start gap-3 rounded-2xl border border-caution-300 bg-primary-50 px-4 py-3.5">
                    {icon(Icon::Warning, "mt-0.5 h-4 w-4 shrink-0 text-caution-800")}
                    <span class="flex-1">
                        <span class="block font-bold text-slate-200">
                            "Possible match: contact \u{201c}" {found.name} "\u{201d}"
                        </span>
                        <span class="text-[13.5px] text-slate-500">
                            {reasons} ". Check before accepting so you don't create a second record."
                        </span>
                    </span>
                    <A href=format!("/contacts/{}", found.contact_id) attr:class=BTN_SM>"Compare"</A>
                </div>
            }
        });
        let mut facts = Vec::new();
        if !info.phone.trim().is_empty() {
            facts.push(row("Phone", info.phone.clone().into_any()));
        }
        if !info.email.trim().is_empty() {
            facts.push(row("Email", info.email.clone().into_any()));
        }
        if !info.services.is_empty() {
            let pills = info
                .services
                .iter()
                .map(|service| view! {
                    <span class="mr-1.5 mb-1.5 inline-flex rounded-full bg-sand-200 px-[11px] py-[3px] text-[13px] font-semibold text-ink-600">
                        {service.clone()}
                    </span>
                })
                .collect_view();
            facts.push(row(
                "Support needed",
                view! { <div>{pills}</div> }.into_any(),
            ));
        }
        if !info.summary.trim().is_empty() {
            facts.push(row(
                "In their words",
                format!("\u{201c}{}\u{201d}", info.summary.trim()).into_any(),
            ));
        }
        let has_facts = !facts.is_empty();
        let hint = if site_admin {
            format!(
                "Accepting opens the case under this name, assigns the caseworker you pick as a manager, and emails the people on the case, including {first}, that it was accepted and the case team will be in touch."
            )
        } else {
            format!(
                "Accepting opens the case under this name and emails the people on the case, including {first}, that it was accepted. Picking a caseworker requests access for them; a site admin approves it."
            )
        };

        view! {
            <div class="flex flex-col gap-5">
                <div>
                    <p class="flex flex-wrap items-center gap-2">
                        <span class="inline-flex items-center gap-1.5 rounded-full bg-primary-100 px-[11px] py-[3px] text-[13px] font-semibold text-caution-800">
                            {icon(Icon::Clock, "h-2.5 w-2.5")}
                            "Pending case request"
                        </span>
                        <span class="text-[13.5px] text-slate-500">
                            {source} {when.map(|when| format!(" \u{b7} {when}"))}
                        </span>
                    </p>
                    <h2 class="mt-2.5 font-serif text-[34px] font-semibold leading-tight text-slate-200">{heading}</h2>
                </div>
                {possible_match}
                <section class=format!("{CARD} {CARD_PAD}")>
                    <div class=CARD_HEAD>
                        <h3 class=SERIF_H2>{format!("What {first} told us")}</h3>
                        <button type="button" on:click=move |_| on_open_full.run(()) class="text-[13.5px] font-semibold text-primary-300 hover:text-primary-800">
                            "Open full application"
                        </button>
                    </div>
                    {if has_facts {
                        view! { <dl class="mt-1.5">{facts}</dl> }.into_any()
                    } else {
                        view! { <p class="mt-3 text-sm text-slate-500">"Nothing was recorded with this request."</p> }.into_any()
                    }}
                </section>
                <section class=format!("{CARD} {CARD_PAD}")>
                    <div class=CARD_HEAD>
                        <h3 class=SERIF_H2>"Accept or decline"</h3>
                    </div>
                    <div class="mt-4 grid grid-cols-1 gap-3.5 sm:grid-cols-2">
                        <div class=FIELD>
                            <label class=LBL for="request-case-name">"Case name"</label>
                            <input
                                id="request-case-name"
                                class=INPUT
                                prop:value=move || name.get()
                                on:input=move |ev| name.set(event_target_value(&ev))
                            />
                        </div>
                        <div class=FIELD>
                            <label class=LBL for="request-caseworker">"Assign caseworker"</label>
                            <select
                                id="request-caseworker"
                                class=INPUT
                                on:change=move |ev| assignee.set(event_target_value(&ev))
                            >
                                <option value="" selected=move || assignee.get().is_empty()>"Don\u{2019}t assign yet"</option>
                                {move || caseworkers.get().into_iter().map(|worker| {
                                    let id = worker.id.clone();
                                    let plural = if worker.open_cases == 1 { "" } else { "s" };
                                    view! {
                                        <option value=worker.id selected=move || assignee.get() == id>
                                            {format!("{} ({} open case{plural})", worker.name, worker.open_cases)}
                                        </option>
                                    }
                                }).collect_view()}
                            </select>
                        </div>
                    </div>
                    <p class=format!("mt-2.5 {HINT}")>{hint}</p>
                    {move || error.get().map(|msg| view! {
                        <p class="mt-2 text-sm text-rose-300" role="alert">{msg}</p>
                    })}
                    <Show when=move || declining.get()>
                        <div class="mt-3.5 space-y-2">
                            <label for="request-decline-reason" class=LBL>"Reason (shown to the client)"</label>
                            <textarea
                                id="request-decline-reason"
                                rows="2"
                                class=INPUT
                                placeholder="e.g. Outside our service area; referred to Lakeside Legal Aid."
                                prop:disabled=busy
                                prop:value=move || reason.get()
                                on:input=move |ev| reason.set(event_target_value(&ev))
                            ></textarea>
                        </div>
                    </Show>
                    <div class="mt-3.5 flex flex-wrap justify-between gap-2">
                        {move || if declining.get() {
                            view! {
                                <div class="flex gap-2">
                                    <button type="button" class=BTN prop:disabled=busy on:click=confirm_decline>
                                        {move || if saving.get() { "Saving\u{2026}" } else { "Confirm decline" }}
                                    </button>
                                    <button
                                        type="button"
                                        class=BTN
                                        on:click=move |_| {
                                            declining.set(false);
                                            error.set(None);
                                        }
                                    >
                                        "Cancel"
                                    </button>
                                </div>
                            }
                            .into_any()
                        } else {
                            view! {
                                <button type="button" class=BTN prop:disabled=busy on:click=move |_| declining.set(true)>
                                    "Decline and choose a reason"
                                </button>
                            }
                            .into_any()
                        }}
                        <Show when=move || !declining.get()>
                            <button type="button" class=BTN_PRIMARY prop:disabled=busy on:click=accept>
                                {move || if saving.get() { "Saving\u{2026}" } else { "Accept and create case" }}
                            </button>
                        </Show>
                    </div>
                </section>
            </div>
        }
        .into_any()
    }
}
