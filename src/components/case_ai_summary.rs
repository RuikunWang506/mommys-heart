//! The AI Case Summary and AI Proposed Action Plan cards on a case's Overview.
//!
//! Both are staff only and always labelled as AI-generated. The summary keeps
//! every point tied to the records it came from; a proposed action changes
//! nothing until someone approves it, which adds it to the approved case plan.

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::case_overview::month_day;
use crate::server_fns::case_ai_summary::{
    decide_ai_action, get_case_ai_summary, mark_ai_summary_reviewed, refresh_case_ai_summary,
    AiAction, AiDecision, AiMode, AiPoint, AiPriority, AiSource, CaseAiSummary,
    CaseAiSummaryView,
};
use crate::server_fns::case_plan::{list_plan_assignees, PlanAssignee};
use crate::server_fns::err_text;
use crate::state::now_stamp;

const CARD: &str =
    "rounded-card border border-slate-800 bg-slate-900 px-6 pt-[22px] pb-4 shadow-card";
const PILL: &str =
    "inline-flex items-center gap-1.5 rounded-full px-[11px] py-[3px] text-[13px] font-semibold leading-5 whitespace-nowrap";
const AI_PILL: &str = "bg-[#efe7fb] text-[#5b2c99]";
const LOCK_PILL: &str = "border border-[#fcd34d] bg-[#fffdf5] text-[#7a4a06]";
const CHIP: &str = "inline-flex items-center rounded-full border border-slate-700 bg-slate-950 px-2 py-0.5 text-[12px] font-semibold text-slate-400";
const PRIMARY: &str = "inline-flex min-h-[34px] items-center rounded-full bg-primary-600 px-3.5 text-[13.5px] font-semibold text-white hover:bg-primary-700 disabled:opacity-60";
const SECONDARY: &str = "inline-flex min-h-[34px] items-center gap-1.5 rounded-full border border-slate-700 bg-slate-900 px-3.5 text-[13.5px] font-semibold text-slate-200 hover:bg-slate-950 disabled:opacity-60";
const FORM: &str = "mt-3 grid gap-x-4 gap-y-3 rounded-[14px] bg-[#fdfaf5] px-4 py-3.5 sm:grid-cols-2";
const FIELD: &str = "flex min-w-0 flex-col gap-1.5";
const FIELD_LABEL: &str = "text-[13.5px] font-bold text-[#4a4038]";
const FIELD_INPUT: &str = "min-h-[42px] w-full rounded-xl border border-[#d9ccb8] bg-slate-900 px-3.5 py-2 text-[14.5px] text-slate-100 focus:border-primary-500 focus:outline-none";
/// Sections shown before "Show all sections".
const FIRST_SECTIONS: usize = 3;

