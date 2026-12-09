use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;

use crate::components::admin_case_team::CaseTeam;
use crate::components::case_contacts::CaseContactsPanel;
use crate::components::case_plan::CasePlanCard;
use crate::components::case_questionnaires::intake_status;
use crate::components::design::{icon, Icon};
use crate::helpers::client_card::{ClientCard, PersonOnFile, SignupOnFile};
use crate::helpers::format::{access_label, badge_pill, initials};
use crate::helpers::visibility::Visibility;
use crate::server_fns::case_contacts::{
    case_client_signup, list_case_contacts, CaseContact, CaseContactRole, ClientSignup,
};
use crate::server_fns::case_notes::{
    list_case_notes, CaseNoteListFilters, CaseNoteListItem, CaseNoteState,
};
use crate::server_fns::case_properties::CaseProperty;
use crate::server_fns::case_team::load_case_team;
use crate::server_fns::cases::list_case_team;
use crate::server_fns::users::AccountRole;
use crate::server_fns::err_text;
use crate::state::AppState;

const CARD: &str =
    "rounded-card border border-slate-800 bg-slate-900 px-[22px] pt-5 pb-[22px] shadow-card";
const CARD_HEAD: &str =
    "-mx-[22px] flex items-center justify-between gap-2 border-b border-slate-800 px-[22px] pb-3.5";
const SMALL_BUTTON: &str = "rounded-full border border-slate-700 bg-slate-900 px-3 py-1 text-sm font-semibold text-slate-200 hover:bg-slate-950";
const LINK: &str = "text-sm font-semibold text-primary-300 underline-offset-2 hover:underline";
const RECENT_LIMIT: usize = 4;

/// One row of the Overview's team card; `role` is only known to admins.
#[derive(Clone)]
struct TeamRow {
    user_id: String,
    name: String,
    capabilities: Vec<crate::server_fns::capabilities::CaseCapability>,
    role: Option<AccountRole>,
}

