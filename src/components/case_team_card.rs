//! The case team card: who is assigned to the case and what they can do, with
//! an editor that stays closed until an admin clicks Edit.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;

use crate::components::admin_case_team::CaseTeam;
use crate::components::design::{icon, Icon};
use crate::helpers::format::{access_label, badge_pill, initials};
use crate::server_fns::case_team::load_case_team;
use crate::server_fns::cases::list_case_team;
use crate::server_fns::err_text;
use crate::server_fns::users::AccountRole;
use crate::state::AppState;

const CARD: &str =
    "rounded-card border border-slate-800 bg-slate-900 px-[22px] pt-5 pb-[22px] shadow-card";
const CARD_HEAD: &str =
    "-mx-[22px] flex items-center justify-between gap-2 border-b border-slate-800 px-[22px] pb-3.5";
const SMALL_BUTTON: &str = "rounded-full border border-slate-700 bg-slate-900 px-3 py-1 text-sm font-semibold text-slate-200 hover:bg-slate-950";

/// One member row; `role` is only known to admins.
#[derive(Clone)]
struct TeamRow {
    user_id: String,
    name: String,
    capabilities: Vec<crate::server_fns::capabilities::CaseCapability>,
    role: Option<AccountRole>,
}

#[component]
pub fn CaseTeamCard(case_id: String) -> impl IntoView {
    let state = expect_context::<AppState>();
    let case_sv = StoredValue::new(case_id);
    let team = RwSignal::new(Vec::<TeamRow>::new());
    let team_loading = RwSignal::new(true);
    let team_error = RwSignal::new(String::new());
    let team_reload = RwSignal::new(0u32);
    // Reactive so the Edit button appears if the role loads after mount.
    let can_edit_team = move || state.has_operations_admin_permissions();
    let is_site_admin = untrack(|| state.is_site_admin());
    let editing_team = RwSignal::new(false);
    let team_notice = RwSignal::new(String::new());
    let editor_reload = RwSignal::new(0u32);
    {
        Effect::new(move |_| {
            let generation = team_reload.get();
            // Admins read the editor's source so both views list the same people.
            let full = can_edit_team();
            spawn_local(async move {
                let case_id = case_sv.get_value();
                let result = if full {
                    load_case_team(case_id).await.map(|members| {
                        members
                            .into_iter()
                            .map(|m| TeamRow {
                                name: m.full_name(),
                                user_id: m.user_id,
                                capabilities: m.capabilities,
                                role: Some(m.role),
                            })
                            .collect::<Vec<_>>()
                    })
                } else {
                    list_case_team(case_id).await.map(|members| {
                        members
                            .into_iter()
                            .map(|m| TeamRow {
                                user_id: m.user_id,
                                name: m.name,
                                capabilities: m.capabilities,
                                role: None,
                            })
                            .collect::<Vec<_>>()
                    })
                };
                if team_reload.try_get_untracked() != Some(generation) {
                    return;
                }
                let _ = team_loading.try_set(false);
                match result {
                    Ok(members) => {
                        let _ = team.try_set(members);
                        let _ = team_error.try_set(String::new());
                    }
                    Err(e) => {
                        let _ = team_error.try_set(err_text(e));
                    }
                }
            });
        });
    }
    let close_team_editor = Callback::new(move |saved: Option<String>| {
        editing_team.set(false);
        if let Some(message) = saved {
            team_notice.set(message);
            team_reload.update(|value| *value += 1);
        }
    });
    let team_summary = move || {
        view! {
            <section id="case-team" class=CARD aria-labelledby="team-heading">
                <div class=CARD_HEAD>
                    <h2 id="team-heading" class="text-[19px] font-semibold">"Case team"</h2>
                    {move || can_edit_team().then(|| view! {
                        <button
                            type="button"
                            class=format!("{SMALL_BUTTON} inline-flex items-center gap-1.5")
                            aria-label="Edit case team"
                            aria-expanded=move || editing_team.get().to_string()
                            on:click=move |_| {
                                team_notice.set(String::new());
                                editing_team.update(|open| *open = !*open);
                            }
                        >
                            {icon(Icon::Pencil, "h-3.5 w-3.5")}
                            "Edit"
                        </button>
                    })}
                </div>
                <Show when=move || !team_notice.get().is_empty()>
                    <p class="mt-3 text-sm text-emerald-300" role="status">{move || team_notice.get()}</p>
                </Show>
                {move || {
                    if team_loading.get() {
                        return view! { <p class="mt-3 text-sm text-slate-500">"Loading\u{2026}"</p> }.into_any();
                    }
                    if !team_error.get().is_empty() {
                        return view! { <p class="mt-3 text-sm text-rose-400">{team_error.get()}</p> }.into_any();
                    }
                    let members = team.get();
                    if members.is_empty() {
                        return view! { <p class="mt-3 text-sm text-slate-500">"No one is assigned to this case yet."</p> }.into_any();
                    }
                    view! {
                        <ul class="mt-4 space-y-4">
                            {members
                                .into_iter()
                                .map(|member| {
                                    let access = access_label(&member.capabilities);
                                    let href = if member.role.is_some() {
                                        format!("/admin/users/{}", member.user_id)
                                    } else {
                                        format!("/profile/{}", member.user_id)
                                    };
                                    view! {
                                        <li class="flex items-center gap-3">
                                            <span
                                                aria-hidden="true"
                                                class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-[#f3ece1] text-sm font-bold text-[#5b4f43]"
                                            >
                                                {initials(&member.name)}
                                            </span>
                                            <div class="min-w-0 flex-1">
                                                <A
                                                    href=href
                                                    attr:class="block truncate font-bold hover:text-primary-300"
                                                >
                                                    {member.name}
                                                </A>
                                                {member.role.map(|role| view! {
                                                    <span class="block text-xs text-slate-500">{role.label()}</span>
                                                })}
                                            </div>
                                            {access.map(|(label, colors)| view! {
                                                <span class=badge_pill(colors)>{label}</span>
                                            })}
                                        </li>
                                    }
                                })
                                .collect_view()}
                        </ul>
                    }
                        .into_any()
                }}
            </section>
        }
        .into_any()
    };

    view! {
        <div class="space-y-6">
            {team_summary}
            <Show when=move || editing_team.get()>
                <CaseTeam
                    case_id=case_sv.get_value()
                    is_site_admin=is_site_admin
                    reload=editor_reload
                    on_close=close_team_editor
                />
            </Show>
        </div>
    }
}
