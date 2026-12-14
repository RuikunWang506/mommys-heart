use leptos::prelude::*;
use leptos_router::components::A;

use super::{
    added, card, case_param, diff_legend, kv, load_into, load_state, removed, AiPageShell, KV,
};
use crate::components::ai_case::{
    month_day, pill, plan_history_href, restricted_notice, sources_href, summary_history_href,
    title_key, when_long, with_role, ActionStatus,
};
use crate::components::design::{Icon, Tone, BTN, BTN_SM, HINT};
use crate::server_fns::ai_case::{
    plan_history, summary_history, ActionView, AiTrigger, PlanView, SourceRecordView,
    SummaryReviewStatus, SummarySection, SummaryView,
};

const VERSION_TILE: &str = "block w-full rounded-2xl border bg-white px-4 py-3.5 text-left text-slate-200 hover:bg-sand-50";
const TILE_ON: &str = "border-2 border-info-600 bg-[#f4f9fe] px-[15px] py-[13px]";
const TILE_OFF: &str = "border-slate-800";
const CMP: &str = "mt-3 grid overflow-hidden rounded-2xl border border-slate-800 sm:grid-cols-2";
const CMP_CELL: &str = "border-t border-slate-800 px-4 py-3.5 first:border-t-0 sm:[&:nth-child(2)]:border-t-0 sm:odd:border-r odd:bg-sand-50";
const CMP_HEAD: &str = "hidden border-slate-800 bg-white px-4 py-3 text-[13px] font-bold uppercase tracking-[.05em] text-slate-500 sm:block sm:odd:border-r";

fn trigger_text(trigger: AiTrigger, note: &str, by: &str) -> String {
    match trigger {
        AiTrigger::Manual => format!("First generation, started manually by {by}"),
        AiTrigger::Refresh => format!("Refresh by {by}"),
        AiTrigger::Auto if note.is_empty() => "Automatic update".to_string(),
        AiTrigger::Auto => format!("Automatic update ({note})"),
    }
}

fn triggered(trigger: AiTrigger, note: &str, by: &str) -> String {
    match trigger {
        AiTrigger::Manual => trigger_text(trigger, note, by),
        AiTrigger::Refresh => format!("Triggered by a refresh by {by}"),
        AiTrigger::Auto if note.is_empty() => "Triggered by an automatic update".to_string(),
        AiTrigger::Auto => format!("Triggered by an automatic update ({note})"),
    }
}

fn version_used(source: &SourceRecordView) -> String {
    match (source.version_label.is_empty(), source.as_of.is_empty()) {
        (false, _) => source.version_label.clone(),
        (true, false) => format!("As of {}", month_day(&source.as_of)),
        (true, true) => "Not recorded".to_string(),
    }
}

fn restricted_card(heading_id: &'static str, title: &str, message: &str) -> AnyView {
    card(
        heading_id,
        title.to_string(),
        None,
        view! { <div class="mt-3.5">{restricted_notice(message)}</div> }.into_any(),
    )
}

fn sources_card(case_id: &str, sources: &[SourceRecordView]) -> AnyView {
    let rows = sources
        .iter()
        .map(|s| {
            view! {
                <tr>
                    <td class="border-b border-sand-300 px-3 py-2.5">{s.label.clone()}</td>
                    <td class="border-b border-sand-300 px-3 py-2.5">{version_used(s)}</td>
                </tr>
            }
        })
        .collect_view();
    let body = view! {
        <div class="overflow-x-auto">
            <table class="mt-1.5 w-full border-collapse text-[14.5px] [&_tr:last-child_td]:border-b-0">
                <thead>
                    <tr>
                        <th scope="col" class="border-b border-slate-800 px-3 py-2.5 text-left text-[12.5px] font-bold uppercase tracking-[.05em] text-slate-500">"Record"</th>
                        <th scope="col" class="border-b border-slate-800 px-3 py-2.5 text-left text-[12.5px] font-bold uppercase tracking-[.05em] text-slate-500">"Version used"</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        <p class=format!("{HINT} pt-2.5")>"No SharePoint documents were read."</p>
    }
    .into_any();
    card(
        "sources-heading",
        format!("Source records used ({})", sources.len()),
        Some(view! { <A href=sources_href(case_id) attr:class=BTN_SM>"View current sources"</A> }.into_any()),
        body,
    )
}

