//! Provisioning a case's folder, and keeping the library's sharing invitations
//! in step with the app's own permissions.
//!
//! Two operations live here, and between them they are the only things that
//! write to the library's *structure* or its *access*:
//!
//! * [`ensure_case_folder`] — create a case's folder and its standing
//!   sub-folders, idempotently.
//! * [`sync_case_access`] — make the invitations on those folders match the
//!   capabilities recorded in `case_assignments`.
//!
//! # Why reconcile rather than grant and revoke in place
//!
//! Case access changes in six different places (assignment, a single capability
//! toggle, a batch save, unassignment, an approved access request, account
//! deactivation). Issuing an invitation at each of them would mean six chances
//! to forget the matching revoke. Instead every one of those places calls
//! [`sync_case_access`], which computes what access *should* look like and
//! changes only the difference. Granting and revoking are then the same code
//! path, and a call that fails is repaired by the next one rather than leaving
//! access permanently wrong.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use tokio::sync::Mutex;

use crate::helpers::new_case_folders::NEW_CASE_FOLDERS;
use crate::server::db::{case_documents as db, cases};
use crate::server::sharepoint::{case_folder_name, store, DocumentRole};

/// Create a case's folder and the standing tree inside it, and record where it
/// landed. Returns the folder reference.
///
/// Idempotent in both directions: a folder that already exists is adopted rather
/// than duplicated, so this is safe to call again after a failure, on a case
/// created before the feature existed, or from the "Set up documents folder"
/// button on the case page.
pub async fn ensure_case_folder(case_id: &str) -> Result<db::CaseFolderRef, String> {
    // The same per-case lock the reconcile takes, so two requests arriving
    // together for an unprovisioned case cannot both walk the creation path.
    let case_lock = lock_for(case_id).await;
    let _guard = case_lock.lock().await;

    let store = store()?;

    let case_name = cases::name(case_id)
        .await
        .map_err(|e| format!("database error: {e}"))?
        .ok_or_else(|| "that case no longer exists".to_string())?;

    // An existing folder is reused: the id is what identifies it, so a case
    // renamed since provisioning keeps the folder it already has.
    let existing = db::folder_ref(case_id)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let case_folder = if existing.is_ready() {
        crate::server::sharepoint::FolderRef {
            item_id: existing.item_id.clone(),
            web_url: existing.web_url.clone(),
        }
    } else {
        let root = store.ensure_root().await?;
        let folder = store
            .ensure_folder(&root.item_id, &case_folder_name(case_id, &case_name))
            .await?;
        db::set_folder_ref(case_id, &folder.item_id, &folder.web_url)
            .await
            .map_err(|e| format!("database error: {e}"))?;
        folder
    };

    // The standing tree every case starts with. Declared in code, created here,
    // and never mirrored into a table.
    for spec in NEW_CASE_FOLDERS {
        let top = store.ensure_folder(&case_folder.item_id, spec.name).await?;
        for child in spec.children {
            store.ensure_folder(&top.item_id, child).await?;
        }
    }

    Ok(db::CaseFolderRef {
        item_id: case_folder.item_id,
        web_url: case_folder.web_url,
    })
}

/// The case's folder, creating it if the case does not have one yet.
///
/// This is what every document request resolves through, so a case that predates
/// the SharePoint feature — or whose provisioning failed when it was created —
/// gets its standing folders the first time somebody opens its Documents panel,
/// rather than showing an error nobody can act on.
///
/// It also recovers a case whose folder exists in the library but whose stored
/// pointer was lost (a database restored from an older backup, say):
/// [`ensure_case_folder`] adopts the folder that is already there by name rather
/// than creating a second one.
pub async fn ensure_folder_ref(case_id: &str) -> Result<db::CaseFolderRef, String> {
    let existing = db::folder_ref(case_id)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    if existing.is_ready() {
        return Ok(existing);
    }

    tracing::info!("case {case_id} has no documents folder; creating it now");
    let folder = ensure_case_folder(case_id).await?;
    // The new folders need their sharing invitations. Spawned, so opening the
    // panel does not wait on it.
    sync_case_access(case_id.to_string());
    Ok(folder)
}

