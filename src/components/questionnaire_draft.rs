use std::collections::BTreeMap;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::server_fns::case_properties;
use crate::server_fns::err_text;

const AUTOSAVE_DELAY: Duration = Duration::from_millis(1500);
const RETRY_DELAY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
pub(crate) struct DraftSaver {
    case_id: StoredValue<String>,
    slug: &'static str,
    answers: RwSignal<BTreeMap<String, String>>,
    submitting: RwSignal<bool>,
    pub(crate) generation: RwSignal<u32>,
    pub(crate) saving: RwSignal<bool>,
    pub(crate) dirty: RwSignal<bool>,
    pub(crate) status: RwSignal<String>,
}

impl DraftSaver {
    pub(crate) fn new(
        case_id: StoredValue<String>,
        slug: &'static str,
        answers: RwSignal<BTreeMap<String, String>>,
        submitting: RwSignal<bool>,
    ) -> Self {
        Self {
            case_id,
            slug,
            answers,
            submitting,
            generation: RwSignal::new(0),
            saving: RwSignal::new(false),
            dirty: RwSignal::new(false),
            status: RwSignal::new(String::new()),
        }
    }

    pub(crate) fn schedule(self) {
        self.dirty.set(true);
        self.generation.update(|value| *value += 1);
        let generation = self.generation.get_untracked();
        set_timeout(move || self.save(generation, false), AUTOSAVE_DELAY);
    }

    fn save(self, generation: u32, is_retry: bool) {
        if self.generation.try_get_untracked() != Some(generation)
            || self.saving.get_untracked()
            || self.submitting.get_untracked()
        {
            return;
        }
        let Some(current) = self.answers.try_get_untracked() else {
            return;
        };
        self.saving.set(true);
        self.status.set("Saving\u{2026}".to_string());
        spawn_local(async move {
            let result = case_properties::save_questionnaire_draft(
                self.case_id.get_value(),
                self.slug.to_string(),
                current,
            )
            .await;
            let _ = self.saving.try_set(false);
            let latest = self.generation.try_get_untracked();
            match result {
                Ok(()) => {
                    if latest == Some(generation) {
                        let _ = self.dirty.try_set(false);
                    }
                    let _ = self.status.try_set("Saved".to_string());
                }
                Err(e) => {
                    let _ = self.status.try_set(format!("Not saved: {}", err_text(e)));
                    if !is_retry && latest == Some(generation) {
                        set_timeout(move || self.save(generation, true), RETRY_DELAY);
                    }
                }
            }
            if let Some(latest) = latest {
                if latest != generation {
                    self.save(latest, false);
                }
            }
        });
    }

    pub(crate) fn flush_on_leave(self) {
        if self.dirty.try_get_untracked() != Some(true)
            || self.submitting.try_get_untracked() != Some(false)
        {
            return;
        }
        let (Some(answers), Some(case_id)) =
            (self.answers.try_get_untracked(), self.case_id.try_get_value())
        else {
            return;
        };
        let slug = self.slug.to_string();
        spawn_local(async move {
            let _ = case_properties::save_questionnaire_draft(case_id, slug, answers).await;
        });
    }
}