fn version_nav<T: Clone + Send + Sync + 'static>(
    label: &'static str,
    versions: Vec<T>,
    selected: RwSignal<usize>,
    tile: impl Fn(usize, &T) -> AnyView + Send + Sync + 'static,
) -> AnyView {
    let tiles = versions
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let body = tile(i, v);
            view! {
                <li>
                    <button
                        type="button"
                        class=move || format!("{VERSION_TILE} {}", if selected.get() == i { TILE_ON } else { TILE_OFF })
                        aria-pressed=move || (selected.get() == i).to_string()
                        on:click=move |_| selected.set(i)
                    >
                        {body}
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <nav aria-label=label class="flex w-full flex-col lg:max-w-[340px] lg:flex-[1_1_280px]">
            <ul class="flex flex-col gap-2.5">{tiles}</ul>
        </nav>
    }
    .into_any()
}

fn tile_head(version: Option<i32>, index: usize, selected: RwSignal<usize>, at: &str) -> AnyView {
    view! {
        <span class="flex items-center justify-between gap-2">
            <strong>{format!("Version {}", version.unwrap_or_default())}</strong>
            {if index == 0 {
                pill("Current", Tone::Blue, None)
            } else {
                view! {
                    <span class="text-[13.5px] font-bold text-info-700">
                        {move || (selected.get() == index).then_some("Comparing")}
                    </span>
                }
                .into_any()
            }}
        </span>
        <span class="mt-0.5 block text-[13.5px]">{when_long(at)}</span>
    }
    .into_any()
}

fn review_pill(summary: &SummaryView) -> AnyView {
    if summary.restricted {
        return pill("Restricted", Tone::Sand, None);
    }
    match summary.review_status {
        SummaryReviewStatus::NotReviewed => pill("Not reviewed", Tone::Yellow, None),
        other => pill(other.label(), Tone::Green, None),
    }
}

