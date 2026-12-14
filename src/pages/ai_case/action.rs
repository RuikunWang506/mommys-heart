use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;

use super::{added, card, removed, H1, SECTION};
use crate::components::ai_case::{
    action_href, eligibility_label, has_deadline, month_day, pill, priority_tone,
    plan_history_href, previous_decision_note, quoted, restricted_notice, source_chips, source_label, sources_href,
    status_pill, with_role, focus_by_id, date_long, AiBadge, ActionStatus,
    BTN_BLUE, REF_CHIP, UNVERIFIED_NOTE,
};
use crate::components::case_tabs::CaseTab;
use crate::components::design::{
    icon, Icon, PageHeader, Tone, VolunteersOnlyBadge, BTN, BTN_SM, CARD, ERRMSG, HINT, INPUT,
    LBL, MUTED,
};
use crate::components::guard::require_login;
use crate::components::layout::Layout;
use crate::components::loading::Loading;
use crate::server_fns::ai_case::{
    ai_action_detail, decide_action, ActionDecision, ActionDetail, ApprovalTaskInput,
    EligibilityStatus, FactKind, LEGAL_MEMO_RESTRICTED,
};
use crate::server_fns::err_text;
use crate::state::{now_stamp, AppState};

const KV_DT: &str = "text-[13px] text-slate-500";
const KV_DD: &str = "font-semibold";
const DECISION_STATUS_ID: &str = "decision-status";
const NEED_CARD: &str = "rounded-card border border-[#efe3cf] bg-[#fdf8ef] px-[18px] pt-5 pb-[22px] shadow-card sm:px-[22px]";

#[derive(Clone)]
struct TaskRow {
    index: usize,
    checked: RwSignal<bool>,
    role: RwSignal<String>,
    task: RwSignal<String>,
    assignee: RwSignal<String>,
    follow_up: RwSignal<String>,
    error: RwSignal<String>,
}

fn fact_tone(kind: FactKind) -> Tone {
    match kind {
        FactKind::ClientReport => Tone::Yellow,
        FactKind::ThirdParty => Tone::Blue,
        FactKind::CaseRecord => Tone::Green,
        FactKind::Guide => Tone::Sand,
    }
}

fn eligibility_tone(status: EligibilityStatus) -> Tone {
    match status {
        EligibilityStatus::Met => Tone::Green,
        EligibilityStatus::PotentiallyUnmet => Tone::Red,
        EligibilityStatus::Unknown => Tone::Sand,
    }
}

fn badge_label(detail: &ActionDetail) -> String {
    match &detail.action.decision {
        None => "AI-generated\u{2014}pending professional review".to_string(),
        Some(d) => format!(
            "AI-generated. {} by {}, {}",
            d.decision.label(),
            with_role(&d.decided_by_name, &d.decided_by_role),
            month_day(&d.decided_at)
        ),
    }
}

