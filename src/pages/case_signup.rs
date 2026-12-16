use leptos::prelude::*;
#[cfg(feature = "hydrate")]
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use serde::{Deserialize, Serialize};

use crate::components::design::{
    icon, StatusPill, Tone, Icon, BTN, BTN_PRIMARY, ERRMSG, FIELD, HINT, INPUT, LBL,
};
use crate::helpers::client_details::{
    ClientAgreementDetails, DetailsField, FieldError, HEARD_ABOUT_OPTIONS, MAX_EMAIL_CHARS,
    MAX_MESSAGE_CHARS, MAX_NAME_CHARS, MAX_PHONE_CHARS, MAX_REFERRAL_DETAIL_CHARS, SERVICES_REQUESTED,
    SUPERVISED_VISITATION, SUPERVISED_VISITATION_NOTE,
};
use crate::helpers::terms::{
    CONSENT_CHECKBOX_LABEL, ELECTRONIC_CONSENT, ELECTRONIC_CONSENT_HEADING, ELECTRONIC_EXECUTION,
    ELECTRONIC_EXECUTION_HEADING, TERMS_ATTESTATION, TERMS_MINOR_NOTICE, TERMS_SECTIONS,
    TERMS_VERSION,
};
use crate::server_fns::auth::{MAX_PASSWORD_LENGTH, MIN_PASSWORD_LENGTH};
#[cfg(feature = "hydrate")]
use crate::server_fns::{auth, err_text};
use crate::server_fns::settings::org_public_phone;

#[cfg(feature = "hydrate")]
const ACCEPTED_KEY: &str = "case-signup-terms-accepted";
#[cfg(feature = "hydrate")]
const DRAFT_KEY: &str = "case-signup-draft";
#[cfg(feature = "hydrate")]
const SENT_KEY: &str = "case-signup-sent";

pub const ORG_SITE_URL: &str = "https://www.mommysheartinc.org";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SignupDraft {
    pub details: ClientAgreementDetails,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SentReceipt {
    pub email: String,
    pub sent_at: String,
}

#[cfg(feature = "hydrate")]
thread_local! {
    static PASSWORDS: std::cell::RefCell<(String, String)> = std::cell::RefCell::default();
}

#[cfg(feature = "hydrate")]
fn session_storage() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|window| window.session_storage().ok().flatten())
}

#[cfg(feature = "hydrate")]
fn read_json<T: for<'de> Deserialize<'de>>(key: &str) -> Option<T> {
    session_storage()
        .and_then(|storage| storage.get_item(key).ok().flatten())
        .and_then(|json| serde_json::from_str(&json).ok())
}

#[cfg(feature = "hydrate")]
fn write_json<T: Serialize>(key: &str, value: &T) {
    if let (Some(storage), Ok(json)) = (session_storage(), serde_json::to_string(value)) {
        let _ = storage.set_item(key, &json);
    }
}

fn remember_acceptance() {
    #[cfg(feature = "hydrate")]
    if let Some(storage) = session_storage() {
        let _ = storage.set_item(ACCEPTED_KEY, TERMS_VERSION);
    }
}

pub fn has_accepted() -> bool {
    #[cfg(feature = "hydrate")]
    {
        session_storage()
            .and_then(|storage| storage.get_item(ACCEPTED_KEY).ok().flatten())
            .is_some_and(|version| version == TERMS_VERSION)
    }
    #[cfg(not(feature = "hydrate"))]
    true
}

