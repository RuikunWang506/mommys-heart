//! The client's contact details as the case Overview shows them: one place that
//! gathers the name, address, phone, email, safe-contact preferences and
//! emergency contacts a case already holds, wherever they were entered.
//!
//! Three sources, best first: the general intake answers, the client's contact
//! record on the case, and what they typed when signing the Service Agreement
//! online. Pure, so the browser and the tests share it.

use std::collections::BTreeMap;

/// Contact methods that reach the client by phone.
const PHONE_METHODS: &[&str] = &["Call", "Text", "Voicemail"];

/// A person already linked to the case (the client, or an emergency contact).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersonOnFile {
    pub name: String,
    pub email: String,
    pub phone: String,
    /// The case-contact note; for an emergency contact, usually the relationship.
    pub note: String,
}

/// What the client gave with their online signature.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignupOnFile {
    pub legal_name: String,
    pub email: String,
    pub phone: String,
    pub emergency_name: String,
    pub emergency_relationship: String,
    pub emergency_phone: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmergencyLine {
    pub name: String,
    pub relationship: String,
    pub phone: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientCard {
    pub name: String,
    pub preferred_name: String,
    pub address: String,
    /// The intake says the residential address is confidential.
    pub address_confidential: bool,
    pub mailing_address: String,
    pub phone: String,
    pub email: String,
    pub safe_methods: Vec<String>,
    pub unsafe_methods: Vec<String>,
    pub best_time: String,
    pub emergency: Vec<EmergencyLine>,
}

fn first_filled<'a>(values: impl IntoIterator<Item = &'a str>) -> String {
    values
        .into_iter()
        .map(str::trim)
        .find(|value| !value.is_empty())
        .unwrap_or_default()
        .to_string()
}

/// A multi-select answer ("Call, Text") as its separate choices, leaving out
/// "None", which means no method was marked.
fn choices(answer: &str) -> Vec<String> {
    answer
        .split(',')
        .map(str::trim)
        .filter(|choice| !choice.is_empty() && !choice.eq_ignore_ascii_case("none"))
        .map(str::to_string)
        .collect()
}

fn same_person(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    !a.trim().is_empty() && norm(a) == norm(b)
}

impl ClientCard {
    /// Build the card from the intake `answers` (question key to answer), the
    /// client's case contact, the case's emergency contacts and the signup.
    pub fn gather(
        answers: &BTreeMap<String, String>,
        client: Option<&PersonOnFile>,
        emergency_contacts: &[PersonOnFile],
        signup: Option<&SignupOnFile>,
    ) -> Self {
        let answer = |key: &str| answers.get(key).map(String::as_str).unwrap_or_default();
        let intake_name = [answer("First name"), answer("Last name")]
            .into_iter()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let client_name = client.map(|c| c.name.as_str()).unwrap_or_default();
        let signup_name = signup.map(|s| s.legal_name.as_str()).unwrap_or_default();

        let mut emergency: Vec<EmergencyLine> = emergency_contacts
            .iter()
            .filter(|person| !person.name.trim().is_empty())
            .map(|person| EmergencyLine {
                name: person.name.trim().to_string(),
                relationship: person.note.trim().to_string(),
                phone: person.phone.trim().to_string(),
            })
            .collect();
        if let Some(signup) = signup {
            let already = emergency
                .iter()
                .any(|line| same_person(&line.name, &signup.emergency_name));
            if !signup.emergency_name.trim().is_empty() && !already {
                emergency.push(EmergencyLine {
                    name: signup.emergency_name.trim().to_string(),
                    relationship: signup.emergency_relationship.trim().to_string(),
                    phone: signup.emergency_phone.trim().to_string(),
                });
            }
        }

        Self {
            name: first_filled([intake_name.as_str(), client_name, signup_name]),
            preferred_name: answer("Preferred name").trim().to_string(),
            address: answer("Residential street address").trim().to_string(),
            address_confidential: answer("Address is confidential").trim() == "Yes",
            mailing_address: answer("Safe mailing address").trim().to_string(),
            phone: first_filled([
                answer("Phone"),
                client.map(|c| c.phone.as_str()).unwrap_or_default(),
                signup.map(|s| s.phone.as_str()).unwrap_or_default(),
            ]),
            email: first_filled([
                answer("Email"),
                client.map(|c| c.email.as_str()).unwrap_or_default(),
                signup.map(|s| s.email.as_str()).unwrap_or_default(),
            ]),
            safe_methods: choices(answer("Safe contact methods")),
            unsafe_methods: choices(answer("Unsafe contact methods")),
            best_time: answer("Best time to contact").trim().to_string(),
            emergency,
        }
    }

