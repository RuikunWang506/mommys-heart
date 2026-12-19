use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_query_map};
use leptos_router::NavigateOptions;

use crate::components::admin_case_team::CaseAccessDenied;
use crate::components::admin_cases::{short_date, CaseRequestReview};
use crate::components::case_number::CaseNumber;
use crate::components::case_overview::CaseOverview;
use crate::components::service_agreement::ServiceAgreementSigned;
use crate::components::case_questionnaires::{intake_status, CaseIntakeTaskSummary};
use crate::components::case_tabs::{CaseTab, CaseTabBar};
use crate::components::change_log::ChangeLog;
use crate::components::closing_notes::ClosingTab;
use crate::components::design::{icon, Icon, VolunteersOnlyBadge, BTN, BTN_PRIMARY, BTN_SM, CARD};
use crate::components::guard::require_login;
use crate::components::layout::Layout;
use crate::components::legal_memos::LegalTab;
use crate::components::loading::Loading;
use crate::components::profile_link::ProfileLink;
use crate::helpers::format::{access_label, encode_query, human_size};
use crate::helpers::new_case_folders::STRATEGY_NOTES;
use crate::helpers::sections;
use crate::helpers::visibility::Visibility;
use crate::pages::case_notes::{CaseNotesPanel, CASE_PLAN_ANCHOR};
use crate::server_fns::audit::AuditScope;
use crate::server_fns::capabilities::CaseCapability;
use crate::server_fns::case_properties::{self, CaseProperty};
use crate::server_fns::cases::{self, Case, CaseCounts, CaseStatus, CaseSummary};
use crate::server_fns::documents::{self, CaseDocument, CaseDocumentListing};
use crate::server_fns::err_text;
use crate::server_fns::users::{search_users, AccountRole, UserSummary};
use crate::state::AppState;

/// Render the selected folder's external link, explaining when it is unavailable.
pub(crate) fn case_documents_sharepoint_link(found: &CaseDocumentListing) -> AnyView {
    if found.web_url.starts_with("https://") {
        view! {
            <a
                href=found.web_url.clone()
                target="_blank"
                rel="noopener"
                class="text-xs font-medium text-primary-400 hover:text-primary-300"
            >
                "Open in SharePoint \u{2197}"
            </a>
        }
        .into_any()
    } else {
        let reason = if found.web_url.starts_with("file://") {
            "Open in SharePoint unavailable: stored locally."
        } else {
            "Open in SharePoint unavailable: no link for this folder."
        };
        view! {
            <span class="text-xs text-slate-500">{reason}</span>
        }
        .into_any()
    }
}

const PAGE_SIZE: i64 = 10;
const MAX_REQUEST: i64 = 100;

async fn fetch_cases(
    scope: CaseScope,
    offset: i64,
    count: i64,
    search: String,
) -> Result<(Vec<CaseSummary>, i64), ServerFnError> {
    let mut items = Vec::new();
    let mut total = 0;
    while (items.len() as i64) < count {
        let start = offset + items.len() as i64;
        let limit = (count - items.len() as i64).min(MAX_REQUEST);
        let page = match scope {
            CaseScope::Mine => {
                cases::load_case_summaries_for_user(start, limit, search.clone()).await?
            }
            CaseScope::All => cases::admin_list_cases_page(start, limit, search.clone()).await?,
        };
        total = page.total;
        let got = page.items.len() as i64;
        items.extend(page.items);
        if got < limit {
            break;
        }
    }
    Ok((items, total))
}

/// One editable property row while a case is in edit mode
#[derive(Clone, Copy)]
struct PropRow {
    id: usize,
    key: RwSignal<String>,
    value: RwSignal<String>,
    section: RwSignal<String>,
    visibility: Visibility,
}

/// The case's properties arranged for display: visibility first, then section.
///
/// Section order is the order each name first appears in the case's own row
/// order, so the intake/outtake fields a case was created with keep the order
/// they were defined in and anything added later follows.
///
/// Files are *not* here: they live in the case's folder tree instead, which the
/// file browser renders on its own.
fn group_case_properties(case: &Case) -> Vec<(Visibility, Vec<(String, Vec<CaseProperty>)>)> {
    Visibility::ALL
        .into_iter()
        .filter_map(|visibility| {
            let props = case.properties.iter().filter(|p| {
                p.visibility == visibility
                    && !crate::helpers::case_questionnaires::is_questionnaire_section(&p.section)
            });

            let mut order: Vec<String> = Vec::new();
            for name in props.clone().map(|p| p.section.clone()) {
                if !order.contains(&name) {
                    order.push(name);
                }
            }
            if order.is_empty() {
                return None;
            }

            let sections = order
                .into_iter()
                .map(|name| {
                    let in_section: Vec<CaseProperty> = props
                        .clone()
                        .filter(|p| p.section == name)
                        .cloned()
                        .collect();
                    (name, in_section)
                })
                .collect();
            Some((visibility, sections))
        })
        .collect()
}

/// Client-side (WASM) document upload: reads the chosen file from an
/// `<input type="file">`, performs a friendly size pre-check, and hands the
/// multipart form to the
/// [`upload_case_document`](crate::server_fns::documents::upload_case_document)
/// server function. The server re-validates every byte — the pre-check is purely
/// for fast UX feedback.
///
/// Returns `Ok(false)` when no file was chosen, so the caller can say so rather
/// than reporting a failure.
#[cfg(feature = "hydrate")]
async fn upload_document_file(
    file_ref: NodeRef<leptos::html::Input>,
    case_id: &str,
    path: &str,
) -> Result<bool, String> {
    use crate::server_fns::documents::upload_case_document;
    use leptos::server_fn::codec::MultipartData;

    const MAX_BYTES: f64 = 25.0 * 1024.0 * 1024.0;

    let Some(input) = file_ref.get_untracked() else {
        return Ok(false);
    };
    let Some(file) = input.files().and_then(|f| f.get(0)) else {
        return Ok(false);
    };

    if file.size() > MAX_BYTES {
        return Err("File is too large; the limit is 25 MB.".to_string());
    }

    let filename = file.name();
    let form = web_sys::FormData::new().map_err(|_| "Could not prepare the upload.".to_string())?;
    form.append_with_blob_and_filename("file", file.as_ref(), &filename)
        .map_err(|_| "Could not attach the file.".to_string())?;
    for (key, value) in [("case_id", case_id), ("path", path)] {
        form.append_with_str(key, value)
            .map_err(|_| "Could not prepare the upload.".to_string())?;
    }

    upload_case_document(MultipartData::from(form))
        .await
        .map(|_name| true)
        .map_err(crate::server_fns::err_text)
}

fn status_pill(status: CaseStatus) -> impl IntoView {
    status_pill_styled(
        status,
        "px-2 py-0.5 text-xs font-medium",
        status.badge_classes(),
    )
}

fn status_pill_styled(status: CaseStatus, size: &str, tone: &str) -> impl IntoView {
    let icon = match status {
        CaseStatus::Open => view! {
            <svg viewBox="0 0 16 16" class="h-2 w-2" aria-hidden="true"><circle cx="8" cy="8" r="7" fill="currentColor"></circle></svg>
        }
        .into_any(),
        CaseStatus::Closed => view! {
            <svg viewBox="0 0 24 24" class="h-2.5 w-2.5" fill="none" stroke="currentColor" stroke-width="3.5" aria-hidden="true"><path d="M5 12l5 5L20 7"></path></svg>
        }
        .into_any(),
        CaseStatus::Declined | CaseStatus::Withdrawn => view! {
            <svg viewBox="0 0 24 24" class="h-2.5 w-2.5" fill="none" stroke="currentColor" stroke-width="3.5" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"></path></svg>
        }
        .into_any(),
        CaseStatus::PendingReview | CaseStatus::Monitor => view! {
            <svg viewBox="0 0 24 24" class="h-2.5 w-2.5" fill="none" stroke="currentColor" stroke-width="3" aria-hidden="true"><circle cx="12" cy="12" r="9"></circle><path d="M12 7v5l3 2"></path></svg>
        }
        .into_any(),
    };
    view! {
        <span class=format!("inline-flex shrink-0 items-center gap-1.5 rounded-full {size} {tone}")>
            {icon}
            {status.label()}
        </span>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CaseScope {
    Mine,
    All,
}

impl CaseScope {
    fn heading(self) -> &'static str {
        match self {
            CaseScope::Mine => "Assigned to you",
            CaseScope::All => "Every case",
        }
    }

    fn empty_text(self) -> &'static str {
        match self {
            CaseScope::Mine => "You have no cases yet.",
            CaseScope::All => "No cases found.",
        }
    }

    fn href(self, case: Option<&str>, tab: CaseTab) -> String {
        match (self, case) {
            (CaseScope::Mine, Some(id)) => tab.href(id),
            (CaseScope::All, Some(id)) => {
                format!("/admin/cases/{}?tab={}", encode_query(id), tab.slug())
            }
            (CaseScope::Mine, None) => "/cases".to_string(),
            (CaseScope::All, None) => "/admin/cases".to_string(),
        }
    }
}

fn scroll_to_anchor_when_ready(anchor: &'static str, attempt: u32) {
    #[cfg(feature = "hydrate")]
    {
        const MAX_ATTEMPTS: u32 = 40;
        if attempt > MAX_ATTEMPTS {
            return;
        }
        let wanted = window().location().hash().ok().is_some_and(|hash| hash == format!("#{anchor}"));
        match document().get_element_by_id(anchor).filter(|_| wanted) {
            Some(element) => {
                const HEADER_CLEARANCE: f64 = 96.0;
                const SETTLE_PASSES: [u64; 3] = [0, 600, 1500];
                for delay in SETTLE_PASSES {
                    let element = element.clone();
                    set_timeout(
                        move || {
                            element.scroll_into_view();
                            window().scroll_by_with_x_and_y(0.0, -HEADER_CLEARANCE);
                        },
                        std::time::Duration::from_millis(delay),
                    );
                }
            }
            None => set_timeout(
                move || scroll_to_anchor_when_ready(anchor, attempt + 1),
                std::time::Duration::from_millis(150),
            ),
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (anchor, attempt);
}

#[component]
pub fn CaseHomePage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let selected = RwSignal::new(use_query_map().read_untracked().get("case"));
    let reload = RwSignal::new(0u32);
    require_login(state, move || {
        view! {
            <Layout title="Cases".to_string() hide_heading=true>
                <CaseWorkspace scope=CaseScope::Mine selected=selected reload=reload />
            </Layout>
        }
        .into_any()
    })
}

const PENDING_BADGE: &str =
    "rounded-full bg-primary-100 px-[7px] text-xs font-bold leading-[19px] text-caution-800";

#[component]
fn CaseScopeSwitch(
    scope: CaseScope,
    counts: RwSignal<Option<CaseCounts>>,
    selected: RwSignal<Option<String>>,
    tab: RwSignal<CaseTab>,
    on_current: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let pending = move || state.cases_pending_review.get() + state.admin_case_request_pending.get();
    let link = move |target: CaseScope, label: &'static str| {
        let current = target == scope;
        let href = move || {
            let case = selected.get().filter(|_| !current);
            target.href(case.as_deref(), tab.get())
        };
        let count = move || {
            counts.get().and_then(|counts| match target {
                CaseScope::Mine => Some(counts.mine),
                CaseScope::All => counts.all,
            })
        };
        let class = if current {
            "flex min-h-10 flex-1 items-center justify-center gap-1.5 whitespace-nowrap rounded-full bg-peach-100 text-[14px] font-semibold text-primary-700 shadow-[inset_0_0_0_1px_var(--color-peach-200)]"
        } else {
            "flex min-h-10 flex-1 items-center justify-center gap-1.5 whitespace-nowrap rounded-full text-[14px] font-semibold text-slate-400 hover:bg-sand-100"
        };
        view! {
            <A
                href=href
                on:click=move |_| {
                    if current {
                        on_current.run(());
                    }
                }
                attr:class=class
            >
                {label}
                {move || count().map(|n| view! { <span class="font-medium opacity-80">{n}</span> })}
                {move || (target == CaseScope::All && pending() > 0).then(|| view! {
                    <span title="Waiting for review" class=PENDING_BADGE>{pending()}</span>
                })}
            </A>
        }
    };
    view! {
        <Show when=move || state.has_operations_admin_permissions()>
            <nav aria-label="Which cases to show" class="flex gap-1 rounded-full border border-slate-800 bg-white p-1">
                {link(CaseScope::Mine, "My cases")}
                {link(CaseScope::All, "All cases")}
            </nav>
        </Show>
    }
}