#[component]
pub fn AiActionPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let params = use_params_map();
    let ids = Memo::new(move |_| {
        params.with(|p| (p.get("case_id").unwrap_or_default(), p.get("action_id").unwrap_or_default()))
    });
    let data = RwSignal::new(None::<Result<ActionDetail, String>>);
    let case_name = super::case_name(Memo::new(move |_| ids.get().0));
    let reload = RwSignal::new(0u32);
    let focus_decision = RwSignal::new(false);
    let generation = RwSignal::new(0u32);
    Effect::new(move |_| {
        reload.track();
        let (case_id, action_id) = ids.get();
        if !state.is_authenticated() || action_id.is_empty() {
            return;
        }
        generation.update(|g| *g += 1);
        let mine = generation.get_untracked();
        spawn_local(async move {
            let result = ai_action_detail(action_id).await.map_err(err_text).and_then(|d| {
                if d.case_id == case_id {
                    Ok(d)
                } else {
                    Err("Proposed action not found.".to_string())
                }
            });
            if generation.try_get_untracked() == Some(mine) {
                let _ = data.try_set(Some(result));
                if focus_decision.try_get_untracked() == Some(true) {
                    focus_decision.set(false);
                    request_animation_frame(|| focus_by_id(DECISION_STATUS_ID));
                }
            }
        });
    });
    let on_decided = Callback::new(move |_: ()| {
        focus_decision.set(true);
        reload.update(|r| *r += 1);
    });

    require_login(state, move || {
        view! {
            <Layout title="Proposed action".to_string() hide_heading=true>
                <div class="flex flex-col gap-6">
                    {move || match data.get() {
                        _ if !state.is_volunteer_or_admin() => super::staff_only(&ids.get().0),
                        None => view! { <Loading label="Loading proposed action\u{2026}" /> }.into_any(),
                        Some(Err(error)) if error == LEGAL_MEMO_RESTRICTED => {
                            let case_id = ids.get().0;
                            let (href, label) = super::back_to_case(&case_id, &case_name.get());
                            view! {
                                <PageHeader back_href=href back_label=label>
                                    <div class="flex flex-wrap items-center gap-2">
                                        <AiBadge label="AI-generated" />
                                        <VolunteersOnlyBadge />
                                    </div>
                                    <h1 class=format!("{H1} mt-2.5")>"Proposed action"</h1>
                                </PageHeader>
                                <section class=format!("{SECTION} flex flex-col gap-4") aria-label="Proposed action not shown">
                                    {restricted_notice(&error)}
                                    <p class=MUTED>"Someone with access to this case's legal documents can review this action."</p>
                                    <p class="flex flex-wrap gap-2">
                                        <A href=format!("{}#ai-plan", CaseTab::Overview.href(&case_id)) attr:class=BTN>"Back to the plan"</A>
                                        <A href=plan_history_href(&case_id) attr:class=BTN>"View next steps history"</A>
                                    </p>
                                </section>
                            }
                            .into_any()
                        }
                        Some(Err(error)) => {
                            let (href, label) = super::back_to_case(&ids.get().0, &case_name.get());
                            view! {
                                <PageHeader back_href=href back_label=label>
                                    <h1 class=H1>"Proposed action"</h1>
                                </PageHeader>
                                <p role="alert" class=format!("{CARD} px-5 py-4 font-semibold text-danger-700")>{error}</p>
                            }
                            .into_any()
                        }
                        Some(Ok(detail)) => action_page(detail, case_name.get(), on_decided),
                    }}
                </div>
            </Layout>
        }
        .into_any()
    })
}

