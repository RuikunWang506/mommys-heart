//! Office details an organization can borrow from someone who works there.
//!
//! Organizations are often added with just a name (typed in while filing a
//! contact), while the people filed under them already carry an office address,
//! a work phone and a work email. This module decides, for one such person,
//! which of those values could fill the organization's empty address, phone and
//! website. Nothing here saves anything: staff see each suggestion and choose
//! whether to use it.
//!
//! Only people whose details are about their work are considered. A client's,
//! volunteer's, staff member's or donor's address is usually their home, so
//! those are never offered, and neither is anyone with a CRM account (their
//! details belong to the account). A mobile number is never used as an office
//! phone.

use crate::server_fns::contacts::ContactType;

/// One organization field this can fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OfficeField {
    Address,
    Phone,
    Website,
}

impl OfficeField {
    pub const ALL: [OfficeField; 3] = [OfficeField::Address, OfficeField::Phone, OfficeField::Website];

    pub fn label(self) -> &'static str {
        match self {
            OfficeField::Address => "Address",
            OfficeField::Phone => "Phone",
            OfficeField::Website => "Website",
        }
    }
}

/// What the organization already has. A field counts as missing when blank.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrganizationOffice {
    pub address: String,
    pub phone: String,
    pub website: String,
}

impl OrganizationOffice {
    pub fn is_missing(&self, field: OfficeField) -> bool {
        let value = match field {
            OfficeField::Address => &self.address,
            OfficeField::Phone => &self.phone,
            OfficeField::Website => &self.website,
        };
        value.trim().is_empty()
    }

    pub fn missing_any(&self) -> bool {
        OfficeField::ALL.iter().any(|field| self.is_missing(*field))
    }
}

/// A person filed under the organization, with only what this needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AffiliatedPerson {
    pub types: Vec<ContactType>,
    pub has_account: bool,
    pub archived: bool,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub website: String,
    /// The person's custom properties, as (label, value).
    pub properties: Vec<(String, String)>,
}

/// One value a person could give the organization, and where it came from.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OfficeValue {
    pub field: OfficeField,
    pub value: String,
    /// Shown beside the value, such as "their address" or "their email address".
    pub source: String,
}

/// Contact types whose details are about their work.
const WORK_TYPES: [ContactType; 7] = [
    ContactType::FunderContact,
    ContactType::Partner,
    ContactType::ServiceProvider,
    ContactType::Attorney,
    ContactType::CourtProfessional,
    ContactType::GovernmentAgency,
    ContactType::Vendor,
];

/// Contact types whose details are usually personal, which rule a person out
/// even when they also have a work type.
const PERSONAL_TYPES: [ContactType; 6] = [
    ContactType::Client,
    ContactType::Volunteer,
    ContactType::Staff,
    ContactType::Donor,
    ContactType::EmergencyContact,
    ContactType::BoardMember,
];

/// Whether this person's details can be offered to their organization at all.
pub fn is_eligible(person: &AffiliatedPerson) -> bool {
    !person.archived
        && !person.has_account
        && person.types.iter().any(|t| WORK_TYPES.contains(t))
        && !person.types.iter().any(|t| PERSONAL_TYPES.contains(t))
}

/// Email domains that say nothing about where someone works.
const PERSONAL_EMAIL_DOMAINS: &[&str] = &[
    "aol.com", "att.net", "comcast.net", "gmail.com", "googlemail.com", "gmx.com", "hotmail.com",
    "icloud.com", "live.com", "mac.com", "mail.com", "me.com", "msn.com", "optonline.net",
    "outlook.com", "proton.me", "protonmail.com", "verizon.net", "yahoo.com", "ymail.com",
    "mommysheartinc.org",
];

/// The website a work email address points to: `jane@nylag.org` → `nylag.org`.
/// `None` for a personal mail provider, our own domain, or anything that is not
/// a plausible address.
pub fn website_from_email(email: &str) -> Option<String> {
    let email = email.trim();
    let (local, domain) = email.rsplit_once('@')?;
    if local.is_empty() || local.contains(char::is_whitespace) {
        return None;
    }
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let labels: Vec<&str> = domain.split('.').collect();
    let well_formed = labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        && labels.last().is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()));
    if !well_formed {
        return None;
    }
    // A provider's regional domains (yahoo.co.uk, hotmail.fr) count as personal too.
    const PROVIDERS: &[&str] = &["aol", "gmail", "googlemail", "hotmail", "live", "msn", "outlook", "yahoo"];
    let regional = PROVIDERS.contains(&labels[0])
        && (labels.len() == 2 || (labels.len() == 3 && matches!(labels[1], "co" | "com")));
    let personal = regional || PERSONAL_EMAIL_DOMAINS.contains(&domain.as_str());
    if personal {
        return None;
    }
    Some(domain)
}

/// The first property whose label names this field, such as "Office address".
fn property_for(person: &AffiliatedPerson, field: OfficeField) -> Option<(String, String)> {
    let wanted: &[&str] = match field {
        OfficeField::Address => &[
            "office address",
            "work address",
            "business address",
            "organization address",
            "company address",
        ],
        OfficeField::Phone => &[
            "office phone",
            "work phone",
            "business phone",
            "main phone",
            "organization phone",
            "company phone",
        ],
        OfficeField::Website => &["website", "web site", "organization website", "company website"],
    };
    person.properties.iter().find_map(|(label, value)| {
        let normalized = label
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        (wanted.contains(&normalized.as_str()) && !value.trim().is_empty())
            .then(|| (label.trim().to_string(), value.trim().to_string()))
    })
}