#[component]
pub fn CaseWorkspace(
    scope: CaseScope,
    selected: RwSignal<Option<String>>,
    reload: RwSignal<u32>,
    #[prop(optional, into)] sidebar_top: ViewFn,
    #[prop(optional, into)] idle_pane: Option<ViewFn>,
    #[prop(optional, into)] idle_summary: Option<Signal<String>>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();
    let linked = use_query_map();
    let linked_case = StoredValue::new(selected.get_untracked());
    let linked_search = StoredValue::new(None::<String>);
    let open_folder = RwSignal::new(String::new());
    let tab = RwSignal::new(
        linked
            .read_untracked()
            .get("tab")
            .and_then(|slug| CaseTab::from_slug(&slug))
            .unwrap_or(CaseTab::Overview),
    );
    if let Some(folder) = tab.get_untracked().folder() {
        open_folder.set(folder.to_string());
    }
    scroll_to_anchor_when_ready(CASE_PLAN_ANCHOR, 0);
    let full_view = RwSignal::new(None::<String>);
    Effect::new(move |previous: Option<Option<String>>| {
        let current = selected.get();
        if previous.is_some_and(|previous| previous != current) {
            open_folder.set(String::new());
            tab.set(CaseTab::Overview);
            full_view.set(None);
        }
        current
    });
    Effect::new(move |previous: Option<String>| {
        let href = scope.href(selected.get().as_deref(), tab.get());
        if previous.is_some_and(|previous| previous != href) {
            navigate(
                &href,
                NavigateOptions {
                    replace: true,
                    scroll: false,
                    ..Default::default()
                },
            );
        }
        href
    });

    let cases = RwSignal::new(Vec::<CaseSummary>::new());
    let total = RwSignal::new(0i64);
    let counts = RwSignal::new(None::<CaseCounts>);
    let query = RwSignal::new(String::new());
    let debounced_query = RwSignal::new(String::new());
    let window = RwSignal::new(PAGE_SIZE);
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(None::<String>);
    let notice = RwSignal::new(String::new());
    let request_generation = RwSignal::new(0u64);
    let fetched = RwSignal::new(None::<CaseSummary>);
    let allowed = move || match scope {
        CaseScope::Mine => state.is_authenticated(),
        CaseScope::All => state.has_operations_admin_permissions(),
    };

    Effect::new(move |_| {
        let count = window.get_untracked();
        let q = debounced_query.get();
        reload.track();
        if !allowed() {
            return;
        }
        request_generation.update(|generation| *generation += 1);
        let generation = request_generation.get_untracked();
        loading.set(true);
        let unfiltered = q.is_empty();
        spawn_local(async move {
            let result = fetch_cases(scope, 0, count, q).await;
            if request_generation.try_get_untracked() != Some(generation) {
                return;
            }
            match result {
                Ok((items, tot)) => {
                    let missing = (unfiltered && scope == CaseScope::Mine)
                        .then(|| linked_case.try_update_value(Option::take).flatten())
                        .flatten()
                        .filter(|id| !items.iter().any(|c| &c.id == id));
                    if let Some(id) = missing {
                        linked_search.set_value(Some(id.clone()));
                        let _ = query.try_set(id.clone());
                        let _ = debounced_query.try_set(id);
                        return;
                    }
                    if let Some(id) = linked_search.try_update_value(Option::take).flatten() {
                        match items.iter().find(|c| c.id == id) {
                            Some(found) => {
                                let _ = fetched.try_set(Some(found.clone()));
                            }
                            None => {
                                if selected.try_get_untracked().flatten().as_ref() == Some(&id) {
                                    let _ = selected.try_set(None);
                                }
                            }
                        }
                        let _ = query.try_set(String::new());
                        let _ = debounced_query.try_set(String::new());
                        return;
                    }
                    let _ = cases.try_set(items);
                    let _ = total.try_set(tot);
                    let _ = load_error.try_set(None);
                }
                Err(e) => {
                    let _ = load_error.try_set(Some(err_text(e)));
                }
            }
            let _ = loading.try_set(false);
        });
    });

    let counts_generation = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        if !state.has_operations_admin_permissions() {
            return;
        }
        counts_generation.update(|generation| *generation += 1);
        let generation = counts_generation.get_untracked();
        spawn_local(async move {
            let result = cases::load_case_counts().await;
            if counts_generation.try_get_untracked() != Some(generation) {
                return;
            }
            if let Ok(loaded) = result {
                let _ = counts.try_set(Some(loaded));
            }
        });
    });

    let fetching = RwSignal::new(false);
    let fetch_generation = RwSignal::new(0u64);
    Effect::new(move |_| {
        let id = selected.get();
        reload.track();
        let Some(id) = id.filter(|_| scope == CaseScope::All && allowed()) else {
            return;
        };
        fetch_generation.update(|generation| *generation += 1);
        let generation = fetch_generation.get_untracked();
        fetching.set(true);
        spawn_local(async move {
            let result = cases::admin_case_summary(id).await;
            if fetch_generation.try_get_untracked() != Some(generation) {
                return;
            }
            let _ = fetched.try_set(result.ok().flatten());
            let _ = fetching.try_set(false);
        });
    });

    let load_more = move || {
        let offset = cases.with_untracked(|list| list.len() as i64);
        let q = debounced_query.get_untracked();
        let generation = request_generation.get_untracked();
        loading.set(true);
        spawn_local(async move {
            let result = fetch_cases(scope, offset, PAGE_SIZE, q).await;
            if request_generation.try_get_untracked() != Some(generation) {
                return;
            }
            match result {
                Ok((items, tot)) => {
                    let _ = cases.try_update(|list| {
                        for c in items {
                            if !list.iter().any(|existing| existing.id == c.id) {
                                list.push(c);
                            }
                        }
                    });
                    let _ = window.try_set(
                        cases
                            .with_untracked(|list| list.len() as i64)
                            .max(PAGE_SIZE),
                    );
                    let _ = total.try_set(tot);
                    let _ = load_error.try_set(None);
                }
                Err(e) => {
                    let _ = load_error.try_set(Some(err_text(e)));
                }
            }
            let _ = loading.try_set(false);
        });
    };

    let cases_list = move || {
        if let Some(msg) = load_error.get() {
            return view! {
                <p class="text-sm text-rose-300">"Could not load cases: " {msg}</p>
            }
            .into_any();
        }
        let all = cases.get();
        if all.is_empty() {
            let text = if loading.get() {
                "Loading\u{2026}"
            } else if query.get().trim().is_empty() {
                scope.empty_text()
            } else {
                "No cases match your search."
            };
            return view! { <p class="text-sm text-slate-400">{text}</p> }.into_any();
        }
        all.into_iter()
            .map(|c| {
                let case_id = c.id.clone();
                let is_selected = {
                    let case_id = case_id.clone();
                    Memo::new(move |_| selected.get().as_deref() == Some(case_id.as_str()))
                };
                let owner = c.owner_full_name();
                let owner_title = owner.clone();
                let inactive = c.inactive;
                let status = c.status;
                let name = c.name.clone();
                let date = c.last_activity.as_deref().and_then(short_date);
                view! {
                    <button
                        on:click=move |_| selected.set(Some(case_id.clone()))
                        aria-current=move || is_selected.get().then_some("true")
                        class=move || {
                            let base = "w-full rounded-2xl border px-3.5 py-3 text-left transition-colors";
                            if is_selected.get() {
                                format!("{base} border-slate-800 bg-slate-900 pl-[18px] shadow-[inset_4px_0_0_var(--color-primary-600),0_4px_14px_rgba(80,60,30,0.06)]")
                            } else {
                                format!("{base} border-transparent hover:bg-slate-900")
                            }
                        }
                    >
                        <span class="flex items-baseline justify-between gap-2">
                            <span class=move || {
                                if is_selected.get() { "min-w-0 line-clamp-2 break-words text-[15.5px] font-bold" } else { "min-w-0 line-clamp-2 break-words text-[15.5px] font-semibold" }
                            }>{name}</span>
                            {date.map(|date| view! {
                                <span class="shrink-0 text-[12.5px] text-slate-500">{date}</span>
                            })}
                        </span>
                        <span class="mt-1.5 flex items-center gap-2">
                            {status_pill_styled(
                                status,
                                "px-[9px] py-px text-[12.5px] font-semibold",
                                if status == CaseStatus::PendingReview {
                                    "bg-primary-100 text-caution-800"
                                } else {
                                    status.badge_classes()
                                },
                            )}
                            <span class="min-w-0 truncate text-[13.5px] text-slate-500" title=owner_title>{owner}</span>
                        </span>
                        {inactive.then(|| view! {
                            <span class="mt-1.5 flex items-center gap-1.5 text-[13.5px] font-semibold text-danger-700">
                                {icon(Icon::Warning, "h-3.5 w-3.5 shrink-0")}
                                "No activity 30+ days"
                            </span>
                        })}
                    </button>
                }
                .into_any()
            })
            .collect_view()
            .into_any()
    };

    let footer = move || {
        let shown = cases.get().len() as i64;
        let tot = total.get();
        if tot == 0 {
            return ().into_any();
        }
        let more = shown < tot;
        let label = move || {
            if loading.get() {
                "Loading\u{2026}"
            } else {
                "Show more"
            }
        };
        view! {
            <p class="mt-2 hidden px-1 text-[13.5px] text-slate-500 lg:block">
                "Showing " {shown} " of " {tot}
                <Show when=move || more>
                    " \u{b7} "
                    <button
                        type="button"
                        on:click=move |_| load_more()
                        prop:disabled=move || loading.get()
                        class="font-semibold text-primary-300 hover:text-primary-800 disabled:opacity-50"
                    >
                        {label}
                    </button>
                </Show>
            </p>
            <Show when=move || more>
                <button
                    type="button"
                    on:click=move |_| load_more()
                    prop:disabled=move || loading.get()
                    class=format!("{BTN} min-h-11 w-full lg:hidden")
                >
                    {label}
                </button>
            </Show>
        }
        .into_any()
    };

    let has_idle_pane = idle_pane.is_some();
    let show_idle = RwSignal::new(false);
    let idle_pane = StoredValue::new(idle_pane);
    let on_withdrawn = Callback::new(move |_| {
        if scope == CaseScope::Mine {
            selected.set(None);
            notice.set(
                "Case withdrawn. An administrator can restore it if you need it back.".to_string(),
            );
        }
    });

    let summary_for = move |id: &str| {
        cases
            .with(|list| list.iter().find(|c| c.id == id).cloned())
            .or_else(|| fetched.with(|found| found.clone().filter(|c| c.id == id)))
    };
    let review_target = Memo::new(move |_| {
        let id = selected.get()?;
        if scope != CaseScope::All || full_view.get().as_deref() == Some(id.as_str()) {
            return None;
        }
        (summary_for(&id)?.status == CaseStatus::PendingReview).then_some(id)
    });

    let detail = move || {
        let Some(id) = selected.get() else {
            return idle_pane.with_value(|pane| match pane {
                Some(pane) => pane.run(),
                None => view! {
                    <div class="rounded-xl border border-dashed border-slate-700 p-8 text-center text-sm text-slate-500">
                        "Select a case to view and manage it."
                    </div>
                }
                .into_any(),
            });
        };
        let Some(c) = summary_for(&id) else {
            if loading.get() || fetching.get() {
                return view! { <Loading label="Loading case\u{2026}" /> }.into_any();
            }
            return view! { <p class="text-sm text-slate-400">"Case not found."</p> }.into_any();
        };
        let back_to_review = (scope == CaseScope::All && c.status == CaseStatus::PendingReview)
            .then(|| view! {
                <button
                    type="button"
                    on:click=move |_| full_view.set(None)
                    class="mb-4 inline-flex items-center gap-1.5 rounded-full border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-200 hover:bg-slate-800"
                >
                    "\u{2190} Back to the request"
                </button>
            });
        let body = if c.capabilities.contains(&CaseCapability::ViewCase) {
            view! {
                <CaseDetail
                    summary=c
                    reload=reload
                    open_folder=open_folder
                    tab=tab
                    on_withdrawn=on_withdrawn
                />
            }
            .into_any()
        } else {
            view! { <CaseAccessDenied case_id=c.id case_name=c.name reload=reload /> }.into_any()
        };
        view! { {back_to_review} {body} }.into_any()
    };

    let pane = move || match review_target.get() {
        Some(id) => view! {
            <CaseRequestReview
                case_id=id
                reload=reload
                on_open_full=Callback::new(move |_| {
                    full_view.set(selected.get_untracked());
                    tab.set(CaseTab::Intake);
                })
                on_decided=Callback::new(move |message: String| notice.set(message))
            />
        }
        .into_any(),
        None => detail(),
    };

    let mut on_search = debounce(std::time::Duration::from_secs(1), move |val: String| {
        window.set(PAGE_SIZE);
        debounced_query.set(val);
    });

    let close_pane = move || {
        selected.set(None);
        show_idle.set(false);
    };

    let sidebar_ref = NodeRef::<leptos::html::Div>::new();
    let search_header_ref = NodeRef::<leptos::html::Div>::new();
    let raise_search = move || {
        request_animation_frame(move || {
            if let (Some(sidebar), Some(header)) = (sidebar_ref.get(), search_header_ref.get()) {
                let top = header.offset_top();
                if sidebar.scroll_top() < top {
                    sidebar.set_scroll_top(top);
                }
            }
        });
    };

    view! {
        <div class="grid items-start gap-8 lg:grid-cols-[290px_minmax(0,1fr)]">
            <div node_ref=sidebar_ref class=move || {
                if selected.get().is_some() || show_idle.get() {
                    "hidden flex-col gap-3 lg:sticky lg:top-[97px] lg:-mx-1 lg:flex lg:max-h-[calc(100dvh-193px)] lg:overflow-y-auto lg:overscroll-contain lg:scroll-smooth lg:px-1"
                } else {
                    "flex flex-col gap-3 lg:sticky lg:top-[97px] lg:-mx-1 lg:max-h-[calc(100dvh-193px)] lg:overflow-y-auto lg:overscroll-contain lg:scroll-smooth lg:px-1"
                }
            }>
                <div class="flex items-center justify-between gap-2">
                    <h1 class="font-serif text-[26px] font-semibold text-slate-200">"Cases"</h1>
                    <A href="/cases/new" attr:class=BTN_SM>
                        {icon(Icon::Plus, "h-4 w-4 shrink-0")}
                        "New case"
                    </A>
                </div>
                <CaseScopeSwitch
                    scope=scope
                    counts=counts
                    selected=selected
                    tab=tab
                    on_current=Callback::new(move |_| close_pane())
                />
                {sidebar_top.run()}
                <Show when=move || !notice.get().is_empty()>
                    <div class="flex items-start justify-between gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2">
                        <p class="text-xs text-emerald-200" role="status">{move || notice.get()}</p>
                        <button
                            type="button"
                            on:click=move |_| notice.set(String::new())
                            aria-label="Dismiss"
                            class="shrink-0 text-xs font-medium text-emerald-300 hover:text-emerald-200"
                        >
                            "\u{2715}"
                        </button>
                    </div>
                </Show>
                <div node_ref=search_header_ref class="flex flex-col gap-3 bg-slate-950 pb-1 lg:sticky lg:top-0 lg:z-10">
                    <div class="flex items-baseline justify-between gap-2 px-1 pt-1">
                        <h2 class="font-sans text-[14.5px] font-bold text-slate-200">{scope.heading()}</h2>
                        <span class="text-[13.5px] text-slate-500">"Latest activity first"</span>
                    </div>
                    <div class="relative">
                        {icon(Icon::Search, "pointer-events-none absolute left-4 top-[13px] h-4 w-4 text-slate-500")}
                        <input
                            type="search"
                            aria-label="Search by case, client or ID"
                            class="min-h-[42px] w-full rounded-full border border-slate-700 bg-white pr-4 pl-[42px] text-[14.5px] text-slate-200 placeholder:text-slate-500 focus:border-primary-500 focus:outline-none focus:ring-2 focus:ring-primary-500/40"
                            placeholder="Search by case, client or ID"
                            prop:value=move || query.get()
                            on:focus=move |_| raise_search()
                            on:click=move |_| raise_search()
                            on:input=move |ev| {
                                raise_search();
                                let val = event_target_value(&ev);
                                linked_search.set_value(None);
                                query.set(val.clone());
                                on_search(val);
                            }
                        />
                    </div>
                </div>
                <div class=("lg:min-h-[calc(100dvh-193px)]", move || !query.get().is_empty())>
                    <div class="flex flex-col gap-1">{cases_list}</div>
                    {footer}
                </div>
                {idle_summary.filter(|_| has_idle_pane).map(|summary| view! {
                    <button
                        type="button"
                        on:click=move |_| show_idle.set(true)
                        class="flex w-full items-center gap-2.5 rounded-2xl border border-slate-800 bg-white px-4 py-3 text-left lg:hidden"
                    >
                        <span class="min-w-0 flex-1">
                            <span class="block font-semibold text-slate-200">"Admin overview"</span>
                            <span class="text-[13.5px] text-slate-500">{move || summary.get()}</span>
                        </span>
                        {icon(Icon::ChevronRight, "h-4 w-4 shrink-0 text-slate-500")}
                    </button>
                })}
            </div>
            <div
                class="min-w-0 lg:block"
                class:hidden=move || selected.get().is_none() && !show_idle.get()
            >
                <Show when=move || selected.get().is_some() || show_idle.get()>
                    <button
                        on:click=move |_| close_pane()
                        class="mb-4 inline-flex items-center gap-1.5 rounded-full border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-200 hover:bg-slate-800 lg:hidden"
                    >
                        "\u{2190} Back to cases"
                    </button>
                </Show>
                {pane}
            </div>
        </div>
    }
}