fn action_page(detail: ActionDetail, case_name: String, on_decided: Callback<()>) -> AnyView {
    let case_id = detail.case_id.clone();
    let a = detail.action.clone();
    let (back_href, back_label) = super::back_to_case(&case_id, &case_name);
    let nav = {
        let prev = detail.prev_action_id.clone().map(|id| action_href(&case_id, &id));
        let next = detail.next_action_id.clone().map(|id| action_href(&case_id, &id));
        view! {
            <nav aria-label="Other proposed actions" class="flex items-center gap-2">
                {prev.map(|href| view! { <span class="hidden sm:inline"><A href=href attr:class=BTN_SM>{icon(Icon::ArrowLeft, "h-4 w-4")}"Previous action"</A></span> })}
                <span class=format!("{MUTED} whitespace-nowrap text-[13.5px]")>{format!("Action {} of {}", detail.position, detail.total)}</span>
                {next.map(|href| view! { <span class="hidden sm:inline"><A href=href attr:class=BTN_SM>"Next action"{icon(Icon::ArrowRight, "h-4 w-4")}</A></span> })}
            </nav>
        }
        .into_any()
    };
    let status = ActionStatus::of(&a);
    let pills = view! {
        {pill(a.priority.label(), priority_tone(&a), None)}
        {pill(a.area.label(), Tone::Sand, None)}
        {eligibility_label(&a).map(|l| pill(l, Tone::Yellow, None))}
        {has_deadline(&a).then(|| pill(format!("Deadline: {}", a.deadline_note), Tone::Yellow, None))}
        {status_pill(&a)}
        {(status == ActionStatus::Pending).then(|| pill("Proposed", Tone::Sand, None))}
    }
    .into_any();
    let older = (!detail.plan_is_latest).then(|| {
        view! {
            <p role="note" class="rounded-2xl border border-caution-300 bg-caution-50 px-5 py-3 text-caution-800">
                {format!(
                    "This action is from plan version {}, which a newer version has replaced. Decisions are made on the current version.",
                    detail.plan_version
                )}
            </p>
        }
    });

    let earlier = a.previous_decision.as_ref().map(|d| {
        let version = a.carried_from_action_id.as_ref().and_then(|from| {
            detail.past_actions.iter().find(|p| &p.action_id == from).map(|p| p.plan_version)
        });
        view! {
            <p role="note" class="rounded-2xl border border-slate-800 bg-sand-50 px-5 py-3">
                <strong>"Earlier decision: "</strong>
                {previous_decision_note(d, version)}
                {(!d.decided_by_name.is_empty()).then(|| format!(" ({}, {})", with_role(&d.decided_by_name, &d.decided_by_role), month_day(&d.decided_at)))}
            </p>
        }
    });

    let need_label = source_label(&detail.sources, &a.need_source);
    let need = (!a.client_need_quote.is_empty()).then(|| {
        let href = sources_href(&case_id);
        view! {
            <section class=NEED_CARD aria-labelledby="need-heading">
                <p id="need-heading" class="text-[12.5px] font-bold uppercase tracking-[.08em] text-slate-500">"The client's need"</p>
                <blockquote class="mt-2.5 border-l-4 border-primary-600 pl-[18px] font-serif text-[20px] font-medium italic leading-snug sm:text-[24px]">
                    {quoted(&a.client_need_quote)}
                </blockquote>
                {need_label.map(|label| view! {
                    <p class="mt-2.5 text-[13.5px] text-slate-500">
                        "From "
                        <A href=href attr:class=REF_CHIP><span class="sr-only">"Source: "</span>{label}</A>
                    </p>
                })}
            </section>
        }
    });

    let step = (!a.step.is_empty()).then(|| {
        card(
            "step-heading",
            "The step".to_string(),
            None,
            view! { <p class="mt-3.5 text-[17px] leading-[1.7]">{a.step.clone()}</p> }.into_any(),
        )
    });

    let why = (!a.why.is_empty()).then(|| {
        let facts = a
            .why
            .iter()
            .map(|f| {
                view! {
                    <li class="grid gap-x-4 gap-y-1.5 border-t border-sand-300 py-3 first:border-t-0 sm:grid-cols-[minmax(0,1fr)_auto]">
                        <p>{f.fact.clone()}</p>
                        <p class="flex flex-wrap items-center gap-1.5 sm:justify-end">
                            {pill(f.kind.label(), fact_tone(f.kind), None)}
                            {source_chips(&case_id, &f.sources, &detail.sources)}
                        </p>
                    </li>
                }
            })
            .collect_view();
        card(
            "why-heading",
            "Why: facts and where they come from".to_string(),
            None,
            view! {
                <ul class="mt-1.5">{facts}</ul>
                <p class=format!("{HINT} mt-1")>{UNVERIFIED_NOTE}</p>
            }
            .into_any(),
        )
    });

    let eligibility = (!a.eligibility.is_empty()).then(|| {
        let unknown = a.eligibility.iter().any(|c| c.status == EligibilityStatus::Unknown);
        let rows = a
            .eligibility
            .iter()
            .map(|c| {
                view! {
                    <tr>
                        <td class="border-b border-sand-300 p-3 align-top">{c.criterion.clone()}</td>
                        <td class="border-b border-sand-300 p-3 align-top">{pill(c.status.label(), eligibility_tone(c.status), None)}</td>
                        <td class="border-b border-sand-300 p-3 align-top">{c.documents_needed.join(", ")}</td>
                    </tr>
                }
            })
            .collect_view();
        let head = "border-b border-slate-800 px-3 py-2.5 text-left text-[12.5px] font-bold uppercase tracking-[.05em] text-slate-500";
        card(
            "eligibility-heading",
            "Eligibility, by criterion".to_string(),
            unknown.then(|| pill("Can't be judged yet: documents not reviewed", Tone::Sand, Some(Icon::Document))),
            view! {
                {(!a.eligibility_note.is_empty()).then(|| view! { <p class="mt-3.5">{a.eligibility_note.clone()}</p> })}
                <div class="mt-2 overflow-x-auto">
                    <table class="w-full min-w-[560px] border-collapse text-[14.5px] [&_tr:last-child_td]:border-b-0">
                        <thead>
                            <tr>
                                <th scope="col" class=head>"Criterion"</th>
                                <th scope="col" class=head>"Status"</th>
                                <th scope="col" class=head>"Documents needed"</th>
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
                <p class=format!("{HINT} mt-2")>
                    "The plan doesn't say the client qualifies. It lists what's needed to find out, and staff confirm it."
                </p>
            }
            .into_any(),
        )
    });

    let can_decide = detail.can_decide;
    let editing = RwSignal::new(false);
    let today = now_stamp().get(..10).unwrap_or_default().to_string();
    let rows: Vec<TaskRow> = a
        .team_assignments
        .iter()
        .enumerate()
        .map(|(index, t)| TaskRow {
            index,
            checked: RwSignal::new(true),
            role: RwSignal::new(t.role.clone()),
            task: RwSignal::new(t.task.clone()),
            assignee: RwSignal::new(String::new()),
            follow_up: RwSignal::new(String::new()),
            error: RwSignal::new(String::new()),
        })
        .collect();
    let team = (!a.team_assignments.is_empty()).then(|| {
        let approved_tasks = a.decision.as_ref().map(|d| d.tasks.clone()).unwrap_or_default();
        let items = rows
            .iter()
            .cloned()
            .map(|row| {
                let i = row.index;
                let assignees = detail.assignees.clone();
                let today = today.clone();
                let controls = can_decide.then(|| {
                    view! {
                        <label class="flex min-h-9 items-center gap-2 text-[13.5px] font-semibold">
                            <input
                                type="checkbox"
                                class="h-[18px] w-[18px] accent-[#1a66a8]"
                                prop:checked=move || row.checked.get()
                                on:change=move |ev| row.checked.set(event_target_checked(&ev))
                            />
                            "Create task on approval"
                        </label>
                    }
                });
                let fields = can_decide.then(|| {
                    view! {
                        <Show when=move || row.checked.get()>
                            <div class="grid gap-3 rounded-xl bg-sand-50 px-3.5 py-3 sm:grid-cols-2">
                                <div class="flex min-w-0 flex-col gap-1.5">
                                    <label for=format!("assignee-{i}") class=LBL>"Assign to"</label>
                                    <select
                                        id=format!("assignee-{i}")
                                        class=INPUT
                                        bind:value=row.assignee
                                        aria-invalid=move || (!row.error.get().is_empty()).to_string()
                                        aria-describedby=format!("assignee-{i}-error")
                                        on:change=move |_| row.error.set(String::new())
                                    >
                                        <option value="">"Choose someone on this case"</option>
                                        {assignees
                                            .iter()
                                            .map(|p| view! { <option value=p.id.clone()>{p.name.clone()}</option> })
                                            .collect_view()}
                                    </select>
                                    <p id=format!("assignee-{i}-error") class=ERRMSG aria-live="polite">{move || row.error.get()}</p>
                                </div>
                                <div class="flex min-w-0 flex-col gap-1.5">
                                    <label for=format!("follow-{i}") class=LBL>"Follow-up date"</label>
                                    <input id=format!("follow-{i}") type="date" min=today.clone() class=INPUT bind:value=row.follow_up />
                                </div>
                            </div>
                        </Show>
                    }
                });
                let suggested = (!a.suggested_follow_up.is_empty()).then(|| a.suggested_follow_up.clone());
                let assigned = approved_tasks
                    .iter()
                    .find(|t| t.role == row.role.get_untracked() || t.task == row.task.get_untracked())
                    .map(|t| {
                        let due = if t.follow_up_on.is_empty() { String::new() } else { format!(", follow up {}", month_day(&t.follow_up_on)) };
                        format!("Task created for {}{due}", t.assignee_name)
                    });
                view! {
                    <li class="flex flex-col gap-2 rounded-2xl border border-slate-800 px-[18px] py-4">
                        <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
                            {move || if editing.get() {
                                view! {
                                    <div class="flex min-w-0 flex-[1_1_240px] flex-col gap-1.5">
                                        <label for=format!("role-{i}") class=LBL>"Responsible role"</label>
                                        <input id=format!("role-{i}") class=INPUT bind:value=row.role />
                                    </div>
                                }.into_any()
                            } else {
                                view! { <p class="font-bold">{move || row.role.get()}</p> }.into_any()
                            }}
                            {controls}
                        </div>
                        {move || if editing.get() {
                            view! {
                                <div class="flex flex-col gap-1.5">
                                    <label for=format!("task-{i}") class=LBL>"Task"</label>
                                    <textarea id=format!("task-{i}") rows="2" class=INPUT bind:value=row.task></textarea>
                                </div>
                            }.into_any()
                        } else {
                            view! { <p>{move || row.task.get()}</p> }.into_any()
                        }}
                        {suggested.map(|text| view! { <p class=HINT>{format!("Suggested: {text}")}</p> })}
                        {assigned.map(|line| view! { <p class="text-[13.5px] font-semibold text-ok-700">{icon(Icon::Check, "mr-1 inline h-3.5 w-3.5")}{line}</p> })}
                        {fields}
                    </li>
                }
            })
            .collect_view();
        card(
            "team-heading",
            "Team assignments".to_string(),
            can_decide.then(|| view! { <p class="text-[13.5px] text-slate-500">"Checked tasks are created when the action is approved."</p> }.into_any()),
            view! { <ul class="mt-4 flex flex-col gap-3">{items}</ul> }.into_any(),
        )
    });

    let documents = (!a.documents.is_empty()).then(|| {
        let items = a
            .documents
            .iter()
            .map(|d| view! { <li class="flex gap-2.5 border-t border-sand-300 py-2.5 first:border-t-0">{icon(Icon::Document, "mt-1 h-4 w-4 flex-none text-slate-500")}{d.clone()}</li> })
            .collect_view();
        card(
            "documents-heading",
            "Documents to gather".to_string(),
            Some(view! { <p class="text-[13.5px] text-slate-500">{crate::components::ai_case::plural(a.documents.len() as i64, "document", "documents")}</p> }.into_any()),
            view! { <ul class="mt-1.5">{items}</ul> }.into_any(),
        )
    });

    let past = {
        let items = detail
            .past_actions
            .iter()
            .map(|p| {
                let what = if p.completed {
                    format!("Completed {}", month_day(&p.decided_at))
                } else {
                    format!("{} {}", p.decision.label(), month_day(&p.decided_at))
                };
                let reason = if p.reason.is_empty() || p.completed { String::new() } else { format!(" Reason: {}", p.reason) };
                view! {
                    <li>
                        <strong>{format!("{what}: ")}</strong>
                        {format!("{} (plan version {}).{reason}", p.title, p.plan_version)}
                    </li>
                }
            })
            .collect_view();
        let empty = detail.past_actions.is_empty().then(|| view! { <li class="text-slate-500">"None recorded."</li> });
        view! {
            <section class="rounded-2xl border border-slate-800 bg-white px-[18px] py-4" aria-labelledby="past-heading">
                <h2 id="past-heading" class="font-sans text-[15.5px] font-bold">"Related past actions"</h2>
                <ul class="mt-1.5 flex flex-col gap-1.5 text-[14.5px]">{empty}{items}</ul>
            </section>
        }
    };
    let clarify = (!a.clarify.is_empty()).then(|| {
        view! {
            <section class="rounded-2xl border border-caution-300 bg-caution-50 px-[18px] py-4" aria-labelledby="clarify-heading">
                <h2 id="clarify-heading" class="font-sans text-[15.5px] font-bold">"What staff need to clarify"</h2>
                <ul class="mt-1.5 flex list-disc flex-col gap-1.5 pl-[18px] text-[14.5px]">
                    {a.clarify.iter().map(|c| view! { <li>{c.clone()}</li> }).collect_view()}
                </ul>
            </section>
        }
    });

    let review = review_panel(&detail, rows, editing, on_decided);

    view! {
        <div class="flex items-center justify-between gap-2.5">
            <A
                href=back_href
                attr:class="inline-flex min-h-10 min-w-0 items-center gap-1.5 text-[14px] font-semibold text-slate-400 no-underline hover:text-slate-200"
            >
                {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                <span class="sm:hidden">"Back to case"</span>
                <span class="hidden sm:inline">{back_label}</span>
            </A>
            {nav}
        </div>
        <section aria-labelledby="action-title">
            <div class="flex flex-wrap items-center gap-2">
                <AiBadge label=badge_label(&detail) />
                <VolunteersOnlyBadge />
            </div>
            <h1 id="action-title" class=format!("{H1} mt-3 max-w-[980px]")>{format!("{}. {}", a.ord, a.title)}</h1>
            <p class="mt-3 flex flex-wrap gap-1.5">{pills}</p>
        </section>
        {older}
        {earlier}
        <div class="flex flex-col gap-6 lg:flex-row lg:items-start">
            <div class="flex min-w-0 flex-col gap-5 lg:flex-[999_1_640px]">
                {need}
                {step}
                {why}
                {eligibility}
                {team}
                {documents}
                <div class="grid gap-4 [grid-template-columns:repeat(auto-fit,minmax(min(300px,100%),1fr))]">
                    {past}
                    {clarify}
                </div>
            </div>
            <aside aria-label="Review this action" class="flex w-full flex-col gap-5 lg:max-w-[400px] lg:flex-[1_1_320px]">
                {review}
                <A href=sources_href(&case_id) attr:class=BTN>{icon(Icon::Link, "h-4 w-4")}"View sources for this action"</A>
            </aside>
        </div>
    }
    .into_any()
}

fn review_panel(
    detail: &ActionDetail,
    rows: Vec<TaskRow>,
    editing: RwSignal<bool>,
    on_decided: Callback<()>,
) -> AnyView {
    let a = &detail.action;
    let status = ActionStatus::of(a);
    let approval = match &a.decision {
        None => pill("Pending", Tone::Yellow, Some(Icon::Clock)),
        Some(d) => pill(
            d.decision.label(),
            match d.decision {
                ActionDecision::Approved => Tone::Green,
                ActionDecision::Deferred => Tone::Sand,
                ActionDecision::Rejected => Tone::Red,
            },
            None,
        ),
    };
    let priority = if a.priority_reason.is_empty() {
        a.priority.label().to_string()
    } else {
        format!("{}. {}", a.priority.label().trim_end_matches(" priority"), a.priority_reason)
    };
    let deadline = if a.deadline_note.trim().is_empty() { "None recorded".to_string() } else { a.deadline_note.clone() };
    let kv = |label: &'static str, value: AnyView, wide: bool| view! {
        <div class=if wide { "col-span-2 lg:col-span-1" } else { "min-w-0" }>
            <dt class=KV_DT>{label}</dt>
            <dd class=KV_DD>{value}</dd>
        </div>
    };
    let court = (!detail.next_court_date.is_empty()).then(|| {
        kv(
            "Next court date on record",
            view! {
                {date_long(&detail.next_court_date)}
                <span class="mt-1 block"><span class=REF_CHIP>"Intake answer \u{b7} Next court date"</span></span>
            }
            .into_any(),
            true,
        )
    });
    let facts = view! {
        <dl class="mt-3.5 grid grid-cols-2 gap-x-4 gap-y-3 lg:flex lg:flex-col">
            {kv("Required reviewer", view! { {if a.required_reviewer_role.is_empty() { "Not stated".to_string() } else { a.required_reviewer_role.clone() }} }.into_any(), false)}
            {kv("Approval status", approval, false)}
            {kv("Documented deadline", view! { {deadline} }.into_any(), false)}
            {kv("Suggested follow-up", view! { {if a.suggested_follow_up.is_empty() { "None suggested".to_string() } else { a.suggested_follow_up.clone() }} }.into_any(), false)}
            {kv("Progress", view! { {status.label()} }.into_any(), false)}
            {court}
            {kv("Priority", view! { {priority} }.into_any(), true)}
        </dl>
    }
    .into_any();

    let decided = a.decision.clone().map(|d| {
        let tone = match d.decision {
            ActionDecision::Approved => Tone::Green,
            ActionDecision::Deferred => Tone::Sand,
            ActionDecision::Rejected => Tone::Red,
        };
        let edits = d
            .edits
            .iter()
            .map(|e| view! {
                <p class="text-[13.5px]">
                    <strong>{format!("{}: ", e.field)}</strong>
                    {(!e.removed.is_empty()).then(|| removed(e.removed.clone()))}" "
                    {(!e.added.is_empty()).then(|| added(e.added.clone()))}
                </p>
            })
            .collect_view();
        let tasks = d
            .tasks
            .iter()
            .map(|t| {
                let due = if t.follow_up_on.is_empty() { String::new() } else { format!(", follow up {}", month_day(&t.follow_up_on)) };
                view! { <li>{format!("{}: {} \u{2014} {}{due}", t.role, t.task, t.assignee_name)}</li> }
            })
            .collect_view();
        let has_tasks = !d.tasks.is_empty();
        let plan_href = CaseTab::Overview.href(&detail.case_id);
        view! {
            <div role="status" id=DECISION_STATUS_ID tabindex="-1" class="mt-4 flex flex-col gap-2 rounded-[14px] bg-[#f8fbfe] p-4 focus:outline-2 focus:outline-info-600">
                <p class="flex flex-wrap items-center gap-2">
                    {pill(d.decision.label(), tone, None)}
                    <span class="text-[13.5px] text-slate-500">{format!("{}, {}", with_role(&d.decided_by_name, &d.decided_by_role), month_day(&d.decided_at))}</span>
                </p>
                {d.carried_forward.then(|| view! { <p class="text-[13.5px] text-slate-500">"Decided on an earlier plan version and carried over."</p> })}
                {(!d.reason.is_empty()).then(|| view! { <p class="text-[13.5px]"><strong>"Reason: "</strong>{d.reason.clone()}</p> })}
                {edits}
                {has_tasks.then(|| view! {
                    <p class="text-[13.5px] font-bold">"Tasks created"</p>
                    <ul class="flex list-disc flex-col gap-1 pl-[18px] text-[13.5px]">{tasks}</ul>
                    <A href=plan_href attr:class="text-[13.5px] font-semibold text-primary-300 underline-offset-[3px] hover:underline">"See them in the Approved case plan"</A>
                })}
            </div>
        }
    });

    let form = detail.can_decide.then(|| decision_form(detail, rows, editing, on_decided));
    let not_allowed = (a.decision.is_none() && !detail.can_decide && detail.plan_is_latest).then(|| {
        view! { <p class=format!("{HINT} mt-4")>"Only staff who can edit this case can approve, defer or reject proposed actions."</p> }
    });

    view! {
        <section class="rounded-card border border-info-200 bg-white px-[18px] pt-5 pb-[22px] shadow-card sm:px-[22px]" aria-labelledby="review-heading">
            <div class="-mx-[18px] border-b border-info-50 px-[18px] pb-3.5 sm:-mx-[22px] sm:px-[22px]">
                <h2 id="review-heading" class="font-serif text-[20px] font-semibold">"Review"</h2>
            </div>
            {facts}
            {decided}
            {form}
            {not_allowed}
        </section>
    }
    .into_any()
}

