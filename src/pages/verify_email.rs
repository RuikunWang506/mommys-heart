use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;

use crate::components::design::{icon, Icon, BTN_PRIMARY, ERRMSG, FIELD, HINT, INPUT, LBL, SAVED};
use crate::pages::case_signup::{
    forget_application, load_draft, now_label, remember_sent, ApplyChrome, ApplyStepper,
    NoEmailNote, SentReceipt,
};
use crate::server_fns::{auth, err_text};
use crate::state::AppState;

const LINK: &str = "text-primary-300 underline underline-offset-[3px] hover:text-primary-800";

#[component]
pub fn CaseSignupVerifyPage() -> impl IntoView {
    let state = expect_context::<AppState>();
    let navigate = use_navigate();

    let code = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let info = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let email = RwSignal::new(String::new());

    Effect::new(move |_| {
        if let Some(draft) = load_draft() {
            email.set(draft.details.email.trim().to_lowercase());
        }
    });

    let submit = move || {
        if pending.get_untracked() {
            return;
        }
        let navigate = navigate.clone();
        let code = code.get_untracked();
        pending.set(true);
        spawn_local(async move {
            match state.verify_registration(&code).await {
                Ok(()) => {
                    remember_sent(&SentReceipt {
                        email: email.get_untracked(),
                        sent_at: now_label(),
                    });
                    forget_application();
                    navigate("/case-signup/sent", Default::default());
                }
                Err(message) => {
                    error.set(message);
                    pending.set(false);
                }
            }
        });
    };

    let resend = move |_| {
        info.set(String::new());
        error.set(String::new());
        spawn_local(async move {
            match auth::resend_registration_code().await.map_err(err_text) {
                Ok(()) => info.set("We sent a new code to your email.".into()),
                Err(message) => error.set(message),
            }
        });
    };

    let has_error = move || !error.with(String::is_empty);
    let input_class = move || {
        let base = format!(
            "{INPUT} min-h-14 max-w-full text-center !text-[26px] tracking-[.4em] sm:max-w-[240px]"
        );
        if has_error() {
            base.replace("border border-sand-500", "border-2 border-danger-600")
                .replace("focus:border-primary-600", "focus:border-danger-600")
                .replace("bg-white", "bg-danger-50")
        } else {
            base
        }
    };

    view! {
        <ApplyChrome>
            <ApplyStepper current=3 />
            <form
                class="flex max-w-[560px] flex-col gap-3.5"
                on:submit=move |event| {
                    event.prevent_default();
                    submit();
                }
            >
                <span class="inline-flex h-[52px] w-[52px] items-center justify-center rounded-full bg-peach-100 text-primary-600">
                    {icon(Icon::Mail, "h-6 w-6")}
                </span>
                <h1 class="font-serif text-[27px] font-semibold leading-[1.15] sm:text-[34px]">
                    "Verify your email"
                </h1>
                <p>
                    {move || {
                        let email = email.get();
                        if email.is_empty() {
                            view! { "We sent a code to your email." }.into_any()
                        } else {
                            view! { "We sent a code to " <strong>{email}</strong> "." }.into_any()
                        }
                    }}
                    " Enter it below to finish your application."
                </p>
                <div class=FIELD>
                    <label class=LBL for="verify-code">"6-digit code"</label>
                    <input
                        id="verify-code"
                        class=input_class
                        type="text"
                        inputmode="numeric"
                        autocomplete="one-time-code"
                        maxlength="6"
                        aria-invalid=move || has_error().then_some("true")
                        aria-describedby=move || {
                            if has_error() { "verify-code-h verify-code-e" } else { "verify-code-h" }
                        }
                        prop:value=move || code.get()
                        on:input=move |event| code.set(event_target_value(&event))
                    />
                    <span id="verify-code-h" class=HINT>"The code expires in 10 minutes."</span>
                    <Show when=has_error>
                        <p id="verify-code-e" class=ERRMSG>
                            {icon(Icon::Warning, "mt-[3px] h-4 w-4 flex-none")}
                            {move || error.get()}
                        </p>
                    </Show>
                </div>
                <button
                    type="submit"
                    class=format!("{BTN_PRIMARY} min-h-12 w-full sm:min-h-10 sm:w-auto sm:self-start")
                    prop:disabled=move || pending.get()
                >
                    "Verify and send"
                    {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
                </button>
                <Show when=move || !info.get().is_empty()>
                    <p role="status" class=SAVED>
                        {icon(Icon::Check, "h-4 w-4 flex-none")}
                        {move || info.get()}
                    </p>
                </Show>
                <p class="text-[13.5px]">
                    "Didn't get it? Check your spam folder, or "
                    <button type="button" class=format!("{LINK} cursor-pointer") on:click=resend>
                        "resend the code"
                    </button>
                    "."
                </p>
                <p class="text-[13.5px]">
                    "Wrong email? "
                    <A href="/case-signup/details" attr:class=LINK>"Go back"</A>
                    " and fix it. Nothing you typed is lost."
                </p>
            </form>
            <NoEmailNote />
        </ApplyChrome>
    }
}
