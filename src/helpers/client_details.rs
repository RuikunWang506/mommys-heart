//! What a prospective client signs the Service Agreement with: their electronic
//! signature, contact details, emergency contact, the services they are asking
//! for, and the optional block a parent or guardian fills in for a minor.
//!
//! The client-side twin of [`volunteer_details`](crate::helpers::volunteer_details):
//! pure functions, so one implementation serves both the browser form and the
//! server function that stores it.

use serde::{Deserialize, Serialize};

use crate::helpers::dates;
use crate::helpers::volunteer_details::format_phone;

/// The earliest date of birth accepted. Anything before this is a typo rather
/// than a person.
const EARLIEST_BIRTH_YEAR: i32 = 1900;

/// A service a client can ask for, with a short description.
pub struct ServiceOption {
    pub label: &'static str,
    pub description: &'static str,
}

pub const SERVICES_REQUESTED: &[ServiceOption] = &[
    ServiceOption {
        label: "Legal help",
        description: "Court cases, orders and legal paperwork",
    },
    ServiceOption {
        label: "Social services / community support",
        description: "Benefits, housing, food and other local programs",
    },
    ServiceOption {
        label: "Mental health support",
        description: "Counseling or someone to talk to",
    },
    ServiceOption {
        label: "Career development",
        description: "Job search, training or resume help",
    },
    ServiceOption {
        label: "Immigration",
        description: "Questions about status or papers",
    },
    ServiceOption {
        label: SUPERVISED_VISITATION,
        description: "Safe, supervised visits between a parent and child",
    },
    ServiceOption {
        label: "Something else",
        description: "Tell us below",
    },
];

pub const SUPERVISED_VISITATION: &str = "Supervised visitation";

pub const SUPERVISED_VISITATION_NOTE: &str = "Supervised visitation can't be combined with other services. If you need it along with something else, choose it anyway and we'll talk with you about which fits best.";

const LEGACY_SERVICE_LABELS: &[(&str, &str)] = &[
    ("Legal Services", "Legal help"),
    ("Mental Health Services", "Mental health support"),
    ("Immigration Paperwork Assistance", "Immigration"),
    ("Economic Empowerment", "Career development"),
    ("Supervised Visitation and Safe Exchange", SUPERVISED_VISITATION),
];

pub fn service_label(stored: &str) -> &str {
    LEGACY_SERVICE_LABELS
        .iter()
        .find(|(legacy, _)| *legacy == stored)
        .map_or(stored, |(_, current)| current)
}

pub const HEARD_ABOUT_OPTIONS: &[&str] = &[
    "A friend or family member",
    "A court or court self-help center",
    "Another agency or nonprofit",
    "A hospital or clinic",
    "A school",
    "Social media",
    "Searching online",
    "A community event",
    "Somewhere else",
];

pub const MAX_NAME_CHARS: usize = 200;
pub const MAX_NAME_PART_CHARS: usize = 100;
pub const MAX_EMAIL_CHARS: usize = 254;
pub const MAX_PHONE_CHARS: usize = 40;
pub const MAX_REFERRAL_DETAIL_CHARS: usize = 500;
pub const MAX_MESSAGE_CHARS: usize = 2000;

/// A field of the details form, ordered as it appears on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DetailsField {
    Consent,
    LegalName,
    Signature,
    Email,
    MinorName,
    GuardianName,
    GuardianSignature,
    GuardianRelationship,
    GuardianEmail,
    DateOfBirth,
    Phone,
    EmergencyName,
    EmergencyRelationship,
    EmergencyPhone,
    Services,
    HeardAboutDetail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldError<F> {
    pub field: F,
    pub summary: String,
    pub message: String,
}

impl<F> FieldError<F> {
    pub fn new(field: F, summary: &str, message: &str) -> Self {
        Self {
            field,
            summary: summary.to_string(),
            message: message.to_string(),
        }
    }
}