    /// Nothing worth a card: no name and no way to reach anyone.
    pub fn is_empty(&self) -> bool {
        self.name.is_empty()
            && self.phone.is_empty()
            && self.email.is_empty()
            && self.address.is_empty()
            && self.emergency.is_empty()
    }

    fn is_unsafe(&self, method: &str) -> bool {
        self.unsafe_methods
            .iter()
            .any(|unsafe_method| unsafe_method.eq_ignore_ascii_case(method))
    }

    /// "Do not call, text" when the intake marks phone methods unsafe.
    pub fn phone_warning(&self) -> Option<String> {
        let blocked: Vec<String> = PHONE_METHODS
            .iter()
            .filter(|method| self.is_unsafe(method))
            .map(|method| match *method {
                "Voicemail" => "leave voicemail".to_string(),
                other => other.to_lowercase(),
            })
            .collect();
        (!blocked.is_empty()).then(|| format!("Do not {}", blocked.join(", ")))
    }

    pub fn email_warning(&self) -> Option<String> {
        self.is_unsafe("Email").then(|| "Do not email".to_string())
    }

    /// Mail is unsafe, or the home address is confidential.
    pub fn address_warning(&self) -> Option<String> {
        if self.is_unsafe("Mail") {
            Some("Do not send mail".to_string())
        } else if self.address_confidential {
            Some("Confidential address".to_string())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answers(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn intake_answers_come_first() {
        let card = ClientCard::gather(
            &answers(&[
                ("First name", "Dana"),
                ("Last name", "Rivers"),
                ("Phone", "(212) 555-0101"),
            ]),
            Some(&PersonOnFile {
                name: "D. Rivers".into(),
                phone: "212-555-9999".into(),
                email: "dana@example.org".into(),
                ..Default::default()
            }),
            &[],
            None,
        );
        assert_eq!(card.name, "Dana Rivers");
        assert_eq!(card.phone, "(212) 555-0101");
        // The intake left email blank, so the contact record fills it.
        assert_eq!(card.email, "dana@example.org");
    }

    #[test]
    fn signup_fills_what_nothing_else_has() {
        let signup = SignupOnFile {
            legal_name: "Dana Rivers".into(),
            email: "dana@example.org".into(),
            phone: "2125550101".into(),
            emergency_name: "Sam Rivers".into(),
            emergency_relationship: "Sister".into(),
            emergency_phone: "2125550102".into(),
        };
        let card = ClientCard::gather(&BTreeMap::new(), None, &[], Some(&signup));
        assert_eq!(card.name, "Dana Rivers");
        assert_eq!(card.email, "dana@example.org");
        assert_eq!(
            card.emergency,
            vec![EmergencyLine {
                name: "Sam Rivers".into(),
                relationship: "Sister".into(),
                phone: "2125550102".into(),
            }]
        );
        assert!(!card.is_empty());
        assert!(ClientCard::default().is_empty());
    }

    #[test]
    fn an_emergency_contact_is_listed_once() {
        let linked = PersonOnFile {
            name: "Sam  Rivers".into(),
            phone: "2125550102".into(),
            note: "Sister".into(),
            ..Default::default()
        };
        let signup = SignupOnFile {
            emergency_name: "sam rivers".into(),
            ..Default::default()
        };
        let card = ClientCard::gather(&BTreeMap::new(), None, &[linked], Some(&signup));
        assert_eq!(card.emergency.len(), 1);
        assert_eq!(card.emergency[0].relationship, "Sister");
    }

    #[test]
    fn unsafe_methods_raise_warnings() {
        let card = ClientCard::gather(
            &answers(&[
                ("Unsafe contact methods", "Call, Voicemail, Email"),
                ("Safe contact methods", "Text"),
                ("Address is confidential", "Yes"),
            ]),
            None,
            &[],
            None,
        );
        assert_eq!(card.phone_warning().as_deref(), Some("Do not call, leave voicemail"));
        assert_eq!(card.email_warning().as_deref(), Some("Do not email"));
        assert_eq!(card.address_warning().as_deref(), Some("Confidential address"));
        assert_eq!(card.safe_methods, vec!["Text".to_string()]);

        let none = ClientCard::gather(
            &answers(&[("Unsafe contact methods", "None")]),
            None,
            &[],
            None,
        );
        assert!(none.unsafe_methods.is_empty());
        assert_eq!(none.phone_warning(), None);
        assert_eq!(none.address_warning(), None);
    }
}