pub fn load_draft() -> Option<SignupDraft> {
    #[cfg(feature = "hydrate")]
    {
        read_json(DRAFT_KEY)
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

fn save_draft(draft: &SignupDraft) {
    #[cfg(feature = "hydrate")]
    write_json(DRAFT_KEY, draft);
    #[cfg(not(feature = "hydrate"))]
    let _ = draft;
}

fn load_passwords() -> (String, String) {
    #[cfg(feature = "hydrate")]
    {
        PASSWORDS.with(|passwords| passwords.borrow().clone())
    }
    #[cfg(not(feature = "hydrate"))]
    Default::default()
}

fn save_passwords(password: String, confirmation: String) {
    #[cfg(feature = "hydrate")]
    PASSWORDS.with(|passwords| *passwords.borrow_mut() = (password, confirmation));
    #[cfg(not(feature = "hydrate"))]
    let _ = (password, confirmation);
}

pub fn forget_application() {
    save_passwords(String::new(), String::new());
    #[cfg(feature = "hydrate")]
    if let Some(storage) = session_storage() {
        let _ = storage.remove_item(ACCEPTED_KEY);
        let _ = storage.remove_item(DRAFT_KEY);
    }
}

pub fn remember_sent(receipt: &SentReceipt) {
    #[cfg(feature = "hydrate")]
    write_json(SENT_KEY, receipt);
    #[cfg(not(feature = "hydrate"))]
    let _ = receipt;
}

fn take_sent() -> Option<SentReceipt> {
    #[cfg(feature = "hydrate")]
    {
        let receipt = read_json(SENT_KEY);
        if let Some(storage) = session_storage() {
            let _ = storage.remove_item(SENT_KEY);
        }
        receipt
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

pub fn now_label() -> String {
    #[cfg(feature = "hydrate")]
    {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let now = js_sys::Date::new_0();
        let hours = now.get_hours();
        let (hour, meridiem) = match hours {
            0 => (12, "AM"),
            1..=11 => (hours, "AM"),
            12 => (12, "PM"),
            _ => (hours - 12, "PM"),
        };
        format!(
            "{} {}, {} at {}:{:02} {}",
            MONTHS[now.get_month() as usize % 12],
            now.get_date(),
            now.get_full_year(),
            hour,
            now.get_minutes(),
            meridiem
        )
    }
    #[cfg(not(feature = "hydrate"))]
    String::new()
}

fn details_open(event: &leptos::ev::Event) -> bool {
    #[cfg(feature = "hydrate")]
    {
        event
            .target()
            .and_then(|target| js_sys::Reflect::get(&target, &wasm_bindgen::JsValue::from_str("open")).ok())
            .and_then(|open| open.as_bool())
            .unwrap_or(false)
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = event;
        false
    }
}

fn focus_element(id: &str) {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        if let Some(element) = document()
            .get_element_by_id(id)
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = id;
}

#[derive(Clone, Copy)]
struct OrgPhone(Resource<Option<String>>);

#[component]
fn OrgPhoneText(
    with_phone: fn(String) -> AnyView,
    without_phone: fn() -> AnyView,
) -> impl IntoView {
    let OrgPhone(phone) = expect_context::<OrgPhone>();
    view! {
        <Suspense fallback=|| ()>
            {move || {
                phone
                    .get()
                    .map(|phone| match phone {
                        Some(phone) => with_phone(phone),
                        None => without_phone(),
                    })
            }}
        </Suspense>
    }
}

#[component]
pub fn ApplyChrome(#[prop(optional)] narrow: bool, children: Children) -> impl IntoView {
    let phone = Resource::new(|| (), |_| async { org_public_phone().await.ok().flatten() });
    provide_context(OrgPhone(phone));
    let width = if narrow { "sm:max-w-[760px]" } else { "sm:max-w-[900px]" };
    view! {
        <div class="apply-page min-h-screen bg-slate-950 text-[15.5px] leading-[1.55] text-slate-200">
            <header class="border-b border-slate-800 bg-white">
                <div class="mx-auto flex max-w-[1280px] flex-wrap items-center justify-between gap-x-5 gap-y-2 px-4 py-2 sm:px-8 sm:py-3">
                    <A
                        href="/"
                        attr:class="flex items-center gap-2 font-serif text-[17px] font-bold text-slate-200 no-underline sm:gap-2.5 sm:text-[18px]"
                    >
                        <span class="inline-flex h-9 w-9 items-center justify-center rounded-full bg-[#fde7cf] text-[#c0392b]">
                            <svg class="h-[19px] w-[19px]" viewBox="0 0 24 24" aria-hidden="true">
                                <path
                                    d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z"
                                    fill="currentColor"
                                ></path>
                            </svg>
                        </span>
                        "Mommy's Heart"
                    </A>
                    <p class="hidden text-[13.5px] text-slate-500 sm:block">
                        <OrgPhoneText
                            with_phone=|phone| view! { "Questions? Call " {phone} }.into_any()
                            without_phone=|| view! { "Questions? Contact Mommy's Heart" }.into_any()
                        />
                    </p>
                </div>
            </header>
            <main class=format!("mx-auto w-full sm:px-8 sm:pb-14 sm:pt-7 {width}")>
                <div class="flex flex-col gap-4 px-4 pb-10 pt-4 sm:gap-[18px] sm:rounded-card sm:border sm:border-slate-800 sm:bg-white sm:px-[30px] sm:pb-[30px] sm:pt-[26px] sm:shadow-card">
                    {children()}
                </div>
            </main>
        </div>
    }
}

const STEPS: [&str; 3] = ["Terms", "Your details", "Verify email"];

#[component]
pub fn ApplyStepper(current: usize) -> impl IntoView {
    let steps = STEPS
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let step = index + 1;
            let is_current = step == current;
            let done = step < current;
            let circle = if done {
                view! {
                    <span class="inline-flex h-7 w-7 flex-none items-center justify-center rounded-full bg-ok-700 text-white">
                        {icon(Icon::Check, "h-4 w-4")}
                    </span>
                }
                .into_any()
            } else if is_current {
                view! {
                    <span class="inline-flex h-7 w-7 flex-none items-center justify-center rounded-full bg-primary-600 text-[13px] font-bold text-white">
                        {step}
                    </span>
                }
                .into_any()
            } else {
                view! {
                    <span class="inline-flex h-7 w-7 flex-none items-center justify-center rounded-full border-2 border-[#d9ccb8] text-[13px] font-bold text-slate-500">
                        {step}
                    </span>
                }
                .into_any()
            };
            let item_class = if is_current {
                "flex flex-1 items-center gap-2 sm:flex-none"
            } else {
                "flex flex-none items-center gap-2"
            };
            let label_class = if is_current {
                "whitespace-nowrap text-[14.5px] font-bold"
            } else {
                "sr-only whitespace-nowrap text-[14.5px] font-semibold sm:not-sr-only"
            };
            let connector = (step < STEPS.len()).then(|| {
                let colour = if done { "bg-ok-700" } else { "bg-slate-700" };
                view! { <li aria-hidden="true" class=format!("h-0.5 min-w-4 flex-1 {colour}")></li> }
            });
            view! {
                <li class=item_class aria-current=is_current.then_some("step")>
                    {circle}
                    <span class=label_class>
                        {*label}
                        {done.then(|| view! { <span class="sr-only">" (done)"</span> })}
                    </span>
                </li>
                {connector}
            }
        })
        .collect_view();
    view! {
        <div>
            <ol aria-label="Application steps" class="flex items-center gap-2.5">
                {steps}
            </ol>
            <p class="mt-1.5 text-[13.5px] text-slate-500 sm:hidden">
                {format!("Step {current} of {}", STEPS.len())}
            </p>
        </div>
    }
}

#[component]
pub fn ApplyHeading(#[prop(into)] title: String, #[prop(into)] lead: String) -> impl IntoView {
    view! {
        <div>
            <h1 class="font-serif text-[27px] font-semibold leading-[1.15] sm:text-[34px]">{title}</h1>
            <p class="mt-1 text-slate-500">{lead}</p>
        </div>
    }
}

#[component]
pub fn NoEmailNote() -> impl IntoView {
    view! {
        <p class="flex items-start gap-2 rounded-xl border border-slate-800 bg-sand-50 px-3.5 py-2.5 text-[13.5px]">
            {icon(Icon::Info, "mt-[3px] h-4 w-4 flex-none")}
            <span>
                <OrgPhoneText
                    with_phone=|phone| {
                        view! {
                            "No email? Call us at " <strong>{phone}</strong>
                            " and we can take your application by phone."
                        }
                            .into_any()
                    }
                    without_phone=|| {
                        view! {
                            "No email? Contact Mommy's Heart and we can take your application by phone."
                        }
                            .into_any()
                    }
                />
            </span>
        </p>
    }
}

const WIDE_BUTTON: &str = "min-h-12 flex-1 sm:min-h-10 sm:flex-none";

const SCROLL_END_SLACK_PX: f64 = 8.0;

fn is_scrolled_to_end(pane: &leptos::web_sys::HtmlDivElement) -> bool {
    #[cfg(feature = "hydrate")]
    {
        let metric = |name: &str| {
            js_sys::Reflect::get(pane, &wasm_bindgen::JsValue::from_str(name))
                .ok()
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0)
        };
        metric("scrollTop") + metric("clientHeight") + SCROLL_END_SLACK_PX
            >= metric("scrollHeight")
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (pane, SCROLL_END_SLACK_PX);
        false
    }
}

#[component]
pub fn CaseSignupTermsPage() -> impl IntoView {
    let navigate = use_navigate();
    let accepted = RwSignal::new(false);
    let read_to_end = RwSignal::new(false);
    let terms_ref = NodeRef::<leptos::html::Div>::new();

    let check_scrolled = move || {
        if terms_ref.get_untracked().is_some_and(|pane| is_scrolled_to_end(&pane)) {
            read_to_end.set(true);
        }
    };

    Effect::new(move |_| {
        if has_accepted() {
            read_to_end.set(true);
            accepted.set(true);
        }
        check_scrolled();
    });

    let decline = {
        let navigate = navigate.clone();
        move |_| {
            forget_application();
            navigate("/login", Default::default());
        }
    };

    let submit = move || {
        if !read_to_end.get_untracked() || !accepted.get_untracked() {
            return;
        }
        remember_acceptance();
        navigate("/case-signup/details", Default::default());
    };

    let label_class = move || {
        if !read_to_end.get() {
            "flex min-h-11 cursor-not-allowed items-start gap-2.5 rounded-xl border border-slate-700 bg-sand-200 px-3.5 py-3 text-[#8a7e72]"
        } else if accepted.get() {
            "flex min-h-11 cursor-pointer items-start gap-2.5 rounded-xl border border-peach-300 bg-peach-100 px-3.5 py-3"
        } else {
            "flex min-h-11 cursor-pointer items-start gap-2.5 rounded-xl border border-slate-700 bg-white px-3.5 py-3"
        }
    };

    view! {
        <ApplyChrome>
            <ApplyStepper current=1 />
            <ApplyHeading title="Apply for services" lead="First, please read our service agreement." />
            <NoEmailNote />
            <form
                class="flex flex-col gap-4 sm:gap-[18px]"
                on:submit=move |event| {
                    event.prevent_default();
                    submit();
                }
            >
                <div class="relative">
                    <div
                        node_ref=terms_ref
                        on:scroll=move |_| check_scrolled()
                        role="region"
                        aria-label="Service agreement"
                        tabindex="0"
                        class="apply-agreement h-[260px] overflow-y-scroll rounded-[14px] border border-[#d9ccb8] bg-white pb-4 pl-[18px] pr-[22px] pt-1 text-[14.5px] leading-[1.6] sm:h-[300px]"
                    >
                        <h2 class="mt-2.5 font-serif text-[18px] font-semibold">
                            "Mommy's Heart service agreement"
                        </h2>
                        {TERMS_SECTIONS
                            .iter()
                            .map(|section| {
                                view! {
                                    {(!section.heading.is_empty())
                                        .then(|| view! { <h3 class="mt-4 font-sans text-[14.5px] font-bold">{section.heading}</h3> })}
                                    {section
                                        .paragraphs
                                        .iter()
                                        .map(|paragraph| view! { <p class="mt-2.5">{*paragraph}</p> })
                                        .collect_view()}
                                }
                            })
                            .collect_view()}
                        <p class="mt-2.5">{TERMS_ATTESTATION}</p>
                        <p class="mt-2.5">{TERMS_MINOR_NOTICE}</p>
                        <h3 class="mt-4 font-sans text-[14.5px] font-bold">{ELECTRONIC_CONSENT_HEADING}</h3>
                        <p class="mt-2.5">{ELECTRONIC_CONSENT}</p>
                        <h3 class="mt-4 font-sans text-[14.5px] font-bold">{ELECTRONIC_EXECUTION_HEADING}</h3>
                        <p class="mt-2.5">{ELECTRONIC_EXECUTION}</p>
                        <p class="mt-2.5">{format!("End of agreement. Version {TERMS_VERSION}.")}</p>
                    </div>
                    <Show when=move || !read_to_end.get()>
                        <span
                            aria-hidden="true"
                            class="pointer-events-none absolute inset-x-px bottom-px h-[60px] rounded-b-[14px] bg-linear-to-b from-transparent to-white"
                        ></span>
                    </Show>
                </div>

                <div>
                    <label class=label_class>
                        <input
                            type="checkbox"
                            class="mt-px h-[22px] w-[22px] flex-none accent-primary-600 disabled:cursor-not-allowed"
                            prop:disabled=move || !read_to_end.get()
                            prop:checked=move || accepted.get()
                            aria-describedby=move || (!read_to_end.get()).then_some("accept-hint")
                            on:change=move |event| accepted.set(event_target_checked(&event))
                        />
                        <span class="font-semibold">"I have read and accept the service agreement"</span>
                    </label>
                    <Show when=move || !read_to_end.get()>
                        <p id="accept-hint" class=format!("{HINT} mt-1.5 flex items-center gap-1.5")>
                            {icon(Icon::Info, "h-4 w-4 flex-none")}
                            "Scroll to the end of the agreement to accept it."
                        </p>
                    </Show>
                </div>

                <div class="flex justify-between gap-2">
                    <button type="button" class=format!("{BTN} {WIDE_BUTTON}") on:click=decline>
                        "Decline"
                    </button>
                    <button
                        type="submit"
                        class=format!("{BTN_PRIMARY} {WIDE_BUTTON}")
                        prop:disabled=move || !read_to_end.get() || !accepted.get()
                    >
                        "Continue"
                        {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
                    </button>
                </div>
                <p class=HINT>"If you decline, nothing is saved and no account is created."</p>
            </form>
        </ApplyChrome>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Details(DetailsField),
    Message,
    Password,
    ConfirmPassword,
}

impl Field {
    fn is_minor(self) -> bool {
        matches!(
            self,
            Field::Details(
                DetailsField::MinorName
                    | DetailsField::GuardianName
                    | DetailsField::GuardianRelationship
                    | DetailsField::GuardianSignature
                    | DetailsField::GuardianEmail
            )
        )
    }

    fn id(self) -> &'static str {
        match self {
            Field::Details(field) => match field {
                DetailsField::Consent => "apply-consent",
                DetailsField::LegalName => "apply-legal-name",
                DetailsField::Signature => "apply-signature",
                DetailsField::Email => "apply-email",
                DetailsField::DateOfBirth => "apply-dob",
                DetailsField::Phone => "apply-phone",
                DetailsField::EmergencyName => "apply-emergency-name",
                DetailsField::EmergencyRelationship => "apply-emergency-relationship",
                DetailsField::EmergencyPhone => "apply-emergency-phone",
                DetailsField::Services => "apply-service-0",
                DetailsField::MinorName => "apply-minor-name",
                DetailsField::GuardianName => "apply-guardian-name",
                DetailsField::GuardianRelationship => "apply-guardian-relationship",
                DetailsField::GuardianSignature => "apply-guardian-signature",
                DetailsField::GuardianEmail => "apply-guardian-email",
                DetailsField::HeardAboutDetail => "apply-heard-detail",
            },
            Field::Message => "apply-message",
            Field::Password => "apply-password",
            Field::ConfirmPassword => "apply-password-confirm",
        }
    }
}

fn password_errors(password: &str, confirmation: &str) -> Vec<FieldError<Field>> {
    let mut errors = Vec::new();
    if password.is_empty() {
        errors.push(FieldError::new(
            Field::Password,
            "Password: choose a password",
            &format!("Choose a password of at least {MIN_PASSWORD_LENGTH} characters."),
        ));
    } else if password.chars().count() < MIN_PASSWORD_LENGTH {
        errors.push(FieldError::new(
            Field::Password,
            &format!("Password: use at least {MIN_PASSWORD_LENGTH} characters"),
            &format!("Use at least {MIN_PASSWORD_LENGTH} characters."),
        ));
    } else if password.chars().count() > MAX_PASSWORD_LENGTH {
        errors.push(FieldError::new(
            Field::Password,
            &format!("Password: use {MAX_PASSWORD_LENGTH} characters or fewer"),
            &format!("Use {MAX_PASSWORD_LENGTH} characters or fewer."),
        ));
    }
    if !password.is_empty() && confirmation.is_empty() {
        errors.push(FieldError::new(
            Field::ConfirmPassword,
            "Confirm password: type it again",
            "Type the password again to confirm it.",
        ));
    } else if confirmation != password {
        errors.push(FieldError::new(
            Field::ConfirmPassword,
            "Confirm password: doesn't match",
            "Doesn't match the password above. Type it again.",
        ));
    }
    errors
}

macro_rules! bound {
    ($signal:ident . $field:ident) => {
        (
            Signal::derive(move || $signal.with(|d| d.$field.clone())),
            Callback::new(move |value: String| $signal.update(|d| d.$field = value)),
        )
    };
}

#[component]
fn ErrorMessage(id: String, message: String) -> impl IntoView {
    view! {
        <p id=id class=ERRMSG>
            {icon(Icon::Warning, "mt-[3px] h-4 w-4 flex-none")}
            {message}
        </p>
    }
}

fn invalid_class(base: &str) -> String {
    base.replace("border border-sand-500", "border-2 border-danger-600")
        .replace("focus:border-primary-600", "focus:border-danger-600")
        .replace("bg-white", "bg-danger-50")
}

fn invalid_input() -> String {
    invalid_class(INPUT)
}

#[component]
fn TextField(
    field: Field,
    label: &'static str,
    #[prop(optional, into)] required: Signal<bool>,
    #[prop(optional)] hint: Option<&'static str>,
    #[prop(optional)] input_type: Option<&'static str>,
    #[prop(optional)] autocomplete: Option<&'static str>,
    #[prop(optional)] signature: bool,
    #[prop(optional)] quiet_label: bool,
    max_chars: usize,
    value: Signal<String>,
    on_input: Callback<String>,
    error: Signal<Option<String>>,
) -> impl IntoView {
    let id = field.id();
    let hint_id = format!("{id}-h");
    let error_id = format!("{id}-e");
    let base = if signature {
        INPUT.replace("text-[14.5px]", "font-serif text-[18px] italic")
    } else {
        INPUT.to_string()
    };
    let invalid = invalid_class(&base);
    let described_by = {
        let hint_id = hint_id.clone();
        let error_id = error_id.clone();
        move || {
            let mut ids = Vec::new();
            if hint.is_some() {
                ids.push(hint_id.clone());
            }
            if error.with(Option::is_some) {
                ids.push(error_id.clone());
            }
            (!ids.is_empty()).then(|| ids.join(" "))
        }
    };
    view! {
        <div class=FIELD>
            <label class=if quiet_label { HINT } else { LBL } for=id>
                {label}
                {move || required.get().then(|| view! { <span class="text-danger-700" aria-hidden="true">" *"</span> })}
            </label>
            <input
                id=id
                class=move || if error.with(Option::is_some) { invalid.clone() } else { base.clone() }
                type=input_type.unwrap_or("text")
                autocomplete=autocomplete
                maxlength=max_chars
                required=move || required.get()
                aria-invalid=move || error.with(Option::is_some).then_some("true")
                aria-describedby=described_by
                prop:value=move || value.get()
                on:input=move |event| on_input.run(event_target_value(&event))
            />
            {hint.map(|hint| view! { <span id=hint_id class=HINT>{hint}</span> })}
            {move || error.get().map(|message| view! { <ErrorMessage id=error_id.clone() message /> })}
        </div>
    }
}

#[component]
fn ConsentCheckbox(
    checked: Signal<bool>,
    on_change: Callback<bool>,
    error: Signal<Option<String>>,
) -> impl IntoView {
    let id = Field::Details(DetailsField::Consent).id();
    let error_id = format!("{id}-e");
    let label_class = move || {
        let tone = if error.with(Option::is_some) {
            "border-2 border-danger-600 bg-danger-50"
        } else if checked.get() {
            "border border-peach-300 bg-peach-100"
        } else {
            "border border-slate-700 bg-white"
        };
        format!("flex min-h-11 cursor-pointer items-start gap-2.5 rounded-xl px-3.5 py-3 {tone}")
    };
    view! {
        <div class=FIELD>
            <label class=label_class>
                <input
                    id=id
                    type="checkbox"
                    required=true
                    class="mt-px h-[22px] w-[22px] flex-none accent-primary-600"
                    aria-invalid=move || error.with(Option::is_some).then_some("true")
                    aria-describedby=move || error.with(Option::is_some).then_some(format!("{id}-e"))
                    prop:checked=move || checked.get()
                    on:change=move |event| on_change.run(event_target_checked(&event))
                />
                <span class="font-semibold">
                    {CONSENT_CHECKBOX_LABEL}
                    <span class="text-danger-700" aria-hidden="true">" *"</span>
                </span>
            </label>
            {move || error.get().map(|message| view! { <ErrorMessage id=error_id.clone() message /> })}
        </div>
    }
}

#[component]
fn Section(
    id: &'static str,
    #[prop(into)] title: String,
    #[prop(optional)] required: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <fieldset aria-labelledby=id class="flex min-w-0 flex-col gap-3 border-t border-slate-800 pt-[18px]">
            <legend id=id class="float-left w-full font-serif text-[20px] font-semibold">
                {title}
                {required.then(|| view! { <span class="text-danger-700" aria-hidden="true">" *"</span> })}
            </legend>
            {children()}
        </fieldset>
    }
}

const GRID: &str = "grid grid-cols-1 gap-x-4 gap-y-3 sm:grid-cols-2";

#[component]
fn CountersignSlot(label: &'static str) -> impl IntoView {
    view! {
        <div>
            <dt class=LBL>{label}</dt>
            <dd class="mt-1.5 flex min-h-[42px] items-center rounded-xl border border-dashed border-[#d9ccb8] bg-sand-200 px-3.5 py-2 text-[13.5px] italic text-[#8a7e72]">
                "Added by Mommy's Heart"
            </dd>
        </div>
    }
}

#[component]
pub fn CaseSignupDetailsPage() -> impl IntoView {
    let navigate = use_navigate();
    let details = RwSignal::new(ClientAgreementDetails::default());
    let message = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let confirmation = RwSignal::new(String::new());
    let show_passwords = RwSignal::new(false);
    let minor_open = RwSignal::new(false);
    let attempted = RwSignal::new(false);
    let server_error = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let summary_ref = NodeRef::<leptos::html::Div>::new();

    Effect::new({
        let navigate = navigate.clone();
        move |_| {
            if !has_accepted() {
                navigate("/case-signup", Default::default());
            }
        }
    });

    let loaded = StoredValue::new(false);
    Effect::new(move |_| {
        let draft = SignupDraft {
            details: details.get(),
            message: message.get(),
        };
        if !loaded.get_value() {
            loaded.set_value(true);
            if let Some(saved) = load_draft() {
                if saved.details.has_minor_section() {
                    minor_open.set(true);
                }
                details.set(saved.details);
                message.set(saved.message);
            }
            let (saved_password, saved_confirmation) = load_passwords();
            password.set(saved_password);
            confirmation.set(saved_confirmation);
            return;
        }
        save_draft(&draft);
    });
    Effect::new(move |previous: Option<()>| {
        let (current, confirm) = (password.get(), confirmation.get());
        if previous.is_some() {
            save_passwords(current, confirm);
        }
    });

    let errors = Memo::new(move |_| {
        if !attempted.get() {
            return Vec::new();
        }
        let mut errors: Vec<FieldError<Field>> = details
            .get()
            .field_errors()
            .into_iter()
            .map(|error| FieldError {
                field: Field::Details(error.field),
                summary: error.summary,
                message: error.message,
            })
            .collect();
        if message.with(|text| text.trim().chars().count() > MAX_MESSAGE_CHARS) {
            errors.push(FieldError::new(
                Field::Message,
                &format!("Anything you'd like us to know: use {MAX_MESSAGE_CHARS} characters or fewer"),
                &format!("Use {MAX_MESSAGE_CHARS} characters or fewer."),
            ));
        }
        errors.extend(password_errors(&password.get(), &confirmation.get()));
        errors
    });
    let error_for = move |field: Field| {
        Signal::derive(move || {
            errors.with(|errors| {
                errors
                    .iter()
                    .find(|error| error.field == field)
                    .map(|error| error.message.clone())
            })
        })
    };

    Effect::new(move |_| {
        let minor_error = errors.with(|errors| errors.iter().any(|error| error.field.is_minor()));
        if minor_error {
            minor_open.set(true);
        }
    });

    let focus_summary = move || {
        set_timeout(
            move || {
                if let Some(summary) = summary_ref.get_untracked() {
                    let _ = summary.focus();
                }
            },
            std::time::Duration::ZERO,
        );
    };

    let submit = {
        let navigate = navigate.clone();
        move || {
            if pending.get_untracked() {
                return;
            }
            if !has_accepted() {
                navigate("/case-signup", Default::default());
                return;
            }
            attempted.set(true);
            server_error.set(String::new());
            if !errors.get_untracked().is_empty() {
                focus_summary();
                return;
            }
            let signed = details.get_untracked().normalized();
            let summary = message.get_untracked().trim().to_string();
            let (password, confirmation) = (password.get_untracked(), confirmation.get_untracked());
            pending.set(true);
            #[cfg(feature = "hydrate")]
            {
                let navigate = navigate.clone();
                spawn_local(async move {
                    let result = auth::register_case_signup(
                        password,
                        confirmation,
                        summary,
                        TERMS_VERSION.to_string(),
                        signed,
                    )
                    .await
                    .map_err(err_text);
                    pending.set(false);
                    match result {
                        Ok(()) => navigate("/case-signup/verify", Default::default()),
                        Err(error) => {
                            server_error.set(error);
                            focus_summary();
                        }
                    }
                });
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = (signed, summary, password, confirmation, &navigate);
        }
    };

    let problem_count = move || {
        errors.with(Vec::len) + usize::from(!server_error.with(String::is_empty))
    };

    let (legal_name, set_legal_name) = bound!(details.legal_name);
    let (signature_name, set_signature_name) = bound!(details.signature_name);
    let (email, set_email) = bound!(details.email);
    let (minor_name, set_minor_name) = bound!(details.minor_name);
    let (guardian_name, set_guardian_name) = bound!(details.guardian_name);
    let (guardian_relationship, set_guardian_relationship) = bound!(details.guardian_relationship);
    let (guardian_signature, set_guardian_signature) = bound!(details.guardian_signature);
    let (guardian_email, set_guardian_email) = bound!(details.guardian_email);
    let (date_of_birth, set_date_of_birth) = bound!(details.date_of_birth);
    let (phone, set_phone) = bound!(details.phone);
    let (emergency_name, set_emergency_name) = bound!(details.emergency_name);
    let (emergency_relationship, set_emergency_relationship) = bound!(details.emergency_relationship);
    let (emergency_phone, set_emergency_phone) = bound!(details.emergency_phone);
    let (heard_detail, set_heard_detail) = bound!(details.heard_about_detail);
    let password_type = move || if show_passwords.get() { "text" } else { "password" };
    let services_error = error_for(Field::Details(DetailsField::Services));
    let message_error = error_for(Field::Message);
    let minor_filled = Signal::derive(move || details.with(ClientAgreementDetails::has_minor_section));

    let toggle_service = move |service: &'static str, on: bool| {
        details.update(|d| {
            d.services.retain(|chosen| chosen != service);
            if on {
                d.services.push(service.to_string());
            }
        });
    };

    view! {
        <ApplyChrome>
            <ApplyStepper current=2 />
            <ApplyHeading
                title="Your details"
                lead="About 5 minutes. Everything you share stays private."
            />
            <NoEmailNote />

            <div aria-live="polite">
                <Show when=move || { problem_count() > 0 }>
                    <div
                        id="apply-error-summary"
                        node_ref=summary_ref
                        tabindex="-1"
                        class="rounded-2xl border-2 border-danger-600 bg-danger-50 px-5 py-4"
                    >
                        <p class="flex items-center gap-2 font-bold text-danger-700">
                            {icon(Icon::Warning, "h-4 w-4 flex-none")}
                            {move || {
                                let count = problem_count();
                                if count == 1 {
                                    "1 thing needs fixing".to_string()
                                } else {
                                    format!("{count} things need fixing")
                                }
                            }}
                        </p>
                        <ul class="mt-2 flex list-disc flex-col gap-1 pl-[26px]">
                            {move || {
                                (!server_error.get().is_empty())
                                    .then(|| view! { <li>{server_error.get()}</li> })
                            }}
                            {move || {
                                errors
                                    .get()
                                    .into_iter()
                                    .map(|error| {
                                        let field = error.field;
                                        let id = field.id();
                                        view! {
                                            <li>
                                                <a
                                                    href=format!("#{id}")
                                                    class="text-primary-300 underline underline-offset-[3px] hover:text-primary-800"
                                                    on:click=move |event| {
                                                        event.prevent_default();
                                                        if field.is_minor() {
                                                            minor_open.set(true);
                                                        }
                                                        set_timeout(move || focus_element(id), std::time::Duration::ZERO);
                                                    }
                                                >
                                                    {error.summary}
                                                </a>
                                            </li>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </ul>
                        <p class="mt-2 text-[13.5px] text-slate-500">"Everything else you typed is still here."</p>
                    </div>
                </Show>
            </div>

            <form
                aria-label="Your details"
                novalidate
                class="flex flex-col gap-[22px]"
                on:submit=move |event| {
                    event.prevent_default();
                    submit();
                }
            >
                <Section id="apply-s-signature" title="Signature">
                    <ConsentCheckbox
                        checked=Signal::derive(move || details.with(|d| d.electronic_consent))
                        on_change=Callback::new(move |on: bool| details.update(|d| d.electronic_consent = on))
                        error=error_for(Field::Details(DetailsField::Consent))
                    />
                    <div class=GRID>
                        <TextField
                            field=Field::Details(DetailsField::LegalName)
                            max_chars=MAX_NAME_CHARS
                            label="Full legal name"
                            required=true
                            autocomplete="name"
                            value=legal_name
                            on_input=set_legal_name
                            error=error_for(Field::Details(DetailsField::LegalName))
                        />
                        <TextField
                            field=Field::Details(DetailsField::Signature)
                            max_chars=MAX_NAME_CHARS
                            label="Electronic signature"
                            required=true
                            signature=true
                            hint="Type your full legal name to sign."
                            value=signature_name
                            on_input=set_signature_name
                            error=error_for(Field::Details(DetailsField::Signature))
                        />
                        <TextField
                            field=Field::Details(DetailsField::Email)
                            max_chars=MAX_EMAIL_CHARS
                            label="Email address"
                            required=true
                            input_type="email"
                            autocomplete="email"
                            hint="This becomes your sign-in username."
                            value=email
                            on_input=set_email
                            error=error_for(Field::Details(DetailsField::Email))
                        />
                    </div>
                    <p class="flex items-center gap-1.5 rounded-[10px] bg-sand-200 px-3 py-2.5 text-[13.5px] text-ink-600">
                        {icon(Icon::Clock, "h-4 w-4 flex-none")}
                        <span>
                            <strong>"Date and time of submission:"</strong>
                            " recorded automatically"
                        </span>
                    </p>
                    <details
                        class="group rounded-[14px] border border-slate-700 px-3.5 py-1"
                        prop:open=move || minor_open.get()
                        on:toggle=move |event| minor_open.set(details_open(&event))
                    >
                        <summary class="flex min-h-11 cursor-pointer list-none items-center gap-2 font-bold text-ink-600 [&::-webkit-details-marker]:hidden">
                            {icon(Icon::ChevronRight, "h-4 w-4 flex-none transition-transform group-open:rotate-90")}
                            "If signing for a minor "
                            <span class=format!("{HINT} font-normal")>"(optional)"</span>
                        </summary>
                        <div class="pb-3.5 pt-1.5">
                            <div class=GRID>
                                <TextField
                                    field=Field::Details(DetailsField::MinorName)
                                    max_chars=MAX_NAME_CHARS
                                    label="Minor's full legal name"
                                    required=minor_filled
                                    value=minor_name
                                    on_input=set_minor_name
                                    error=error_for(Field::Details(DetailsField::MinorName))
                                />
                                <TextField
                                    field=Field::Details(DetailsField::GuardianName)
                                    max_chars=MAX_NAME_CHARS
                                    label="Parent or guardian's full legal name"
                                    required=minor_filled
                                    value=guardian_name
                                    on_input=set_guardian_name
                                    error=error_for(Field::Details(DetailsField::GuardianName))
                                />
                                <TextField
                                    field=Field::Details(DetailsField::GuardianSignature)
                                    max_chars=MAX_NAME_CHARS
                                    label="Parent or guardian's electronic signature"
                                    required=minor_filled
                                    signature=true
                                    hint="Type the parent or guardian's full legal name to sign."
                                    value=guardian_signature
                                    on_input=set_guardian_signature
                                    error=error_for(Field::Details(DetailsField::GuardianSignature))
                                />
                                <TextField
                                    field=Field::Details(DetailsField::GuardianRelationship)
                                    max_chars=MAX_NAME_CHARS
                                    label="Relationship to the minor"
                                    required=minor_filled
                                    value=guardian_relationship
                                    on_input=set_guardian_relationship
                                    error=error_for(Field::Details(DetailsField::GuardianRelationship))
                                />
                                <TextField
                                    field=Field::Details(DetailsField::GuardianEmail)
                                    max_chars=MAX_EMAIL_CHARS
                                    label="Parent or guardian's email"
                                    required=minor_filled
                                    input_type="email"
                                    value=guardian_email
                                    on_input=set_guardian_email
                                    error=error_for(Field::Details(DetailsField::GuardianEmail))
                                />
                            </div>
                        </div>
                    </details>
                </Section>

                <Section id="apply-s-acceptance" title="Mommy's Heart acceptance">
                    <p class="flex flex-wrap items-center gap-2">
                        <StatusPill label="Read only" tone=Tone::Sand icon_kind=Icon::Lock />
                        <StatusPill
                            label="Countersigned when your agreement is filed"
                            tone=Tone::Blue
                            icon_kind=Icon::Clock
                        />
                    </p>
                    <dl class=GRID>
                        <CountersignSlot label="Authorized representative's name" />
                        <CountersignSlot label="Title" />
                        <CountersignSlot label="Signature" />
                        <CountersignSlot label="Date" />
                    </dl>
                    <p class=HINT>
                        "You don't fill this in. A Mommy's Heart representative signs after your agreement is filed."
                    </p>
                </Section>

                <Section id="apply-s-contact" title="Contact information">
                    <div class=GRID>
                        <TextField
                            field=Field::Details(DetailsField::DateOfBirth)
                            max_chars=10
                            label="Date of birth"
                            required=true
                            input_type="date"
                            autocomplete="bday"
                            value=date_of_birth
                            on_input=set_date_of_birth
                            error=error_for(Field::Details(DetailsField::DateOfBirth))
                        />
                        <TextField
                            field=Field::Details(DetailsField::Phone)
                            max_chars=MAX_PHONE_CHARS
                            label="Phone"
                            required=true
                            input_type="tel"
                            autocomplete="tel"
                            value=phone
                            on_input=set_phone
                            error=error_for(Field::Details(DetailsField::Phone))
                        />
                    </div>
                </Section>

                <Section id="apply-s-emergency" title="Emergency contact">
                    <div class=GRID>
                        <TextField
                            field=Field::Details(DetailsField::EmergencyName)
                            max_chars=MAX_NAME_CHARS
                            label="Name"
                            required=true
                            value=emergency_name
                            on_input=set_emergency_name
                            error=error_for(Field::Details(DetailsField::EmergencyName))
                        />
                        <TextField
                            field=Field::Details(DetailsField::EmergencyRelationship)
                            max_chars=MAX_NAME_CHARS
                            label="Relationship"
                            required=true
                            value=emergency_relationship
                            on_input=set_emergency_relationship
                            error=error_for(Field::Details(DetailsField::EmergencyRelationship))
                        />
                        <TextField
                            field=Field::Details(DetailsField::EmergencyPhone)
                            max_chars=MAX_PHONE_CHARS
                            label="Phone"
                            required=true
                            input_type="tel"
                            value=emergency_phone
                            on_input=set_emergency_phone
                            error=error_for(Field::Details(DetailsField::EmergencyPhone))
                        />
                    </div>
                </Section>

                <Section id="apply-s-services" title="Services requested" required=true>
                    <p class="-mt-1.5 text-[13.5px] text-slate-500">"Check all that apply."</p>
                    <ul class="mt-2 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                        {SERVICES_REQUESTED
                            .iter()
                            .enumerate()
                            .map(|(index, service)| {
                                let label = service.label;
                                let checked = move || details.with(|d| d.services.iter().any(|c| c == label));
                                view! {
                                    <li>
                                        <label class=move || {
                                            if checked() {
                                                "flex min-h-11 cursor-pointer items-start gap-3 rounded-[14px] border border-peach-300 bg-peach-100 px-3.5 py-3"
                                            } else {
                                                "flex min-h-11 cursor-pointer items-start gap-3 rounded-[14px] border border-slate-700 bg-white px-3.5 py-3"
                                            }
                                        }>
                                            <input
                                                id=format!("apply-service-{index}")
                                                type="checkbox"
                                                class="mt-px h-[22px] w-[22px] flex-none accent-primary-600"
                                                aria-describedby=move || services_error.with(Option::is_some).then_some("apply-services-e")
                                                prop:checked=checked
                                                on:change=move |event| toggle_service(label, event_target_checked(&event))
                                            />
                                            <span>
                                                <span class="block font-bold">{label}</span>
                                                <span class="block text-[13.5px] text-slate-500">{service.description}</span>
                                                {(label == SUPERVISED_VISITATION).then(|| view! {
                                                    <span class="mt-1.5 flex items-start gap-1.5 rounded-lg border border-caution-300 bg-caution-50 px-2.5 py-2 text-[13.5px] text-caution-700">
                                                        {icon(Icon::Info, "mt-[3px] h-4 w-4 flex-none")}
                                                        <span>{SUPERVISED_VISITATION_NOTE}</span>
                                                    </span>
                                                })}
                                            </span>
                                        </label>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                    {move || services_error.get().map(|message| view! { <ErrorMessage id="apply-services-e".to_string() message /> })}
                </Section>

                <Section id="apply-s-heard" title="How did you hear about us?">
                    <div class=FIELD>
                        <label class=LBL for="apply-heard">"Choose one"</label>
                        <select
                            id="apply-heard"
                            class=INPUT
                            prop:value=move || details.with(|d| d.heard_about.clone())
                            on:change=move |event| {
                                let value = event_target_value(&event);
                                details.update(|d| d.heard_about = value);
                            }
                        >
                            <option value="">"Choose one"</option>
                            {HEARD_ABOUT_OPTIONS
                                .iter()
                                .map(|option| {
                                    view! {
                                        <option
                                            value=*option
                                            selected=move || details.with(|d| d.heard_about == *option)
                                        >
                                            {*option}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </div>
                    <TextField
                        field=Field::Details(DetailsField::HeardAboutDetail)
                        label="If somewhere else or an agency, tell us which (optional)"
                        quiet_label=true
                        max_chars=MAX_REFERRAL_DETAIL_CHARS
                        value=heard_detail
                        on_input=set_heard_detail
                        error=error_for(Field::Details(DetailsField::HeardAboutDetail))
                    />
                </Section>

                <Section id="apply-s-message" title="Anything you'd like us to know?">
                    <div class=FIELD>
                        <label class=HINT for="apply-message">"Optional"</label>
                        <textarea
                            id="apply-message"
                            class=move || if message_error.with(Option::is_some) { invalid_input() } else { INPUT.to_string() }
                            rows="3"
                            maxlength=MAX_MESSAGE_CHARS
                            aria-invalid=move || message_error.with(Option::is_some).then_some("true")
                            aria-describedby=move || message_error.with(Option::is_some).then_some("apply-message-e")
                            prop:value=move || message.get()
                            on:input=move |event| message.set(event_target_value(&event))
                        ></textarea>
                        {move || message_error.get().map(|text| view! { <ErrorMessage id="apply-message-e".to_string() message=text /> })}
                    </div>
                </Section>

                <Section id="apply-s-password" title="Choose a password">
                    <div class=GRID>
                        <PasswordField
                            field=Field::Password
                            label="Password"
                            hint=Some(format!("At least {MIN_PASSWORD_LENGTH} characters."))
                            input_type=Signal::derive(password_type)
                            value=password
                            error=error_for(Field::Password)
                        />
                        <PasswordField
                            field=Field::ConfirmPassword
                            label="Confirm password"
                            hint=None
                            input_type=Signal::derive(password_type)
                            value=confirmation
                            error=error_for(Field::ConfirmPassword)
                        />
                    </div>
                    <label class="flex min-h-8 items-center gap-2 text-[13.5px]">
                        <input
                            type="checkbox"
                            class="h-[18px] w-[18px] accent-primary-600"
                            prop:checked=move || show_passwords.get()
                            on:change=move |event| show_passwords.set(event_target_checked(&event))
                        />
                        "Show passwords"
                    </label>
                </Section>

                <div class="flex flex-col-reverse gap-2 pt-1.5 sm:flex-row sm:flex-wrap sm:justify-between">
                    <A href="/case-signup" attr:class=format!("{BTN} min-h-12 w-full no-underline sm:min-h-10 sm:w-auto")>
                        {icon(Icon::ArrowLeft, "h-4 w-4 flex-none")}
                        "Back"
                    </A>
                    <button
                        type="submit"
                        class=format!("{BTN_PRIMARY} min-h-12 w-full sm:min-h-10 sm:w-auto")
                        prop:disabled=move || pending.get()
                    >
                        {move || if pending.get() { "Sending\u{2026}" } else { "Send application" }}
                        {icon(Icon::ArrowRight, "h-4 w-4 flex-none")}
                    </button>
                </div>
                <p class=HINT>
                    "Fields marked " <span class="text-danger-700">"*"</span>
                    " are required. Sending creates your account and your case."
                </p>
            </form>
        </ApplyChrome>
    }
}

#[component]
fn PasswordField(
    field: Field,
    label: &'static str,
    hint: Option<String>,
    input_type: Signal<&'static str>,
    value: RwSignal<String>,
    error: Signal<Option<String>>,
) -> impl IntoView {
    let id = field.id();
    let hint_id = format!("{id}-h");
    let error_id = format!("{id}-e");
    let invalid = invalid_input();
    let has_hint = hint.is_some();
    let described_by = {
        let hint_id = hint_id.clone();
        let error_id = error_id.clone();
        move || {
            let mut ids = Vec::new();
            if has_hint {
                ids.push(hint_id.clone());
            }
            if error.with(Option::is_some) {
                ids.push(error_id.clone());
            }
            (!ids.is_empty()).then(|| ids.join(" "))
        }
    };
    view! {
        <div class=FIELD>
            <label class=LBL for=id>
                {label}
                <span class="text-danger-700" aria-hidden="true">" *"</span>
            </label>
            <input
                id=id
                class=move || if error.with(Option::is_some) { invalid.clone() } else { INPUT.to_string() }
                type=move || input_type.get()
                autocomplete="new-password"
                maxlength=MAX_PASSWORD_LENGTH
                required=true
                aria-invalid=move || error.with(Option::is_some).then_some("true")
                aria-describedby=described_by
                prop:value=move || value.get()
                on:input=move |event| value.set(event_target_value(&event))
            />
            {hint.map(|hint| view! { <span id=hint_id class=HINT>{hint}</span> })}
            {move || error.get().map(|message| view! { <ErrorMessage id=error_id.clone() message /> })}
        </div>
    }
}

#[component]
pub fn CaseSignupSentPage() -> impl IntoView {
    let receipt = RwSignal::new(None::<SentReceipt>);
    Effect::new(move |_| receipt.set(take_sent()));
    let email = move || receipt.with(|r| r.as_ref().map(|r| r.email.clone()).filter(|e| !e.is_empty()));
    let sent_at = move || receipt.with(|r| r.as_ref().map(|r| r.sent_at.clone()).filter(|s| !s.is_empty()));

    view! {
        <ApplyChrome narrow=true>
            <div class="flex flex-col items-start gap-3.5">
                <span class="inline-flex h-14 w-14 items-center justify-center rounded-full bg-ok-700 text-white">
                    {icon(Icon::Check, "h-[26px] w-[26px]")}
                </span>
                <h1 class="font-serif text-[27px] font-semibold leading-[1.15] sm:text-[34px]">
                    "Your application was sent"
                </h1>
                <p class="text-[17px]">
                    "We'll reach out within 2 business days to start your intake."
                </p>
                <div class="w-full rounded-2xl border border-slate-800 bg-sand-50 px-[18px] py-4">
                    <p class="font-bold">"Your account is ready"</p>
                    <p class="mt-0.5 text-[13.5px]">
                        {move || match email() {
                            Some(email) => view! {
                                "Sign in any time with " <strong>{email}</strong>
                                " and the password you chose."
                            }
                                .into_any(),
                            None => view! { "Sign in any time with your email and the password you chose." }
                                .into_any(),
                        }}
                        " You'll see your case and messages there."
                    </p>
                </div>
                {move || sent_at().map(|sent_at| view! { <p class="text-[13.5px] text-slate-500">{format!("Sent {sent_at}.")}</p> })}
                <div class="flex flex-wrap gap-2">
                    <A href="/cases" attr:class=format!("{BTN_PRIMARY} no-underline")>"Go to my account"</A>
                    <a href=ORG_SITE_URL class=format!("{BTN} no-underline")>"Back to Mommy's Heart"</a>
                </div>
                <p class="text-[13.5px]">"If you're in danger right now, call 911."</p>
            </div>
        </ApplyChrome>
    }
}