#[component]
pub fn CaseOverview(
    case_id: String,
    properties: Signal<Vec<CaseProperty>>,
    client_first_name: String,
    show_intake: bool,
    show_case_info: bool,
    show_people: bool,
    show_team: bool,
    can_edit_people: bool,
    show_plan: bool,
    can_edit_plan: bool,
    can_note_plan: bool,
    on_open_intake: Callback<()>,
    on_open_notes: Callback<()>,
    /// Open a folder of the case's documents (a path like `Intake/Service Agreement`).
    on_open_folder: Callback<String>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    let viewer_id = StoredValue::new(
        state
            .current_user_summary
            .with_untracked(|user| user.as_ref().map(|user| user.id.clone()))
            .unwrap_or_default(),
    );
    let case_sv = StoredValue::new(case_id.clone());
    let notes = RwSignal::new(Vec::<CaseNoteListItem>::new());
    let drafts = RwSignal::new(Vec::<CaseNoteListItem>::new());
    let notes_loading = RwSignal::new(true);
    let notes_error = RwSignal::new(String::new());
    let contacts = RwSignal::new(Vec::<CaseContact>::new());
    let contacts_error = RwSignal::new(String::new());
    let managing_people = RwSignal::new(false);

    {
        let case_id = case_id.clone();
        spawn_local(async move {
            let recent =
                list_case_notes(case_id.clone(), CaseNoteListFilters::default(), 0, 20).await;
            let draft_filter = CaseNoteListFilters {
                state: Some(CaseNoteState::Draft),
                ..CaseNoteListFilters::default()
            };
            let own_drafts = list_case_notes(case_id, draft_filter, 0, 100).await;
            let _ = notes_loading.try_set(false);
            match (recent, own_drafts) {
                (Ok(recent), Ok(own_drafts)) => {
                    let _ = notes.try_set(recent.items);
                    let _ = drafts.try_set(own_drafts.items);
                }
                (Err(e), _) | (_, Err(e)) => {
                    let _ = notes_error.try_set(err_text(e));
                }
            }
        });
    }
    let load_contacts = move || {
        let case_id = case_sv.get_value();
        spawn_local(async move {
            match list_case_contacts(case_id).await {
                Ok(found) => {
                    let _ = contacts.try_set(found);
                    let _ = contacts_error.try_set(String::new());
                }
                Err(e) => {
                    let _ = contacts_error.try_set(err_text(e));
                }
            }
        });
    };
    if show_people {
        load_contacts();
        // The summary reflects changes made in the full list once it closes.
        Effect::new(move |was_open: Option<bool>| {
            let open = managing_people.get();
            if was_open == Some(true) && !open {
                load_contacts();
            }
            open
        });
    }

    let signup = RwSignal::new(None::<ClientSignup>);
    if show_people {
        spawn_local(async move {
            if let Ok(found) = case_client_signup(case_sv.get_value()).await {
                let _ = signup.try_set(found);
            }
        });
    }

    let team = RwSignal::new(Vec::<TeamRow>::new());
    let team_loading = RwSignal::new(show_team);
    let team_error = RwSignal::new(String::new());
    let team_reload = RwSignal::new(0u32);
    // Reactive so the Edit button appears if the role loads after mount.
    let can_edit_team = move || show_team && state.has_operations_admin_permissions();
    let is_site_admin = untrack(|| state.is_site_admin());
    let editing_team = RwSignal::new(false);
    let team_notice = RwSignal::new(String::new());
    let editor_reload = RwSignal::new(0u32);
    if show_team {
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
        if !show_team {
            return ().into_any();
        }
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

    let intake = Memo::new(move |_| properties.with(|all| intake_status(all)));
    let intake_item = move || {
        let (intake_active, intake_summary) = intake.get();
        (show_intake && intake_active > 0).then(|| {
            view! {
                <li class="flex flex-wrap items-center justify-between gap-3 py-3">
                    <div class="min-w-0">
                        <p class="flex flex-wrap items-center gap-2 font-semibold">
                            "Case intake"
                            <span class="rounded-full bg-amber-500/15 px-2 py-0.5 text-xs font-semibold text-amber-300">
                                {format!("{intake_active} active")}
                            </span>
                        </p>
                        <p class="mt-0.5 text-sm text-slate-500">{intake_summary.clone()}</p>
                    </div>
                    <A
                        href=format!("/cases/{}/intake", case_sv.get_value())
                        attr:class="shrink-0 rounded-full bg-primary-600 px-4 py-2 text-sm font-semibold text-white hover:bg-primary-700"
                    >
                        "Open intake"
                    </A>
                </li>
            }
        })
    };

    let draft_items = move || {
        drafts
            .get()
            .into_iter()
            .filter(|n| viewer_id.with_value(|v| n.author_user_id == *v))
            .map(|n| {
                let href = format!("/cases/{}/notes/{}", case_sv.get_value(), n.id);
                view! {
                    <li class="flex flex-wrap items-center justify-between gap-3 py-3">
                        <div class="min-w-0">
                            <p class="font-semibold">
                                {format!("Your note from {} is still a draft", month_day(&n.activity_date))}
                            </p>
                            <p class="mt-0.5 text-sm text-slate-500">
                                "Only you and admins can see it until it's finalized."
                            </p>
                        </div>
                        <A
                            href=href
                            attr:class="shrink-0 rounded-full border border-slate-700 bg-slate-900 px-4 py-2 text-sm font-semibold text-slate-200 hover:bg-slate-950"
                        >
                            "Open draft"
                        </A>
                    </li>
                }
            })
            .collect::<Vec<_>>()
    };

    let needs_count = move || {
        let own_drafts = drafts.with(|all| {
            all.iter()
                .filter(|n| viewer_id.with_value(|v| n.author_user_id == *v))
                .count()
        });
        own_drafts + usize::from(show_intake && intake.with(|(active, _)| *active > 0))
    };

    let needs_you = view! {
        <section class=CARD aria-labelledby="needs-you-heading">
            <div class="flex items-center gap-3">
                <h2 id="needs-you-heading" class="text-xl font-semibold">"What needs you today"</h2>
                <span class="rounded-full bg-slate-950 px-2.5 py-0.5 text-xs font-semibold text-slate-400">
                    {move || match needs_count() {
                        1 => "1 item".to_string(),
                        n => format!("{n} items"),
                    }}
                </span>
            </div>
            <Show
                when=move || { needs_count() > 0 }
                fallback=move || {
                    let message = if notes_loading.get() {
                        "Loading\u{2026}".to_string()
                    } else if !notes_error.get().is_empty() {
                        notes_error.get()
                    } else {
                        "Nothing needs you on this case right now.".to_string()
                    };
                    view! { <p class="mt-3 text-sm text-slate-500">{message}</p> }
                }
            >
                <ul class="mt-1 divide-y divide-slate-800">
                    {intake_item}
                    {draft_items}
                </ul>
            </Show>
        </section>
    };

    let people_summary = move || {
        if !show_people {
            return ().into_any();
        }
        let manage = move |_| managing_people.set(true);
        view! {
            <section class=CARD aria-labelledby="people-heading">
                <div class=CARD_HEAD>
                    <h2 id="people-heading" class="text-[19px] font-semibold">"People on this case"</h2>
                    {can_edit_people.then(|| view! {
                        <button type="button" on:click=manage class=SMALL_BUTTON>"+ Add"</button>
                    })}
                </div>
                <Show when=move || !contacts_error.get().is_empty()>
                    <p class="mt-3 text-sm text-rose-400">{move || contacts_error.get()}</p>
                </Show>
                <ul class="mt-4 space-y-4">
                    {move || {
                        contacts
                            .get()
                            .into_iter()
                            .map(|c| {
                                let detail = person_detail(&c);
                                let contact_href = format!("/contacts/{}", c.contact_id);
                                view! {
                                    <li class="flex items-start gap-3">
                                        <span
                                            aria-hidden="true"
                                            class=format!("flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-sm font-bold {}", avatar_classes(c.role))
                                        >
                                            {initials(&c.contact_name)}
                                        </span>
                                        <div class="min-w-0 flex-1">
                                            <A href=contact_href attr:class="block truncate font-bold hover:text-primary-300">{c.contact_name}</A>
                                            <p class="text-sm text-slate-500">{detail}</p>
                                        </div>
                                        {can_edit_people.then(|| view! {
                                            <button type="button" on:click=manage class=SMALL_BUTTON>"Manage"</button>
                                        })}
                                    </li>
                                }
                            })
                            .collect::<Vec<_>>()
                    }}
                </ul>
                <button
                    type="button"
                    on:click=move |_| managing_people.update(|open| *open = !*open)
                    aria-expanded=move || managing_people.get().to_string()
                    class=format!("mt-3.5 {LINK}")
                >
                    {move || if managing_people.get() { "Hide the full list" } else { "Manage everyone on this case" }}
                </button>
            </section>
        }
        .into_any()
    };

    let client_details = move || {
        if !show_people {
            return ().into_any();
        }
        // Only the general intake's own answers, read the way the rest of the
        // intake code reads them, so a shared or custom field that happens to be
        // called "Phone" is never taken for the client's phone.
        let answers = properties.with(|props| {
            crate::helpers::case_questionnaires::answers_for(
                props,
                &crate::helpers::case_questionnaires::GENERAL_QUESTIONNAIRE,
            )
        });
        let linked = contacts.get();
        let person = |c: &CaseContact| PersonOnFile {
            name: c.contact_name.clone(),
            email: c.email.clone(),
            phone: c.phone.clone(),
            note: c.note.clone(),
        };
        let client = linked
            .iter()
            .filter(|c| c.role == CaseContactRole::Client)
            .max_by_key(|c| c.is_primary)
            .map(person);
        let emergency: Vec<PersonOnFile> = linked
            .iter()
            .filter(|c| c.role == CaseContactRole::EmergencyContact)
            .map(person)
            .collect();
        let signed = signup.get();
        let signup_on_file = signed.as_ref().map(|s| SignupOnFile {
            legal_name: s.legal_name.clone(),
            email: s.email.clone(),
            phone: s.phone.clone(),
            emergency_name: s.emergency_name.clone(),
            emergency_relationship: s.emergency_relationship.clone(),
            emergency_phone: s.emergency_phone.clone(),
        });
        let card = ClientCard::gather(&answers, client.as_ref(), &emergency, signup_on_file.as_ref());
        if card.is_empty() && signed.is_none() {
            return ().into_any();
        }
        let not_on_file = || view! { <span class="text-slate-500">"Not on file"</span> };
        let value_or_blank = move |value: String| {
            if value.is_empty() { not_on_file().into_any() } else { view! { <span class="break-words">{value}</span> }.into_any() }
        };
        let warning = |text: Option<String>| text.map(|text| view! {
            <span class="ml-1.5 inline-block rounded-full bg-rose-500/15 px-2 py-0.5 text-xs font-semibold text-rose-300">{text}</span>
        });
        let name_line = if card.preferred_name.is_empty() || card.preferred_name == card.name {
            card.name.clone()
        } else {
            format!("{} (goes by {})", card.name, card.preferred_name)
        };
        let pdf_href = format!(
            "/api/cases/{}/service-agreement.pdf",
            crate::helpers::format::encode_query(&case_sv.get_value())
        );
        let open_agreement_folder = move |_| on_open_folder.run("Intake/Service Agreement".to_string());
        view! {
            <section class=CARD aria-labelledby="client-details-heading">
                <div class=CARD_HEAD>
                    <h2 id="client-details-heading" class="text-[19px] font-semibold">"Client details"</h2>
                </div>
                <dl class="mt-3.5 space-y-2.5 text-sm">
                    <div>
                        <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Name"</dt>
                        <dd class="font-semibold text-slate-100">{value_or_blank(name_line)}</dd>
                    </div>
                    <div>
                        <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Address"</dt>
                        <dd class="text-slate-200">
                            {value_or_blank(card.address.clone())}
                            {warning(card.address_warning())}
                        </dd>
                        {(!card.mailing_address.is_empty()).then(|| view! {
                            <dd class="mt-1 text-slate-300">"Safe mailing address: " {card.mailing_address.clone()}</dd>
                        })}
                    </div>
                    <div>
                        <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Phone"</dt>
                        <dd class="text-slate-200">{value_or_blank(card.phone.clone())} {warning(card.phone_warning())}</dd>
                    </div>
                    <div>
                        <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Email"</dt>
                        <dd class="text-slate-200">{value_or_blank(card.email.clone())} {warning(card.email_warning())}</dd>
                    </div>
                    {(!card.safe_methods.is_empty() || !card.best_time.is_empty()).then(|| {
                        let mut parts = Vec::new();
                        if !card.safe_methods.is_empty() {
                            parts.push(card.safe_methods.join(", "));
                        }
                        if !card.best_time.is_empty() {
                            parts.push(format!("best time: {}", card.best_time.to_lowercase()));
                        }
                        view! {
                            <div>
                                <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Safe to use"</dt>
                                <dd class="text-slate-200">{parts.join("; ")}</dd>
                            </div>
                        }
                    })}
                    <div>
                        <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Emergency contacts"</dt>
                        {if card.emergency.is_empty() {
                            view! { <dd>{not_on_file()}</dd> }.into_any()
                        } else {
                            card.emergency.iter().map(|line| {
                                let detail = [line.relationship.as_str(), line.phone.as_str()]
                                    .into_iter()
                                    .filter(|part| !part.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" \u{b7} ");
                                view! {
                                    <dd class="text-slate-200">
                                        <span class="font-semibold">{line.name.clone()}</span>
                                        {(!detail.is_empty()).then(|| view! { <span class="text-slate-400">" \u{b7} " {detail}</span> })}
                                    </dd>
                                }
                            }).collect_view().into_any()
                        }}
                    </div>
                    <div>
                        <dt class="text-xs font-semibold uppercase tracking-wide text-slate-500">"Service agreement"</dt>
                        {match signed {
                            Some(s) => view! {
                                <dd class="text-slate-200">
                                    "Signed online " {s.signed_at} {(!s.signature_name.is_empty()).then(|| format!(" by {}", s.signature_name))}
                                </dd>
                                {s.can_download.then(|| view! {
                                    <dd class="mt-1">
                                        <a href=pdf_href.clone() class=LINK download="service-agreement.pdf">"Download the signed agreement (PDF)"</a>
                                    </dd>
                                })}
                            }.into_any(),
                            None => view! { <dd class="text-slate-400">"No online signature on file."</dd> }.into_any(),
                        }}
                        {show_case_info.then(|| view! {
                            <dd class="mt-1">
                                <button type="button" on:click=open_agreement_folder class=LINK>
                                    "Open uploaded copies (Intake \u{203a} Service Agreement)"
                                </button>
                            </dd>
                        })}
                    </div>
                </dl>
                <p class="mt-3.5 text-xs text-slate-500">
                    "From the intake, the client\u{2019}s contact record and their online signup. Update them on the Intake tab."
                </p>
            </section>
        }
        .into_any()
    };

    let client_label = if client_first_name.is_empty() {
        "The client can see these".to_string()
    } else {
        format!("{client_first_name} can see these")
    };
    let case_info = view! {
        <section class=CARD aria-labelledby="case-info-heading">
            <div class=CARD_HEAD>
                <h2 id="case-info-heading" class="text-[19px] font-semibold">"Case information"</h2>
            </div>
            <p class="mt-3.5 flex items-center gap-1.5 text-sm font-semibold text-slate-400">
                <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"></path><circle cx="12" cy="12" r="3"></circle></svg>
                {client_label}
            </p>
            <dl class="mt-2 space-y-2 text-[14.5px]">
                {move || properties
                    .get()
                    .into_iter()
                    .filter(|p| p.visibility == Visibility::Shared)
                    .filter(|p| !p.value.trim().is_empty())
                    .map(|p| view! {
                        <div class="flex justify-between gap-3">
                            <dt class="text-slate-500">{p.key}</dt>
                            <dd class="text-right">{p.value}</dd>
                        </div>
                    })
                    .collect::<Vec<_>>()}
            </dl>
            {move || {
                let restricted_sections = properties.with(|all| {
                    let restricted: Vec<CaseProperty> = all
                        .iter()
                        .filter(|p| p.visibility != Visibility::Shared)
                        .cloned()
                        .collect();
                    section_fill_counts(&restricted)
                });
                (!restricted_sections.is_empty()).then(|| {
                let last = restricted_sections.len() - 1;
                view! {
                    <div class="mt-4 rounded-[14px] border border-[#fcd34d] bg-[#fffdf5] px-4 py-3.5">
                        <p class="flex items-center gap-1.5 text-sm font-semibold text-[#7a4a06]">
                            <svg class="h-4 w-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2"></rect><path d="M8 11V7a4 4 0 0 1 8 0v4"></path></svg>
                            "Volunteers only"
                        </p>
                        <p class="mt-1 text-sm text-[#5b4a2c]">
                            {restricted_sections
                                .into_iter()
                                .enumerate()
                                .map(|(i, (name, filled, total))| view! {
                                    <button
                                        type="button"
                                        on:click=move |_| on_open_intake.run(())
                                        class="font-semibold text-primary-300 underline underline-offset-2"
                                    >
                                        {name}
                                    </button>
                                    {format!(" {filled} of {total} filled in")}
                                    {(i < last).then_some(" \u{b7} ")}
                                })
                                .collect::<Vec<_>>()}
                        </p>
                    </div>
                }
                })
            }}
        </section>
    };

    let recent_activity = view! {
        <section class=CARD aria-labelledby="activity-heading">
            <div class=CARD_HEAD>
                <h2 id="activity-heading" class="text-[19px] font-semibold">"Recent activity"</h2>
            </div>
            {move || {
                let items: Vec<_> = notes
                    .get()
                    .into_iter()
                    .filter(|n| n.state != CaseNoteState::Discarded)
                    .take(RECENT_LIMIT)
                    .map(|n| {
                        let mine = viewer_id.with_value(|v| n.author_user_id == *v);
                        let kind = n
                            .primary_interaction
                            .map(|kind| format!("{} note", kind.label()))
                            .unwrap_or_else(|| "Note".to_string());
                        let (what, dot) = if n.state == CaseNoteState::Draft {
                            let who = if mine { "You".to_string() } else { n.author.clone() };
                            (format!("{who} started a draft note"), "bg-amber-500")
                        } else {
                            (format!("{kind} finalized by {}", n.author), "bg-slate-700")
                        };
                        view! {
                            <li class="relative">
                                <span class=format!("absolute -left-[25px] top-1.5 h-3 w-3 rounded-full border-2 border-slate-900 {dot}")></span>
                                <p class="text-sm text-slate-500">{month_day(&n.activity_date)}</p>
                                <p>{what}</p>
                            </li>
                        }
                    })
                    .collect();
                if items.is_empty() {
                    let message = if notes_loading.get() {
                        "Loading\u{2026}".to_string()
                    } else if !notes_error.get().is_empty() {
                        notes_error.get()
                    } else {
                        "No notes on this case yet.".to_string()
                    };
                    view! { <p class="mt-4 text-sm text-slate-500">{message}</p> }.into_any()
                } else {
                    view! {
                        <ol class="mt-4 ml-1.5 space-y-3.5 border-l-2 border-slate-800 pl-[18px]">{items}</ol>
                    }
                    .into_any()
                }
            }}
            <button type="button" on:click=move |_| on_open_notes.run(()) class=format!("mt-3.5 {LINK}")>
                "See all activity"
            </button>
        </section>
    };

    view! {
        <div class="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_20rem]">
            <div class="min-w-0 space-y-6">
                {needs_you}
                {show_plan.then(|| view! { <CasePlanCard case_id=case_sv.get_value() can_edit=can_edit_plan can_note=can_note_plan /> })}
                <Show when=move || managing_people.get()>
                    <CaseContactsPanel case_id=case_sv.get_value() can_edit=can_edit_people />
                </Show>
                <Show when=move || editing_team.get()>
                    <CaseTeam
                        case_id=case_sv.get_value()
                        is_site_admin=is_site_admin
                        reload=editor_reload
                        on_close=close_team_editor
                    />
                </Show>
            </div>
            <aside class="space-y-6" aria-label="Case at a glance">
                {client_details}
                {people_summary}
                {team_summary}
                {show_case_info.then_some(case_info)}
                {recent_activity}
            </aside>
        </div>
    }
}

fn short_date(raw: &str) -> String {
    raw.get(..10).unwrap_or(raw).to_string()
}

pub(crate) fn month_day(raw: &str) -> String {
    match crate::helpers::format::date_parts(raw) {
        Some((month, day, _)) => format!("{month} {day}"),
        None => short_date(raw),
    }
}

fn avatar_classes(role: CaseContactRole) -> &'static str {
    match role {
        CaseContactRole::Client => "bg-[#e3f5ec] text-[#11633f]",
        CaseContactRole::Attorney => "bg-[#e3effa] text-[#1a5d99]",
        CaseContactRole::EmergencyContact => "bg-[#fbe4e1] text-[#9b2c22]",
        _ => "bg-[#f3ece1] text-[#5b4f43]",
    }
}

fn person_detail(contact: &CaseContact) -> String {
    let preferred = match contact.role {
        CaseContactRole::Client => [&contact.phone, &contact.email, &contact.note],
        _ => [&contact.organization_name, &contact.note, &contact.phone],
    };
    match preferred.into_iter().find(|v| !v.trim().is_empty()) {
        Some(extra) => format!("{} \u{b7} {extra}", contact.role.label()),
        None => contact.role.label().to_string(),
    }
}

fn section_fill_counts(properties: &[CaseProperty]) -> Vec<(String, usize, usize)> {
    let mut sections: Vec<(String, usize, usize)> = Vec::new();
    for p in properties {
        if p.section.trim().is_empty() || p.section.starts_with("Questionnaire") {
            continue;
        }
        let filled = usize::from(!p.value.trim().is_empty());
        match sections.iter_mut().find(|(name, _, _)| *name == p.section) {
            Some(entry) => {
                entry.1 += filled;
                entry.2 += 1;
            }
            None => sections.push((p.section.clone(), filled, 1)),
        }
    }
    sections
}