fn decision_form(
    detail: &ActionDetail,
    rows: Vec<TaskRow>,
    editing: RwSignal<bool>,
    on_decided: Callback<()>,
) -> AnyView {
    let action_id = StoredValue::new(detail.action.id.clone());
    let rows = StoredValue::new(rows);
    let reason = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let reason_error = RwSignal::new(String::new());
    let busy = RwSignal::new(None::<ActionDecision>);
    let has_assignments = !detail.action.team_assignments.is_empty();
    let reason_field = NodeRef::<leptos::html::Textarea>::new();

    let submit = move |decision: ActionDecision| {
        if busy.get_untracked().is_some() {
            return;
        }
        error.set(String::new());
        reason_error.set(String::new());
        let why = reason.get_untracked().trim().to_string();
        if decision != ActionDecision::Approved && why.is_empty() {
            let verb = if decision == ActionDecision::Deferred { "defer" } else { "reject" };
            reason_error.set(format!("Give a reason to {verb} this action."));
            if let Some(el) = reason_field.get_untracked() {
                let _ = el.focus();
            }
            return;
        }
        let mut tasks = Vec::new();
        if decision == ActionDecision::Approved {
            let picked: Vec<TaskRow> = rows.with_value(|r| r.iter().filter(|r| r.checked.get_untracked()).cloned().collect());
            if picked.is_empty() {
                error.set("Check at least one team assignment to create a task.".to_string());
                return;
            }
            rows.with_value(|r| r.iter().for_each(|row| row.error.set(String::new())));
            let missing: Vec<usize> = picked.iter().filter(|r| r.assignee.get_untracked().is_empty()).map(|r| r.index).collect();
            if let Some(first) = missing.first() {
                for row in picked.iter().filter(|r| missing.contains(&r.index)) {
                    row.error.set("Choose who this task is assigned to.".to_string());
                }
                let id = format!("assignee-{first}");
                request_animation_frame(move || focus_by_id(&id));
                return;
            }
            tasks = picked
                .iter()
                .map(|r| ApprovalTaskInput {
                    from_assignment: Some(r.index),
                    role: r.role.get_untracked(),
                    task: r.task.get_untracked(),
                    assignee_id: r.assignee.get_untracked(),
                    follow_up_on: r.follow_up.get_untracked(),
                })
                .collect();
        }
        busy.set(Some(decision));
        let request = decide_action(action_id.get_value(), decision, why, tasks);
        spawn_local(async move {
            let result = request.await;
            let _ = busy.try_set(None);
            match result {
                Ok(()) => on_decided.run(()),
                Err(e) => {
                    let _ = error.try_set(err_text(e));
                }
            }
        });
    };
    let checked_count = move || rows.with_value(|r| r.iter().filter(|r| r.checked.get()).count());
    let label = move |decision: ActionDecision, idle: &'static str| {
        move || if busy.get() == Some(decision) { "Saving\u{2026}" } else { idle }
    };

    view! {
        <form
            class="mt-[18px] flex flex-col gap-2.5 rounded-[14px] bg-[#f8fbfe] p-4"
            aria-label="Decide on this action"
            on:submit=move |ev| {
                ev.prevent_default();
                submit(ActionDecision::Approved);
            }
        >
            <label for="decision-reason" class="text-[14px] font-semibold">
                "Reason " <span class="font-normal text-slate-500">"(required to reject or defer)"</span>
            </label>
            <textarea
                id="decision-reason"
                node_ref=reason_field
                rows="3"
                class=format!("{INPUT} border-info-200")
                bind:value=reason
                aria-invalid=move || (!reason_error.get().is_empty()).to_string()
                aria-describedby="decision-reason-error"
            ></textarea>
            <p id="decision-reason-error" class=ERRMSG aria-live="polite">{move || reason_error.get()}</p>
            <div class="grid grid-cols-2 gap-2">
                <button type="submit" class=BTN_BLUE prop:disabled=move || busy.get().is_some()>
                    {label(ActionDecision::Approved, "Approve")}
                </button>
                <button
                    type="button"
                    class=BTN
                    disabled=!has_assignments
                    aria-pressed=move || editing.get().to_string()
                    on:click=move |_| {
                        let start = !editing.get_untracked();
                        editing.set(start);
                        if start {
                            request_animation_frame(|| focus_by_id("role-0"));
                        }
                    }
                >
                    "Edit"
                </button>
                <button type="button" class=BTN prop:disabled=move || busy.get().is_some() on:click=move |_| submit(ActionDecision::Deferred)>
                    {label(ActionDecision::Deferred, "Defer")}
                </button>
                <button type="button" class=format!("{BTN} text-danger-700") prop:disabled=move || busy.get().is_some() on:click=move |_| submit(ActionDecision::Rejected)>
                    {label(ActionDecision::Rejected, "Reject")}
                </button>
            </div>
            <Show when=move || editing.get()>
                <p class=HINT>"Edit the role and task text in Team assignments. Your changes are recorded with the approval."</p>
            </Show>
            <Show when=move || !error.get().is_empty()>
                <p role="alert" class=ERRMSG>{move || error.get()}</p>
            </Show>
            <p class="text-[13.5px] text-slate-500">
                {move || {
                    let n = checked_count();
                    format!(
                        "Approving adds this to the Approved case plan and creates {}.",
                        if n == 1 { "the 1 checked task".to_string() } else { format!("the {n} checked tasks") }
                    )
                }}
            </p>
            {(!has_assignments).then(|| view! {
                <p class=HINT>"This action has no team assignments, so it can't be approved here. Defer or reject it with a reason."</p>
            })}
        </form>
    }
    .into_any()
}