fn statements(summary: &SummaryView, section: SummarySection) -> Vec<(String, String)> {
    summary
        .content
        .as_ref()
        .map(|c| {
            c.section(section)
                .iter()
                .map(|s| {
                    let date = if s.date.is_empty() { String::new() } else { month_day(&s.date) };
                    (date, s.text.trim().to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn statement_line(date: &str, text: &str, mark: Option<bool>) -> AnyView {
    let prefix = (!date.is_empty()).then(|| view! { <strong>{date.to_string()}</strong>" \u{b7} " });
    let body = view! { {prefix}{text.to_string()} }.into_any();
    let inner = match mark {
        Some(true) => view! { <ins class=super::INS><span class=format!("{} bg-ok-700", super::TAG)>"Added"</span>{body}</ins> }.into_any(),
        Some(false) => view! { <del class=super::DEL><span class=format!("{} bg-danger-700", super::TAG)>"Removed"</span>{body}</del> }.into_any(),
        None => body,
    };
    view! { <p class="mt-1 first:mt-0">{inner}</p> }.into_any()
}

fn summary_compare(old: &SummaryView, new: &SummaryView) -> AnyView {
    let (old_v, new_v) = (old.version_no.unwrap_or_default(), new.version_no.unwrap_or_default());
    let mut changed = 0;
    let mut cells = Vec::new();
    for section in SummarySection::ALL {
        let before = statements(old, *section);
        let after = statements(new, *section);
        let texts = |list: &[(String, String)]| list.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>();
        let (before_texts, after_texts) = (texts(&before), texts(&after));
        if before_texts == after_texts {
            continue;
        }
        changed += 1;
        let left = before
            .iter()
            .map(|(d, t)| statement_line(d, t, (!after_texts.contains(t)).then_some(false)))
            .collect_view();
        let right = after
            .iter()
            .map(|(d, t)| statement_line(d, t, (!before_texts.contains(t)).then_some(true)))
            .collect_view();
        let label = section.label();
        cells.push(view! {
            <div class=CMP_CELL>
                <p class="text-[12px] font-bold uppercase tracking-[.05em] text-slate-500 sm:hidden">{format!("Version {old_v}")}</p>
                <h3 class="mb-1 font-sans text-[14.5px] font-bold">{label}</h3>
                {if before.is_empty() { Some(view! { <p class="text-slate-500">"Nothing recorded."</p> }) } else { None }}
                {left}
            </div>
            <div class=CMP_CELL>
                <p class="text-[12px] font-bold uppercase tracking-[.05em] text-slate-500 sm:hidden">{format!("Version {new_v} \u{b7} current")}</p>
                <h3 class="mb-1 font-sans text-[14.5px] font-bold">{label}</h3>
                {if after.is_empty() { Some(view! { <p class="text-slate-500">"Nothing recorded."</p> }) } else { None }}
                {right}
            </div>
        }.into_any());
    }
    let same = SummarySection::ALL.len() - changed;
    let lead = format!(
        "{} changed. {} the same in both versions.",
        crate::components::ai_case::plural(changed as i64, "section", "sections"),
        if same == 1 { "1 section is".to_string() } else { format!("{same} sections are") }
    );
    let grid = (changed > 0).then(|| view! {
        <div class=CMP>
            <div class=CMP_HEAD>{format!("Version {old_v} \u{b7} {}", month_day(&old.finished_at))}</div>
            <div class=CMP_HEAD>{format!("Version {new_v} \u{b7} Current \u{b7} {}", month_day(&new.finished_at))}</div>
            {cells}
        </div>
    });
    card(
        "compare-heading",
        format!("Version {old_v} compared with current (version {new_v})"),
        Some(diff_legend(new_v, old_v)),
        view! { <p class="mt-3.5 text-[13.5px] text-slate-500">{lead}</p>{grid} }.into_any(),
    )
}

fn summary_details(case_id: &str, s: &SummaryView, current: &SummaryView) -> AnyView {
    let version = s.version_no.unwrap_or_default();
    let reviewed = s.review_status != SummaryReviewStatus::NotReviewed;
    let details = card(
        "details-heading",
        format!("Version {version} details"),
        Some(review_pill(s)),
        view! {
            <dl class=KV>
                {kv("Generated", when_long(&s.finished_at))}
                {kv("Triggered by", trigger_text(s.trigger, &s.trigger_note, &s.started_by_name))}
                {kv("Prompt version", s.prompt_version.clone())}
                {kv("Model version", s.model.clone())}
                {kv("Reviewer", if reviewed { with_role(&s.reviewed_by_name, &s.reviewed_by_role) } else { "Not reviewed yet".to_string() })}
                {reviewed.then(|| kv("Reviewed on", when_long(&s.reviewed_at)))}
            </dl>
        }
        .into_any(),
    );
    let edits = s
        .edits
        .iter()
        .map(|e| {
            view! {
                <div class="mt-2 rounded-[14px] border border-slate-800 px-4 py-3.5">
                    <p class="text-[13.5px] text-slate-500">
                        {format!("{} \u{b7} edited by {}, {}", e.section.label(), e.edited_by_name, month_day(&e.edited_at))}
                    </p>
                    {e.removed.lines().filter(|l| !l.trim().is_empty()).map(|l| view! { <p class="mt-1.5">{removed(l.to_string())}</p> }).collect_view()}
                    {e.added.lines().filter(|l| !l.trim().is_empty()).map(|l| view! { <p class="mt-1">{added(l.to_string())}</p> }).collect_view()}
                </div>
            }
        })
        .collect_view();
    let review_body = if reviewed {
        let decision = match s.review_status {
            SummaryReviewStatus::ReviewedWithEdits => "Marked reviewed with edits",
            _ => "Marked reviewed",
        };
        view! {
            <p class="mt-4 font-bold">{format!("Edits made during review ({})", s.edits.len())}</p>
            {s.edits.is_empty().then(|| view! { <p class="mt-1 text-slate-500">"No edits were made during review."</p> })}
            {edits}
            <p class="mt-4 font-bold">"Decision"</p>
            <p class="mt-1 flex flex-wrap items-center gap-2">
                {pill(decision, Tone::Green, None)}
                <span class="text-[13.5px] text-slate-500">{format!("{}, {}", with_role(&s.reviewed_by_name, &s.reviewed_by_role), month_day(&s.reviewed_at))}</span>
            </p>
            {(!s.review_reason.is_empty()).then(|| view! {
                <p class="mt-1.5 text-[13.5px]"><strong>"Reason: "</strong>{s.review_reason.clone()}</p>
            })}
        }
        .into_any()
    } else {
        view! { <p class="mt-4 text-slate-500">"Not reviewed yet. The summary has one review status for the whole summary."</p> }.into_any()
    };
    let compare = if s.id == current.id {
        card(
            "compare-heading",
            "Compare versions".to_string(),
            None,
            view! { <p class="mt-3.5 text-slate-500">"This is the current version. Select an earlier version to compare it with this one."</p> }.into_any(),
        )
    } else if s.restricted || current.restricted {
        let message = if s.restricted { &s.restricted_message } else { &current.restricted_message };
        restricted_card("compare-heading", "Compare versions", message)
    } else {
        summary_compare(s, current)
    };
    if s.restricted {
        return view! {
            {details}
            {restricted_card("sources-heading", "Source records used", &s.restricted_message)}
            {restricted_card("review-heading", "Review", &s.restricted_message)}
            {compare}
        }
        .into_any();
    }
    view! {
        {details}
        {sources_card(case_id, &s.sources)}
        {card("review-heading", "Review".to_string(), None, review_body)}
        {compare}
    }
    .into_any()
}

#[component]
pub fn SummaryHistoryPage() -> impl IntoView {
    let case_id = case_param();
    let data = RwSignal::new(None::<Result<Vec<SummaryView>, String>>);
    load_into(case_id, data, summary_history);
    let selected = RwSignal::new(usize::MAX);
    let actions = ViewFn::from(move || {
        view! { <A href=plan_history_href(&case_id.get()) attr:class=BTN>"Go to plan history"</A> }
    });
    let body = StoredValue::new(load_state(data, "Loading summary history\u{2026}", move |versions: Vec<SummaryView>| {
        if versions.is_empty() {
            return view! { <p class="text-slate-500">"No AI summary has been generated for this case yet."</p> }.into_any();
        }
        if selected.get_untracked() == usize::MAX {
            selected.set(if versions.len() > 1 { 1 } else { 0 });
        }
        let current = versions[0].clone();
        let nav = version_nav("Summary versions", versions.clone(), selected, move |i, s: &SummaryView| {
            let meta = if s.review_status == SummaryReviewStatus::NotReviewed {
                format!("{} source records \u{b7} {}", s.source_count, triggered(s.trigger, &s.trigger_note, &s.started_by_name))
            } else {
                format!(
                    "{}, {} \u{b7} {}",
                    with_role(&s.reviewed_by_name, &s.reviewed_by_role),
                    month_day(&s.reviewed_at),
                    trigger_text(s.trigger, &s.trigger_note, &s.started_by_name)
                )
            };
            view! {
                {tile_head(s.version_no, i, selected, &s.finished_at)}
                <span class="mt-2 flex flex-wrap gap-1.5">{review_pill(s)}</span>
                <span class="mt-1.5 block text-[13.5px] text-slate-500">{meta}</span>
            }
            .into_any()
        });
        let versions_sv = StoredValue::new(versions);
        view! {
            <div class="flex flex-col gap-7 lg:flex-row lg:items-start">
                {nav}
                <div class="flex min-w-0 flex-col gap-[22px] lg:flex-[999_1_640px]" aria-live="polite">
                    {move || {
                        let i = selected.get();
                        versions_sv.with_value(|v| v.get(i).map(|s| summary_details(&case_id.get_untracked(), s, &current)))
                    }}
                </div>
            </div>
        }
        .into_any()
    }));
    view! {
        <AiPageShell
            title="AI Case Summary history"
            intro="Every version of this case's summary, newest first. Select a version to compare it with the current one.".to_string()
            case_id=case_id
            badge="AI-generated"
            actions=actions
        >
            {move || body.with_value(|b| b())}
        </AiPageShell>
    }
}

fn plan_tally(plan: &PlanView) -> String {
    let decided = plan.actions.iter().filter(|a| a.decision.is_some()).count();
    format!("{decided} of {} decided", plan.actions.len())
}

fn became_task(action: &ActionView) -> Option<String> {
    let decision = action.decision.as_ref()?;
    if decision.tasks.is_empty() {
        return None;
    }
    let who = decision
        .tasks
        .iter()
        .map(|t| {
            if t.follow_up_on.is_empty() {
                format!("{} ({})", t.assignee_name, t.role)
            } else {
                format!("{} ({}), follow up {}", t.assignee_name, t.role, month_day(&t.follow_up_on))
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    let progress = match (ActionStatus::of(action), &action.progress) {
        (ActionStatus::Completed, Some(p)) => {
            let outcome = if p.last_outcome_notes.is_empty() { String::new() } else { format!(" Outcome: {}", p.last_outcome_notes) };
            format!(" Completed {}.{outcome}", month_day(&p.last_outcome_on))
        }
        (ActionStatus::InProgress, _) => " In progress.".to_string(),
        _ => String::new(),
    };
    Some(format!("assigned to {who}.{progress}"))
}

fn decision_item(action: &ActionView) -> AnyView {
    let title = format!("{}. {}", action.ord, action.title);
    let Some(d) = &action.decision else {
        return view! {
            <li class="flex flex-col gap-1.5 rounded-[14px] border border-slate-800 px-4 py-3.5">
                <p class="font-bold">{title}</p>
                <p>{pill("Not decided", Tone::Yellow, None)}</p>
            </li>
        }
        .into_any();
    };
    let (tone, mark) = match ActionStatus::of(action) {
        ActionStatus::Declined => (Tone::Red, Some(Icon::Cross)),
        ActionStatus::Deferred => (Tone::Sand, Some(Icon::Pause)),
        _ => (Tone::Green, Some(Icon::Check)),
    };
    let edits = d
        .edits
        .iter()
        .map(|e| {
            view! {
                <p class="text-[13.5px]">
                    <strong>"Edit during review: "</strong>
                    {e.field.clone()}" "
                    {(!e.removed.is_empty()).then(|| removed(e.removed.clone()))}" "
                    {(!e.added.is_empty()).then(|| added(e.added.clone()))}
                </p>
            }
        })
        .collect_view();
    view! {
        <li class="flex flex-col gap-1.5 rounded-[14px] border border-slate-800 px-4 py-3.5">
            <p class="font-bold">{title}</p>
            <p class="flex flex-wrap items-center gap-1.5">
                {pill(d.decision.label(), tone, mark)}
                <span class="text-[13.5px] text-slate-500">{format!("{}, {}", with_role(&d.decided_by_name, &d.decided_by_role), month_day(&d.decided_at))}</span>
                {d.carried_forward.then(|| view! { <span class="text-[13.5px] text-slate-500">"\u{b7} Carried over from an earlier version"</span> })}
            </p>
            {(!d.reason.is_empty()).then(|| view! { <p class="text-[13.5px]"><strong>"Reason: "</strong>{d.reason.clone()}</p> })}
            {edits}
            {became_task(action).map(|t| view! { <p class="text-[13.5px]"><strong>"Became a task: "</strong>{t}</p> })}
        </li>
    }
    .into_any()
}

fn dropped_note(action: &ActionView) -> String {
    match ActionStatus::of(action) {
        ActionStatus::Completed => "Completed. It stays in the Approved case plan.".to_string(),
        ActionStatus::Declined => format!(
            "Rejected {}. Not proposed again because staff rejected it.",
            action.decision.as_ref().map(|d| month_day(&d.decided_at)).unwrap_or_default()
        ),
        ActionStatus::Pending => "It was never decided and isn't proposed now.".to_string(),
        ActionStatus::Deferred => "Deferred. Not proposed in the current version.".to_string(),
        _ => "Approved. It stays in the Approved case plan.".to_string(),
    }
}

fn plan_compare(old: &PlanView, new: &PlanView) -> AnyView {
    let (old_v, new_v) = (old.version_no.unwrap_or_default(), new.version_no.unwrap_or_default());
    let new_keys: Vec<String> = new.actions.iter().map(|a| title_key(&a.title)).collect();
    let old_keys: Vec<String> = old.actions.iter().map(|a| title_key(&a.title)).collect();
    let mut cells = Vec::new();
    let mark = |note: &str| view! { <p class="mt-1 text-[13.5px] text-slate-500">{note.to_string()}</p> };
    let phone_label = |text: String| view! { <p class="text-[12px] font-bold uppercase tracking-[.05em] text-slate-500 sm:hidden">{text}</p> };
    let (old_label, new_label) = (format!("Version {old_v}"), format!("Version {new_v} \u{b7} current"));
    for a in &old.actions {
        let in_new = new_keys.contains(&title_key(&a.title));
        let left = if in_new {
            view! { <p>{a.title.clone()}</p> }.into_any()
        } else {
            view! { <p>{removed(a.title.clone())}</p>{mark(&dropped_note(a))} }.into_any()
        };
        let right = if in_new {
            let ord = new.actions.iter().find(|n| title_key(&n.title) == title_key(&a.title)).map(|n| n.ord).unwrap_or_default();
            view! { <p>{format!("{ord}. {}", a.title)}</p>{mark("In both versions.")} }.into_any()
        } else {
            mark("Not proposed again.").into_any()
        };
        cells.push(view! {
            <div class=CMP_CELL>{phone_label(old_label.clone())}{left}</div>
            <div class=CMP_CELL>{phone_label(new_label.clone())}{right}</div>
        }.into_any());
    }
    for a in &new.actions {
        if old_keys.contains(&title_key(&a.title)) {
            continue;
        }
        cells.push(view! {
            <div class=CMP_CELL>{phone_label(old_label.clone())}{mark(&format!("Not in version {old_v}"))}</div>
            <div class=CMP_CELL>{phone_label(new_label.clone())}<p>{added(format!("{}. {}", a.ord, a.title))}</p></div>
        }.into_any());
    }
    card(
        "compare-heading",
        format!("Version {old_v} compared with current (version {new_v})"),
        Some(diff_legend(new_v, old_v)),
        view! {
            <div class=format!("{CMP} mt-4")>
                <div class=CMP_HEAD>{format!("Version {old_v} \u{b7} {}", month_day(&old.finished_at))}</div>
                <div class=CMP_HEAD>{format!("Version {new_v} \u{b7} Current \u{b7} {}", month_day(&new.finished_at))}</div>
                {cells}
            </div>
        }
        .into_any(),
    )
}

fn plan_details(case_id: &str, p: &PlanView, current: &PlanView) -> AnyView {
    let version = p.version_no.unwrap_or_default();
    let mut reviewers: Vec<String> = Vec::new();
    for d in p.actions.iter().filter_map(|a| a.decision.as_ref()) {
        let who = with_role(&d.decided_by_name, &d.decided_by_role);
        if !reviewers.contains(&who) {
            reviewers.push(who);
        }
    }
    let last = p.actions.iter().filter_map(|a| a.decision.as_ref().map(|d| d.decided_at.clone())).max();
    let details = card(
        "details-heading",
        format!("Version {version} details"),
        Some(if p.restricted { pill("Restricted", Tone::Sand, None) } else { pill(plan_tally(p), Tone::Sand, None) }),
        view! {
            <dl class=KV>
                {kv("Generated", when_long(&p.finished_at))}
                {kv("Triggered by", trigger_text(p.trigger, &p.trigger_note, &p.started_by_name))}
                {kv("Prompt version", p.prompt_version.clone())}
                {kv("Model version", p.model.clone())}
                {kv("Reviewer", if p.restricted { "Not shown".to_string() } else if reviewers.is_empty() { "No decisions yet".to_string() } else { reviewers.join(", ") })}
                {last.map(|l| kv("Last decided on", when_long(&l)))}
            </dl>
        }
        .into_any(),
    );
    let decisions = p.actions.iter().map(decision_item).collect_view();
    let compare = if p.id == current.id {
        card(
            "compare-heading",
            "Compare versions".to_string(),
            None,
            view! { <p class="mt-3.5 text-slate-500">"This is the current version. Select an earlier version to compare it with this one."</p> }.into_any(),
        )
    } else if p.restricted || current.restricted {
        let message = if p.restricted { &p.restricted_message } else { &current.restricted_message };
        restricted_card("compare-heading", "Compare versions", message)
    } else {
        plan_compare(p, current)
    };
    if p.restricted {
        return view! {
            {details}
            {restricted_card("sources-heading", "Source records used", &p.restricted_message)}
            {restricted_card("decisions-heading", "Decisions and edits", &p.restricted_message)}
            {compare}
        }
        .into_any();
    }
    view! {
        {details}
        {sources_card(case_id, &p.sources)}
        {card("decisions-heading", "Decisions and edits".to_string(), None, view! { <ul class="mt-4 flex flex-col gap-3">{decisions}</ul> }.into_any())}
        {compare}
    }
    .into_any()
}

#[component]
pub fn PlanHistoryPage() -> impl IntoView {
    let case_id = case_param();
    let data = RwSignal::new(None::<Result<Vec<PlanView>, String>>);
    load_into(case_id, data, plan_history);
    let selected = RwSignal::new(usize::MAX);
    let actions = ViewFn::from(move || {
        view! { <A href=summary_history_href(&case_id.get()) attr:class=BTN>"Go to summary history"</A> }
    });
    let body = StoredValue::new(load_state(data, "Loading plan history\u{2026}", move |versions: Vec<PlanView>| {
        if versions.is_empty() {
            return view! { <p class="text-slate-500">"No AI recommended next steps have been generated for this case yet."</p> }.into_any();
        }
        if selected.get_untracked() == usize::MAX {
            selected.set(if versions.len() > 1 { 1 } else { 0 });
        }
        let current = versions[0].clone();
        let nav = version_nav("Plan versions", versions.clone(), selected, move |i, p: &PlanView| {
            let decided = p.actions.iter().any(|a| a.decision.is_some() && !a.decision.as_ref().is_some_and(|d| d.carried_forward));
            let status = if p.restricted {
                pill("Restricted", Tone::Sand, None)
            } else if i > 0 && !decided {
                pill("Replaced before review", Tone::Sand, None)
            } else {
                pill(plan_tally(p), if p.actions.iter().all(|a| a.decision.is_some()) { Tone::Green } else { Tone::Yellow }, None)
            };
            let last = p
                .actions
                .iter()
                .filter_map(|a| a.decision.as_ref())
                .filter(|d| !d.carried_forward)
                .max_by(|a, b| a.decided_at.cmp(&b.decided_at));
            let meta = match last {
                Some(d) if !p.restricted => format!(
                    "{}, {} \u{b7} {}",
                    with_role(&d.decided_by_name, &d.decided_by_role),
                    month_day(&d.decided_at),
                    trigger_text(p.trigger, &p.trigger_note, &p.started_by_name)
                ),
                _ if i > 0 && !p.restricted => format!(
                    "{}, none decided \u{b7} {}",
                    crate::components::ai_case::plural(p.actions.len() as i64, "action", "actions"),
                    triggered(p.trigger, &p.trigger_note, &p.started_by_name)
                ),
                _ => format!("{} source records \u{b7} {}", p.source_count, triggered(p.trigger, &p.trigger_note, &p.started_by_name)),
            };
            view! {
                {tile_head(p.version_no, i, selected, &p.finished_at)}
                <span class="mt-2 flex flex-wrap gap-1.5">{status}</span>
                <span class="mt-1.5 block text-[13.5px] text-slate-500">{meta}</span>
            }
            .into_any()
        });
        let versions_sv = StoredValue::new(versions);
        view! {
            <div class="flex flex-col gap-7 lg:flex-row lg:items-start">
                {nav}
                <div class="flex min-w-0 flex-col gap-[22px] lg:flex-[999_1_640px]" aria-live="polite">
                    {move || {
                        let i = selected.get();
                        versions_sv.with_value(|v| v.get(i).map(|p| plan_details(&case_id.get_untracked(), p, &current)))
                    }}
                </div>
            </div>
        }
        .into_any()
    }));
    view! {
        <AiPageShell
            title="AI Recommended Next Steps history"
            intro="Every version of this case's proposed plan, newest first, with the decisions staff made on each action. Select a version to compare it with the current one.".to_string()
            case_id=case_id
            badge="AI-generated"
            actions=actions
        >
            {move || body.with_value(|b| b())}
        </AiPageShell>
    }
}
