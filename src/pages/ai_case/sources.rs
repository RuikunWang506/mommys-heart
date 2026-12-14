use leptos::prelude::*;
use leptos_router::components::A;

use super::{card, case_param, load_into, load_state, AiPageShell};
use crate::components::ai_case::{month_day, pill, plural, restricted_notice, when_long};
use crate::components::design::{icon, Icon, Tone};
use crate::server_fns::ai_case::{ai_sources, AiSourceList, SourceKind, SourceUsage};

const REC: &str = "flex flex-wrap justify-between gap-x-4 gap-y-1 border-t border-sand-300 py-2.5 first:border-t-0";
const META: &str = "flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[13.5px] text-slate-500";
const OPEN_LINK: &str =
    "font-semibold text-primary-300 underline underline-offset-[3px] hover:text-primary-800";
const GROUPS: [(&str, &[SourceKind]); 7] = [
    ("Case notes", &[SourceKind::Note, SourceKind::LegacyNote]),
    ("People on this case", &[SourceKind::People]),
    (
        "Case records",
        &[
            SourceKind::CaseInfo,
            SourceKind::StatusHistory,
            SourceKind::Task,
        ],
    ),
    ("Intake answers", &[SourceKind::Intake]),
    ("Legal memos", &[SourceKind::LegalMemo]),
    ("Uploaded documents", &[SourceKind::Document]),
    ("Next-steps guide", &[SourceKind::Guide]),
];

fn open_href(case_id: &str, usage: &SourceUsage) -> Option<String> {
    let id = &usage.record.record_id;
    match usage.record.kind {
        SourceKind::Note | SourceKind::LegacyNote if !id.is_empty() => {
            Some(format!("/cases/{case_id}/notes/{id}"))
        }
        SourceKind::Intake => Some(format!("/cases/{case_id}/intake")),
        SourceKind::LegalMemo if !id.is_empty() => {
            Some(format!("/cases/{case_id}/legal-memos/{id}"))
        }
        SourceKind::Document if !id.is_empty() => Some(format!(
            "/api/cases/{case_id}/documents/download?path={}",
            crate::helpers::format::encode_query(id)
        )),
        SourceKind::Guide => Some("/ai-guide".to_string()),
        _ => None,
    }
}

fn record_row(case_id: &str, usage: SourceUsage) -> AnyView {
    let version = if !usage.record.version_label.is_empty() {
        usage.record.version_label.clone()
    } else if !usage.record.as_of.is_empty() {
        format!("As of {}", month_day(&usage.record.as_of))
    } else {
        String::new()
    };
    let used_by = match (usage.in_summary, usage.in_plan) {
        (true, true) => None,
        (true, false) => Some("Summary only"),
        _ => Some("Plan only"),
    };
    let href = open_href(case_id, &usage);
    let label = usage.record.label.clone();
    view! {
        <li class=REC>
            <span>{label.clone()}</span>
            <span class=META>
                {used_by.map(|u| pill(u, Tone::Sand, None))}
                {(!version.is_empty()).then(|| view! { <span>{version.clone()}</span> })}
                {href.map(|href| view! {
                    {(!version.is_empty()).then_some(view! { <span aria-hidden="true">"\u{b7}"</span> })}
                    {if href.starts_with("/api/") {
                        // A file download, not a page in the app.
                        view! { <a href=href class=OPEN_LINK rel="external" aria-label=format!("Download {label}")>"Download"</a> }.into_any()
                    } else {
                        view! { <A href=href attr:class=OPEN_LINK attr:aria-label=format!("Open {label}")>"Open"</A> }.into_any()
                    }}
                })}
            </span>
        </li>
    }
    .into_any()
}