/// The values this person could give the organization, only for the fields it
/// is missing. Empty when the person is not eligible or has nothing to give.
pub fn suggest(org: &OrganizationOffice, person: &AffiliatedPerson) -> Vec<OfficeValue> {
    if !is_eligible(person) {
        return Vec::new();
    }
    let mut values = Vec::new();
    for field in OfficeField::ALL {
        if !org.is_missing(field) {
            continue;
        }
        // A labelled property says outright that it is the office's, so it
        // wins over the person's general field.
        let found = property_for(person, field)
            .map(|(label, value)| (value, format!("their \u{201c}{label}\u{201d}")))
            .or_else(|| match field {
                OfficeField::Address => non_empty(&person.address).map(|v| (v, "their address".into())),
                OfficeField::Phone => non_empty(&person.phone).map(|v| (v, "their phone".into())),
                OfficeField::Website => non_empty(&person.website)
                    .map(|v| (v, "their website".into()))
                    .or_else(|| {
                        website_from_email(&person.email).map(|v| (v, "their email address".into()))
                    }),
            });
        if let Some((value, source)) = found {
            values.push(OfficeValue { field, value, source });
        }
    }
    values
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attorney() -> AffiliatedPerson {
        AffiliatedPerson {
            types: vec![ContactType::Attorney, ContactType::Partner],
            email: "jane.doe@examplelegal.org".into(),
            phone: "(555) 010-2000".into(),
            address: "100 Example Plaza, New York, NY".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_work_email_points_to_its_website() {
        assert_eq!(website_from_email("jane@examplelegal.org").as_deref(), Some("examplelegal.org"));
        assert_eq!(website_from_email(" Jane@Sub.Example.ORG. ").as_deref(), Some("sub.example.org"));
        assert_eq!(website_from_email("jane@gmail.com"), None);
        assert_eq!(website_from_email("jane@yahoo.co.uk"), None);
        assert_eq!(website_from_email("someone@mommysheartinc.org"), None);
        assert_eq!(website_from_email("not an email"), None);
        assert_eq!(website_from_email("jane@localhost"), None);
        assert_eq!(website_from_email("@example.org"), None);
        // "mail" is a common first label of real work domains (mail.example.org).
        assert_eq!(website_from_email("jane@mail.examplelegal.org").as_deref(), Some("mail.examplelegal.org"));
        assert_eq!(website_from_email("jane@live.examplelegal.org").as_deref(), Some("live.examplelegal.org"));
        assert_eq!(website_from_email("jane@hotmail.fr"), None);
    }

    #[test]
    fn only_missing_fields_are_offered() {
        let org = OrganizationOffice { phone: "(555) 010-9999".into(), ..Default::default() };
        let values = suggest(&org, &attorney());
        let fields: Vec<_> = values.iter().map(|v| v.field).collect();
        assert_eq!(fields, vec![OfficeField::Address, OfficeField::Website]);
        assert_eq!(values[0].value, "100 Example Plaza, New York, NY");
        assert_eq!(values[1].value, "examplelegal.org");
        assert_eq!(values[1].source, "their email address");

        // Their own website field comes before a guess from their email.
        let with_site = AffiliatedPerson { website: "https://www.examplelegal.org".into(), ..attorney() };
        let site = suggest(&org, &with_site).into_iter().find(|v| v.field == OfficeField::Website).unwrap();
        assert_eq!(site.value, "https://www.examplelegal.org");
        assert_eq!(site.source, "their website");

        let full = OrganizationOffice {
            address: "x".into(),
            phone: "y".into(),
            website: "z".into(),
        };
        assert!(suggest(&full, &attorney()).is_empty());
        assert!(!full.missing_any());
    }

    #[test]
    fn personal_details_are_never_offered() {
        let org = OrganizationOffice::default();
        for personal in [
            ContactType::Client,
            ContactType::Volunteer,
            ContactType::Staff,
            ContactType::Donor,
            ContactType::EmergencyContact,
            ContactType::BoardMember,
        ] {
            let mut person = attorney();
            person.types.push(personal);
            assert!(suggest(&org, &person).is_empty(), "{personal:?} should rule the person out");
        }
        let mut with_account = attorney();
        with_account.has_account = true;
        assert!(suggest(&org, &with_account).is_empty());
        let mut archived = attorney();
        archived.archived = true;
        assert!(suggest(&org, &archived).is_empty());
        // "Other" alone says nothing about whether the details are work ones.
        let other = AffiliatedPerson { types: vec![ContactType::Other], ..attorney() };
        assert!(suggest(&org, &other).is_empty());
    }

    #[test]
    fn a_labelled_office_property_wins_and_mobile_is_never_used() {
        let mut person = attorney();
        person.phone = String::new();
        person.properties = vec![
            ("Mobile".into(), "(555) 010-3333".into()),
            ("Office  Phone".into(), "(555) 010-4444".into()),
            ("Office address".into(), "  ".into()),
        ];
        let values = suggest(&OrganizationOffice::default(), &person);
        let phone = values.iter().find(|v| v.field == OfficeField::Phone).unwrap();
        assert_eq!(phone.value, "(555) 010-4444");
        assert_eq!(phone.source, "their \u{201c}Office  Phone\u{201d}");
        // A blank property falls back to the person's own address.
        let address = values.iter().find(|v| v.field == OfficeField::Address).unwrap();
        assert_eq!(address.source, "their address");
    }
}
