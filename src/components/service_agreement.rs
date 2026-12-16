use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::design::{CARD, CARD_PAD};
use crate::server_fns::case_contacts::{case_client_signup, ClientSignup};

#[component]
pub fn ServiceAgreementSigned(case_id: String) -> impl IntoView {
    let signup = RwSignal::new(None::<ClientSignup>);
    let pdf_href = format!(
        "/api/cases/{}/service-agreement.pdf",
        crate::helpers::format::encode_query(&case_id)
    );
    spawn_local(async move {
        if let Ok(found) = case_client_signup(case_id).await {
            let _ = signup.try_set(found);
        }
    });
    move || {
        signup.get().map(|s| {
            let by = (!s.signature_name.is_empty()).then(|| format!(" by {}", s.signature_name));
            view! {
                <section class=format!("{CARD} {CARD_PAD}") aria-label="Service agreement">
                    <h3 class="text-sm font-semibold text-slate-200">"Service agreement"</h3>
                    <p class="mt-1 text-sm text-slate-300">"Signed online " {s.signed_at} {by}</p>
                    {s.can_download.then(|| view! {
                        <a
                            href=pdf_href.clone()
                            download="service-agreement.pdf"
                            class="mt-1 inline-block text-sm font-semibold text-primary-300 underline-offset-2 hover:underline"
                        >
                            "Download the signed agreement (PDF)"
                        </a>
                    })}
                </section>
            }
        })
    }
}
