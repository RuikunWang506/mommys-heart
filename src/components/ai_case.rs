mod plan;
mod summary;

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;

pub(crate) use crate::components::case_overview::month_day;
use crate::components::design::{icon, Icon, Tone, VolunteersOnlyBadge};
use crate::helpers::format::date_parts;
use crate::server_fns::ai_case::{
    ai_generation_status, ai_overview, plan_history, start_ai_generation, ActionDecision,
    ActionView, AiRunStatus, CaseAiOverview, DecisionView, NewerInfo, PlanView, SourceRecordView,
    SummaryView,
};
use crate::server_fns::err_text;

pub use plan::{plan_history_href, title_key, AiPlanCard};
pub use summary::{summary_history_href, AiSummaryCard, UNVERIFIED_NOTE};

pub const AI_CARD: &str = "scroll-mt-4 overflow-hidden rounded-card border border-info-200 bg-white shadow-[0_6px_18px_rgba(26,102,168,.06)]";
pub const AI_HEAD: &str = "bg-linear-to-b from-info-25 to-white px-[18px] pt-5 pb-4 sm:px-[26px]";
pub const AI_BODY: &str = "flex flex-col gap-4 px-[18px] pt-2 pb-[22px] sm:px-[26px]";
pub const AI_FOOT: &str = "flex flex-wrap items-center justify-between gap-3 border-t border-info-50 bg-[#f8fbfe] px-[18px] py-4 sm:px-[26px]";
pub const BTN_SOFT: &str = "inline-flex min-h-[34px] items-center justify-center gap-[7px] whitespace-nowrap rounded-full border border-info-200 bg-white px-3.5 text-[13.5px] font-semibold leading-none text-info-600 no-underline hover:bg-info-25 hover:text-info-700 disabled:cursor-not-allowed disabled:opacity-55";
pub const BTN_BLUE: &str = "inline-flex min-h-10 items-center justify-center gap-[7px] whitespace-nowrap rounded-full border border-info-600 bg-info-600 px-[18px] text-[14.5px] font-semibold leading-none text-white no-underline hover:bg-info-700 disabled:cursor-not-allowed disabled:opacity-55";
pub const REF_CHIP: &str = "inline-flex items-center whitespace-nowrap rounded-full bg-info-50 px-[9px] align-baseline text-[12.5px] font-semibold leading-[21px] text-info-700 no-underline hover:bg-info-200";
pub const PILL: &str = "inline-flex items-center gap-1.5 rounded-full px-[11px] py-[3px] text-[13px] font-semibold leading-5";
pub const NOTICE: &str = "flex items-start gap-2.5 rounded-[14px] px-3.5 py-3 text-[14.5px]";
pub const NOTICE_YELLOW: &str = "border border-caution-300 bg-caution-50 text-caution-800";
pub const NOTICE_RED: &str = "border border-[#fecaca] bg-danger-50 text-[#7f1d1d]";
pub const ALERT_TEXT: &str = "text-[13.5px] font-semibold text-danger-700";
const POLL_EVERY: Duration = Duration::from_secs(3);

pub fn when(stamp: &str) -> String {
    let Some((m, d, _)) = date_parts(stamp) else {
        return stamp.to_string();
    };
    match stamp.get(11..16).and_then(clock) {
        Some(t) => format!("{m} {d}, {t}"),
        None => format!("{m} {d}"),
    }
}

pub fn when_long(stamp: &str) -> String {
    let Some((m, d, y)) = date_parts(stamp) else {
        return stamp.to_string();
    };
    match stamp.get(11..16).and_then(clock) {
        Some(t) => format!("{m} {d}, {y}, {t}"),
        None => format!("{m} {d}, {y}"),
    }
}

pub fn date_long(stamp: &str) -> String {
    date_parts(stamp)
        .map(|(m, d, y)| format!("{m} {d}, {y}"))
        .unwrap_or_else(|| stamp.to_string())
}

