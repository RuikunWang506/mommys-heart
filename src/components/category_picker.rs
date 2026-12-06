//! The shared category controls: the general picker every classification list
//! uses, and the rule-driven groups that sit above it.
//!
//! Before this existed the contact editor, the outreach panel and the mail
//! campaign filters each rendered their own flat checkbox list, so they drifted
//! apart. One component keeps them consistent and gives the taxonomy's parent
//! headings and stored order a single place to be honoured.

use leptos::prelude::*;

use crate::server_fns::contact_directory::ContactCategory;
use crate::server_fns::contact_rules::RuleGroup;

/// Add or remove an id, leaving the rest of the selection untouched.
pub fn toggle_id(ids: &mut Vec<String>, id: &str, checked: bool) {
    if checked {
        if !ids.iter().any(|selected| selected == id) {
            ids.push(id.to_string());
        }
    } else {
        ids.retain(|selected| selected != id);
    }
}

/// Whether a category belongs in a list narrowed to `query`: an empty query
/// keeps everything, otherwise the text is matched anywhere in the label,
/// ignoring case, so "legal" keeps "Legal / Family Law" and
/// "Programs / Legal Services".
pub fn matches_category_query(label: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || label.to_lowercase().contains(&query)
}

/// The text beside a category's checkbox in the picker.
///
/// A top-level category heads its own section and is also the first checkbox
/// in it, which read as the same name listed twice ("LEGAL" then "Legal"), so
/// it says what ticking it does:
///
/// - Filing a contact, it files them under the category itself with no
///   particular subcategory: "Legal (general)".
/// - Filtering, it matches everyone under the category, because filing someone
///   under a subcategory files them under its parent too: "Legal (all)".
pub fn picker_item_label(category: &ContactCategory, filtering: bool) -> String {
    if !category.parent_name.is_empty() {
        category.name.clone()
    } else if filtering {
        format!("{} (all)", category.name)
    } else {
        format!("{} (general)", category.name)
    }
}

/// The text box that narrows a long category list as you type.
#[component]
pub fn CategoryQueryInput(query: RwSignal<String>) -> impl IntoView {
    view! {
        <input
            type="search"
            class="mb-2 w-full rounded-lg border border-slate-800 bg-slate-950 px-3 py-1.5 text-xs text-slate-200 placeholder:text-slate-500 focus:border-primary-500 focus:outline-none"
            placeholder="Find a category…"
            aria-label="Find a category"
            prop:value=move || query.get()
            on:input=move |event| query.set(event_target_value(&event))
        />
    }
}

