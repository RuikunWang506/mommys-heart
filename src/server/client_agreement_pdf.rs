//! Render a client's signed Service Agreement as a PDF: the wording they
//! accepted, the details they gave with it, and their electronic signature.
//!
//! Built from the stored record on demand, like the volunteer agreement, using
//! the same page layout.

use printpdf::{PdfDocument, PdfSaveOptions};

use crate::helpers::terms::{
    CONSENT_CHECKBOX_LABEL, ELECTRONIC_CONSENT, ELECTRONIC_CONSENT_HEADING, ELECTRONIC_EXECUTION,
    ELECTRONIC_EXECUTION_HEADING, FOUNDATION_SIGNATORY, FOUNDATION_SIGNATORY_TITLE,
    TERMS_ATTESTATION, TERMS_SECTIONS, TERMS_VERSION,
};
use crate::helpers::volunteer_details::format_dob;
use crate::server::db::client_agreements::ClientAgreementRecord;
use crate::server::volunteer_agreement_pdf::{Layout, BODY_SIZE, FOOTER_SIZE, TITLE_SIZE};

/// Render the agreement in `record` as PDF bytes.
pub fn render(record: &ClientAgreementRecord) -> Vec<u8> {
    let generated_at = chrono::Local::now()
        .format("%m-%d-%Y %I:%M %p")
        .to_string();
    let current_wording = record.terms_version == TERMS_VERSION;
    let mut layout = Layout::new();

    layout.paragraph(
        "Mommy\u{2019}s Heart, Inc. \u{2014} Service Agreement",
        TITLE_SIZE,
        true,
        0.0,
    );
    layout.gap(2.0);
    layout.paragraph(
        &format!("Record of acceptance for {}", record.legal_name.trim()),
        BODY_SIZE,
        false,
        0.0,
    );

    layout.heading("Acceptance");
    layout.field("Recipient of Services", &record.legal_name);
    layout.field("Account email", &record.account_email);
    layout.field("Signed on", &record.signed_at);
    layout.field("Agreement version", &record.terms_version);

    layout.heading("Recipient information");
    layout.field("Email", &record.email);
    layout.field("Phone", &record.phone);
    layout.field("Date of birth", &format_dob(&record.date_of_birth));
    layout.field("Services requested", &record.services_requested);
    layout.field("Emergency contact", &record.emergency_name);
    layout.field("Relationship", &record.emergency_relationship);
    layout.field("Emergency contact phone", &record.emergency_phone);

    layout.heading("Agreement text");
    if current_wording {
        for section in TERMS_SECTIONS {
            if !section.heading.is_empty() {
                layout.gap(2.0);
                layout.paragraph(section.heading, BODY_SIZE + 0.5, true, 0.0);
            }
            for paragraph in section.paragraphs {
                layout.paragraph(paragraph, BODY_SIZE, false, 0.0);
                layout.gap(1.5);
            }
        }
        layout.heading("Attestation");
        layout.paragraph(TERMS_ATTESTATION, BODY_SIZE, false, 0.0);
        layout.heading(ELECTRONIC_CONSENT_HEADING);
        layout.paragraph(ELECTRONIC_CONSENT, BODY_SIZE, false, 0.0);
        layout.gap(3.0);
        // The marker shows the box the signer actually ticked.
        let marker = if record.electronic_consent { "[X]" } else { "[ ]" };
        layout.paragraph(
            &format!("{marker} {CONSENT_CHECKBOX_LABEL}"),
            BODY_SIZE,
            false,
            0.0,
        );
    } else {
        // Showing today's wording for an older acceptance would misrepresent
        // what was agreed to.
        layout.paragraph(
            &format!(
                "This acceptance records version {}, which is not the wording this version of the application carries. The text is omitted rather than showing wording the signer never saw.",
                record.terms_version
            ),
            BODY_SIZE,
            false,
            0.0,
        );
        layout.gap(2.0);
        layout.field(
            "Acknowledgment box",
            if record.electronic_consent {
                "Checked at signing"
            } else {
                "Not recorded"
            },
        );
    }

    layout.heading("Electronic signature");
    layout.paragraph(
        "The signer typed the name below and acknowledged that it is their electronic signature, with the same effect as a handwritten one.",
        BODY_SIZE,
        false,
        0.0,
    );
    layout.gap(2.0);
    layout.field("Recipient\u{2019}s full legal name", &record.legal_name);
    let signed_for_minor = !record.guardian_name.trim().is_empty();
    if signed_for_minor {
        layout.field("Minor", &record.minor_name);
        layout.field("Signed by parent or legal guardian", &record.guardian_name);
        layout.field("Guardian\u{2019}s relationship", &record.guardian_relationship);
        layout.field("Guardian\u{2019}s email", &record.guardian_email);
    }
    let signature = if signed_for_minor && !record.guardian_signature.trim().is_empty() {
        record.guardian_signature.trim()
    } else {
        record.signature_name.trim()
    };
    layout.gap(4.0);
    layout.line(
        if signature.is_empty() { "Not provided" } else { signature },
        13.0,
        false,
        0.0,
    );
    layout.rule(90.0);
    layout.line("Electronic signature", FOOTER_SIZE, false, 0.0);
    layout.field("Signed on", &record.signed_at);

    layout.heading("For Mommy\u{2019}s Heart, Inc.");
    layout.gap(4.0);
    layout.line(FOUNDATION_SIGNATORY, 13.0, false, 0.0);
    layout.rule(90.0);
    layout.line("Countersignature", FOOTER_SIZE, false, 0.0);
    layout.field("Name", FOUNDATION_SIGNATORY);
    layout.field("Title", FOUNDATION_SIGNATORY_TITLE);

    if current_wording {
        layout.heading(ELECTRONIC_EXECUTION_HEADING);
        layout.paragraph(ELECTRONIC_EXECUTION, BODY_SIZE, false, 0.0);
    }

    let pages = layout.finish("Service Agreement", &record.terms_version, &generated_at);
    let mut document = PdfDocument::new("Service Agreement");
    document
        .with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut Vec::new())
}