fn clock(hhmm: &str) -> Option<String> {
    let (h, min) = hhmm.split_once(':')?;
    let h = h.parse::<u32>().ok()?;
    let suffix = if h >= 12 { "PM" } else { "AM" };
    let h12 = match h % 12 {
        0 => 12,
        other => other,
    };
    Some(format!("{h12}:{min} {suffix}"))
}

pub fn plural(n: impl Into<i64>, one: &str, many: &str) -> String {
    let n = n.into();
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

pub fn join_and(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

pub fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn newer_breakdown(newer: &NewerInfo) -> String {
    let mut parts = Vec::new();
    if newer.notes > 0 {
        parts.push(plural(newer.notes, "case note", "case notes"));
    }
    if newer.contacts > 0 {
        parts.push(plural(newer.contacts, "change to People", "changes to People"));
    }
    if newer.status_changes > 0 {
        parts.push(plural(newer.status_changes, "case status change", "case status changes"));
    }
    if newer.legal_memos > 0 {
        parts.push(plural(newer.legal_memos, "approved legal memo", "approved legal memos"));
    }
    if newer.tasks > 0 {
        parts.push(plural(newer.tasks, "task update", "task updates"));
    }
    if newer.case_details > 0 {
        parts.push(plural(newer.case_details, "change to case details", "changes to case details"));
    }
    join_and(&parts)
}

pub fn newer_fact(newer: &NewerInfo) -> String {
    if newer.count == 0 {
        "None waiting".to_string()
    } else {
        format!("{} waiting", plural(newer.count, "update", "updates"))
    }
}

pub fn previous_decision_note(decision: &DecisionView, version: Option<i32>) -> String {
    let when = match version {
        Some(v) => format!("in version {v}"),
        None => month_day(&decision.decided_at),
    };
    if decision.reason.is_empty() {
        format!("{} {when}", decision.decision.label())
    } else {
        format!("{} {when}: {}", decision.decision.label(), decision.reason)
    }
}

pub fn focus_by_id(id: &str) {
    use leptos::wasm_bindgen::JsCast;
    if let Some(el) = document()
        .get_element_by_id(id)
        .and_then(|el| el.dyn_into::<leptos::web_sys::HtmlElement>().ok())
    {
        let _ = el.focus();
    }
}

pub fn with_role(name: &str, role: &str) -> String {
    if role.is_empty() {
        name.to_string()
    } else {
        format!("{name}, {role}")
    }
}

pub fn restricted_notice(message: &str) -> AnyView {
    view! {
        <div role="note" class=format!("{NOTICE} border border-slate-700 bg-sand-50 text-slate-200")>
            {icon(Icon::Lock, "mt-0.5 h-[18px] w-[18px] flex-none")}
            <p>{message.to_string()}</p>
        </div>
    }
    .into_any()
}

pub fn quoted(text: &str) -> String {
    if text.chars().next().is_some_and(char::is_lowercase) {
        text.to_string()
    } else {
        format!("\u{201c}{text}\u{201d}")
    }
}

pub fn sources_href(case_id: &str) -> String {
    format!("/cases/{case_id}/ai/sources")
}

pub fn action_href(case_id: &str, action_id: &str) -> String {
    format!("/cases/{case_id}/ai/actions/{action_id}")
}

pub fn pill(label: impl Into<String>, tone: Tone, kind: Option<Icon>) -> AnyView {
    view! {
        <span class=format!("{PILL} {}", tone.classes())>
            {kind.map(|kind| {
                if kind == Icon::Spinner {
                    icon(kind, "h-3.5 w-3.5 flex-none animate-spin motion-reduce:animate-none")
                } else {
                    icon(kind, "h-3.5 w-3.5 flex-none")
                }
            })}
            {label.into()}
        </span>
    }
    .into_any()
}

#[component]
pub fn AiBadge(#[prop(into)] label: String) -> impl IntoView {
    view! {
        <span class="inline-flex items-center gap-1.5 rounded-full border border-info-200 bg-white py-[3px] pr-2.5 pl-1 text-[12.5px] font-bold text-info-700">
            <span aria-hidden="true" class="inline-flex h-[22px] w-[22px] flex-none items-center justify-center rounded-full bg-info-600 text-[10.5px] text-white">
                "AI"
            </span>
            <span class="sr-only">"AI: "</span>
            {label}
        </span>
    }
}

pub fn source_label(sources: &[SourceRecordView], ref_id: &str) -> Option<String> {
    sources
        .iter()
        .find(|s| s.ref_id == ref_id)
        .map(|s| s.label.clone())
}

pub fn source_chips(case_id: &str, refs: &[String], sources: &[SourceRecordView]) -> AnyView {
    let href = sources_href(case_id);
    refs.iter()
        .filter_map(|r| source_label(sources, r))
        .map(|label| {
            view! {
                " "
                <A href=href.clone() attr:class=REF_CHIP attr:title="Open the sources for the AI sections">
                    <span class="sr-only">"Source: "</span>
                    {label}
                </A>
            }
        })
        .collect_view()
        .into_any()
}

pub struct CardMenu {
    pub id: &'static str,
    pub label: &'static str,
    pub items: Vec<MenuItem>,
}

pub struct CardHeader {
    pub heading_id: &'static str,
    pub title: &'static str,
    pub badge: String,
    pub state: (String, Tone, Option<Icon>),
    pub facts: Vec<(&'static str, String)>,
    pub facts_label: &'static str,
    pub sources_href: Option<String>,
    pub menu: Option<CardMenu>,
}

fn compact_fact(label: &str, value: &str) -> (Icon, String) {
    match label {
        "Covered" | "Covering" => (Icon::Document, value.to_string()),
        "Review" => {
            let text = match value {
                "Not yet" | "Not reviewed" => "Not reviewed yet".to_string(),
                "Not applicable" => "Review not applicable".to_string(),
                other => other.to_string(),
            };
            (Icon::Clock, text)
        }
        "Newer info" => match value {
            "None waiting" => (Icon::Check, "Nothing newer".to_string()),
            "Included" => (Icon::Check, "Newer info included".to_string()),
            "Not applicable" => (Icon::Check, "Nothing newer".to_string()),
            other => (Icon::Warning, other.to_string()),
        },
        _ if value == "Never" => (Icon::Calendar, format!("{label} never")),
        _ => {
            let date = value.split_once(", ").map(|(d, _)| d).unwrap_or(value);
            (Icon::Calendar, format!("{label} {date}"))
        }
    }
}

pub fn card_header(h: CardHeader) -> AnyView {
    let (state, tone, kind) = h.state;
    let compact = h
        .facts
        .iter()
        .map(|(label, value)| {
            let (kind, text) = compact_fact(label, value);
            view! {
                <li class="flex min-w-0 items-start gap-1.5">
                    {icon(kind, "mt-0.5 h-3.5 w-3.5 flex-none text-slate-500")}
                    <span>{text}</span>
                </li>
            }
        })
        .collect_view();
    let sources_link = h.sources_href.clone();
    let wide_actions = (h.sources_href.is_some() || h.menu.is_some()).then(|| {
        let sources = h.sources_href.clone().map(|href| {
            view! {
                <A href=href attr:class=BTN_SOFT>
                    {icon(Icon::Link, "h-4 w-4 flex-none")}
                    "View sources"
                </A>
            }
        });
        let menu = h.menu.as_ref().map(|m| view! { <MoreMenu id=m.id label=m.label items=m.items.clone() /> });
        view! { <div class="hidden flex-none items-center gap-2 sm:flex">{sources}{menu}</div> }
    });
    let phone_menu = h.menu.map(|m| {
        let mut items = m.items;
        if let Some(href) = h.sources_href {
            let navigate = leptos_router::hooks::use_navigate();
            items.insert(
                0,
                MenuItem {
                    label: "View sources".to_string(),
                    disabled: false,
                    run: Callback::new(move |_| navigate(&href, Default::default())),
                },
            );
        }
        view! { <div class="sm:hidden"><MoreMenu id=format!("{}-phone", m.id) label=m.label items=items /></div> }
    });
    view! {
        <div class=AI_HEAD>
            <div class="flex flex-wrap items-start justify-between gap-3">
                <div class="flex min-w-0 flex-wrap items-center gap-2">
                    <AiBadge label=h.badge />
                    <VolunteersOnlyBadge />
                </div>
                {wide_actions}
            </div>
            <div class="mt-2.5 flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5">
                <h2 id=h.heading_id class="min-w-0 font-serif text-[21px] font-semibold text-slate-200 sm:text-2xl">{h.title}</h2>
                <div class="flex items-center gap-2">
                    <span role="status" id=format!("{}-status", h.heading_id) tabindex="-1" class="rounded-full focus:outline-2 focus:outline-offset-2 focus:outline-info-600">{pill(state, tone, kind)}</span>
                    {phone_menu}
                </div>
            </div>
            <dl aria-label=h.facts_label class="mt-3 hidden gap-x-[18px] gap-y-1 text-[13.5px] text-[#4b5563] sm:grid sm:grid-cols-2">
                {h.facts
                    .into_iter()
                    .map(|(label, value)| {
                        let link = sources_link.clone().filter(|_| label == "Covered");
                        view! {
                            <div class="flex flex-wrap gap-x-1.5">
                                <dt class="font-bold text-slate-200">{label}</dt>
                                <dd>
                                    {value}
                                    {link.map(|href| view! {
                                        " \u{b7} "
                                        <A href=href attr:class="text-primary-300 underline underline-offset-[3px] hover:text-primary-800">"no SharePoint files read"</A>
                                    })}
                                </dd>
                            </div>
                        }
                    })
                    .collect_view()}
            </dl>
            <ul aria-label=h.facts_label class="mt-3 grid grid-cols-2 gap-x-3 gap-y-1.5 text-[13px] text-[#4b5563] sm:hidden">{compact}</ul>
        </div>
    }
    .into_any()
}

#[derive(Clone)]
pub struct MenuItem {
    pub label: String,
    pub disabled: bool,
    pub run: Callback<()>,
}

#[component]
pub fn MoreMenu(
    #[prop(into)] id: String,
    #[prop(into)] label: String,
    items: Vec<MenuItem>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let wrapper = NodeRef::<leptos::html::Div>::new();
    let toggle = NodeRef::<leptos::html::Button>::new();
    let refs: Vec<NodeRef<leptos::html::Button>> = items.iter().map(|_| NodeRef::new()).collect();
    let enabled: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| !item.disabled)
        .map(|(i, _)| i)
        .collect();
    let refs_sv = StoredValue::new(refs.clone());
    let enabled_sv = StoredValue::new(enabled);
    let active = RwSignal::new(0usize);
    let menu_id = format!("{id}-menu");

    let focus_nth = move |slot: usize| {
        let Some(index) = enabled_sv.with_value(|e| e.get(slot).copied()) else {
            return;
        };
        active.set(slot);
        if let Some(el) = refs_sv.with_value(|r| r.get(index).and_then(|n| n.get())) {
            let _ = el.focus();
        }
    };
    let close = move |refocus: bool| {
        open.set(false);
        if refocus {
            if let Some(el) = toggle.get() {
                let _ = el.focus();
            }
        }
    };
    let open_menu = move |slot_from_end: bool| {
        open.set(true);
        request_animation_frame(move || {
            let count = enabled_sv.try_with_value(Vec::len).unwrap_or(0);
            if count > 0 {
                focus_nth(if slot_from_end { count - 1 } else { 0 });
            }
        });
    };
    let on_menu_key = move |ev: leptos::ev::KeyboardEvent| {
        let count = enabled_sv.with_value(Vec::len);
        if count == 0 {
            return;
        }
        let current = active.get_untracked();
        match ev.key().as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                focus_nth((current + 1) % count);
            }
            "ArrowUp" => {
                ev.prevent_default();
                focus_nth((current + count - 1) % count);
            }
            "Home" => {
                ev.prevent_default();
                focus_nth(0);
            }
            "End" => {
                ev.prevent_default();
                focus_nth(count - 1);
            }
            "Escape" => {
                ev.prevent_default();
                close(true);
            }
            "Tab" => close(false),
            _ => {}
        }
    };
    let on_focus_out = move |ev: leptos::ev::FocusEvent| {
        use leptos::wasm_bindgen::JsCast;
        if open.try_get_untracked().is_none() {
            return;
        }
        let inside = match (ev.related_target(), wrapper.get_untracked()) {
            (Some(target), Some(root)) => target
                .dyn_ref::<leptos::web_sys::Node>()
                .is_some_and(|node| root.contains(Some(node))),
            _ => false,
        };
        if !inside {
            open.set(false);
        }
    };

    view! {
        <div class="relative" node_ref=wrapper on:focusout=on_focus_out>
            <button
                type="button"
                node_ref=toggle
                class=BTN_SOFT
                aria-label=label
                aria-haspopup="menu"
                aria-controls=menu_id.clone()
                aria-expanded=move || open.get().to_string()
                on:click=move |_| if open.get_untracked() { close(false) } else { open_menu(false) }
                on:keydown=move |ev: leptos::ev::KeyboardEvent| match ev.key().as_str() {
                    "ArrowDown" => {
                        ev.prevent_default();
                        open_menu(false);
                    }
                    "ArrowUp" => {
                        ev.prevent_default();
                        open_menu(true);
                    }
                    _ => {}
                }
            >
                "More"
                {icon(Icon::ChevronDown, "h-4 w-4 flex-none")}
            </button>
            <div
                id=menu_id
                role="menu"
                aria-label=format!("{} options", id)
                on:keydown=on_menu_key
                class=move || {
                    format!(
                        "absolute right-0 top-[42px] z-20 min-w-[220px] flex-col rounded-[14px] border border-slate-700 bg-white p-1.5 shadow-[0_10px_30px_rgba(60,40,20,.12)] {}",
                        if open.get() { "flex" } else { "hidden" },
                    )
                }
            >
                {items
                    .into_iter()
                    .zip(refs)
                    .map(|(item, node)| {
                        let run = item.run;
                        view! {
                            <button
                                type="button"
                                role="menuitem"
                                tabindex="-1"
                                node_ref=node
                                disabled=item.disabled
                                class="flex min-h-10 items-center gap-2.5 rounded-[10px] px-3 text-left text-[14px] text-slate-200 hover:bg-sand-300 focus:bg-sand-300 disabled:cursor-not-allowed disabled:text-[#8a7e72] disabled:hover:bg-transparent"
                                on:click=move |_| {
                                    close(true);
                                    run.run(());
                                }
                            >
                                {item.label}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

#[cfg(feature = "hydrate")]
mod clipboard {
    use leptos::wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch, js_namespace = ["navigator", "clipboard"], js_name = writeText)]
        pub fn write_text(text: &str) -> Result<js_sys::Promise, JsValue>;
    }
}

pub async fn copy_text(text: String) -> bool {
    #[cfg(feature = "hydrate")]
    {
        match clipboard::write_text(&text) {
            Ok(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_ok(),
            Err(_) => false,
        }
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = text;
        false
    }
}

pub fn copy_with_status(text: String, status: RwSignal<String>) {
    spawn_local(async move {
        let message = if copy_text(text).await {
            "Copied to the clipboard."
        } else {
            "Couldn't copy. Select the text and copy it instead."
        };
        let _ = status.try_set(message.to_string());
    });
}

pub fn is_generating(ov: &CaseAiOverview) -> bool {
    let running = |status: Option<AiRunStatus>| status == Some(AiRunStatus::Generating);
    running(ov.summary.as_ref().map(|s| s.status)) || running(ov.plan.as_ref().map(|p| p.status))
}

pub fn nothing_new(ov: &CaseAiOverview) -> bool {
    let failed = |status: Option<AiRunStatus>| status == Some(AiRunStatus::Failed);
    ov.newer_info.count == 0
        && !failed(ov.summary.as_ref().map(|s| s.status))
        && !failed(ov.plan.as_ref().map(|p| p.status))
}

pub fn covering(ov: &CaseAiOverview) -> String {
    let records = plural(ov.records_available, "record", "records");
    if ov.records_available_through.is_empty() {
        records
    } else {
        format!("{records} to {}", month_day(&ov.records_available_through))
    }
}

pub fn refresh_label(ov: &CaseAiOverview) -> String {
    if nothing_new(ov) {
        "Refresh (nothing new)".to_string()
    } else {
        "Refresh".to_string()
    }
}

pub fn summary_badge(summary: &SummaryView) -> String {
    use crate::server_fns::ai_case::SummaryReviewStatus as R;
    match summary.review_status {
        R::NotReviewed => "AI-generated\u{2014}pending professional review".to_string(),
        R::Reviewed => format!(
            "AI-generated. Reviewed by {}, {}",
            with_role(&summary.reviewed_by_name, &summary.reviewed_by_role),
            month_day(&summary.reviewed_at)
        ),
        R::ReviewedWithEdits => format!(
            "AI-generated. Reviewed with edits by {}, {}",
            with_role(&summary.reviewed_by_name, &summary.reviewed_by_role),
            month_day(&summary.reviewed_at)
        ),
    }
}

pub fn plan_badge(plan: &PlanView) -> String {
    let undecided = plan.actions.iter().any(|a| a.decision.is_none());
    let last = plan
        .actions
        .iter()
        .filter_map(|a| a.decision.as_ref().map(|d| d.decided_at.clone()))
        .max();
    match (undecided || plan.actions.is_empty(), last) {
        (false, Some(last)) => format!("AI-generated. All actions decided by {}", month_day(&last)),
        _ => "AI-generated\u{2014}pending professional review".to_string(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActionStatus {
    Pending,
    Approved,
    InProgress,
    Completed,
    Closed,
    Deferred,
    Declined,
}

impl ActionStatus {
    pub fn of(action: &ActionView) -> Self {
        let Some(decision) = &action.decision else {
            return ActionStatus::Pending;
        };
        match decision.decision {
            ActionDecision::Deferred => ActionStatus::Deferred,
            ActionDecision::Rejected => ActionStatus::Declined,
            ActionDecision::Approved => match &action.progress {
                Some(p) if p.open_tasks == 0 && p.completed_tasks > 0 => ActionStatus::Completed,
                Some(p) if p.open_tasks == 0 && p.closed_tasks > 0 => ActionStatus::Closed,
                Some(p) if p.closed_tasks > 0 => ActionStatus::InProgress,
                _ => ActionStatus::Approved,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ActionStatus::Pending => "Proposed",
            ActionStatus::Approved => "Approved",
            ActionStatus::InProgress => "In progress",
            ActionStatus::Completed => "Completed",
            ActionStatus::Closed => "Closed",
            ActionStatus::Deferred => "Deferred",
            ActionStatus::Declined => "Declined",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            ActionStatus::Pending => Tone::Yellow,
            ActionStatus::Approved | ActionStatus::Completed => Tone::Green,
            ActionStatus::InProgress => Tone::Blue,
            ActionStatus::Closed | ActionStatus::Deferred => Tone::Sand,
            ActionStatus::Declined => Tone::Red,
        }
    }
}

pub fn status_pill(action: &ActionView) -> AnyView {
    let status = ActionStatus::of(action);
    if status == ActionStatus::Pending {
        let role = if action.required_reviewer_role.is_empty() {
            "a reviewer".to_string()
        } else {
            lower_first(&action.required_reviewer_role)
        };
        return pill(format!("Approval pending: {role}"), Tone::Yellow, Some(Icon::Clock));
    }
    let kind = match status {
        ActionStatus::Approved | ActionStatus::Completed => Some(Icon::Check),
        ActionStatus::Declined => Some(Icon::Cross),
        ActionStatus::Deferred => Some(Icon::Pause),
        _ => None,
    };
    pill(status.label(), status.tone(), kind)
}

pub fn priority_tone(action: &ActionView) -> Tone {
    use crate::server_fns::ai_case::ActionPriority as P;
    match action.priority {
        P::High => Tone::Red,
        P::Medium | P::Low => Tone::Sand,
    }
}

pub fn eligibility_label(action: &ActionView) -> Option<String> {
    use crate::server_fns::ai_case::EligibilityStatus as E;
    if action.eligibility.is_empty() {
        return (!action.eligibility_note.is_empty()).then(|| action.eligibility_note.clone());
    }
    if action.eligibility.iter().all(|c| c.status == E::Met) {
        return Some(if action.eligibility_note.is_empty() {
            crate::server_fns::ai_case::ELIGIBILITY_ESTABLISHED.to_string()
        } else {
            action.eligibility_note.clone()
        });
    }
    if action.eligibility.iter().any(|c| c.status == E::Unknown) {
        return Some("Eligibility: documents needed".to_string());
    }
    Some(if action.eligibility_note.is_empty() {
        crate::server_fns::ai_case::POTENTIALLY_ELIGIBLE.to_string()
    } else {
        action.eligibility_note.clone()
    })
}

pub fn has_deadline(action: &ActionView) -> bool {
    let note = action.deadline_note.trim();
    !note.is_empty() && !note.to_lowercase().starts_with("none")
}

#[derive(Clone, Copy)]
pub struct AiOverview {
    pub case_id: StoredValue<String>,
    pub data: RwSignal<Option<CaseAiOverview>>,
    pub load_error: RwSignal<String>,
    pub previous_plan: RwSignal<Option<PlanView>>,
    pub starting: RwSignal<bool>,
    pub start_error: RwSignal<String>,
    pub focus_status: RwSignal<Option<&'static str>>,
    generation: RwSignal<u32>,
}

impl AiOverview {
    pub fn new(case_id: String) -> Self {
        let this = AiOverview {
            case_id: StoredValue::new(case_id),
            data: RwSignal::new(None),
            load_error: RwSignal::new(String::new()),
            previous_plan: RwSignal::new(None),
            starting: RwSignal::new(false),
            start_error: RwSignal::new(String::new()),
            focus_status: RwSignal::new(None),
            generation: RwSignal::new(0),
        };
        this.reload();
        Effect::new(move |_| {
            this.data.track();
            if let Some(id) = this.focus_status.get_untracked() {
                this.focus_status.set(None);
                request_animation_frame(move || focus_by_id(id));
            }
        });

        let generating = Memo::new(move |_| this.data.with(|d| d.as_ref().is_some_and(is_generating)));
        let handle = StoredValue::new(None::<IntervalHandle>);
        let polling = StoredValue::new(false);
        let stop = move || {
            if let Some(Some(h)) = handle.try_update_value(Option::take) {
                h.clear();
            }
        };
        Effect::new(move |_| {
            if !generating.get() {
                stop();
                return;
            }
            if handle.with_value(Option::is_some) {
                return;
            }
            let tick = move || {
                if polling.try_get_value() != Some(false) {
                    return;
                }
                polling.set_value(true);
                let Some(case_id) = this.case_id.try_get_value() else {
                    return;
                };
                spawn_local(async move {
                    let status = ai_generation_status(case_id).await;
                    let _ = polling.try_set_value(false);
                    if matches!(status, Ok(progress) if !progress.generating) {
                        this.reload();
                    }
                });
            };
            handle.set_value(set_interval_with_handle(tick, POLL_EVERY).ok());
        });
        on_cleanup(stop);
        this
    }

    pub fn reload(self) {
        let Some(case_id) = self.case_id.try_get_value() else {
            return;
        };
        let Some(mine) = self.generation.try_update(|g| {
            *g += 1;
            *g
        }) else {
            return;
        };
        spawn_local(async move {
            let result = ai_overview(case_id.clone()).await;
            if self.generation.try_get_untracked() != Some(mine) {
                return;
            }
            match result {
                Ok(found) => {
                    let shown_version = found.plan_shown.as_ref().and_then(|p| p.version_no);
                    let _ = self.load_error.try_set(String::new());
                    let _ = self.data.try_set(Some(found));
                    match shown_version {
                        Some(version) if version > 1 => {
                            if let Ok(history) = plan_history(case_id).await {
                                let previous = history
                                    .into_iter()
                                    .filter(|p| p.version_no.is_some_and(|v| v < version))
                                    .max_by_key(|p| p.version_no);
                                let _ = self.previous_plan.try_set(previous);
                            }
                        }
                        _ => {
                            let _ = self.previous_plan.try_set(None);
                        }
                    }
                }
                Err(e) => {
                    let _ = self.load_error.try_set(err_text(e));
                }
            }
        });
    }

    pub fn start(self, refresh: bool) {
        if self.starting.get_untracked() {
            return;
        }
        self.starting.set(true);
        self.start_error.set(String::new());
        let case_id = self.case_id.get_value();
        spawn_local(async move {
            let result = start_ai_generation(case_id, refresh).await;
            let _ = self.starting.try_set(false);
            match result {
                Ok(()) => self.reload(),
                Err(e) => {
                    let _ = self.start_error.try_set(err_text(e));
                    self.reload();
                }
            }
        });
    }

    pub fn undecided(self) -> usize {
        self.data.with(|d| {
            d.as_ref()
                .filter(|ov| ov.can_edit)
                .and_then(|ov| ov.plan_shown.as_ref())
                .map(|p| p.actions.iter().filter(|a| a.decision.is_none()).count())
                .unwrap_or(0)
        })
    }

    pub fn activity(self) -> Option<(String, String)> {
        self.data.with(|d| {
            let ov = d.as_ref()?;
            let summary = ov.summary_shown.as_ref()?;
            let with_plan = ov
                .plan_shown
                .as_ref()
                .is_some_and(|p| p.summary_id == summary.id);
            let text = if with_plan {
                "AI summary and next steps generated"
            } else {
                "AI summary generated"
            };
            Some((summary.finished_at.clone(), text.to_string()))
        })
    }
}

#[component]
pub fn AiNeedsYouItem(ai: AiOverview) -> impl IntoView {
    move || {
        let count = ai.undecided();
        (count > 0).then(|| {
            let title = if count == 1 {
                "1 proposed action waiting for review".to_string()
            } else {
                format!("{count} proposed actions waiting for review")
            };
            view! {
                <li class="py-3">
                    <a
                        href="#ai-plan"
                        class="flex min-h-12 items-center gap-3 rounded-2xl border border-[#8fc1ea] bg-[#f4f9fe] px-4 py-3 font-semibold text-slate-200 no-underline hover:bg-info-25 sm:hidden"
                    >
                        <span aria-hidden="true" class="inline-flex h-[22px] w-[22px] flex-none items-center justify-center rounded-full bg-info-600 text-[10.5px] font-bold text-white">"AI"</span>
                        <span class="min-w-0 flex-1">{title.clone()}</span>
                        {icon(Icon::ChevronRight, "h-5 w-5 flex-none text-info-600")}
                    </a>
                    <div class="hidden flex-wrap items-center justify-between gap-3 rounded-2xl border border-[#8fc1ea] bg-[#f4f9fe] px-4 py-3.5 sm:flex">
                        <div class="min-w-0">
                            <AiBadge label="Proposed" />
                            <p class="mt-1.5 font-semibold">{title}</p>
                            <p class="mt-0.5 text-sm text-[#3c5470]">
                                "Nothing becomes a task until a reviewer approves it."
                            </p>
                        </div>
                        <a href="#ai-plan" class=format!("shrink-0 {BTN_SOFT} min-h-10 px-4 text-sm")>"Review plan"</a>
                    </div>
                </li>
            }
        })
    }
}

pub fn loading_card(title: &'static str, ai: AiOverview) -> AnyView {
    view! {
        <section class=AI_CARD aria-label=title>
            <div class=AI_HEAD>
                <div class="flex flex-wrap items-center gap-2">
                    <AiBadge label="AI-generated" />
                    <VolunteersOnlyBadge />
                </div>
                <h2 class="mt-2.5 font-serif text-[22px] font-semibold text-slate-200 sm:text-2xl">{title}</h2>
                <p class="mt-2 text-sm text-slate-500" role="status">
                    {move || {
                        let error = ai.load_error.get();
                        if error.is_empty() { "Loading\u{2026}".to_string() } else { error }
                    }}
                </p>
            </div>
        </section>
    }
    .into_any()
}