/// The signature and contact block captured with the Service Agreement. Every
/// field is a string because this is form input; [`Self::normalized`] is what
/// turns it into storable values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClientAgreementDetails {
    /// The recipient's full legal name, as printed on the agreement.
    pub legal_name: String,
    /// The full legal name typed into the electronic-signature field.
    pub signature_name: String,
    pub email: String,
    /// ISO `YYYY-MM-DD`, as an `<input type="date">` produces.
    pub date_of_birth: String,
    pub phone: String,
    pub emergency_name: String,
    pub emergency_relationship: String,
    pub emergency_phone: String,
    /// The ticked services, in the order of [`SERVICES_REQUESTED`].
    #[serde(default)]
    pub services: Vec<String>,
    /// Whether the electronic consent box was clicked.
    #[serde(default)]
    pub electronic_consent: bool,
    // The minor block. Every field here is optional: it is filled in only when a
    // parent or legal guardian is signing on a minor's behalf.
    #[serde(default)]
    pub minor_name: String,
    #[serde(default)]
    pub guardian_name: String,
    #[serde(default)]
    pub guardian_relationship: String,
    #[serde(default)]
    pub guardian_signature: String,
    #[serde(default)]
    pub guardian_email: String,
    #[serde(default)]
    pub heard_about: String,
    #[serde(default)]
    pub heard_about_detail: String,
}

impl ClientAgreementDetails {
    /// Trim everything, format both phones, and drop services we do not offer.
    /// Always run before [`Self::validate`] and before storing.
    pub fn normalized(&self) -> Self {
        Self {
            legal_name: collapse_whitespace(&self.legal_name),
            signature_name: self.signature_name.trim().to_string(),
            email: self.email.trim().to_lowercase(),
            date_of_birth: self.date_of_birth.trim().to_string(),
            phone: normalize_phone(&self.phone),
            emergency_name: self.emergency_name.trim().to_string(),
            emergency_relationship: self.emergency_relationship.trim().to_string(),
            emergency_phone: normalize_phone(&self.emergency_phone),
            services: SERVICES_REQUESTED
                .iter()
                .filter(|service| {
                    self.services
                        .iter()
                        .any(|chosen| service_label(chosen.trim()) == service.label)
                })
                .map(|service| service.label.to_string())
                .collect(),
            electronic_consent: self.electronic_consent,
            minor_name: self.minor_name.trim().to_string(),
            guardian_name: self.guardian_name.trim().to_string(),
            guardian_relationship: self.guardian_relationship.trim().to_string(),
            guardian_signature: self.guardian_signature.trim().to_string(),
            guardian_email: self.guardian_email.trim().to_string(),
            heard_about: HEARD_ABOUT_OPTIONS
                .iter()
                .find(|option| **option == self.heard_about.trim())
                .map(|option| option.to_string())
                .unwrap_or_default(),
            heard_about_detail: self.heard_about_detail.trim().to_string(),
        }
    }

    /// The first field error's message, for the server to return.
    pub fn validate(&self) -> Result<(), String> {
        match self.field_errors().into_iter().next() {
            Some(error) => Err(error.message),
            None => Ok(()),
        }
    }