/// New Case: a dedicated form to open a case with its key details.
#[component]
pub fn NewCasePage() -> impl IntoView {
    let state = expect_context::<AppState>();

    let navigate = use_navigate();

    let name = RwSignal::new(String::new());
    let status = RwSignal::new(CaseStatus::Open.slug().to_string());
    let error = RwSignal::new(String::new());

    let input_class = "w-full rounded-xl border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-500 focus:border-primary-500 focus:outline-none focus:ring-2 focus:ring-primary-500/40";
    let label_class = "block text-xs font-medium text-slate-400";

    require_login(state, move || {
        let submit = {
            let navigate = navigate.clone();
            move |_| {
                let navigate = navigate.clone();
                let status =
                    CaseStatus::from_slug(&status.get_untracked()).unwrap_or(CaseStatus::Open);
                let name_val = name.get_untracked();
                spawn_local(async move {
                    match cases::create_case(name_val, status).await {
                        // Straight into the intake questionnaire: creating the
                        // case is the start of intake, not a separate errand to
                        // remember later.
                        Ok(case_id) => {
                            navigate(&format!("/cases/{case_id}/intake"), Default::default())
                        }
                        Err(e) => error.set(err_text(e)),
                    }
                });
            }
        };

        view! {
        <Layout title="New case".to_string()>
            <div class="mx-auto max-w-2xl space-y-6">
                <div class="rounded-card border border-slate-800 bg-slate-900 shadow-card p-6 space-y-5">
                    <div>
                        <label class=label_class>
                            "Case name "
                            <span class="text-rose-400" aria-hidden="true">"*"</span>
                        </label>
                        <input
                            class=format!("mt-1 {input_class}")
                            placeholder="e.g. Rivera custody support"
                            required
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev))
                        />
                    </div>
                    <Show when=move || {
                        state.role().is_some_and(|role| role.has_volunteer_privileges())
                    }>
                        <div>
                            <label class=label_class>"Status"</label>
                            <select
                                class=format!("mt-1 {input_class}")
                                on:change=move |ev| status.set(event_target_value(&ev))
                            >
                                {CaseStatus::STAFF_SELECTABLE
                                    .into_iter()
                                    .map(|s| {
                                        view! {
                                            <option value=s.slug() selected=s == CaseStatus::Open>
                                                {s.label()}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>
                    </Show>
                    // A client's case goes to an admin for review, so offering
                    // them a status choice would be a lie.
                    <Show when=move || matches!(state.role(), Some(AccountRole::Client))>
                        <p class="rounded-lg bg-slate-800/60 px-3 py-2 text-sm text-slate-400">
                            "A coordinator will review this case before it is opened."
                        </p>
                    </Show>
                    <div class="rounded-lg border border-slate-800 bg-slate-950 p-4">
                        <h2 class="text-sm font-semibold text-slate-200">"What happens next"</h2>
                        <p class="mt-1 text-sm text-slate-400">
                            "Creating the case opens the intake questionnaire. The general \
                             intake decides which specialised intakes are needed."
                        </p>
                    </div>
                    <Show when=move || !error.get().is_empty()>
                        <p class="text-sm text-rose-300">{move || error.get()}</p>
                    </Show>
                    <div class="flex gap-3">
                        <button
                            on:click=submit
                            class="rounded-full bg-primary-500 px-4 py-2 text-sm font-semibold text-white hover:bg-primary-600"
                        >
                            "Create case"
                        </button>
                        <A
                            href="/cases"
                            attr:class="rounded-full border border-slate-700 px-4 py-2 text-sm font-semibold text-slate-300 hover:bg-slate-800"
                        >
                            "Cancel"
                        </A>
                    </div>
                </div>
            </div>
        </Layout>
    }
    .into_any()
    })
}

/// The case detail panel shared by the normal case page and the admin case
/// view. Both load the case the same way; a site admin simply holds every
/// capability on it.
#[component]
pub fn CaseDetail(
    summary: CaseSummary,
    reload: RwSignal<u32>,
    open_folder: RwSignal<String>,
    tab: RwSignal<CaseTab>,
    on_withdrawn: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let case_id = summary.id.clone();

    let owner = StoredValue::new(Owner::current().expect("component owner"));

    // Capability gates for this case, resolved server-side and delivered with
    // the case summary. Site admins arrive here holding every capability.
    let caps = summary.capabilities.clone();
    // Mirrors `CaseStatus::accepts_changes`: a declined case refuses writes
    // server-side, so the UI hides the write affordances too.
    let accepts_changes = summary.status.accepts_changes();
    let can_edit = caps.contains(&CaseCapability::EditCase) && accepts_changes;
    let can_upload_evidence = caps.contains(&CaseCapability::UploadEvidence) && accepts_changes;
    let role = state
        .current_user_summary
        .with_untracked(|user| user.as_ref().map(|user| user.role));
    let has_operations_admin_permissions =
        role.is_some_and(|role| role.has_operations_admin_permissions());
    let has_information_management_access = state.has_information_management_access();
    let is_site_admin = role.is_some_and(|role| role.is_site_admin());
    // The admin's own user page, where case capabilities are granted.
    let access_href = StoredValue::new(
        state
            .current_user_summary
            .get_untracked()
            .map(|user| format!("/admin/users/{}", user.id))
            .unwrap_or_else(|| "/admin/users".to_string()),
    );
    let is_client = matches!(role, Some(AccountRole::Client));
    let can_note = caps.contains(&CaseCapability::AddNotes) && accepts_changes;
    // Withdrawal is an ownership right, not a case capability: signup grants the
    // client owner every capability, so capabilities cannot express "this is
    // mine". The server enforces the same rule.
    let is_owner = state.current_user_summary.with_untracked(|user| {
        user.as_ref()
            .is_some_and(|user| user.id == summary.owner_id)
    });
    let can_view_evidence = caps.contains(&CaseCapability::ViewEvidence);
    let can_manage_case_information = can_edit;
    let can_read_case_material = can_view_evidence;

    // The full case behind the summary — the heavy sub-resources are pulled on
    // demand only for the open case, keeping the list load lightweight.
    let case_sv = StoredValue::new(case_id.clone());
    let detail = RwSignal::new(None::<Case>);
    let detail_generation = RwSignal::new(0u64);
    // Tracks the in-flight fetch of the full case so the view can show a loading
    // state instead of a premature "empty" one while the request is pending.
    let detail_loading = RwSignal::new(true);
    {
        let case_id = case_id.clone();
        Effect::new(move |_| {
            reload.track();
            let case_id = case_id.clone();
            detail_loading.set(true);
            detail_generation.update(|generation| *generation += 1);
            let generation = detail_generation.get_untracked();
            spawn_local(async move {
                let loaded = cases::load_case(case_id).await;
                if detail_generation.get_untracked() != generation {
                    return;
                }
                detail.set(loaded.ok().flatten());
                detail_loading.set(false);
            });
        });
    }

    let owner_name = StoredValue::new(summary.owner_full_name());
    let client_first_name = StoredValue::new(summary.owner_first_name.clone());

    // Owner picker (edit mode only)
    let owner_query = RwSignal::new(String::new());
    let owner_label = RwSignal::new(String::new());
    let owner_results = RwSignal::new(Vec::<UserSummary>::new());
    let owner_picker_open = RwSignal::new(false);
    let active_owner_result = RwSignal::new(None::<usize>);
    let owner_search_generation = RwSignal::new(0u64);
    let owner_search_id = StoredValue::new(format!("case-owner-search-{case_id}"));
    let owner_results_id = StoredValue::new(format!("case-owner-results-{case_id}"));

    // Refetch matching users whenever the query changes while the picker is
    // open. An empty query returns a starting set. Only editors ever open it.
    Effect::new(move |_| {
        if !owner_picker_open.get() {
            return;
        }
        let q = owner_query.get();
        owner_search_generation.update(|generation| *generation += 1);
        let generation = owner_search_generation.get_untracked();
        spawn_local(async move {
            let response = search_users(q).await;
            if owner_search_generation.get_untracked() != generation {
                return;
            }
            if let Ok(list) = response {
                owner_results.set(list);
                active_owner_result.set(None);
            }
        });
    });

    let live_case = move || detail.get();

    let input_class = "w-full rounded-xl border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-500 focus:border-primary-500 focus:outline-none focus:ring-2 focus:ring-primary-500/40";
    // The card styling shared by every panel on the page. Named `panel` rather
    // than `section` so it is never confused with a case information *section*.
    let panel = "rounded-card border border-slate-800 bg-slate-900 shadow-card p-4";

    // --- global edit mode ---
    let editing = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let edit_name = RwSignal::new(String::new());
    let edit_status = RwSignal::new(String::new());
    let edit_loaded_status = RwSignal::new(String::new());
    let edit_owner = RwSignal::new(String::new());
    let edit_error = RwSignal::new(String::new());
    let case_name_input_id = StoredValue::new(format!("case-name-{case_id}"));
    let case_status_input_id = StoredValue::new(format!("case-status-{case_id}"));

    let edit_props: RwSignal<Vec<PropRow>> = RwSignal::new(Vec::new());
    let props_error = RwSignal::new(String::new());
    let row_seq = RwSignal::new(0usize);

    // --- withdraw / restore ---
    // Two-step: the button reveals a confirm panel, matching the admin decline
    // flow. Withdrawal frees nothing and deletes nothing; it freezes the case.
    let withdrawing = RwSignal::new(false);
    let withdraw_reason = RwSignal::new(String::new());
    let withdraw_error = RwSignal::new(String::new());
    let withdraw_saving = RwSignal::new(false);
    let withdraw_reason_id = StoredValue::new(format!("case-withdraw-reason-{case_id}"));

    let confirm_withdraw = move |_| {
        let case_id = case_sv.get_value();
        let reason = withdraw_reason.get_untracked();
        withdraw_saving.set(true);
        withdraw_error.set(String::new());
        spawn_local(async move {
            match cases::withdraw_case(case_id, reason).await {
                Ok(()) => {
                    withdrawing.set(false);
                    withdraw_saving.set(false);
                    withdraw_reason.set(String::new());
                    reload.update(|n| *n += 1);
                    on_withdrawn.run(());
                }
                Err(e) => {
                    withdraw_error.set(err_text(e));
                    withdraw_saving.set(false);
                }
            }
        });
    };

    let restore = move |_| {
        let case_id = case_sv.get_value();
        withdraw_saving.set(true);
        withdraw_error.set(String::new());
        spawn_local(async move {
            match cases::restore_case(case_id).await {
                Ok(()) => {
                    withdraw_saving.set(false);
                    reload.update(|n| *n += 1);
                }
                Err(e) => {
                    withdraw_error.set(err_text(e));
                    withdraw_saving.set(false);
                }
            }
        });
    };

    let make_row =
        move |key: String, value: String, section: String, visibility: Visibility| -> PropRow {
            let id = row_seq.get_untracked();
            row_seq.set(id + 1);
            owner.with_value(|o| {
                o.with(|| PropRow {
                    id,
                    key: RwSignal::new(key),
                    value: RwSignal::new(value),
                    section: RwSignal::new(section),
                    visibility,
                })
            })
        };

    let begin_edit = move |_| {
        if let Some(c) = live_case() {
            // Clients keep the single-page layout, and the Intake folder is
            // volunteer-only, so only staff who can see it are moved there.
            if !is_client && can_read_case_material {
                tab.set(CaseTab::Intake);
                open_folder.set(CaseTab::Intake.folder().unwrap_or_default().to_string());
            }
            edit_name.set(c.name.clone());
            edit_status.set(c.status.slug().to_string());
            edit_loaded_status.set(c.status.slug().to_string());
            edit_owner.set(c.owner_id.clone());
            owner_label.set(owner_name.get_value());
            owner_query.set(String::new());
            owner_picker_open.set(false);
            edit_error.set(String::new());
            props_error.set(String::new());
            edit_props.set(
                c.properties
                    .iter()
                    .map(|p| {
                        make_row(
                            p.key.clone(),
                            p.value.clone(),
                            p.section.clone(),
                            p.visibility,
                        )
                    })
                    .collect(),
            );
            editing.set(true);
        }
    };

    let cancel_edit = move |_| {
        edit_error.set(String::new());
        props_error.set(String::new());
        owner_picker_open.set(false);
        editing.set(false);
    };

    let save_edit = move |_| {
        let case_id = case_sv.get_value();
        let name = edit_name.get_untracked();
        let status_slug = edit_status.get_untracked();
        let status_changed = status_slug != edit_loaded_status.get_untracked();
        let owner = edit_owner.get_untracked();
        let can_see_restricted = state.is_volunteer_or_admin();
        let properties = edit_props.get_untracked();
        if saving.get_untracked() {
            return;
        }
        saving.set(true);
        spawn_local(async move {
            let saved = async {
                if can_edit {
                    if let Err(e) = cases::set_case_name(case_id.clone(), name).await {
                        edit_error.set(err_text(e));
                        return false;
                    }
                    if can_see_restricted && status_changed {
                        if let Some(s) = CaseStatus::from_slug(&status_slug) {
                            if let Err(e) = cases::set_case_status(case_id.clone(), s).await {
                                edit_error.set(err_text(e));
                                return false;
                            }
                        }
                    }
                    if is_site_admin {
                        if let Err(e) = cases::set_case_owner(case_id.clone(), owner).await {
                            edit_error.set(err_text(e));
                            return false;
                        }
                    }

                    for visibility in Visibility::ALL {
                        if visibility.is_restricted() && !can_see_restricted {
                            continue;
                        }
                        let rows = properties
                            .iter()
                            .filter(|row| row.visibility == visibility)
                            .map(|row| CaseProperty {
                                key: row.key.get_untracked(),
                                value: row.value.get_untracked(),
                                section: row.section.get_untracked(),
                                visibility,
                            })
                            .collect();
                        if let Err(e) =
                            case_properties::set_case_properties(case_id.clone(), visibility, rows)
                                .await
                        {
                            props_error.set(err_text(e));
                            return false;
                        }
                    }
                }
                true
            }
            .await;
            saving.set(false);
            if !saved {
                return;
            }
            edit_error.set(String::new());
            props_error.set(String::new());
            editing.set(false);
            reload.update(|n| *n += 1);
        });
    };

    let notes_view = {
        move || {
            let notes = live_case().map(|c| c.notes).unwrap_or_default();
            if notes.is_empty() {
                return view! { <p class="text-sm text-slate-500">"No notes yet."</p> }.into_any();
            }
            notes
                .into_iter()
                .map(|n| {
                    view! {
                        <div class="rounded-lg border border-slate-800 bg-slate-950 p-3">
                            <div class="mb-2 flex flex-wrap gap-2">
                                <span class="rounded-full bg-sky-500/15 px-2 py-0.5 text-xs font-medium text-sky-300 ring-1 ring-sky-500/30">"Legacy"</span>
                                <span class="rounded-full bg-slate-700/50 px-2 py-0.5 text-xs text-slate-300">"Shared historical note"</span>
                            </div>
                            <p class="text-sm text-slate-200">{n.body}</p>
                            <p class="mt-1 text-xs text-slate-500">
                                {n.author} " · " {n.created_at}
                            </p>
                            {n.addenda.into_iter().map(|addendum| view! {
                                <div class="mt-3 border-l-2 border-sky-500/40 pl-3">
                                    <p class="text-xs font-semibold uppercase tracking-wide text-sky-300">"Signed addendum"</p>
                                    <p class="mt-1 text-sm text-slate-200">{addendum.information}</p>
                                    <p class="mt-1 text-xs text-slate-500">
                                        "Reason: " {addendum.reason} " · " {addendum.author} " · " {addendum.signed_at}
                                    </p>
                                    {(!addendum.follow_up.is_empty()).then(|| view! {
                                        <p class="mt-1 text-xs text-slate-400">"Follow-up: " {addendum.follow_up}</p>
                                    })}
                                </div>
                            }).collect_view()}
                        </div>
                    }
                    .into_any()
                })
                .collect_view()
                .into_any()
        }
    };

    // The rendering of one visibility: its sections, each listing that section's
    // properties.
    let sections_view = move |visibility: Visibility, groups: Vec<(String, Vec<CaseProperty>)>| {
        if groups.is_empty() {
            return view! {
                <p class="px-4 py-5 text-sm text-slate-500">
                    "No information has been added yet."
                </p>
            }
            .into_any();
        }
        groups
            .into_iter()
            .map(|(name, props)| {
                let heading = sections::label(&name).to_string();
                let property_rows = if editing.get() && can_edit {
                    let row_section = name.clone();
                    let add_section = name.clone();
                    view! {
                        <div class="space-y-2">
                            <For
                                each=move || {
                                    let section = row_section.clone();
                                    edit_props
                                        .get()
                                        .into_iter()
                                        .filter(move |row| {
                                            row.visibility == visibility
                                                && row.section.get() == section
                                        })
                                        .collect::<Vec<_>>()
                                }
                                key=|row| row.id
                                let:row
                            >
                                <div class="flex flex-col gap-2 sm:flex-row">
                                    <input
                                        class=input_class
                                        placeholder="Name (e.g. Attorney)"
                                        prop:value=move || row.key.get()
                                        on:input=move |ev| row.key.set(event_target_value(&ev))
                                    />
                                    // A long note gets room to read and keeps its line breaks.
                                    <textarea
                                        class=format!("{input_class} resize-y")
                                        placeholder="Value"
                                        rows=move || {
                                            let value = row.value.get();
                                            let notes = row.key.get().trim().eq_ignore_ascii_case(
                                                crate::helpers::new_case_fields::ADDITIONAL_NOTES,
                                            );
                                            let long = value.contains('\n') || value.chars().count() > 80;
                                            if long || notes { 6 } else { 1 }
                                        }
                                        prop:value=move || row.value.get()
                                        on:input=move |ev| row.value.set(event_target_value(&ev))
                                    ></textarea>
                                    <button
                                        on:click=move |_| {
                                            edit_props.update(|rows| {
                                                rows.retain(|entry| entry.id != row.id)
                                            })
                                        }
                                        class="shrink-0 rounded-full border border-rose-500/40 px-3 py-2 text-sm font-medium text-rose-300 hover:bg-rose-500/10"
                                    >
                                        "Remove"
                                    </button>
                                </div>
                            </For>
                            <button
                                on:click=move |_| {
                                    let row = make_row(
                                        String::new(),
                                        String::new(),
                                        add_section.clone(),
                                        visibility,
                                    );
                                    edit_props.update(|rows| rows.push(row));
                                }
                                class="rounded-full border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-200 hover:bg-slate-800"
                            >
                                "+ Add property"
                            </button>
                        </div>
                    }
                    .into_any()
                } else {
                    props
                        .into_iter()
                        .map(|p| {
                            let value = p.value.clone();
                            // A long answer (pasted notes, a summary) reads as a
                            // paragraph under its name, with its own line breaks
                            // kept. Beside the name it would squeeze the name into
                            // a one-letter column and right-align every line.
                            let long = is_long_property_value(&value);
                            // A long property name is free text, so it must be
                            // able to wrap mid-token; otherwise it sets the row's
                            // intrinsic width and stretches the whole page.
                            let shown = if value.trim().is_empty() {
                                view! {
                                    <span class="min-w-0 wrap-anywhere text-slate-600 italic sm:text-right">
                                        "Not filled in"
                                    </span>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    <span class=if long {
                                        "min-w-0 wrap-anywhere whitespace-pre-wrap text-slate-200"
                                    } else {
                                        "min-w-0 wrap-anywhere whitespace-pre-wrap text-slate-200 sm:max-w-[60%] sm:text-right"
                                    }>
                                        {value}
                                    </span>
                                }
                                    .into_any()
                            };
                            view! {
                                <div class=if long {
                                    "flex flex-col gap-1 border-b border-slate-800 py-1.5 text-sm"
                                } else {
                                    "flex flex-col gap-1 border-b border-slate-800 py-1.5 text-sm sm:flex-row sm:items-baseline sm:justify-between sm:gap-4"
                                }>
                                    <span class="min-w-0 wrap-anywhere text-slate-400 sm:flex-1">{p.key}</span>
                                    {shown}
                                </div>
                            }
                            .into_any()
                        })
                        .collect_view()
                        .into_any()
                };
                view! {
                    <section class="border-t border-slate-800 px-4 py-5 first:border-t-0">
                        <h4 class="text-base font-semibold text-slate-100">
                            {heading}
                        </h4>
                        <div class="mt-2">{property_rows}</div>
                    </section>
                }
                .into_any()
            })
            .collect_view()
            .into_any()
    };

    // Case information: what is recorded about the case, grouped by who can see
    // it and then by section. Anything the viewer may not see never reaches the
    // browser, so this renders only what they are allowed to know about. The
    // case's *files* are not here — they have their own folder tree below.
    let case_information = move || {
        if !can_read_case_material {
            return ().into_any();
        }
        let Some(c) = live_case() else {
            return ().into_any();
        };
        let mut grouped = group_case_properties(&c);
        // A visibility with nothing in it yet still needs somewhere to add the
        // first entry, so every one the viewer may write to is shown.
        if can_edit {
            for visibility in Visibility::ALL {
                let allowed = !visibility.is_restricted() || state.is_volunteer_or_admin();
                if allowed && !grouped.iter().any(|(v, _)| *v == visibility) {
                    grouped.push((visibility, Vec::new()));
                }
            }
            grouped.sort_by_key(|(v, _)| Visibility::ALL.iter().position(|x| x == v));
        }
        if grouped.is_empty() {
            return ().into_any();
        }

        let groups = grouped
            .into_iter()
            .map(|(visibility, groups)| {
                let (heading, container_class, header_class) = match visibility {
                    Visibility::VolunteerOnly => (
                        "Volunteer only",
                        "overflow-hidden rounded-card border border-amber-500/30 bg-slate-900 shadow-card",
                        "border-b border-amber-500/20 bg-amber-500/10 px-4 py-4",
                    ),
                    Visibility::Shared => (
                        "Shared with volunteers and client",
                        "overflow-hidden rounded-card border border-slate-800 bg-slate-900 shadow-card",
                        "border-b border-slate-800 bg-slate-800/40 px-4 py-4",
                    ),
                };
                let section_groups = if groups.is_empty() && editing.get() {
                    vec![(String::new(), Vec::new())]
                } else {
                    groups
                };
                view! {
                    <section class=container_class>
                        <div class=header_class>
                            <div>
                                <h3 class="text-base font-semibold text-slate-100">{heading}</h3>
                                <p class="mt-1 text-sm text-slate-400">
                                    {visibility.description()}
                                </p>
                            </div>
                        </div>
                        {sections_view(visibility, section_groups)}
                    </section>
                }
                .into_any()
            })
            .collect_view();

        view! {
            <div>
                <div class="mb-3">
                    <h2 class="text-lg font-semibold text-slate-100">"Case information"</h2>
                    <p class="mt-1 text-sm text-slate-500">
                        "Information organized by who can see it."
                    </p>
                </div>
                <div class="space-y-5">{groups}</div>
                <Show when=move || !props_error.get().is_empty()>
                    <p class="mt-3 text-sm text-rose-400">{move || props_error.get()}</p>
                </Show>
            </div>
        }
        .into_any()
    };

    // ---------------------------------------------------------------
    // Documents: the case's folder in the SharePoint library.
    //
    // The listing is fetched separately from the case itself, so opening a case
    // never waits on the library, and a slow or unreachable one degrades to this
    // panel alone rather than the whole page.
    // ---------------------------------------------------------------
    let listing = RwSignal::new(None::<CaseDocumentListing>);
    let docs_loading = RwSignal::new(true);
    let docs_error = RwSignal::new(String::new());
    let docs_reload = RwSignal::new(0u32);
    // Which entry has its delete confirmation showing, by path.
    let pending_delete = RwSignal::new(None::<String>);
    let delete_busy = RwSignal::new(false);
    let new_folder_name = RwSignal::new(String::new());
    let upload_busy = RwSignal::new(false);
    let docs_file_ref: NodeRef<leptos::html::Input> = owner.with_value(|o| o.with(NodeRef::new));

    {
        let case_id = case_id.clone();
        Effect::new(move |_| {
            // Re-runs whenever the open folder changes, or something in it does.
            let path = open_folder.get();
            docs_reload.track();
            reload.track();
            if !can_view_evidence {
                return;
            }
            let case_id = case_id.clone();
            docs_loading.set(true);
            spawn_local(async move {
                match documents::list_case_documents(case_id, path).await {
                    Ok(found) => {
                        listing.set(Some(found));
                        docs_error.set(String::new());
                    }
                    Err(e) => {
                        listing.set(None);
                        docs_error.set(err_text(e));
                    }
                }
                docs_loading.set(false);
            });
        });
    }

    let refresh_documents = move || {
        pending_delete.set(None);
        docs_reload.update(|n| *n += 1);
    };

    let add_folder = move |_| {
        let name = new_folder_name.get_untracked().trim().to_string();
        if name.is_empty() {
            docs_error.set("Give the folder a name.".to_string());
            return;
        }
        let case_id = case_sv.get_value();
        let path = open_folder.get_untracked();
        spawn_local(async move {
            match documents::create_case_document_folder(case_id, path, name).await {
                Ok(()) => {
                    new_folder_name.set(String::new());
                    docs_error.set(String::new());
                    refresh_documents();
                }
                Err(e) => docs_error.set(err_text(e)),
            }
        });
    };

    let upload_here = move |_| {
        if upload_busy.get_untracked() {
            return;
        }
        let case_id = case_sv.get_value();
        let path = open_folder.get_untracked();
        upload_busy.set(true);
        docs_error.set(String::new());
        spawn_local(async move {
            #[cfg(feature = "hydrate")]
            {
                match upload_document_file(docs_file_ref, &case_id, &path).await {
                    Ok(true) => refresh_documents(),
                    Ok(false) => docs_error.set("Choose a file first.".to_string()),
                    Err(e) => docs_error.set(e),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            {
                let _ = (&case_id, &path);
            }
            upload_busy.set(false);
        });
    };

    let delete_entry = move |path: String| {
        let case_id = case_sv.get_value();
        delete_busy.set(true);
        spawn_local(async move {
            match documents::delete_case_document(case_id, path).await {
                Ok(()) => {
                    docs_error.set(String::new());
                    refresh_documents();
                }
                Err(e) => docs_error.set(err_text(e)),
            }
            delete_busy.set(false);
        });
    };

    let provision_documents = move |_| {
        let case_id = case_sv.get_value();
        docs_error.set(String::new());
        spawn_local(async move {
            match documents::provision_case_documents(case_id).await {
                Ok(()) => refresh_documents(),
                Err(e) => docs_error.set(err_text(e)),
            }
        });
    };

    // One row: a folder you can open, or a file you can download.
    let document_row = move |entry: CaseDocument, can_delete: bool, restricted: bool| {
        let path = entry.path.clone();
        let confirm_path = StoredValue::new(path.clone());
        let confirming = move || {
            confirm_path.with_value(|p| pending_delete.get().as_deref() == Some(p.as_str()))
        };

        // The standing folders are part of every case's filing scheme, so they
        // have no delete control; the server refuses it too.
        let is_standing_folder = entry.is_folder && !path.contains('/');
        let delete_btn = if can_delete && !is_standing_folder {
            let path = path.clone();
            view! {
                {move || {
                    if confirming() {
                        return ().into_any();
                    }
                    let path = path.clone();
                    view! {
                        <button
                            type="button"
                            title="Delete"
                            aria-label="Delete"
                            on:click=move |_| {
                                docs_error.set(String::new());
                                pending_delete.set(Some(path.clone()));
                            }
                            class="shrink-0 rounded-md px-1.5 py-1 text-sm text-slate-600 hover:bg-rose-500/10 hover:text-rose-300"
                        >
                            "\u{1f5d1}"
                        </button>
                    }
                        .into_any()
                }}
            }
            .into_any()
        } else {
            ().into_any()
        };

        // The confirm gets a full-width bar of its own so it never crowds the
        // name.
        let confirm_bar = {
            let path = path.clone();
            let name = entry.name.clone();
            let is_folder = entry.is_folder;
            view! {
                {move || {
                    if !confirming() {
                        return ().into_any();
                    }
                    let path = path.clone();
                    // A folder has to be emptied before it goes, so deleting one
                    // never takes anything with it. The server enforces it too.
                    let warning = if is_folder {
                        format!("Delete the folder \"{name}\"? It must be empty first.")
                    } else {
                        format!("Delete \"{name}\"? This cannot be undone.")
                    };
                    view! {
                        <div class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-rose-500/30 bg-rose-500/5 px-3 py-2">
                            <span class="min-w-0 text-xs text-rose-200">{warning}</span>
                            <div class="flex shrink-0 items-center gap-2">
                                <button
                                    type="button"
                                    on:click=move |_| pending_delete.set(None)
                                    class="rounded-md border border-slate-700 px-2 py-1 text-xs font-medium text-slate-300 hover:bg-slate-800"
                                >
                                    "Cancel"
                                </button>
                                <button
                                    type="button"
                                    prop:disabled=move || delete_busy.get()
                                    on:click=move |_| {
                                        if !delete_busy.get_untracked() {
                                            delete_entry(path.clone());
                                        }
                                    }
                                    class="rounded-md bg-rose-500/15 px-2 py-1 text-xs font-semibold text-rose-300 hover:bg-rose-500/25 disabled:opacity-60"
                                >
                                    "Delete"
                                </button>
                            </div>
                        </div>
                    }
                        .into_any()
                }}
            }
            .into_any()
        };

        if entry.is_folder {
            let open = {
                let path = path.clone();
                move |_| open_folder.set(path.clone())
            };
            view! {
                <div class="group rounded-lg border border-slate-800 bg-slate-950 p-3 transition-colors hover:border-primary-500/40 hover:bg-slate-900">
                    <div class="flex items-center justify-between gap-2">
                        <button
                            on:click=open
                            class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
                        >
                            <span class="text-base transition-transform group-hover:scale-110">
                                {if restricted { "\u{1f512}" } else { "\u{1f4c1}" }}
                            </span>
                            <span class="block min-w-0 truncate text-sm font-medium text-slate-200 transition-colors group-hover:text-primary-300">
                                {entry.name.clone()}
                            </span>
                        </button>
                        {delete_btn}
                    </div>
                    {confirm_bar}
                </div>
            }
            .into_any()
        } else {
            let download_url = format!(
                "/api/cases/{}/documents/download?path={}",
                case_sv.get_value(),
                encode_query(&path),
            );
            let mut details = human_size(entry.size_bytes);
            if !entry.modified.is_empty() {
                details.push_str(&format!(" \u{b7} {}", entry.modified));
            }
            if !entry.modified_by.is_empty() {
                details.push_str(&format!(" \u{b7} {}", entry.modified_by));
            }
            view! {
                <div class="group rounded-lg border border-slate-800 bg-slate-950 p-3 transition-colors hover:border-slate-700 hover:bg-slate-900/60">
                    <div class="flex items-start justify-between gap-2">
                        <p class="min-w-0 truncate text-sm font-medium text-slate-200 transition-colors group-hover:text-slate-100">
                            "\u{1f4c4} " {entry.name.clone()}
                        </p>
                        <div class="flex shrink-0 items-center gap-2">{delete_btn}</div>
                    </div>
                    <div class="mt-1 flex flex-wrap items-center gap-2 text-xs text-slate-500">
                        <a
                            href=download_url
                            download=entry.name.clone()
                            class="rounded-full border border-primary-500/40 px-2 py-1 font-medium text-primary-300 hover:bg-primary-500/10"
                        >
                            "Download"
                        </a>
                        <span>{details}</span>
                    </div>
                    {confirm_bar}
                </div>
            }
            .into_any()
        }
    };

    let documents_panel = move || {
        if !can_read_case_material {
            return ().into_any();
        }

        let blurb = if is_client {
            "The documents your case team has shared with you."
        } else {
            "Everything filed on this case, in its SharePoint folder. A file's folder decides who can see it."
        };

        let body = move || {
            if docs_loading.get() && listing.get().is_none() {
                return view! { <Loading label="Loading documents\u{2026}" /> }.into_any();
            }
            let Some(found) = listing.get() else {
                let retry = (can_upload_evidence
                    && docs_error.get() == documents::MISSING_FOLDER)
                    .then(|| {
                    view! {
                        <button
                            on:click=provision_documents
                            class="mt-3 rounded-full border border-primary-500/40 px-3 py-1.5 text-sm font-medium text-primary-300 hover:bg-primary-500/10"
                        >
                            "Set up documents folder"
                        </button>
                    }
                });
                return view! {
                    <div>
                        <p class="text-sm text-slate-500">"Documents are unavailable right now."</p>
                        {retry}
                    </div>
                }
                .into_any();
            };

            // The folder has not been created yet: say so plainly, and offer the
            // retry to anyone who could file something in it.
            if !found.ready {
                let retry = if found.can_upload {
                    view! {
                        <button
                            on:click=provision_documents
                            class="mt-3 rounded-full border border-primary-500/40 px-3 py-1.5 text-sm font-medium text-primary-300 hover:bg-primary-500/10"
                        >
                            "Set up documents folder"
                        </button>
                    }
                    .into_any()
                } else {
                    ().into_any()
                };
                return view! {
                    <div>
                        <p class="text-sm text-slate-400">
                            "This case does not have a documents folder yet."
                        </p>
                        {retry}
                    </div>
                }
                .into_any();
            }

            // Breadcrumbs back up the tree; the first steps out to the top.
            let mut trail = vec![("Documents".to_string(), String::new())];
            let mut so_far = String::new();
            for segment in found.path.split('/').filter(|s| !s.is_empty()) {
                if so_far.is_empty() {
                    so_far = segment.to_string();
                } else {
                    so_far = format!("{so_far}/{segment}");
                }
                trail.push((segment.to_string(), so_far.clone()));
            }
            let last = trail.len() - 1;
            let crumbs = trail
                .into_iter()
                .enumerate()
                .map(|(i, (label, target))| {
                    let is_current = i == last;
                    let separator = (i > 0)
                        .then(|| view! { <span class="text-slate-600">"/"</span> }.into_any())
                        .unwrap_or_else(|| ().into_any());
                    let crumb = if is_current {
                        view! { <span class="font-medium text-slate-200">{label}</span> }.into_any()
                    } else {
                        view! {
                            <button
                                on:click=move |_| open_folder.set(target.clone())
                                class="text-slate-400 hover:text-slate-200"
                            >
                                {label}
                            </button>
                        }
                        .into_any()
                    };
                    view! { <span class="flex items-center gap-2">{separator} {crumb}</span> }
                        .into_any()
                })
                .collect_view();

            let is_empty = found.entries.is_empty();
            let can_delete = found.can_delete;
            // At the top level each standing folder names its own audience; below
            // it the whole subtree shares the one the breadcrumb came from.
            let at_top = found.path.is_empty();
            let here_restricted = found.visibility.is_some_and(|v| v.is_restricted());
            let rows = found
                .entries
                .clone()
                .into_iter()
                .map(move |entry| {
                    let restricted = if at_top {
                        crate::helpers::new_case_folders::NEW_CASE_FOLDERS
                            .iter()
                            .find(|spec| spec.name.eq_ignore_ascii_case(&entry.name))
                            .map(|spec| spec.visibility.is_restricted())
                            // A folder made directly in SharePoint names no
                            // audience, and the server treats it as staff-only.
                            .unwrap_or(true)
                    } else {
                        here_restricted
                    };
                    document_row(entry, can_delete, restricted)
                })
                .collect_view();

            let empty_note = if is_empty {
                view! { <p class="text-sm text-slate-500">"This folder is empty."</p> }.into_any()
            } else {
                ().into_any()
            };

            // Adding to the open folder. At the very top there is nowhere to put
            // a file: the standing folders are the case's filing scheme, and a
            // file belongs inside one of them.
            let tools = if !found.can_upload {
                ().into_any()
            } else if found.path.is_empty() {
                view! {
                    <p class="mt-4 border-t border-slate-800 pt-4 text-xs text-slate-500">
                        "Open a folder to add files to it."
                    </p>
                }
                .into_any()
            } else {
                view! {
                    <div class="mt-4 space-y-4 border-t border-slate-800 pt-4">
                        <div class="flex flex-col gap-2 sm:flex-row">
                            <input
                                class=input_class
                                placeholder="New folder name"
                                prop:value=move || new_folder_name.get()
                                on:input=move |ev| new_folder_name.set(event_target_value(&ev))
                            />
                            <button
                                on:click=add_folder
                                class="shrink-0 rounded-full border border-slate-700 px-3 py-2 text-sm font-medium text-slate-200 hover:bg-slate-800"
                            >
                                "+ New folder"
                            </button>
                        </div>
                        <div class="flex flex-col gap-2 sm:flex-row">
                            <input
                                node_ref=docs_file_ref
                                type="file"
                                accept=".pdf,.png,.jpg,.jpeg,.gif,.webp,.doc,.docx,.xls,.xlsx,.ppt,.pptx"
                                class="block w-full text-sm text-slate-300 file:mr-3 file:rounded-lg file:border-0 file:bg-slate-800 file:px-3 file:py-2 file:text-sm file:font-medium file:text-slate-200 hover:file:bg-slate-700"
                            />
                            <button
                                on:click=upload_here
                                prop:disabled=move || upload_busy.get()
                                class="shrink-0 rounded-full bg-primary-500 px-3 py-2 text-sm font-semibold text-white hover:bg-primary-600 disabled:opacity-60"
                            >
                                {move || {
                                    if upload_busy.get() { "Uploading\u{2026}" } else { "Upload" }
                                }}
                            </button>
                        </div>
                        <p class="text-xs text-slate-500">
                            "PDF, images, and Office documents up to 25 MB."
                        </p>
                    </div>
                }
                .into_any()
            };

            let open_in_sharepoint = case_documents_sharepoint_link(&found);

            view! {
                <div>
                    <div class="flex flex-wrap items-center justify-between gap-2">
                        <div class="flex flex-wrap items-center gap-2 text-sm">{crumbs}</div>
                        {open_in_sharepoint}
                    </div>
                    <div class="mt-3 space-y-2">{rows} {empty_note}</div>
                    {tools}
                </div>
            }
            .into_any()
        };

        view! {
            <div>
                <div class="mb-3">
                    <h2 class="text-lg font-semibold text-slate-100">"Documents"</h2>
                    <p class="mt-1 text-sm text-slate-500">{blurb}</p>
                </div>
                <div class=panel>
                    {body}
                    <Show when=move || !docs_error.get().is_empty()>
                        <p class="mt-3 text-sm text-rose-400">{move || docs_error.get()}</p>
                    </Show>
                </div>
            </div>
        }
        .into_any()
    };

    let log_open = RwSignal::new(false);
    let log_case_id = StoredValue::new(case_id.clone());
    let log_region_id = StoredValue::new(format!("case-change-log-{case_id}"));
    let audit_view = move || {
        if !log_open.get() {
            return ().into_any();
        }
        view! { <ChangeLog scope=AuditScope::Case entity_id=log_case_id.get_value() /> }.into_any()
    };

    let details_section = move || {
        let Some(c) = live_case() else {
            return ().into_any();
        };
        if !editing.get() || !can_edit {
            let owner_name = owner_name.get_value();
            let status = c.status;
            let terms_accepted = c.terms_accepted.clone();
            let client_banner = if state.is_volunteer_or_admin() {
                ().into_any()
            } else {
                // A decline is a dead end without a next step.
                let next_step = if status == CaseStatus::Declined {
                    view! {
                        <p class="mt-2 text-sm text-slate-400">
                            "If your circumstances have changed, you can "
                            <A
                                href="/cases/new"
                                attr:class="font-medium text-primary-400 hover:text-primary-300"
                            >
                                "submit a new case"
                            </A>
                            "."
                        </p>
                    }
                    .into_any()
                } else {
                    ().into_any()
                };
                view! {
                    <div>
                        <p class=format!(
                            "mt-3 rounded-lg px-3 py-2 text-sm {}",
                            c.status.badge_classes(),
                        )>{c.client_message()}</p>
                        {next_step}
                    </div>
                }
                .into_any()
            };
            let edit_controls = if can_manage_case_information {
                let header_button = "shrink-0 rounded-full border border-slate-700 bg-slate-900 px-4 py-2 text-sm font-semibold text-slate-200 hover:bg-slate-950";
                view! {
                    <div class="flex flex-wrap gap-2">
                        {has_operations_admin_permissions.then(|| view! {
                            <A href=access_href.get_value() attr:class=header_button>"Case access"</A>
                        })}
                        {is_site_admin.then(|| view! {
                            <button
                                on:click=move |ev| {
                                    begin_edit(ev);
                                    owner_picker_open.set(true);
                                }
                                class=header_button
                            >
                                "Reassign"
                            </button>
                        })}
                        <button on:click=begin_edit class=format!("inline-flex items-center gap-2 {header_button}")>
                            <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16z"></path></svg>
                            "Edit case"
                        </button>
                    </div>
                }
                .into_any()
            } else {
                ().into_any()
            };
            // Withdraw (owner) and restore (admin) live together: both are
            // lifecycle actions on a case rather than edits to its contents.
            let withdrawal = c.withdrawal.clone();
            let withdraw_panel = {
                let show_withdraw = is_owner && status.can_be_withdrawn();
                let show_restore =
                    has_operations_admin_permissions && status == CaseStatus::Withdrawn;
                let withdrawn_note = withdrawal.map(|w| {
                    let who = if w.by.is_empty() { "someone".to_string() } else { w.by };
                    let when = if w.at.is_empty() {
                        String::new()
                    } else {
                        format!(" on {}", w.at)
                    };
                    let reason = (!w.reason.is_empty())
                        .then(|| view! {
                            <p class="mt-1 text-xs text-slate-400">"Reason given: " {w.reason}</p>
                        });
                    view! {
                        <div class="mt-3 rounded-xl border border-slate-700 bg-slate-900 px-3 py-2">
                            <p class="text-xs text-slate-300">
                                "Withdrawn by " {who} {when}
                                ". Nothing was deleted \u{2014} the case is frozen and can be restored by an administrator."
                            </p>
                            {reason}
                        </div>
                    }
                });

                if !show_withdraw && !show_restore && withdrawn_note.is_none() {
                    ().into_any()
                } else {
                    view! {
                        <div>
                            {withdrawn_note}
                            <Show when=move || !withdraw_error.get().is_empty()>
                                <p class="mt-2 text-xs text-rose-300" role="alert">
                                    {move || withdraw_error.get()}
                                </p>
                            </Show>
                            {show_restore.then(|| view! {
                                <button
                                    type="button"
                                    on:click=restore
                                    prop:disabled=move || withdraw_saving.get()
                                    class="mt-3 rounded-full border border-emerald-500/40 px-3 py-1.5 text-xs font-semibold text-emerald-300 hover:bg-emerald-500/10 disabled:opacity-50"
                                >
                                    {move || if withdraw_saving.get() { "Restoring\u{2026}" } else { "Restore case" }}
                                </button>
                            })}
                            {show_withdraw.then(|| view! {
                                <div>
                                    <Show when=move || !withdrawing.get()>
                                        <button
                                            type="button"
                                            on:click=move |_| {
                                                withdrawing.set(true);
                                                withdraw_error.set(String::new());
                                            }
                                            class="mt-3 rounded-full border border-rose-500/40 px-3 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/10"
                                        >
                                            "Withdraw this case"
                                        </button>
                                    </Show>
                                    <Show when=move || withdrawing.get()>
                                        <div class="mt-3 rounded-lg border border-rose-500/30 bg-rose-500/5 p-3">
                                            <p class="text-sm text-slate-200">
                                                "Withdraw this case?"
                                            </p>
                                            <p class="mt-1 text-xs text-slate-400">
                                                "It will be removed from your list and no longer accept messages, notes, or files. Nothing is deleted, and an administrator can restore it if you change your mind."
                                            </p>
                                            <label
                                                for=withdraw_reason_id.get_value()
                                                class="mt-3 block text-xs font-medium text-slate-300"
                                            >
                                                "Reason (optional)"
                                            </label>
                                            <textarea
                                                id=withdraw_reason_id.get_value()
                                                rows="2"
                                                maxlength="1000"
                                                class="mt-1 w-full rounded-xl border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-500"
                                                placeholder="e.g. I filed this by mistake."
                                                prop:disabled=move || withdraw_saving.get()
                                                prop:value=move || withdraw_reason.get()
                                                on:input=move |ev| withdraw_reason.set(event_target_value(&ev))
                                            ></textarea>
                                            <div class="mt-2 flex flex-wrap gap-2">
                                                <button
                                                    type="button"
                                                    on:click=confirm_withdraw
                                                    prop:disabled=move || withdraw_saving.get()
                                                    class="rounded-full bg-rose-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-500 disabled:opacity-50"
                                                >
                                                    {move || if withdraw_saving.get() { "Withdrawing\u{2026}" } else { "Confirm withdrawal" }}
                                                </button>
                                                <button
                                                    type="button"
                                                    on:click=move |_| {
                                                        withdrawing.set(false);
                                                        withdraw_error.set(String::new());
                                                    }
                                                    prop:disabled=move || withdraw_saving.get()
                                                    class="rounded-full border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800 disabled:opacity-50"
                                                >
                                                    "Keep the case"
                                                </button>
                                            </div>
                                        </div>
                                    </Show>
                                </div>
                            })}
                        </div>
                    }
                    .into_any()
                }
            };

            let access = access_label(&caps)
                .filter(|_| !is_client)
                .map(|(label, _)| format!(" \u{b7} {label}"));
            let court = c
                .properties
                .iter()
                .filter(|p| !p.value.trim().is_empty())
                .find(|p| p.key == "Court location")
                .or_else(|| {
                    c.properties
                        .iter()
                        .find(|p| p.key == "Court" && !p.value.trim().is_empty())
                })
                .map(|p| p.value.clone());
            return view! {
                <section>
                    <div class="flex flex-col items-start gap-4">
                        <div class="min-w-0">
                            <p class="flex flex-wrap items-center gap-2">
                                {status_pill(status)}
                                <CaseNumber id=c.id.clone() />
                                <span class="text-sm text-slate-500">
                                    "Filed by "
                                    <ProfileLink user_id=c.owner_id.clone() name=owner_name />
                                    {access}
                                </span>
                            </p>
                            <h2 class="mt-2.5 text-4xl leading-tight font-semibold">{c.name.clone()}</h2>
                            {court.map(|court| view! { <p class="mt-1.5 text-slate-500">{court}</p> })}
                            {terms_accepted.map(|accepted| view! {
                                <p class="mt-1 text-xs text-slate-500">
                                    "Terms accepted " {accepted}
                                </p>
                            })}
                        </div>
                        <div class="flex flex-wrap gap-2">
                            {can_note.then(|| view! {
                                <A
                                    href=format!("/cases/{}/notes/new", c.id)
                                    attr:class=format!("{BTN_PRIMARY} shrink-0")
                                >
                                    {icon(Icon::Pencil, "h-4 w-4 flex-none")}
                                    "Add case note"
                                </A>
                            })}
                            {edit_controls}
                        </div>
                    </div>
                    {client_banner}
                    {withdraw_panel}
                    <Show when=move || !can_edit && !can_note>
                        <p class="mt-2 text-xs text-slate-500">
                            "You have view-only access to this case."
                        </p>
                    </Show>
                </section>
            }
            .into_any();
        }

        // --- edit mode ---
        // The dropdown of owner search results; clicking one selects it.
        let owner_result_list = move || {
            if !owner_picker_open.get() {
                return ().into_any();
            }
            let items = owner_results.get();
            if items.is_empty() {
                return view! {
                    <div
                        id=owner_results_id.get_value()
                        role="listbox"
                        class="absolute z-10 mt-1 w-full rounded-xl border border-slate-700 bg-slate-900 px-3 py-2 text-xs text-slate-500"
                    >
                        "No matching users."
                    </div>
                }
                .into_any();
            }
            let rows = items
                .into_iter()
                .enumerate()
                .map(|(index, u)| {
                    let id = u.id.clone();
                    let name = u.full_name();
                    let label = format!("{} ({})", u.full_name(), u.id);
                    let option_id = format!("{}-{index}", owner_results_id.get_value());
                    let select = move |_| {
                        edit_owner.set(id.clone());
                        owner_label.set(name.clone());
                        owner_picker_open.set(false);
                        active_owner_result.set(None);
                    };
                    view! {
                        <button
                            id=option_id
                            type="button"
                            role="option"
                            tabindex="-1"
                            aria-selected=move || (active_owner_result.get() == Some(index)).to_string()
                            on:click=select
                            class=move || if active_owner_result.get() == Some(index) {
                                "block w-full truncate bg-slate-800 px-3 py-1.5 text-left text-sm text-slate-100"
                            } else {
                                "block w-full truncate px-3 py-1.5 text-left text-sm text-slate-200 hover:bg-slate-800"
                            }
                        >
                            {label}
                        </button>
                    }
                    .into_any()
                })
                .collect_view();
            view! {
                <div
                    id=owner_results_id.get_value()
                    role="listbox"
                    class="absolute z-10 mt-1 max-h-48 w-full overflow-y-auto rounded-xl border border-slate-700 bg-slate-900"
                >
                    {rows}
                </div>
            }
            .into_any()
        };
        view! {
            <div class=panel>
                <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold">"Edit case"</h2>
                    <div class="flex items-center gap-2">
                        <button
                            on:click=save_edit
                            prop:disabled=move || saving.get()
                            class="shrink-0 rounded-full bg-primary-500 px-3 py-1.5 text-sm font-semibold text-white hover:bg-primary-600 disabled:opacity-60"
                        >
                            {move || if saving.get() { "Saving\u{2026}" } else { "Save" }}
                        </button>
                        <button
                            on:click=cancel_edit
                            class="shrink-0 rounded-full border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-300 hover:bg-slate-800"
                        >
                            "Cancel"
                        </button>
                    </div>
                </div>
                <Show when=move || !edit_error.get().is_empty()>
                    <p class="mt-3 rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-sm text-rose-300">
                        {move || edit_error.get()}
                    </p>
                </Show>
                <div class="mt-4 space-y-4">
                    <div>
                        <label for=case_name_input_id.get_value() class="text-xs font-medium text-slate-400">
                            "Case name"
                        </label>
                        <input
                            id=case_name_input_id.get_value()
                            class=input_class
                            prop:value=move || edit_name.get()
                            on:input=move |ev| edit_name.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="grid gap-4 sm:grid-cols-2">
                        <Show when=move || state.is_volunteer_or_admin()>
                        <div>
                            <label for=case_status_input_id.get_value() class="text-xs font-medium text-slate-400">
                                "Status"
                            </label>
                            <select
                                id=case_status_input_id.get_value()
                                class=input_class
                                on:change=move |ev| edit_status.set(event_target_value(&ev))
                            >
                                <Show when=move || edit_loaded_status.get() == CaseStatus::Closed.slug()>
                                    <option
                                        value=CaseStatus::Closed.slug()
                                        selected=move || edit_status.get() == CaseStatus::Closed.slug()
                                    >
                                        {CaseStatus::Closed.label()}
                                    </option>
                                </Show>
                                {CaseStatus::STAFF_SELECTABLE
                                    .into_iter()
                                    .map(|s| {
                                        view! {
                                            <option
                                                value=s.slug()
                                                selected=move || edit_status.get() == s.slug()
                                            >
                                                {s.label()}
                                            </option>
                                        }
                                    })
                                    .collect_view()}
                            </select>
                        </div>
                        </Show>
                        <div>
                            <label
                                for=owner_search_id.get_value()
                                class="text-xs font-medium text-slate-400"
                            >
                                "Owner (who filed it)"
                            </label>
                            {if is_site_admin {
                                view! {
                                    <div class="relative">
                                        <input
                                            id=owner_search_id.get_value()
                                            type="search"
                                            role="combobox"
                                            aria-autocomplete="list"
                                            aria-expanded=move || owner_picker_open.get().to_string()
                                            aria-controls=owner_results_id.get_value()
                                            aria-activedescendant=move || {
                                                active_owner_result
                                                    .get()
                                                    .map(|index| format!("{}-{index}", owner_results_id.get_value()))
                                            }
                                            class=input_class
                                            placeholder="Search users by name or email\u{2026}"
                                            prop:value=move || {
                                                if owner_picker_open.get() {
                                                    owner_query.get()
                                                } else {
                                                    owner_label.get()
                                                }
                                            }
                                            on:focus=move |_| {
                                                owner_query.set(String::new());
                                                owner_picker_open.set(true);
                                                active_owner_result.set(None);
                                            }
                                            on:input=move |ev| {
                                                owner_picker_open.set(true);
                                                active_owner_result.set(None);
                                                owner_query.set(event_target_value(&ev));
                                            }
                                            on:keydown=move |event: leptos::ev::KeyboardEvent| {
                                                let count = owner_results.with(Vec::len);
                                                match event.key().as_str() {
                                                    "ArrowDown" if count > 0 => {
                                                        event.prevent_default();
                                                        active_owner_result.update(|active| {
                                                            *active = Some(active.map_or(0, |index| (index + 1).min(count - 1)));
                                                        });
                                                    }
                                                    "ArrowUp" if count > 0 => {
                                                        event.prevent_default();
                                                        active_owner_result.update(|active| {
                                                            *active = Some(active.map_or(count - 1, |index| index.saturating_sub(1)));
                                                        });
                                                    }
                                                    "Enter" => {
                                                        if let Some(index) = active_owner_result.get_untracked() {
                                                            event.prevent_default();
                                                            if let Some(user) = owner_results
                                                                .get_untracked()
                                                                .get(index)
                                                                .cloned()
                                                            {
                                                                let name = user.full_name();
                                                                edit_owner.set(user.id);
                                                                owner_label.set(name);
                                                                owner_picker_open.set(false);
                                                                active_owner_result.set(None);
                                                            }
                                                        }
                                                    }
                                                    "Escape" => {
                                                        owner_picker_open.set(false);
                                                        active_owner_result.set(None);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        />
                                        {owner_result_list}
                                    </div>
                                }
                                    .into_any()
                            } else {
                                view! {
                                    <input
                                        id=owner_search_id.get_value()
                                        class=input_class
                                        prop:value=move || owner_label.get()
                                        disabled=true
                                        title="Only a site administrator can change the owner."
                                    />
                                }
                                    .into_any()
                            }}
                        </div>
                    </div>
                </div>
            </div>
        }
        .into_any()
    };

    let intake_tasks = move || {
        if state.is_volunteer_or_admin() && can_read_case_material {
            view! {
                {move || {
                    let properties = live_case()
                        .map(|case| case.properties)
                        .unwrap_or_default();
                    view! {
                        <CaseIntakeTaskSummary
                            case_id=case_sv.get_value()
                            properties=properties
                        />
                    }
                }}
            }
            .into_any()
        } else {
            ().into_any()
        }
    };

    let change_log_panel = move || {
        if has_operations_admin_permissions {
            view! {
                <div class=panel>
                    <div class="flex items-center justify-between">
                        <h3 class="text-sm font-semibold text-slate-200">"Change log"</h3>
                        <button
                            type="button"
                            on:click=move |_| log_open.update(|o| *o = !*o)
                            aria-expanded=move || log_open.get().to_string()
                            aria-controls=log_region_id.get_value()
                            class="rounded-full border border-slate-700 px-2 py-1 text-xs font-medium text-slate-300 hover:bg-slate-800"
                        >
                            {move || if log_open.get() { "Hide" } else { "Open change log" }}
                        </button>
                    </div>
                    <div id=log_region_id.get_value() class="mt-3 space-y-1.5">{audit_view}</div>
                </div>
            }
                .into_any()
        } else {
            ().into_any()
        }
    };

    let tab_note = move |text: &'static str| {
        view! { <p class="px-1 text-sm text-slate-400">{text}</p> }
    };

    let sections = if is_client {
        view! {
            {documents_panel}
            {case_information}
            // Notes: clients retain only legacy shared notes.
            <div class=panel>
                <h3 class="text-sm font-semibold text-slate-200">"Notes"</h3>
                <div class="mt-3 space-y-2">{notes_view}</div>
            </div>
        }
        .into_any()
    } else {
        let tabs: Vec<CaseTab> = CaseTab::ALL
            .into_iter()
            .filter(|t| *t != CaseTab::Activity || has_operations_admin_permissions)
            .filter(|t| {
                can_read_case_material
                    || matches!(
                        t,
                        CaseTab::Overview
                            | CaseTab::CareerBuilding
                            | CaseTab::CaseNotes
                            | CaseTab::Activity
                    )
            })
            .collect();
        if !tabs.contains(&tab.get_untracked()) {
            tab.set(CaseTab::Overview);
            open_folder.set(String::new());
        }
        let shows_legal = tabs.contains(&CaseTab::Legal);
        let documents_ref = NodeRef::<leptos::html::Div>::new();
        let shows_closing = tabs.contains(&CaseTab::Closing);
        let has_other_documents = tabs.contains(&CaseTab::OtherDocuments);
        let select_tab = Callback::new(move |t: CaseTab| {
            tab.set(t);
            if let Some(folder) = t.folder() {
                open_folder.set(folder.to_string());
            }
        });
        let folder_card = has_other_documents.then(|| {
            let open_case_notes_folder = move |_| {
                select_tab.run(CaseTab::OtherDocuments);
                open_folder.set(CaseTab::CaseNotes.folder().unwrap_or_default().to_string());
            };
            view! {
                <section
                    aria-labelledby="folder-h"
                    class=move || if tab.get() == CaseTab::CaseNotes {
                        format!("{CARD} flex flex-wrap items-center justify-between gap-x-5 gap-y-3 px-[22px] py-5")
                    } else {
                        "hidden".to_string()
                    }
                >
                    <div class="flex min-w-0 items-center gap-3.5">
                        <span class="inline-flex h-[42px] w-[42px] flex-none items-center justify-center rounded-xl bg-peach-100 text-[#b45309]">
                            {icon(Icon::Folder, "h-5 w-5 flex-none")}
                        </span>
                        <div>
                            <h3 id="folder-h" class="font-serif text-[18px] font-semibold text-slate-200">"Case Notes folder"</h3>
                            <p class="text-[13.5px] text-slate-500">"SharePoint · files outside the structured notes above"</p>
                        </div>
                    </div>
                    <div class="flex flex-wrap items-center gap-2.5">
                        <VolunteersOnlyBadge />
                        <button type="button" class=BTN_SM on:click=open_case_notes_folder>"Open folder"</button>
                    </div>
                </section>
            }
        });
        // Every section stays mounted and is hidden off its tab, so switching
        // tabs keeps filters and half-typed input and does not refetch.
        let overview_properties =
            Memo::new(move |_| live_case().map(|case| case.properties).unwrap_or_default());
        let overview = move || {
            view! {
                <CaseOverview
                    case_id=case_sv.get_value()
                    properties=Signal::from(overview_properties)
                    client_first_name=client_first_name.get_value()
                    show_intake=state.is_volunteer_or_admin() && can_read_case_material
                    show_case_info=can_read_case_material
                    show_people=has_information_management_access
                    show_team=state.is_volunteer_or_admin()
                    can_edit_people=can_edit && has_information_management_access
                    show_plan=state.is_volunteer_or_admin()
                    can_edit_plan=can_edit
                    can_note_plan=can_note
                    on_open_intake=Callback::new(move |_| select_tab.run(CaseTab::Intake))
                    on_open_notes=Callback::new(move |_| select_tab.run(CaseTab::CaseNotes))
                />
            }
        };
        let shown_on = move |tabs: &'static [CaseTab]| {
            move || {
                if tabs.contains(&tab.get()) {
                    "space-y-6"
                } else {
                    "hidden"
                }
            }
        };
        let tab_note_view = move || {
            match tab.get() {
            CaseTab::SocialServices => {
                tab_note("Social services work isn't tracked here yet. Its documents are below.")
                    .into_any()
            }
            CaseTab::CareerBuilding => {
                tab_note("Career building work isn't tracked here yet.").into_any()
            }
            CaseTab::ClientCommunications => view! {
                <p class="px-1 text-sm text-slate-400">
                    "Messages with the client happen in "
                    <A href="/inbox" attr:class="text-primary-300 hover:text-primary-200">"Case Chat"</A>
                    ". Saved emails and texts are below."
                </p>
            }
            .into_any(),
            _ => ().into_any(),
        }
        };
        view! {
            <CaseTabBar
                tabs=tabs
                active=tab
                on_select=select_tab
                badges=Signal::derive(move || {
                    if !(state.is_volunteer_or_admin() && can_read_case_material) {
                        return Vec::new();
                    }
                    let properties = live_case().map(|case| case.properties).unwrap_or_default();
                    vec![(CaseTab::Intake, intake_status(&properties).0)]
                })
            />
            <div
                role="tabpanel"
                id=CaseTab::panel_id()
                aria-labelledby=move || tab.get().tab_id()
                class="space-y-6"
            >
                <div class=shown_on(&[CaseTab::Overview])>{overview}</div>
                <div class=shown_on(&[CaseTab::Intake])>
                    {intake_tasks}
                    {(has_information_management_access && state.is_volunteer_or_admin() && can_read_case_material).then(|| view! {
                        <ServiceAgreementSigned case_id=case_sv.get_value() />
                    })}
                    {case_information}
                </div>
                <div class=shown_on(&[CaseTab::CaseNotes])>
                    <CaseNotesPanel case_id=case_sv.get_value() can_add=can_note />
                </div>
                <div class=shown_on(&[CaseTab::Activity])>{change_log_panel}</div>
                {shows_legal.then(|| view! {
                    <div class=shown_on(&[CaseTab::Legal])>
                        <LegalTab
                            case_id=case_sv.get_value()
                            client_first_name=client_first_name.get_value()
                            properties=Signal::from(overview_properties)
                            can_create=can_note
                            show_contacts=has_information_management_access
                            can_edit_people=can_edit && has_information_management_access
                            on_open_strategy=Callback::new(move |_| {
                                open_folder.set(STRATEGY_NOTES.to_string());
                                if let Some(panel) = documents_ref.get() {
                                    panel.scroll_into_view();
                                }
                            })
                            on_edit_fields=Callback::new(move |_| select_tab.run(CaseTab::Intake))
                            on_manage_people=Callback::new(move |_| select_tab.run(CaseTab::Overview))
                            shown=Signal::derive(move || tab.get() == CaseTab::Legal)
                        />
                    </div>
                })}
                {shows_closing.then(|| view! {
                    <div class=shown_on(&[CaseTab::Closing])>
                        <ClosingTab case_id=case_sv.get_value() />
                    </div>
                })}
                {tab_note_view}
                {folder_card}
                <div node_ref=documents_ref class=move || {
                    let compact = has_other_documents && tab.get() == CaseTab::CaseNotes;
                    if tab.get().folder().is_some() && !compact { "" } else { "hidden" }
                }>
                    {documents_panel}
                </div>
            </div>
        }
        .into_any()
    };

    view! {
        <div>
            // While the full case is loading, show only a loading indicator and
            // hide the (empty) section scaffolding beneath it.
            <div class=move || {
                if detail_loading.get() { panel.to_string() } else { "hidden".to_string() }
            }>
                <Loading label="Loading case details\u{2026}" />
            </div>
            <div class=move || {
                if detail_loading.get() { "hidden".to_string() } else { "space-y-6".to_string() }
            }>
            {details_section}
            {sections}
            </div>
        </div>
    }
}

/// Whether a case property's value is long enough to show under its name
/// rather than beside it: several lines, or more than fits on one.
fn is_long_property_value(value: &str) -> bool {
    let value = value.trim();
    value.contains('\n') || value.chars().count() > 80
}
