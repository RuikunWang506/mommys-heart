//! Guides the AI uses for recommended next steps: documents the organization
//! uploads, such as a court guide or a list of resources for parents.

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::guard::require_volunteer_privileges;
use crate::components::layout::Layout;
use crate::helpers::us_states::{state_name, US_STATES};
use crate::server_fns::ai_guide::{
    list_ai_guides, update_ai_guide, GuideDocument, GuideUpdate, GUIDE_ACCEPT_LABEL,
};
use crate::server_fns::err_text;
use crate::state::AppState;

const INPUT: &str = "w-full rounded-xl border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-500 focus:border-primary-500 focus:outline-none focus:ring-2 focus:ring-primary-500/40";
const LABEL: &str = "mb-1 block text-xs font-medium text-slate-400";
const PANEL: &str = "rounded-card border border-slate-800 bg-slate-900 shadow-card p-5";
const BTN: &str = "rounded-full border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800 disabled:opacity-50";
const PRIMARY_BTN: &str = "rounded-full bg-primary-500 px-4 py-2 text-sm font-semibold text-white hover:bg-primary-600 disabled:opacity-50";

fn state_label(code: &str) -> String {
    state_name(code).map_or_else(|| "All states".to_string(), str::to_string)
}

fn state_options(selected: String) -> impl IntoView {
    let all = selected.is_empty();
    view! {
        <option value="" selected=all>"All states"</option>
        {US_STATES
            .iter()
            .map(|(code, name)| {
                let chosen = selected == *code;
                view! { <option value=*code selected=chosen>{*name}</option> }
            })
            .collect_view()}
    }
}

/// Send the chosen file with its title and state. The server reads and checks it.
#[cfg(feature = "hydrate")]
async fn send_guide(
    file_ref: NodeRef<leptos::html::Input>,
    title: String,
    state: String,
) -> Result<Option<Vec<GuideDocument>>, String> {
    use crate::server_fns::ai_guide::{upload_ai_guide, MAX_GUIDE_BYTES};
    use leptos::server_fn::codec::MultipartData;

    let Some(file) = file_ref
        .get_untracked()
        .and_then(|input| input.files())
        .and_then(|files| files.get(0))
    else {
        return Ok(None);
    };
    if file.size() > MAX_GUIDE_BYTES as f64 {
        return Err(format!(
            "That file is too large; the limit is {} MB.",
            MAX_GUIDE_BYTES / (1024 * 1024)
        ));
    }
    let form = web_sys::FormData::new().map_err(|_| "Could not prepare the upload.".to_string())?;
    form.append_with_str("title", &title)
        .and_then(|_| form.append_with_str("state", &state))
        .and_then(|_| form.append_with_blob_and_filename("file", file.as_ref(), &file.name()))
        .map_err(|_| "Could not attach the file.".to_string())?;
    upload_ai_guide(MultipartData::from(form))
        .await
        .map(Some)
        .map_err(err_text)
}

#[cfg(not(feature = "hydrate"))]
async fn send_guide(
    _file_ref: NodeRef<leptos::html::Input>,
    _title: String,
    _state: String,
) -> Result<Option<Vec<GuideDocument>>, String> {
    Ok(None)
}

#[component]
pub fn AiGuidePage() -> impl IntoView {
    let state = expect_context::<AppState>();
    require_volunteer_privileges(state, move || {
        view! {
            <Layout title="Guides the AI uses".to_string()>
                <GuideManager can_edit=state.is_site_admin() />
            </Layout>
        }
        .into_any()
    })
}