    /// Every problem with the details, in page order; shared by client and server.
    pub fn field_errors(&self) -> Vec<FieldError<DetailsField>> {
        use DetailsField::*;
        let mut errors = Vec::new();
        let mut push = |field, summary: &str, message: &str| {
            errors.push(FieldError::new(field, summary, message));
        };
        if !self.electronic_consent {
            push(
                Consent,
                "Electronic signature consent: check the box",
                "Click the acknowledgment box to adopt your typed name as your electronic signature.",
            );
        }
        if self.legal_name.trim().is_empty() {
            push(LegalName, "Full legal name: enter your name", "Enter your full legal name.");
        }
        if self.signature_name.trim().is_empty() {
            push(
                Signature,
                "Electronic signature: type your name to sign",
                "Type your full legal name to sign.",
            );
        }
        if self.email.trim().is_empty() {
            push(Email, "Email address: enter your email", "Enter your email address.");
        } else if !is_email(&self.email) {
            push(
                Email,
                "Email address: check it",
                "Enter a valid email address, for example name@example.com.",
            );
        }
        if self.has_minor_section() {
            if self.minor_name.trim().is_empty() {
                push(
                    MinorName,
                    "Minor's full legal name: enter it or clear the minor section",
                    "Enter the minor's full legal name.",
                );
            }
            if self.guardian_name.trim().is_empty() {
                push(
                    GuardianName,
                    "Parent or guardian's full legal name: enter it or clear the minor section",
                    "Enter the parent or guardian's full legal name.",
                );
            }
            if self.guardian_signature.trim().is_empty() {
                push(
                    GuardianSignature,
                    "Parent or guardian's electronic signature: type their name to sign",
                    "Type the parent or guardian's full legal name to sign.",
                );
            }
            if self.guardian_relationship.trim().is_empty() {
                push(
                    GuardianRelationship,
                    "Relationship to the minor: enter it or clear the minor section",
                    "Enter your relationship to the minor.",
                );
            }
            if self.guardian_email.trim().is_empty() {
                push(
                    GuardianEmail,
                    "Parent or guardian's email: enter it or clear the minor section",
                    "Enter the parent or guardian's email address.",
                );
            } else if !is_email(&self.guardian_email) {
                push(
                    GuardianEmail,
                    "Parent or guardian's email: check it",
                    "Enter a valid email address for the parent or guardian.",
                );
            }
        }
        if let Err((summary, message)) = check_date_of_birth(self.date_of_birth.trim()) {
            push(DateOfBirth, summary, message);
        }
        if self.phone.trim().is_empty() {
            push(Phone, "Phone: enter a phone number", "Enter your phone number.");
        } else if format_phone(&self.phone).is_none() {
            push(
                Phone,
                "Phone: use 10 digits",
                "Enter your phone number as 10 digits, for example (555) 123-4567.",
            );
        }
        if self.emergency_name.trim().is_empty() {
            push(
                EmergencyName,
                "Emergency contact name: enter a name",
                "Enter your emergency contact's name.",
            );
        }
        if self.emergency_relationship.trim().is_empty() {
            push(
                EmergencyRelationship,
                "Emergency contact relationship: say how you know them",
                "Enter your emergency contact's relationship to you.",
            );
        }
        if self.emergency_phone.trim().is_empty() {
            push(
                EmergencyPhone,
                "Emergency contact phone: enter a phone number",
                "Enter a phone number for your emergency contact.",
            );
        } else if format_phone(&self.emergency_phone).is_none() {
            push(
                EmergencyPhone,
                "Emergency contact phone: use 10 digits",
                "Enter your emergency contact's phone number as 10 digits, for example (555) 123-4567.",
            );
        }
        if self.services.is_empty() {
            push(
                Services,
                "Services requested: choose at least one",
                "Choose at least one service.",
            );
        }
        let limits: [(DetailsField, &str, &String, usize); 13] = [
            (LegalName, "Full legal name", &self.legal_name, MAX_NAME_CHARS),
            (Signature, "Electronic signature", &self.signature_name, MAX_NAME_CHARS),
            (Email, "Email address", &self.email, MAX_EMAIL_CHARS),
            (MinorName, "Minor's full legal name", &self.minor_name, MAX_NAME_CHARS),
            (GuardianName, "Parent or guardian's full legal name", &self.guardian_name, MAX_NAME_CHARS),
            (GuardianSignature, "Parent or guardian's electronic signature", &self.guardian_signature, MAX_NAME_CHARS),
            (GuardianRelationship, "Relationship to the minor", &self.guardian_relationship, MAX_NAME_CHARS),
            (GuardianEmail, "Parent or guardian's email", &self.guardian_email, MAX_EMAIL_CHARS),
            (Phone, "Phone", &self.phone, MAX_PHONE_CHARS),
            (EmergencyName, "Emergency contact name", &self.emergency_name, MAX_NAME_CHARS),
            (EmergencyRelationship, "Emergency contact relationship", &self.emergency_relationship, MAX_NAME_CHARS),
            (EmergencyPhone, "Emergency contact phone", &self.emergency_phone, MAX_PHONE_CHARS),
            (HeardAboutDetail, "How you heard about us", &self.heard_about_detail, MAX_REFERRAL_DETAIL_CHARS),
        ];
        for (field, label, value, max) in limits {
            let already_flagged = errors.iter().any(|error| error.field == field);
            if !already_flagged && value.trim().chars().count() > max {
                errors.push(FieldError {
                    field,
                    summary: format!("{label}: use {max} characters or fewer"),
                    message: format!("Use {max} characters or fewer."),
                });
            }
        }
        let (first, last) = self.account_names();
        let name_part_too_long = [first, last]
            .iter()
            .any(|part| part.chars().count() > MAX_NAME_PART_CHARS);
        if name_part_too_long && !errors.iter().any(|error| error.field == LegalName) {
            errors.push(FieldError {
                field: LegalName,
                summary: format!("Full legal name: keep each part to {MAX_NAME_PART_CHARS} characters"),
                message: format!(
                    "Your last name and the names before it must each be {MAX_NAME_PART_CHARS} characters or fewer."
                ),
            });
        }
        errors.sort_by_key(|error| error.field);
        errors
    }