#[component]
pub fn CaseAiSummaryCards(
    case_id: String,
    /// Run after an approval adds an action to the approved case plan.
    on_plan_changed: Callback<()>,
) -> impl IntoView {
    let case_sv = StoredValue::new(case_id);
    let data = RwSignal::new(None::<CaseAiSummaryView>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let refreshing = RwSignal::new(false);
    let version = RwSignal::new(None::<i32>);
    let assignees = RwSignal::new(Vec::<PlanAssignee>::new());

    let load = move || {
        let Some(case_id) = case_sv.try_get_value() else {
            return;
        };
        let wanted = version.get_untracked();
        spawn_local(async move {
            let result = get_case_ai_summary(case_id, wanted).await;
            let _ = loading.try_set(false);
            match result {
                Ok(found) => {
                    let _ = data.try_set(Some(found));
                    let _ = error.try_set(String::new());
                }
                Err(e) => {
                    let _ = error.try_set(err_text(e));
                }
            }
        });
    };
    load();

    // Assignees are only needed by someone who can approve.
    Effect::new(move |loaded: Option<bool>| {
        let can_review = data.with(|d| d.as_ref().is_some_and(|d| d.can_review));
        if can_review && loaded != Some(true) {
            let case_id = case_sv.get_value();
            spawn_local(async move {
                if let Ok(found) = list_plan_assignees(case_id).await {
                    let _ = assignees.try_set(found);
                }
            });
            return true;
        }
        loaded.unwrap_or(false)
    });

    let refresh = move |_| {
        if refreshing.get_untracked() {
            return;
        }
        refreshing.set(true);
        notice.set(String::new());
        error.set(String::new());
        let case_id = case_sv.get_value();
        spawn_local(async move {
            let result = refresh_case_ai_summary(case_id).await;
            let _ = refreshing.try_set(false);
            match result {
                Ok(found) => {
                    let _ = version.try_set(None);
                    let _ = notice.try_set(found.notice.clone());
                    let _ = data.try_set(Some(found));
                }
                Err(e) => {
                    let _ = error.try_set(err_text(e));
                    load();
                }
            }
        });
    };

    let on_decided = Callback::new(move |_| {
        load();
        on_plan_changed.run(());
    });

    let summary_card = move || {
        let Some(view_data) = data.get() else {
            let message = if loading.get() {
                "Loading\u{2026}".to_string()
            } else {
                error.get()
            };
            return view! {
                <section class=CARD aria-labelledby="ai-summary-heading">
                    <h2 id="ai-summary-heading" class="text-2xl font-semibold">"AI Case Summary"</h2>
                    <p class="py-4 text-sm text-slate-500">{message}</p>
                </section>
            }
            .into_any();
        };
        let viewing_latest = view_data
            .summary
            .as_ref()
            .is_none_or(|s| s.version == view_data.latest_version);
        view! {
            <SummaryCard
                view_data=view_data
                viewing_latest=viewing_latest
                refreshing=refreshing
                version=version
                notice=notice
                error=error
                on_refresh=Callback::new(refresh)
                on_reload=Callback::new(move |_| load())
            />
        }
        .into_any()
    };

    let plan_card = move || {
        let view_data = data.get()?;
        let summary = view_data.summary.clone()?;
        let viewing_latest = summary.version == view_data.latest_version;
        Some(view! {
            <PlanCard
                summary=summary
                can_decide=view_data.can_review && viewing_latest
                assignees=assignees
                on_decided=on_decided
            />
        })
    };

    view! {
        {summary_card}
        {plan_card}
    }
}

#[component]
fn SummaryCard(
    view_data: CaseAiSummaryView,
    viewing_latest: bool,
    refreshing: RwSignal<bool>,
    version: RwSignal<Option<i32>>,
    notice: RwSignal<String>,
    error: RwSignal<String>,
    on_refresh: Callback<leptos::ev::MouseEvent>,
    on_reload: Callback<()>,
) -> impl IntoView {
    let show_sources = RwSignal::new(false);
    let show_all = RwSignal::new(false);
    let reviewing = RwSignal::new(false);
    let CaseAiSummaryView {
        summary,
        history,
        newer_information_waiting,
        last_attempt_failed,
        generating,
        mode,
        can_refresh,
        can_review,
        ..
    } = view_data;

    let review_status = summary.as_ref().map(|s| {
        if s.reviewed_by_name.is_empty() {
            "AI-generated\u{2014}pending professional review".to_string()
        } else {
            format!("Reviewed by {}, {}", s.reviewed_by_name, month_day(&s.reviewed_on))
        }
    });

    let refresh_button = can_refresh.then(|| {
        let label = if summary.is_some() { "Refresh" } else { "Generate summary" };
        view! {
            <button type="button" class=SECONDARY on:click=move |ev| on_refresh.run(ev)
                prop:disabled=move || refreshing.get() || generating>
                {move || if refreshing.get() || generating { "Generating\u{2026}" } else { label }}
            </button>
        }
    });

    let history_picker = (history.len() > 1).then(|| {
        let options = history
            .iter()
            .map(|h| {
                let value = h.version.to_string();
                let text = format!("Version {} \u{b7} {}", h.version, month_day(&h.generated_at));
                view! { <option value=value>{text}</option> }
            })
            .collect::<Vec<_>>();
        let current = summary.as_ref().map(|s| s.version.to_string()).unwrap_or_default();
        view! {
            <label class="sr-only" for="ai-summary-version">"Summary version"</label>
            <select id="ai-summary-version" class="min-h-[34px] rounded-full border border-slate-700 bg-slate-900 px-3 text-[13.5px] font-semibold text-slate-200"
                prop:value=current
                on:change=move |ev| {
                    let picked = event_target_value(&ev).parse::<i32>().ok();
                    version.set(picked);
                    on_reload.run(());
                }>
                {options}
            </select>
        }
    });

    let status_lines = {
        let mut lines: Vec<(&'static str, String)> = Vec::new();
        if !viewing_latest {
            lines.push(("text-[#7a4a06]", "You are looking at an earlier version.".into()));
        } else if newer_information_waiting {
            lines.push((
                "text-[#7a4a06]",
                "Newer information is waiting: case records changed since this version.".into(),
            ));
        } else if summary.is_some() {
            lines.push(("text-slate-500", "No newer information waiting.".into()));
        }
        if !last_attempt_failed.is_empty() {
            lines.push((
                "text-rose-300",
                format!("The last attempt failed, so this is the previous version. {last_attempt_failed}"),
            ));
        }
        lines
            .into_iter()
            .map(|(class, text)| view! { <p class=format!("text-[13px] {class}")>{text}</p> })
            .collect::<Vec<_>>()
    };

    let body = match summary.clone() {
        None => {
            let message = match mode {
                AiMode::Off => "AI case summaries are turned off on this server. They stay off until the organization approves sending case records to Azure OpenAI.",
                _ if can_refresh => "No summary yet. Generate one from this case's notes and intake answers.",
                _ => "No summary yet. Someone who can edit this case can generate one.",
            };
            view! { <p class="py-4 text-sm text-slate-500">{message}</p> }.into_any()
        }
        Some(s) => {
            let summary_id = StoredValue::new(s.id.clone());
            let sources = StoredValue::new(s.sources.clone());
            let section_count = s.sections.iter().filter(|x| !x.points.is_empty()).count();
            let sections = s
                .sections
                .clone()
                .into_iter()
                .filter(|x| !x.points.is_empty())
                .enumerate()
                .map(|(i, section)| {
                    let points = section
                        .points
                        .into_iter()
                        .map(|p| view! { <PointItem point=p sources=sources.get_value() /> })
                        .collect::<Vec<_>>();
                    let folded = i >= FIRST_SECTIONS;
                    let hidden = move || folded && !show_all.get();
                    view! {
                        <section class="border-t border-slate-800 pt-3" class:hidden=hidden>
                            <h3 class="text-[15px] font-bold text-slate-100">{section.kind.label()}</h3>
                            <ul class="mt-1.5 flex flex-col gap-2">{points}</ul>
                        </section>
                    }
                })
                .collect::<Vec<_>>();
            let sources_list = move || {
                sources
                    .get_value()
                    .into_iter()
                    .map(|src| {
                        let date = if src.date.is_empty() { String::new() } else { format!(" \u{b7} {}", month_day(&src.date)) };
                        view! {
                            <li class="text-[13px] text-slate-300">
                                <span class=CHIP>{src.id}</span>" "{src.label}{date}
                            </li>
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let reviewed = !s.reviewed_by_name.is_empty();
            let mark_reviewed = move |_| {
                if reviewing.get_untracked() {
                    return;
                }
                reviewing.set(true);
                let id = summary_id.get_value();
                spawn_local(async move {
                    let result = mark_ai_summary_reviewed(id).await;
                    let _ = reviewing.try_set(false);
                    match result {
                        Ok(()) => on_reload.run(()),
                        Err(e) => {
                            let _ = error.try_set(err_text(e));
                        }
                    }
                });
            };
            view! {
                <Show when=move || show_sources.get()>
                    <div class="mt-3 rounded-[14px] bg-slate-950 px-4 py-3">
                        <p class="text-[13px] font-bold text-slate-200">"Records this version was given"</p>
                        <ul class="mt-2 flex flex-col gap-1.5">{sources_list}</ul>
                        <p class="mt-2 text-[12.5px] text-slate-500">"Names, contact details, dates of birth and ID numbers were left out before anything was sent."</p>
                    </div>
                </Show>
                <div class="mt-3 flex flex-col gap-3">{sections}</div>
                {(section_count > FIRST_SECTIONS).then(|| view! {
                    <button type="button" class="mt-3 text-sm font-semibold text-primary-300 hover:underline"
                        on:click=move |_| show_all.update(|v| *v = !*v)>
                        {move || if show_all.get() { "Show fewer sections".to_string() } else { format!("Show all {section_count} sections") }}
                    </button>
                })}
                <div class="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-slate-800 pt-3">
                    <p class="text-[12.5px] text-slate-500">"Client and third-party statements are attributed, not verified. Check each point against its source."</p>
                    {(can_review && viewing_latest && !reviewed).then(|| view! {
                        <button type="button" class=SECONDARY on:click=mark_reviewed prop:disabled=move || reviewing.get()>
                            "Mark summary as reviewed"
                        </button>
                    })}
                </div>
            }
            .into_any()
        }
    };

    let meta = summary.as_ref().map(|s| {
        let through = s.sources_through();
        let through = if through.is_empty() { String::new() } else { format!(" through {}", month_day(&through)) };
        format!(
            "Version {} \u{b7} generated {} by {} \u{b7} {} records{through} \u{b7} no SharePoint files read",
            s.version,
            month_day(&s.generated_at),
            s.requested_by_name,
            s.sources.len()
        )
    });
    let demo_note = summary.as_ref().is_some_and(|s| s.generator == "demo").then(|| view! {
        <p class="mt-1 text-[13px] font-semibold text-[#7a4a06]">
            "Demo version: written from the records by fixed rules, not by an AI model. For testing on demo data."
        </p>
    });

    view! {
        <section class=CARD aria-labelledby="ai-summary-heading">
            <div class="-mx-6 flex flex-wrap items-start justify-between gap-3 border-b border-slate-800 px-6 pb-3.5">
                <div class="min-w-0 flex-[1_1_260px]">
                    <p class="flex flex-wrap items-center gap-2">
                        <span class=format!("{PILL} {AI_PILL}")>"AI"</span>
                        {review_status.map(|text| view! { <span class=format!("{PILL} bg-slate-950 text-slate-300")>{text}</span> })}
                        <span class=format!("{PILL} {LOCK_PILL}")>"Volunteers only"</span>
                    </p>
                    <h2 id="ai-summary-heading" class="mt-2.5 text-2xl font-semibold">"AI Case Summary"</h2>
                    {meta.map(|m| view! { <p class="mt-0.5 text-[13.5px] text-slate-500">{m}</p> })}
                    {demo_note}
                    {status_lines}
                </div>
                <div class="flex shrink-0 flex-wrap items-center gap-2">
                    {summary.is_some().then(|| view! {
                        <button type="button" class=SECONDARY aria-expanded=move || show_sources.get().to_string()
                            on:click=move |_| show_sources.update(|v| *v = !*v)>
                            {move || if show_sources.get() { "Hide sources" } else { "View sources" }}
                        </button>
                    })}
                    {history_picker}
                    {refresh_button}
                </div>
            </div>
            <Show when=move || !notice.get().is_empty()>
                <p role="status" class="mt-3 text-sm text-[#7a4a06]">{move || notice.get()}</p>
            </Show>
            <Show when=move || !error.get().is_empty()>
                <p role="alert" class="mt-3 text-sm text-rose-300">{move || error.get()}</p>
            </Show>
            {body}
        </section>
    }
}

#[component]
fn PointItem(point: AiPoint, sources: Vec<AiSource>) -> impl IntoView {
    let chips = point
        .sources
        .iter()
        .map(|id| {
            let label = sources
                .iter()
                .find(|s| &s.id == id)
                .map(|s| {
                    if s.date.is_empty() {
                        s.label.clone()
                    } else {
                        format!("{} \u{b7} {}", s.label, month_day(&s.date))
                    }
                })
                .unwrap_or_else(|| id.clone());
            view! { <span class=CHIP title=id.clone()>{label}</span> }
        })
        .collect::<Vec<_>>();
    let date = (!point.date.is_empty()).then(|| format!("{} \u{b7} ", month_day(&point.date)));
    view! {
        <li class="text-[14.5px] leading-6 text-slate-200">
            <span class="font-semibold">{date}</span>{point.text.clone()}
            <span class="mt-1 flex flex-wrap items-center gap-1.5">
                <span class="text-[12px] font-semibold uppercase tracking-wide text-slate-500">{point.basis.label()}</span>
                {chips}
            </span>
        </li>
    }
}

#[component]
fn PlanCard(
    summary: CaseAiSummary,
    can_decide: bool,
    assignees: RwSignal<Vec<PlanAssignee>>,
    on_decided: Callback<()>,
) -> impl IntoView {
    let decided = summary.decided_count();
    let total = summary.actions.len();
    let sources = summary.sources.clone();
    let items = summary
        .actions
        .into_iter()
        .map(|action| {
            view! {
                <ActionItem
                    action=action
                    sources=sources.clone()
                    can_decide=can_decide
                    assignees=assignees
                    on_decided=on_decided
                />
            }
        })
        .collect::<Vec<_>>();
    let empty = (total == 0).then(|| {
        view! { <p class="py-4 text-sm text-slate-500">"This version proposes no actions."</p> }
    });
    view! {
        <section class=CARD aria-labelledby="ai-plan-heading">
            <div class="-mx-6 border-b border-slate-800 px-6 pb-3.5">
                <p class="flex flex-wrap items-center gap-2">
                    <span class=format!("{PILL} {AI_PILL}")>"AI"</span>
                    <span class=format!("{PILL} bg-slate-950 text-slate-300")>"AI-generated\u{2014}pending professional review"</span>
                    <span class=format!("{PILL} {LOCK_PILL}")>"Volunteers only"</span>
                </p>
                <h2 id="ai-plan-heading" class="mt-2.5 text-2xl font-semibold">"AI Proposed Action Plan"</h2>
                <p class="mt-0.5 text-[13.5px] text-slate-500">
                    {format!("Version {} \u{b7} {decided} of {total} decided \u{b7} nothing becomes a task until someone approves it", summary.version)}
                </p>
            </div>
            {empty}
            <ol class="mt-4 mb-2 flex flex-col gap-3">{items}</ol>
        </section>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Closed,
    Approve,
    Defer,
    Reject,
}

#[component]
fn ActionItem(
    action: AiAction,
    sources: Vec<AiSource>,
    can_decide: bool,
    assignees: RwSignal<Vec<PlanAssignee>>,
    on_decided: Callback<()>,
) -> impl IntoView {
    let panel = RwSignal::new(Panel::Closed);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let title = RwSignal::new(action.title.clone());
    let assignee = RwSignal::new(String::new());
    let follow_up = RwSignal::new(String::new());
    let reason = RwSignal::new(String::new());
    let action_id = StoredValue::new(action.id.clone());
    let ids = StoredValue::new(action.id.clone());
    let today = StoredValue::new(now_stamp()[..10].to_string());

    let detail = action.detail.clone();
    let priority_class = match detail.priority {
        AiPriority::High => "bg-[#fbe4e1] text-[#9b2c22]",
        AiPriority::Medium => "bg-[#fdf0e1] text-[#7c2d12]",
        AiPriority::Low => "bg-slate-950 text-slate-300",
    };
    let status = match action.decision {
        AiDecision::Proposed => format!("Approval pending: {}", detail.reviewer_role.to_lowercase()),
        AiDecision::Approved if action.in_plan => format!(
            "Approved by {}, {} \u{b7} in the approved case plan",
            action.decided_by_name,
            month_day(&action.decided_on)
        ),
        decision => format!(
            "{} by {}, {}",
            decision.label(),
            action.decided_by_name,
            month_day(&action.decided_on)
        ),
    };
    let reason_line = (!action.decision_reason.is_empty())
        .then(|| view! { <p class="mt-1 text-[13px] text-slate-500">{format!("Reason: {}", action.decision_reason)}</p> });

    let rationale = detail
        .rationale
        .iter()
        .cloned()
        .map(|p| view! { <PointItem point=p sources=sources.clone() /> })
        .collect::<Vec<_>>();
    let clarify = detail
        .staff_to_clarify
        .iter()
        .map(|c| view! { <li>{c.clone()}</li> })
        .collect::<Vec<_>>();
    let deadline = detail.documented_deadline.clone();

    let submit = move |decision: AiDecision| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let request = decide_ai_action(
            action_id.get_value(),
            decision,
            reason.get_untracked(),
            title.get_untracked(),
            assignee.get_untracked(),
            follow_up.get_untracked(),
        );
        spawn_local(async move {
            let result = request.await;
            let _ = busy.try_set(false);
            match result {
                Ok(()) => on_decided.run(()),
                Err(e) => {
                    let _ = error.try_set(err_text(e));
                }
            }
        });
    };

    let decision_form = move || {
        let id = ids.get_value();
        match panel.get() {
            Panel::Closed => ().into_any(),
            Panel::Approve => view! {
                <form class=FORM aria-label="Approve this action" on:submit=move |ev| { ev.prevent_default(); submit(AiDecision::Approved); }>
                    <div class=format!("{FIELD} sm:col-span-2")>
                        <label for=format!("{id}-title") class=FIELD_LABEL>"Action, as it will appear in the approved plan"</label>
                        <input id=format!("{id}-title") class=FIELD_INPUT required bind:value=title />
                    </div>
                    <div class=FIELD>
                        <label for=format!("{id}-assignee") class=FIELD_LABEL>"Assigned to"</label>
                        <select id=format!("{id}-assignee") class=FIELD_INPUT required bind:value=assignee>
                            <option value="">"Choose someone on this case"</option>
                            {move || assignees.get().into_iter().map(|a| view! { <option value=a.id>{a.name}</option> }).collect::<Vec<_>>()}
                        </select>
                    </div>
                    <div class=FIELD>
                        <label for=format!("{id}-follow-up") class=FIELD_LABEL>"Follow-up date"</label>
                        <input id=format!("{id}-follow-up") type="date" min=today.get_value() class=FIELD_INPUT bind:value=follow_up />
                    </div>
                    <div class="flex gap-2 sm:col-span-2">
                        <button type="submit" class=PRIMARY prop:disabled=move || busy.get()>"Approve and add to plan"</button>
                        <button type="button" class=SECONDARY on:click=move |_| panel.set(Panel::Closed)>"Cancel"</button>
                    </div>
                </form>
            }
            .into_any(),
            which @ (Panel::Defer | Panel::Reject) => {
                let decision = if which == Panel::Defer { AiDecision::Deferred } else { AiDecision::Rejected };
                let verb = if which == Panel::Defer { "Defer" } else { "Reject" };
                view! {
                    <form class=FORM aria-label=format!("{verb} this action") on:submit=move |ev| { ev.prevent_default(); submit(decision); }>
                        <div class=format!("{FIELD} sm:col-span-2")>
                            <label for=format!("{id}-reason") class=FIELD_LABEL>{format!("Why {}?", verb.to_lowercase())}</label>
                            <textarea id=format!("{id}-reason") class=FIELD_INPUT required rows="2" bind:value=reason></textarea>
                        </div>
                        <div class="flex gap-2 sm:col-span-2">
                            <button type="submit" class=PRIMARY prop:disabled=move || busy.get()>{verb}</button>
                            <button type="button" class=SECONDARY on:click=move |_| panel.set(Panel::Closed)>"Cancel"</button>
                        </div>
                    </form>
                }
                .into_any()
            }
        }
    };

    let controls = (can_decide && action.decision == AiDecision::Proposed).then(|| view! {
        <div class="mt-3 flex flex-wrap gap-2">
            <button type="button" class=PRIMARY on:click=move |_| panel.set(Panel::Approve)>"Approve"</button>
            <button type="button" class=SECONDARY on:click=move |_| panel.set(Panel::Defer)>"Defer"</button>
            <button type="button" class=SECONDARY on:click=move |_| panel.set(Panel::Reject)>"Reject"</button>
        </div>
    });

    let responds = action.detail.responds_to.clone();
    view! {
        <li class="rounded-[14px] border border-slate-800 bg-slate-950 px-4 py-3.5">
            <p class="text-[15.5px] font-bold text-slate-100">{format!("{}. {}", action.number, action.title)}</p>
            <div class="mt-1 text-[13.5px] text-slate-400">
                <span class="font-semibold">"Responds to: "</span>
                <ul class="mt-1"><PointItem point=responds sources=sources.clone() /></ul>
            </div>
            <p class="mt-2 flex flex-wrap items-center gap-2">
                <span class=format!("{PILL} {priority_class}")>{detail.priority.label()}</span>
                <span class=format!("{PILL} bg-slate-900 text-slate-300")>{detail.area.label()}</span>
                <span class="text-[13px] text-slate-500">{status}</span>
            </p>
            {reason_line}
            <details class="group mt-2">
                <summary class="cursor-pointer text-sm font-semibold text-primary-300">"Details"</summary>
                <div class="mt-2 flex flex-col gap-2 text-[14px] text-slate-300">
                    <p><span class="font-semibold">"The step: "</span>{detail.step.clone()}</p>
                    {(!rationale.is_empty()).then(|| view! {
                        <div>
                            <p class="font-semibold">"Why: facts and where they come from"</p>
                            <ul class="mt-1 flex flex-col gap-2">{rationale}</ul>
                        </div>
                    })}
                    <p><span class="font-semibold">"Priority: "</span>{detail.priority_reason.clone()}</p>
                    <p><span class="font-semibold">"Required reviewer: "</span>{detail.reviewer_role.clone()}</p>
                    <p><span class="font-semibold">"Documented deadline: "</span>
                        {match deadline {
                            Some(d) => view! { <ul class="mt-1"><PointItem point=d sources=sources.clone() /></ul> }.into_any(),
                            None => view! { <span>"None recorded. No deadline has been calculated."</span> }.into_any(),
                        }}
                    </p>
                    <p><span class="font-semibold">"Suggested follow-up: "</span>{detail.suggested_follow_up.clone()}</p>
                    {(!clarify.is_empty()).then(|| view! {
                        <div>
                            <p class="font-semibold">"What staff need to clarify"</p>
                            <ul class="mt-1 list-disc pl-5">{clarify}</ul>
                        </div>
                    })}
                </div>
            </details>
            {controls}
            {decision_form}
            <Show when=move || !error.get().is_empty()>
                <p role="alert" class="mt-2 text-sm text-rose-300">{move || error.get()}</p>
            </Show>
        </li>
    }
}