fn sources_view(case_id: &str, list: AiSourceList) -> AnyView {
    if list.summary_version.is_none() && list.plan_version.is_none() {
        return view! { <p class="text-slate-500">"No AI summary or plan has been generated for this case yet, so no records have been used."</p> }.into_any();
    }
    let total: usize = list.groups.iter().map(|g| g.records.len()).sum();
    let all_both = list
        .groups
        .iter()
        .all(|g| g.records.iter().all(|r| r.in_summary && r.in_plan));
    let read_documents = list
        .groups
        .iter()
        .any(|g| g.kind == SourceKind::Document && !g.records.is_empty());
    let groups = GROUPS
        .iter()
        .filter_map(|(title, kinds)| {
            let records: Vec<SourceUsage> = kinds
                .iter()
                .flat_map(|kind| {
                    list.groups
                        .iter()
                        .filter(move |g| g.kind == *kind)
                        .flat_map(|g| g.records.iter().cloned())
                })
                .collect();
            if records.is_empty() {
                return None;
            }
            let count = records.len();
            let rows = records.into_iter().map(|r| record_row(case_id, r)).collect_view();
            Some(view! {
                <div class="mt-4">
                    <h3 class="flex items-center gap-2 font-sans text-[15px] font-bold">
                        {*title}
                        {pill(count.to_string(), Tone::Sand, None)}
                    </h3>
                    <ul class="mt-1">{rows}</ul>
                </div>
            })
        })
        .collect_view();
    let folders = list
        .folders_not_connected
        .iter()
        .map(|f| {
            view! {
                <li class=REC>
                    <span>{format!("{f} folder")}</span>
                    {pill("Not read", Tone::Sand, None)}
                </li>
            }
        })
        .collect_view();
    let drafts = (list.draft_notes > 0).then(|| {
        view! {
            <li class=REC>
                <span>{plural(list.draft_notes, "draft case note", "draft case notes")}</span>
                <span class=META>"Drafts are never used"</span>
            </li>
        }
    });
    let privacy =
        view! { <p class="mt-2 text-[13.5px] text-slate-500">{list.privacy_note.clone()}</p> };
    view! {
        {(!read_documents && list.restricted_message.is_empty()).then(|| view! {
            <section
                aria-labelledby="sharepoint-heading"
                class="flex items-start gap-3.5 rounded-card border border-caution-300 bg-caution-50 px-5 py-[18px]"
            >
                <span aria-hidden="true" class="inline-flex h-[42px] w-[42px] flex-none items-center justify-center rounded-xl bg-primary-100 text-primary-600">
                    {icon(Icon::FolderOff, "h-5 w-5")}
                </span>
                <div>
                    <h2 id="sharepoint-heading" class="font-sans text-[16.5px] font-bold text-caution-800">
                        "No uploaded documents were used"
                    </h2>
                    <p class="mt-0.5 text-[#5b4a2c]">
                        "The text of Word, PDF and text files in the case's Documents is read, newest first, up to 8 files. None were used for this version: there were none with readable text, or it was made before documents were read. Scanned images aren't read."
                    </p>
                </div>
            </section>
        })}
        {if list.restricted_message.is_empty() {
            card(
                "used-heading",
                format!("Records used ({total})"),
                all_both.then(|| pill("Used by both sections", Tone::Green, None)),
                view! { {privacy} {groups} }.into_any(),
            )
        } else {
            card(
                "used-heading",
                "Records used".to_string(),
                None,
                view! { {privacy} <div class="mt-3.5">{restricted_notice(&list.restricted_message)}</div> }.into_any(),
            )
        }}
        {card(
            "unused-heading",
            "Not used".to_string(),
            None,
            view! { <ul class="mt-2">{drafts}{folders}</ul> }.into_any(),
        )}
    }
    .into_any()
}

#[component]
pub fn AiSourcesPage() -> impl IntoView {
    let case_id = case_param();
    let data = RwSignal::new(None::<Result<AiSourceList, String>>);
    load_into(case_id, data, ai_sources);
    let intro = Signal::derive(move || match data.get() {
        Some(Ok(list)) if list.summary_version.is_some() || list.plan_version.is_some() => {
            let part = |name: &str, v: Option<i32>| v.map(|v| format!("{name} (version {v})"));
            let used = [
                part("AI Case Summary", list.summary_version),
                part("AI Recommended Next Steps", list.plan_version),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" and ");
            let generated = if list.generated_at.is_empty() {
                String::new()
            } else {
                format!(" Generated {}.", when_long(&list.generated_at))
            };
            format!("Exactly which records the current {used} used.{generated}")
        }
        _ => "Exactly which records the current AI sections used.".to_string(),
    });
    let body = StoredValue::new(load_state(data, "Loading sources\u{2026}", move |list| {
        view! { <div class="flex flex-col gap-6">{sources_view(&case_id.get_untracked(), list)}</div> }.into_any()
    }));
    view! {
        <AiPageShell title="Sources" intro=intro case_id=case_id badge="AI-generated" narrow=true>
            {move || body.with_value(|b| b())}
        </AiPageShell>
    }
}