#[component]
fn GuideManager(can_edit: bool) -> impl IntoView {
    let guides = RwSignal::new(None::<Vec<GuideDocument>>);
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let file_ref = NodeRef::<leptos::html::Input>::new();
    let new_title = RwSignal::new(String::new());
    let new_state = RwSignal::new(String::new());
    // The guide whose title and state are being edited.
    let editing = RwSignal::new(None::<GuideUpdate>);

    Effect::new(move |_| {
        spawn_local(async move {
            match list_ai_guides().await {
                Ok(list) => guides.set(Some(list)),
                Err(e) => error.set(err_text(e)),
            }
        });
    });

    let upload = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        notice.set(String::new());
        let (title, state) = (new_title.get_untracked(), new_state.get_untracked());
        spawn_local(async move {
            match send_guide(file_ref, title, state).await {
                Ok(Some(list)) => {
                    guides.set(Some(list));
                    new_title.set(String::new());
                    if let Some(input) = file_ref.get_untracked() {
                        input.set_value("");
                    }
                    notice.set("Uploaded. The AI uses it from the next refresh.".to_string());
                }
                Ok(None) => error.set("Choose a file first.".to_string()),
                Err(message) => error.set(message),
            }
            busy.set(false);
        });
    };

    let save = move |input: GuideUpdate| {
        busy.set(true);
        error.set(String::new());
        notice.set(String::new());
        spawn_local(async move {
            match update_ai_guide(input).await {
                Ok(list) => {
                    guides.set(Some(list));
                    editing.set(None);
                    notice.set("Saved.".to_string());
                }
                Err(e) => error.set(err_text(e)),
            }
            busy.set(false);
        });
    };

    let upload_form = move || {
        can_edit.then(|| {
            view! {
                <section class=PANEL>
                    <h2 class="text-lg font-semibold text-slate-100">"Add a guide"</h2>
                    <p class="mt-1 text-xs text-slate-500">
                        {format!("{GUIDE_ACCEPT_LABEL}. Only the text is kept, so scanned pages can't be used.")}
                    </p>
                    <div class="mt-4 grid gap-4 sm:grid-cols-3">
                        <label class="block sm:col-span-3">
                            <span class=LABEL>"File"</span>
                            <input id="ai-guide-file" type="file" class="block text-sm text-slate-300"
                                accept=".docx,.pdf,.txt,.md" node_ref=file_ref />
                        </label>
                        <label class="block sm:col-span-2">
                            <span class=LABEL>"Title (optional)"</span>
                            <input id="ai-guide-title" class=INPUT placeholder="The file name if left blank"
                                prop:value=move || new_title.get()
                                on:input=move |ev| new_title.set(event_target_value(&ev)) />
                        </label>
                        <label class="block">
                            <span class=LABEL>"Applies in"</span>
                            <select id="ai-guide-state" class=INPUT
                                on:change=move |ev| new_state.set(event_target_value(&ev))>
                                {state_options(String::new())}
                            </select>
                        </label>
                    </div>
                    <button type="button" class=format!("mt-4 {PRIMARY_BTN}")
                        prop:disabled=move || busy.get() on:click=upload>
                        "Upload"
                    </button>
                </section>
            }
        })
    };

    let edit_form = move |current: GuideUpdate| {
        let title = RwSignal::new(current.title.clone());
        let state = RwSignal::new(current.state.clone());
        let selected = current.state.clone();
        view! {
            <div class="mt-3 grid gap-3 sm:grid-cols-3">
                <label class="block sm:col-span-2">
                    <span class=LABEL>"Title"</span>
                    <input class=INPUT prop:value=move || title.get()
                        on:input=move |ev| title.set(event_target_value(&ev)) />
                </label>
                <label class="block">
                    <span class=LABEL>"Applies in"</span>
                    <select class=INPUT on:change=move |ev| state.set(event_target_value(&ev))>
                        {state_options(selected)}
                    </select>
                </label>
            </div>
            <div class="mt-3 flex flex-wrap gap-2">
                <button type="button" class=PRIMARY_BTN prop:disabled=move || busy.get()
                    on:click=move |_| save(GuideUpdate {
                        title: title.get_untracked(),
                        state: state.get_untracked(),
                        ..current.clone()
                    })>
                    "Save"
                </button>
                <button type="button" class=BTN on:click=move |_| editing.set(None)>"Cancel"</button>
            </div>
        }
    };

    let guide_card = move |guide: GuideDocument| {
        let as_update = GuideUpdate {
            id: guide.id.clone(),
            title: guide.title.clone(),
            state: guide.state.clone(),
            archived: guide.archived,
        };
        let toggled = GuideUpdate {
            archived: !guide.archived,
            ..as_update.clone()
        };
        let id = guide.id.clone();
        let is_editing = move || editing.with(|e| e.as_ref().is_some_and(|e| e.id == id));
        let open_edit = as_update.clone();
        let (status, tone) = if guide.archived {
            ("Archived, not used", "text-slate-400")
        } else {
            ("In use", "text-emerald-300")
        };
        let archived = guide.archived;
        view! {
            <li class=PANEL>
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <h3 class="font-semibold text-slate-100">{guide.title.clone()}</h3>
                    <span class=format!("text-xs font-medium {tone}")>{status}</span>
                </div>
                <dl class="mt-2 grid gap-1 text-xs text-slate-500">
                    <div>"Applies in: " {state_label(&guide.state)}</div>
                    <div>{format!("File: {} \u{b7} {} characters of text", guide.file_name, guide.chars)}</div>
                    <div>"Uploaded by " {guide.uploaded_by_name.clone()} " \u{b7} last changed " {guide.updated_at.clone()}</div>
                </dl>
                {move || {
                    if !can_edit {
                        return None;
                    }
                    Some(if is_editing() {
                        editing.get().map(edit_form).into_any()
                    } else {
                        let open_edit = open_edit.clone();
                        let toggled = toggled.clone();
                        view! {
                            <div class="mt-3 flex flex-wrap gap-2">
                                <button type="button" class=BTN on:click=move |_| editing.set(Some(open_edit.clone()))>"Edit"</button>
                                <button type="button" class=BTN prop:disabled=move || busy.get()
                                    on:click=move |_| save(toggled.clone())>
                                    {if archived { "Use again" } else { "Stop using" }}
                                </button>
                            </div>
                        }
                        .into_any()
                    })
                }}
            </li>
        }
    };

    view! {
        <div class="space-y-5">
            <p class="max-w-3xl text-sm text-slate-400">
                "Guides the organization has written, such as a court guide or resources for parents. When the AI writes recommended next steps, it reads the guides for the case's state and those for all states, and cites the parts it relies on. A step it takes from a guide must also cite the case records that show the guide applies. Every step still needs approval by the right reviewer."
            </p>
            <Show when=move || !error.get().is_empty()>
                <p role="alert" class="rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-2 text-sm text-rose-300">{move || error.get()}</p>
            </Show>
            <Show when=move || !notice.get().is_empty()>
                <p role="status" class="rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-3 py-2 text-sm text-emerald-300">{move || notice.get()}</p>
            </Show>
            {upload_form}
            {move || match guides.get() {
                None => view! { <p class="text-sm text-slate-500">"Loading\u{2026}"</p> }.into_any(),
                Some(list) if list.is_empty() => view! {
                    <p class=PANEL>"No guides yet. Until some are added, the recommended next steps rely on the case records alone."</p>
                }.into_any(),
                Some(list) => view! {
                    <ul class="space-y-3">{list.into_iter().map(guide_card).collect_view()}</ul>
                }.into_any(),
            }}
        </div>
    }
}