    /// Whether any minor field is filled, which makes the whole section required.
    pub fn has_minor_section(&self) -> bool {
        [
            &self.minor_name,
            &self.guardian_name,
            &self.guardian_relationship,
            &self.guardian_signature,
            &self.guardian_email,
        ]
        .iter()
        .any(|value| !value.trim().is_empty())
    }

    /// Splits the legal name into (first, last); a one-word name is all first name.
    pub fn account_names(&self) -> (String, String) {
        let mut words: Vec<&str> = self.legal_name.split_whitespace().collect();
        if words.len() == 1 {
            return (words.remove(0).to_string(), String::new());
        }
        let last = words.pop().unwrap_or_default().to_string();
        (words.join(" "), last)
    }

    /// The heard-about choice and detail joined for the Referral source property.
    pub fn referral_source(&self) -> String {
        match (self.heard_about.trim(), self.heard_about_detail.trim()) {
            ("", detail) => detail.to_string(),
            (choice, "") => choice.to_string(),
            (choice, detail) => format!("{choice}: {detail}"),
        }
    }

    /// The ticked services as one comma-separated string, for display and for
    /// the case property staff read them from.
    pub fn services_line(&self) -> String {
        self.services.join(", ")
    }
}

/// A crude but sufficient email check: one `@` with something either side and a
/// dot in the domain.
fn is_email(value: &str) -> bool {
    let value = value.trim();
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A phone number as `(000) 000-0000`, or the trimmed input when it is not ten
/// digits, so validation can quote back what was typed.
fn normalize_phone(value: &str) -> String {
    format_phone(value).unwrap_or_else(|| value.trim().to_string())
}

fn check_date_of_birth(value: &str) -> Result<(), (&'static str, &'static str)> {
    const MALFORMED: (&str, &str) = (
        "Date of birth: enter a real date",
        "Enter your date of birth as a valid date.",
    );
    if value.is_empty() {
        return Err(("Date of birth: enter your date of birth", "Enter your date of birth."));
    }
    let (year, _, _) = dates::parse_iso(value).ok_or(MALFORMED)?;
    if year < EARLIEST_BIRTH_YEAR {
        return Err(MALFORMED);
    }
    if value >= dates::today().as_str() {
        return Err((
            "Date of birth: must be in the past",
            "Your date of birth must be in the past.",
        ));
    }
    Ok(())
}