/// The folders directly in the case root that this case could be linked to.
///
/// Left out: the volunteer root, templates and holding folders
/// ([`is_unlinkable_folder`](super::is_unlinkable_folder)), and any folder
/// another case already uses. The case's own current folder stays in, so the
/// list shows where it points now.
pub async fn linkable_folders(case_id: &str) -> Result<Vec<String>, String> {
    let store = store()?;
    let root = store.ensure_root().await?;
    let in_use: HashMap<String, String> = db::folders_in_use()
        .await
        .map_err(|e| format!("database error: {e}"))?
        .into_iter()
        .collect();
    Ok(store
        .list_children(&root.item_id)
        .await?
        .into_iter()
        .filter(|entry| entry.is_folder && !super::is_unlinkable_folder(&entry.name))
        .filter(|entry| {
            in_use
                .get(&entry.item_id)
                .is_none_or(|owner| owner == case_id)
        })
        .map(|entry| entry.name)
        .collect())
}

/// What linking a case to an existing folder did.
pub struct LinkedFolder {
    /// The case's folder before, for the change log. Empty if it had none.
    pub previous_url: String,
    /// The case's folder now.
    pub web_url: String,
    /// Whether the previous folder was in another library (the old site, once
    /// case folders have moved), so its sharing could not be withdrawn here.
    pub previous_elsewhere: bool,
}

/// Point a case at a client folder that already exists in the case root, such
/// as one filed by hand before the CRM was used, and move the case team's
/// access to it.
///
/// The team's invitations on the previous folder are withdrawn first. When the
/// previous folder is in this library, every withdrawal must succeed or the
/// case stays where it was, with its access restored. When it is not (the case
/// library has moved site), there is nothing here to withdraw from: the records
/// are dropped and the old site's sharing is left to be cleaned up there.
///
/// Afterwards the standing folders are added to the new folder (existing ones
/// and their files are kept), access is issued on it, and filed case-note links
/// are pointed at the copies in its `Case Notes` folder, if they were moved
/// there.
pub async fn link_case_folder(case_id: &str, folder_name: &str) -> Result<LinkedFolder, String> {
    let store = store()?;
    // Matched exactly against the folders that are there, so no other check on
    // the name is needed beyond keeping it to one level.
    let name = folder_name.trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err("choose a folder directly in the client library".to_string());
    }
    if super::is_unlinkable_folder(name) {
        return Err(format!("'{name}' cannot be linked to a case"));
    }

    // One link at a time across all cases, so two admins cannot claim the same
    // folder for different cases at once.
    let link_lock = LINK_LOCK.get_or_init(|| Mutex::new(()));
    let _link_guard = link_lock.lock().await;

    let (linked, previous_elsewhere, previous_url) = {
        let case_lock = lock_for(case_id).await;
        let _guard = case_lock.lock().await;

        cases::name(case_id)
            .await
            .map_err(|e| format!("database error: {e}"))?
            .ok_or_else(|| "that case no longer exists".to_string())?;

        let root = store.ensure_root().await?;
        let target = store
            .list_children(&root.item_id)
            .await?
            .into_iter()
            .find(|entry| entry.is_folder && entry.name == name)
            .ok_or_else(|| format!("there is no folder named '{name}'"))?;

        let owner = db::case_using_folder(&target.item_id)
            .await
            .map_err(|e| format!("database error: {e}"))?;
        if let Some(other) = owner.filter(|other| other != case_id) {
            return Err(format!("that folder is already used by case {other}"));
        }

        let previous = db::folder_ref(case_id)
            .await
            .map_err(|e| format!("database error: {e}"))?;
        let mut previous_elsewhere = false;
        if previous.is_ready() && previous.item_id != target.item_id {
            let recorded = db::recorded_grants(case_id)
                .await
                .map_err(|e| format!("database error: {e}"))?;
            if store.item_exists(&previous.item_id).await? {
                for grant in &recorded {
                    let withdrawn = match top_folder_id(store, &previous.item_id, &grant.folder_name)
                        .await
                    {
                        Ok(Some(id)) => store.revoke(&id, &grant.permission_id).await,
                        Ok(None) => Ok(()),
                        Err(e) => Err(e),
                    };
                    if let Err(e) = withdrawn {
                        drop(_guard);
                        // Reissue anything already withdrawn, on the folder the
                        // case still uses.
                        if let Err(restore) = reconcile(case_id).await {
                            tracing::warn!(
                                "could not restore document access for case {case_id}: {restore}"
                            );
                        }
                        return Err(format!(
                            "could not withdraw access on the current folder, so nothing was changed: {e}"
                        ));
                    }
                    db::forget_grant(case_id, &grant.user_id, &grant.folder_name)
                        .await
                        .map_err(|e| format!("database error: {e}"))?;
                }
            } else {
                previous_elsewhere = true;
                for grant in &recorded {
                    db::forget_grant(case_id, &grant.user_id, &grant.folder_name)
                        .await
                        .map_err(|e| format!("database error: {e}"))?;
                }
                tracing::warn!(
                    "case {case_id}'s previous folder is not in this library; {} invitation(s) \
                     there were not withdrawn and are left for cleanup on that site",
                    recorded.len()
                );
            }
        }

        db::set_folder_ref(case_id, &target.item_id, &target.web_url)
            .await
            .map_err(|e| format!("database error: {e}"))?;
        (target, previous_elsewhere, previous.web_url)
    };

    // Standing folders and access, each taking the case lock themselves.
    ensure_case_folder(case_id).await?;
    reconcile(case_id).await?;
    refresh_filed_note_links(store, case_id, &linked.item_id).await;

    Ok(LinkedFolder {
        previous_url,
        web_url: linked.web_url,
        previous_elsewhere,
    })
}

