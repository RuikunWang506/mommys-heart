use leptos::prelude::*;

use super::section_card;
use crate::components::design::{HINT, MUTED};
use crate::helpers::format::date_long;
use crate::server_fns::closing_notes::{ClosingNote, NoteState, ServiceKind};

fn or_none(value: &str) -> String {
    if value.trim().is_empty() {
        "Not recorded".to_string()
    } else {
        value.trim().to_string()
    }
}

fn rows(items: Vec<(&'static str, String)>) -> AnyView {
    view! {
        <dl class="grid gap-x-5 gap-y-3 text-[15px] sm:grid-cols-2">
            {items
                .into_iter()
                .map(|(label, value)| view! {
                    <div><dt class=HINT>{label}</dt><dd class="whitespace-pre-line font-semibold">{value}</dd></div>
                })
                .collect_view()}
        </dl>
    }
    .into_any()
}

pub(super) fn content_cards(note: &ClosingNote) -> AnyView {
    let c = &note.content;
    let mut outcome = vec![
        (
            "Outcome",
            note.outcome
                .map(|o| format!("{}. {}", o.label(), o.description()))
                .unwrap_or_else(|| "Not chosen yet".to_string()),
        ),
        ("Reason for intake", or_none(&c.reason_for_intake)),
    ];
    if note.state == NoteState::Finalized {
        if !c.client_reason.trim().is_empty() {
            outcome.push(("Reason the client sees", or_none(&c.client_reason)));
        }
    } else if note.declining() || !c.client_reason.trim().is_empty() {
        outcome.push((
            "Reason for the client if the case is declined",
            or_none(&c.client_reason),
        ));
    }

    let provided: Vec<_> = c.services.iter().filter(|s| s.provided).cloned().collect();
    let services = if provided.is_empty() {
        view! { <p class=format!("{MUTED} text-[14.5px]")>"No services marked as provided."</p> }
            .into_any()
    } else {
        let scope = c.legal_scope;
        view! {
            <ul class="flex flex-col gap-3">
                {provided
                    .into_iter()
                    .map(|s| {
                        let mut title = s.kind.label().to_string();
                        if let (ServiceKind::Legal, Some(scope)) = (s.kind, scope) {
                            title = format!("{title} ({})", scope.label().to_lowercase());
                        }
                        let status = s.status.map(|st| st.label()).unwrap_or("No status");
                        view! {
                            <li class="border-t border-sand-300 pt-3 first:border-t-0 first:pt-0">
                                <p class="font-bold">{title}</p>
                                <p class="mt-0.5 whitespace-pre-line">{or_none(&s.what)}</p>
                                <p class=format!("{MUTED} mt-0.5 text-[13.5px]")>
                                    {format!("{} \u{b7} {status}", if s.dates.trim().is_empty() { "No dates" } else { s.dates.trim() })}
                                </p>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };

    let mut safety = vec![(
        "Immediate safety concerns at closure",
        match c.safety_concern {
            Some(true) => "Yes".to_string(),
            Some(false) => "No".to_string(),
            None => "Not recorded".to_string(),
        },
    )];
    if c.safety_concern == Some(true) {
        safety.push(("What was done", or_none(&c.safety_action)));
    }

    let contact = vec![
        (
            "Date",
            if c.contact_date.is_empty() {
                "Not recorded".to_string()
            } else {
                date_long(&c.contact_date)
            },
        ),
        (
            "Method",
            c.contact_method
                .map(|m| m.label().to_string())
                .unwrap_or_else(|| "Not recorded".to_string()),
        ),
        ("Staff member", or_none(&c.contact_staff)),
        (
            "Told how to contact us again",
            match c.told_how_to_return {
                Some(true) => "Yes",
                Some(false) => "No",
                None => "Not recorded",
            }
            .to_string(),
        ),
    ];

    let pending = if c.pending.is_empty() {
        view! { <p class=format!("{MUTED} text-[14.5px]")>"Nothing pending."</p> }.into_any()
    } else {
        view! {
            <ul class="flex list-disc flex-col gap-1.5 pl-[22px]">
                {c.pending
                    .iter()
                    .map(|p| {
                        let mut extra = Vec::new();
                        if !p.date.is_empty() {
                            extra.push(date_long(&p.date));
                        }
                        if let Some(r) = p.responsible {
                            extra.push(r.label().to_string());
                        }
                        let line = if extra.is_empty() {
                            p.item.clone()
                        } else {
                            format!("{} ({})", p.item, extra.join(", "))
                        };
                        view! { <li>{line}</li> }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };

    view! {
        {section_card("outcome", rows(outcome))}
        {section_card("services", services)}
        {section_card("safety", rows(safety))}
        {section_card("contact", rows(contact))}
        {section_card("pending", pending)}
    }
    .into_any()
}
