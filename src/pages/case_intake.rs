use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use leptos_router::NavigateOptions;

use crate::components::case_number::CaseNumber;
use crate::components::case_questionnaires::CaseQuestionnaires;
use crate::components::case_tabs::CaseTab;
use crate::components::design::{icon, Icon, BTN};
use crate::components::guard::require_login;
use crate::components::guided_intake::{
    intake_href, minutes_label, sent_heading, GuidedIntake, GuidedIntakeStart,
};

const PAGE_TITLE: &str = "mb-6 text-2xl font-semibold tracking-tight";
const PAGE_WIDTH: &str = "mx-auto max-w-[1232px]";
use crate::components::layout::Layout;
use crate::components::loading::Loading;
use crate::helpers::case_questionnaires::{answers_for, is_complete, GENERAL_QUESTIONNAIRE};
use crate::server_fns::capabilities::CaseCapability;
use crate::server_fns::case_intakes::{load_case_intake, CaseIntake};
use crate::server_fns::cases::{self, Case};
use crate::server_fns::err_text;
use crate::state::AppState;

#[component]
pub fn CaseIntakePage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let params = use_params_map();
    let case_id = StoredValue::new(params.read_untracked().get("case_id").unwrap_or_default());
    let detail = RwSignal::new(None::<Case>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(String::new());
    let reload = RwSignal::new(0u32);
    let intake = RwSignal::new(None::<CaseIntake>);
    let navigate = StoredValue::new_local(use_navigate());

    Effect::new(move |_| {
        reload.track();
        if !state.is_authenticated() || !state.is_volunteer_or_admin() {
            loading.set(false);
            return;
        }
        let id = case_id.get_value();
        loading.set(true);
        spawn_local(async move {
            match cases::load_case(id).await {
                Ok(Some(case)) => {
                    let found = if can_complete(&case) {
                        load_case_intake(case.id.clone()).await
                    } else {
                        Ok(None)
                    };
                    match found {
                        Ok(found) => {
                            intake.set(found);
                            detail.set(Some(case));
                            error.set(String::new());
                        }
                        Err(server_error) => {
                            detail.set(None);
                            error.set(format!(
                                "The intake could not be loaded: {}",
                                err_text(server_error)
                            ));
                        }
                    }
                }
                Ok(None) => error.set("Case not found.".to_string()),
                Err(server_error) => error.set(err_text(server_error)),
            }
            loading.set(false);
        });
    });

    let query = use_query_map();
    Effect::new(move |_| {
        let stale_step = query.with(|query| query.get("step").is_some());
        let completed = detail.with(|case| {
            case.as_ref()
                .is_some_and(|case| intake.with(|found| intake_view(case, found.as_ref())) == IntakeView::Questionnaires)
        });
        if stale_step && completed && !loading.get() {
            let href = format!("/cases/{}/intake", case_id.get_value());
            navigate.with_value(|navigate| {
                navigate(
                    &href,
                    NavigateOptions {
                        replace: true,
                        ..Default::default()
                    },
                )
            });
        }
    });

    require_login(state, move || {
        view! {
            <Layout title="Case intake".to_string() hide_heading=true wide=true>
                <div>
                    {move || {
                        if !state.is_volunteer_or_admin() {
                            return view! {
                                <div class=PAGE_WIDTH>
                                    <h1 class=PAGE_TITLE>"Case intake"</h1>
                                    <div class="mx-auto max-w-4xl rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-sm text-rose-200">
                                        "Volunteer access is required to view case intake questionnaires."
                                    </div>
                                </div>
                            }
                                .into_any();
                        }
                        if loading.get() {
                            return view! {
                                <div class=PAGE_WIDTH>
                                    <h1 class=PAGE_TITLE>"Case intake"</h1>
                                    <div class="mx-auto max-w-4xl rounded-card border border-slate-800 bg-slate-900 shadow-card p-4">
                                        <Loading label="Loading intake\u{2026}" />
                                    </div>
                                </div>
                            }
                                .into_any();
                        }
                        if let Some(case) = detail.get() {
                            let can_complete = can_complete(&case);
                            let found = intake.get();
                            match (intake_view(&case, found.as_ref()), found.clone()) {
                                (IntakeView::Guided, Some(started)) => {
                                    return view! {
                                        <GuidedIntake
                                            case_id=case.id
                                            case_name=case.name
                                            properties=case.properties
                                            intake=started
                                            on_sent=Callback::new(move |_| reload.update(|value| *value += 1))
                                        />
                                    }
                                        .into_any();
                                }
                                (IntakeView::Start, _) => {
                                    let case_id = case.id.clone();
                                    return view! {
                                        <div class="mx-auto max-w-[1036px]">
                                        <GuidedIntakeStart
                                            case_id=case.id
                                            case_name=case.name
                                            case_status=case.status.label()
                                            on_started=Callback::new(move |started: CaseIntake| {
                                                intake.set(Some(started));
                                                navigate.with_value(|navigate| {
                                                    navigate(&intake_href(&case_id, 1), Default::default())
                                                });
                                            })
                                        />
                                        </div>
                                    }
                                        .into_any();
                                }
                                _ => {}
                            }
                            let found = found.unwrap_or_default();
                            let case_href = CaseTab::Overview.href(&case.id);
                            let sent_note = found.sent_to_triage_on.map(|on| {
                                let taken = found
                                    .minutes_taken
                                    .map(|minutes| format!(" \u{00B7} {}", minutes_label(minutes)))
                                    .unwrap_or_default();
                                let detail = format!(
                                    "Sent {on} by {}{taken}. An operations admin reviews it next.",
                                    found.sent_to_triage_by_name
                                );
                                view! {
                                    <section
                                        role="status"
                                        class="flex flex-wrap items-center justify-between gap-3 rounded-card border border-ok-200 bg-ok-25 px-5 py-4 shadow-card"
                                    >
                                        <div class="flex items-start gap-3">
                                            {icon(Icon::Check, "mt-1 h-5 w-5 flex-none text-ok-700")}
                                            <div>
                                                <h2 class="font-serif text-[19px] font-semibold text-ok-800">
                                                    "Intake summary sent to triage"
                                                </h2>
                                                <p class="mt-0.5 text-[14px] text-slate-400">{detail}</p>
                                            </div>
                                        </div>
                                        <a class=BTN href=case_href>"Back to the case"</a>
                                    </section>
                                }
                            });
                            let markers = found.markers;
                            let was_sent = sent_note.is_some();
                            let heading = was_sent.then(|| {
                                sent_heading(
                                    &case.id,
                                    case.name.clone(),
                                    &answers_for(&case.properties, &GENERAL_QUESTIONNAIRE),
                                )
                            });
                            return view! {
                                <div class=PAGE_WIDTH>
                                {(!was_sent).then(|| view! { <h1 class=PAGE_TITLE>"Case intake"</h1> })}
                                <div class=if was_sent { "mx-auto max-w-[1036px] space-y-6" } else { "mx-auto max-w-4xl space-y-6" }>
                                // Back to the case this intake belongs to, not the top of
                                // the case list, which for an admin may not even list it.
                                {(!was_sent).then(|| view! {
                                    <A
                                        href=CaseTab::Overview.href(&case.id)
                                        attr:class="inline-flex items-center gap-1 text-sm font-medium text-slate-400 hover:text-slate-200"
                                    >
                                        "\u{2190} Back to the case"
                                    </A>
                                })}
                                {heading}
                                {sent_note}
                                <header class:hidden=was_sent class="rounded-card border border-slate-800 bg-slate-900 shadow-card p-5">
                                    <div class="flex flex-wrap items-center justify-between gap-3">
                                        <div>
                                            <p class="text-xs font-semibold uppercase tracking-wide text-primary-400">
                                                "Volunteer-only case intake"
                                            </p>
                                            <h1 class="mt-1 text-2xl font-semibold text-slate-100">
                                                {case.name.clone()}
                                            </h1>
                                            <p class="mt-1"><CaseNumber id=case.id.clone() /></p>
                                            <p class="mt-1 text-sm text-slate-400">
                                                "Complete active questionnaires and review prior intake answers."
                                            </p>
                                        </div>
                                        <span class="rounded-full bg-amber-500/15 px-2.5 py-1 text-xs font-medium text-amber-300 ring-1 ring-amber-500/30">
                                            "Volunteers and admins only"
                                        </span>
                                    </div>
                                </header>
                                <CaseQuestionnaires
                                    case_id=case.id
                                    properties=case.properties
                                    can_complete=can_complete
                                    on_saved=Callback::new(move |_| reload.update(|value| *value += 1))
                                    markers=markers
                                />
                                </div>
                                </div>
                            }
                                .into_any();
                        }
                        view! {
                            <div class=PAGE_WIDTH>
                                <h1 class=PAGE_TITLE>"Case intake"</h1>
                                <div class="mx-auto max-w-4xl rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-sm text-rose-200">
                                    {move || {
                                        if error.get().is_empty() {
                                            "Case intake is unavailable.".to_string()
                                        } else {
                                            error.get()
                                        }
                                    }}
                                </div>
                            </div>
                        }
                            .into_any()
                    }}
                </div>
            </Layout>
        }
        .into_any()
    })
}

fn can_complete(case: &Case) -> bool {
    case.capabilities.contains(&CaseCapability::AddNotes) && case.status.accepts_changes()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntakeView {
    Start,
    Guided,
    Questionnaires,
}

fn intake_view(case: &Case, intake: Option<&CaseIntake>) -> IntakeView {
    if !can_complete(case) || is_complete(&case.properties, &GENERAL_QUESTIONNAIRE) {
        return IntakeView::Questionnaires;
    }
    match intake {
        Some(found) if found.mode == "phone" && found.sent_to_triage_on.is_none() => {
            IntakeView::Guided
        }
        None if answers_for(&case.properties, &GENERAL_QUESTIONNAIRE).is_empty() => {
            IntakeView::Start
        }
        _ => IntakeView::Questionnaires,
    }
}