/// Categories grouped under their parent, in the taxonomy's stored order.
///
/// `hidden` drops the categories a rule group already offers, so a vendor
/// subcategory is not presented twice on the same form.
#[component]
pub fn CategoryPicker(
    categories: Signal<Vec<ContactCategory>>,
    selected: RwSignal<Vec<String>>,
    /// Category ids to leave out, because a rule group covers them.
    #[prop(into, optional)]
    hidden: Signal<Vec<String>>,
    #[prop(optional)] class: &'static str,
    /// The picker narrows a list rather than filing a contact, so a top-level
    /// category stands for everyone under it.
    #[prop(optional)]
    filtering: bool,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let sections = move || {
        let hidden = hidden.get();
        let all = categories.get();
        let query = query.get();
        // Read without tracking, so ticking a box does not rebuild the list.
        let chosen = selected.get_untracked();
        // `list_categories` returns each root immediately before its own
        // children, already ordered, so one pass preserves the arrangement.
        // A root heads the section it belongs to and stays selectable within
        // it, rather than being stranded under a repeated "Top level".
        let mut sections: Vec<(String, Vec<ContactCategory>)> = Vec::new();
        for category in all {
            if hidden.iter().any(|id| id == &category.id) {
                continue;
            }
            // A ticked category stays in view while the list is narrowed, so
            // what is selected is never hidden.
            if !chosen.contains(&category.id)
                && !matches_category_query(&category.label(), &query)
            {
                continue;
            }
            let heading = if category.parent_name.is_empty() {
                category.name.clone()
            } else {
                category.parent_name.clone()
            };
            match sections.last_mut() {
                Some((existing, items)) if existing == &heading => items.push(category),
                _ => sections.push((heading, vec![category])),
            }
        }
        sections
    };

    view! {
        <div>
            <CategoryQueryInput query=query />
            <div class=move || format!("max-h-64 overflow-y-auto rounded-lg border border-slate-800 bg-slate-950 p-2 {class}")>
                <Show when=move || sections().is_empty()>
                    <p class="px-2 py-1 text-xs text-slate-500">"No categories match."</p>
                </Show>
                {move || sections()
                    .into_iter()
                    .map(|(heading, items)| {
                        let label = if heading.is_empty() {
                            "Other".to_string()
                        } else {
                            heading
                        };
                        view! {
                            <div class="mb-2 last:mb-0">
                                <p class="px-2 py-1 text-[0.65rem] font-semibold uppercase tracking-wide text-slate-500">
                                    {label}
                                </p>
                                {items
                                    .into_iter()
                                    .map(|category| {
                                        let id = category.id.clone();
                                        let checked_id = id.clone();
                                        let item_label = picker_item_label(&category, filtering);
                                        view! {
                                            <label class="flex cursor-pointer items-start gap-2 rounded-md px-2 py-1.5 text-xs text-slate-300 hover:bg-slate-800">
                                                <input
                                                    type="checkbox"
                                                    class="mt-0.5 accent-primary-500"
                                                    prop:checked=move || selected.get().contains(&checked_id)
                                                    on:change=move |event| {
                                                        let checked = event_target_checked(&event);
                                                        selected.update(|ids| toggle_id(ids, &id, checked));
                                                    }
                                                />
                                                <span>{item_label}</span>
                                            </label>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

/// The category groups a rule offers for the current selection.
///
/// A group capped at one choice renders as radio buttons, which is what makes
/// "one location only" obvious before the server has to say so. Everything else
/// is a checkbox grid.
#[component]
pub fn RuleGroupSelector(
    groups: Signal<Vec<RuleGroup>>,
    selected: RwSignal<Vec<String>>,
) -> impl IntoView {
    view! {
        <Show when=move || !groups.get().is_empty()>
            <div class="space-y-3">
                {move || groups
                    .get()
                    .into_iter()
                    .map(|group| {
                        let single = group.is_single_select();
                        let limit = group.limit_label();
                        let group_name = format!("rule-group-{}", group.id);
                        let option_ids: Vec<String> = group
                            .options
                            .iter()
                            .map(|option| option.category_id.clone())
                            .collect();
                        view! {
                            <fieldset class="rounded-lg border border-primary-500/30 bg-primary-500/5 p-3">
                                <legend class="px-1 text-xs font-semibold text-primary-300">
                                    {group.label.clone()}
                                    <span class="ml-2 font-normal text-slate-500">{limit}</span>
                                </legend>
                                <Show when={
                                    let help = group.help_text.clone();
                                    move || !help.is_empty()
                                }>
                                    <p class="mb-2 px-1 text-xs text-slate-500">
                                        {group.help_text.clone()}
                                    </p>
                                </Show>
                                <div class="grid gap-x-3 sm:grid-cols-2">
                                    {group
                                        .options
                                        .iter()
                                        .map(|option| {
                                            let id = option.category_id.clone();
                                            let checked_id = id.clone();
                                            let siblings = option_ids.clone();
                                            view! {
                                                <label class="flex cursor-pointer items-start gap-2 rounded-md px-2 py-1.5 text-xs text-slate-300 hover:bg-slate-800">
                                                    <input
                                                        type=if single { "radio" } else { "checkbox" }
                                                        name=group_name.clone()
                                                        class="mt-0.5 accent-primary-500"
                                                        prop:checked=move || selected.get().contains(&checked_id)
                                                        on:change=move |event| {
                                                            let checked = event_target_checked(&event);
                                                            selected.update(|ids| {
                                                                // A single-select replaces its siblings, so the
                                                                // limit cannot be broken from the form at all.
                                                                if single && checked {
                                                                    ids.retain(|selected| !siblings.contains(selected));
                                                                }
                                                                toggle_id(ids, &id, checked);
                                                            });
                                                        }
                                                    />
                                                    <span>{option.category_name.clone()}</span>
                                                </label>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            </fieldset>
                        }
                    })
                    .collect_view()}
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::{matches_category_query, picker_item_label};
    use crate::server_fns::contact_directory::ContactCategory;

    fn category(name: &str, parent_name: &str) -> ContactCategory {
        ContactCategory {
            id: format!("cc-{name}"),
            name: name.to_string(),
            parent_id: (!parent_name.is_empty()).then(|| format!("cc-{parent_name}")),
            parent_name: parent_name.to_string(),
        }
    }

    #[test]
    fn a_top_level_category_is_marked_general_under_its_own_heading() {
        assert_eq!(picker_item_label(&category("Legal", ""), false), "Legal (general)");
    }

    #[test]
    fn a_top_level_category_in_a_filter_stands_for_everyone_under_it() {
        assert_eq!(picker_item_label(&category("Legal", ""), true), "Legal (all)");
    }

    #[test]
    fn a_subcategory_keeps_its_own_name() {
        assert_eq!(picker_item_label(&category("Family Law", "Legal"), false), "Family Law");
        assert_eq!(picker_item_label(&category("Family Law", "Legal"), true), "Family Law");
    }

    #[test]
    fn empty_query_keeps_everything() {
        assert!(matches_category_query("Legal / Family Law", ""));
        assert!(matches_category_query("Legal / Family Law", "   "));
    }

    #[test]
    fn part_of_a_word_matches_anywhere_in_the_label_ignoring_case() {
        assert!(matches_category_query("Legal / Family Law", "legal"));
        assert!(matches_category_query("Programs / Legal Services", "LEGAL"));
        assert!(matches_category_query("Vendor / Hamptons Vendors", "hampton"));
        assert!(matches_category_query("Location / Palm Beach", " palm "));
    }

    #[test]
    fn unrelated_text_does_not_match() {
        assert!(!matches_category_query("Vendor / Caterers", "legal"));
    }
}
