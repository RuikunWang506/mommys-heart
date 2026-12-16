//! `GET /api/cases/{case_id}/service-agreement.pdf`: the Service Agreement the
//! client signed online, as a generated PDF. For the client who signed it, and
//! for staff who can view the case's documents.

use axum::{
    extract::Path,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};

use crate::helpers::visibility::Visibility;
use crate::server::auth::AuthUser;
use crate::server::client_agreement_pdf;
use crate::server::db::{audit, client_agreements};
use crate::server::permissions::{has_information_management_access, require_cap};
use crate::server_fns::capabilities::CaseCapability;

pub fn install<S>(router: Router<S>) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    router.route("/api/cases/{case_id}/service-agreement.pdf", get(download))
}

async fn download(AuthUser(viewer): AuthUser, Path(case_id): Path<String>) -> Response {
    // One answer for "no such agreement" and "not yours to see", so the URL
    // does not reveal which cases have a signed agreement.
    let missing = || (StatusCode::NOT_FOUND, "Agreement not found.").into_response();
    let Ok(Some(record)) = client_agreements::for_case(&case_id).await else {
        return missing();
    };
    let is_signer = viewer.id == record.user_id;
    let is_staff = has_information_management_access(&viewer)
        && viewer.role.has_volunteer_privileges()
        && require_cap(&viewer, &case_id, CaseCapability::ViewEvidence)
            .await
            .is_ok();
    if !is_signer && !is_staff {
        return missing();
    }

    let bytes = client_agreement_pdf::render(&record);

    // Staff reading a client's signed paperwork is recorded on the case's
    // staff-only history; the client downloading their own copy is not.
    if !is_signer {
        if let Err(error) = audit::record_with_visibility(
            crate::server::db::pool(),
            audit::Entity::Case,
            &case_id,
            &viewer.full_name(),
            "service_agreement_pdf",
            "",
            "downloaded",
            Visibility::VolunteerOnly,
        )
        .await
        {
            tracing::warn!("could not record service agreement download: {error}");
        }
    }

    (
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"service-agreement.pdf\"".to_string(),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        bytes,
    )
        .into_response()
}