/// Point each filed case-note link at the file in the case's `Case Notes`
/// folder, where it is after the folders were moved. A file that is not there
/// keeps its old link. Best-effort: failures are logged.
async fn refresh_filed_note_links(
    store: &dyn super::DocumentStore,
    case_id: &str,
    case_item_id: &str,
) {
    use crate::server::db::case_note_documents;

    let documents = match case_note_documents::for_case(case_id).await {
        Ok(documents) => documents,
        Err(e) => {
            tracing::warn!("could not read filed notes for case {case_id}: {e}");
            return;
        }
    };
    for document in documents {
        match store
            .resolve_item(case_item_id, &document.relative_path())
            .await
        {
            Ok(Some(found)) if found.web_url != document.web_url => {
                if let Err(e) =
                    case_note_documents::set_web_url(&document.note_id, &found.web_url).await
                {
                    tracing::warn!("could not update the link to note {}: {e}", document.note_id);
                }
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(
                "could not find the filed copy of note {} on case {case_id}: {e}",
                document.note_id
            ),
        }
    }
}

/// Make the library's sharing invitations for a case match the app's own
/// permissions. Best-effort: errors are logged, never returned to the caller.
///
/// Spawned rather than awaited by its callers, exactly like
/// [`crate::server::notifications::notify_case`], so a slow or unreachable
/// library never delays a permission change in the CRM.
pub fn sync_case_access(case_id: String) {
    tokio::spawn(async move {
        if let Err(e) = reconcile(&case_id).await {
            tracing::warn!("could not sync document access for case {case_id}: {e}");
        }
    });
}

/// One lock per case, so two reconciles of the same case never interleave.
///
/// Without this, two overlapping runs both read "nothing granted yet" and both
/// issue an invitation; the second overwrites the first's row and the first
/// permission is left live in the library with its id recorded nowhere — access
/// that can never be revoked. Several call sites fire at once (a batch save
/// spawns one task per case, two admins can edit the same case), so the overlap
/// is ordinary rather than exotic.
static CASE_LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();

/// Held for the whole of a link, across every case.
static LINK_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

async fn lock_for(case_id: &str) -> Arc<Mutex<()>> {
    let locks = CASE_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = locks.lock().await;
    map.entry(case_id.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

/// The reconciliation itself, awaited. Separate from [`sync_case_access`] so the
/// one-shot check command and the startup reconciler can wait for the outcome
/// and report it.
pub async fn reconcile(case_id: &str) -> Result<(), String> {
    let case_lock = lock_for(case_id).await;
    let _guard = case_lock.lock().await;

    let store = store()?;

    let folder = db::folder_ref(case_id)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    if !folder.is_ready() {
        // Nothing to grant access *to* yet. Provisioning will call back here.
        return Ok(());
    }

    let desired = db::desired_grants(case_id)
        .await
        .map_err(|e| format!("database error: {e}"))?;
    let recorded = db::recorded_grants(case_id)
        .await
        .map_err(|e| format!("database error: {e}"))?;

    // What access *should* exist: one entry per (user, top-level folder) pair
    // the user's audience allows.
    let mut wanted: Vec<(String, String, DocumentRole, String)> = Vec::new();
    for grant in &desired {
        for spec in NEW_CASE_FOLDERS {
            // The audience gate. A client is never invited to a volunteer-only
            // folder, whatever capabilities they hold on the case.
            if spec.visibility.is_restricted() && !grant.sees_volunteer_only {
                continue;
            }
            wanted.push((
                grant.user_id.clone(),
                spec.name.to_string(),
                grant.role,
                grant.email.clone(),
            ));
        }
    }

    // Withdraw anything recorded that is no longer wanted, or whose role or
    // address has changed (re-granted below with the new one).
    //
    // One failure must not abort the pass: a revoke that cannot be completed now
    // would otherwise skip every remaining revoke *and* every grant, and would
    // keep doing so on each later attempt — turning one stuck permission into a
    // case whose access never updates again.
    for existing in &recorded {
        let still_wanted = wanted.iter().any(|(user_id, folder_name, role, email)| {
            *user_id == existing.user_id
                && *folder_name == existing.folder_name
                && role.slug() == existing.role
                && email.eq_ignore_ascii_case(&existing.email)
        });
        if still_wanted {
            continue;
        }
        let item_id = match top_folder_id(store, &folder.item_id, &existing.folder_name).await {
            Ok(Some(id)) => id,
            Ok(None) => continue,
            Err(e) => {
                tracing::warn!(
                    "could not find folder '{}' on case {case_id} to revoke access: {e}",
                    existing.folder_name
                );
                continue;
            }
        };
        if let Err(e) = store.revoke(&item_id, &existing.permission_id).await {
            tracing::warn!(
                "could not revoke document access for {} on case {case_id} folder '{}': {e}",
                existing.user_id,
                existing.folder_name
            );
            continue;
        }
        db::forget_grant(case_id, &existing.user_id, &existing.folder_name)
            .await
            .map_err(|e| format!("database error: {e}"))?;
        tracing::info!(
            "revoked document access for {} on case {case_id} folder '{}'",
            existing.user_id,
            existing.folder_name
        );
    }

    // Issue anything wanted that is not already recorded exactly as wanted.
    for (user_id, folder_name, role, email) in &wanted {
        let already = recorded.iter().any(|existing| {
            existing.user_id == *user_id
                && existing.folder_name == *folder_name
                && existing.role == role.slug()
                && existing.email.eq_ignore_ascii_case(email)
        });
        if already {
            continue;
        }
        let item_id = match top_folder_id(store, &folder.item_id, folder_name).await {
            Ok(Some(id)) => id,
            Ok(None) => continue,
            Err(e) => {
                tracing::warn!(
                    "could not find folder '{folder_name}' on case {case_id} to grant access: {e}"
                );
                continue;
            }
        };
        match store.invite(&item_id, email, *role).await {
            Ok(permission) => {
                db::record_grant(
                    case_id,
                    user_id,
                    folder_name,
                    &permission.permission_id,
                    *role,
                    email,
                )
                .await
                .map_err(|e| format!("database error: {e}"))?;
                tracing::info!(
                    "granted {} document access to {email} on case {case_id} folder '{folder_name}'",
                    role.slug()
                );
            }
            // One address the tenant will not share with (commonly an external
            // recipient where external sharing is off) must not stop the rest.
            Err(e) => tracing::warn!(
                "could not invite {email} to case {case_id} folder '{folder_name}': {e}"
            ),
        }
    }

    Ok(())
}

/// The library id of one of a case's top-level folders, or `None` when it is
/// not there — which happens only if provisioning was interrupted.
async fn top_folder_id(
    store: &dyn super::DocumentStore,
    case_item_id: &str,
    folder_name: &str,
) -> Result<Option<String>, String> {
    store.resolve_path(case_item_id, folder_name).await
}

/// Finish provisioning for cases that have no documents folder yet.
///
/// Runs once in the background at startup. A case created while the library was
/// unreachable gets its folder here rather than waiting for somebody to notice
/// and press a button.
pub fn start_provisioning_backfill() {
    tokio::spawn(async move {
        // Wait a moment so startup logging is not interleaved with this.
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;

        let case_ids = match db::unprovisioned_case_ids(50).await {
            Ok(ids) => ids,
            Err(e) => {
                tracing::warn!("could not look for unprovisioned case folders: {e}");
                return;
            }
        };
        if case_ids.is_empty() {
            return;
        }
        tracing::info!(
            "creating document folders for {} case(s) that had none",
            case_ids.len()
        );
        for case_id in case_ids {
            match ensure_case_folder(&case_id).await {
                Ok(_) => {
                    if let Err(e) = reconcile(&case_id).await {
                        tracing::warn!("could not sync access for case {case_id}: {e}");
                    }
                }
                Err(e) => {
                    tracing::warn!("could not create the document folder for {case_id}: {e}");
                    // The library is likely unreachable; stop rather than
                    // hammering it once per case.
                    return;
                }
            }
        }
    });
}
