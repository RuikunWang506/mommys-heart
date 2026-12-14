//! Users, their per-case capability assignments, and admin mutations.

use crate::server::db::{audit, clients, contacts, deactivations, ids, pool};
use crate::server_fns::capabilities::{CaseAssignment, CaseCapability};
use crate::server_fns::pagination::Page;
use crate::server_fns::profile::ProfileEdit;
use crate::server_fns::users::{
    AccountRole, Activity, AgreementStatus, User, UserDirectoryItem, UserDirectoryRoleGroup,
    VolunteerListItem, ACTIVE_WITHIN_DAYS,
};
use std::collections::BTreeMap;

#[derive(sqlx::FromRow)]
struct UserRow {
    id: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    home_address: String,
    role: String,
    information_management_access: bool,
}

impl UserRow {
    /// Build the domain user. `deactivation` is left `None`: it is an extra
    /// query, and only the admin detail view needs it, so [`get`] fills it in
    /// rather than every list and session lookup paying for a join.
    fn into_user(self, assigned_cases: Vec<CaseAssignment>) -> User {
        User {
            id: self.id,
            first_name: self.first_name,
            last_name: self.last_name,
            email: self.email,
            phone: self.phone,
            home_address: self.home_address,
            role: AccountRole::from_slug(&self.role).unwrap_or(AccountRole::Client),
            information_management_access: self.information_management_access,
            assigned_cases,
            deactivation: None,
        }
    }
}

#[derive(sqlx::FromRow)]
struct DirectoryRow {
    id: String,
    first_name: String,
    last_name: String,
    email: String,
    role: String,
    agreement_version: Option<String>,
    assignment_count: i64,
    assignment_capabilities: Option<Vec<String>>,
    active: Option<bool>,
    last_active: Option<String>,
}

impl DirectoryRow {
    fn into_item(self, current_version: &str) -> Result<UserDirectoryItem, sqlx::Error> {
        let role = AccountRole::from_slug(&self.role).ok_or_else(|| {
            sqlx::Error::Decode(format!("invalid account role slug: {:?}", self.role).into())
        })?;
        let assignment_count = self.assignment_count.max(0);
        Ok(UserDirectoryItem {
            id: self.id,
            first_name: self.first_name,
            last_name: self.last_name,
            email: self.email,
            role,
            agreement: (role == AccountRole::Volunteer).then_some(
                if self.agreement_version.as_deref() == Some(current_version) {
                    AgreementStatus::Completed
                } else {
                    AgreementStatus::Outstanding
                },
            ),
            assignment_count,
            assignment_summary: assignment_summary(
                role,
                assignment_count,
                self.assignment_capabilities.as_deref().unwrap_or(&[]),
            ),
            activity: role
                .has_volunteer_privileges()
                .then(|| activity_of(self.active)),
            last_active: self.last_active.unwrap_or_default(),
        })
    }
}

/// SQL for whether `u` used the CRM within [`ACTIVE_WITHIN_DAYS`].
fn active_sql() -> String {
    format!("COALESCE(u.last_active_at > now() - interval '{ACTIVE_WITHIN_DAYS} days', false)")
}

/// SQL for `u`'s last CRM use as "Mon D, YYYY" in Eastern time.
const LAST_ACTIVE_SQL: &str =
    "to_char(u.last_active_at AT TIME ZONE 'America/New_York', 'FMMon FMDD, YYYY')";

fn activity_of(active: Option<bool>) -> Activity {
    if active.unwrap_or(false) {
        Activity::Active
    } else {
        Activity::Inactive
    }
}

/// Record that a user is using the CRM. Writes at most once an hour per user
/// per server, so busy pages don't add a write to every request.
pub fn note_activity(user_id: &str) {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    static SEEN: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    let now = Instant::now();
    {
        let mut seen = SEEN
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if seen
            .get(user_id)
            .is_some_and(|last| now.duration_since(*last) < Duration::from_secs(3600))
        {
            return;
        }
        seen.insert(user_id.to_string(), now);
    }
    let user_id = user_id.to_string();
    tokio::spawn(async move {
        if let Err(e) = sqlx::query("UPDATE users SET last_active_at = now() WHERE id = $1")
            .bind(&user_id)
            .execute(pool())
            .await
        {
            tracing::warn!("could not record activity for {user_id}: {e}");
        }
    });
}

fn escaped_like_pattern(search: &str) -> Option<String> {
    let term = search.trim();
    if term.is_empty() {
        None
    } else {
        Some(format!(
            "%{}%",
            term.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        ))
    }
}

fn assignment_summary(
    role: AccountRole,
    assignment_count: i64,
    capability_slugs: &[String],
) -> String {
    // A site admin holds every capability everywhere, so a count of stored
    // assignments would understate their access.
    if role.has_full_case_access() {
        return "Every case".to_string();
    }
    if assignment_count <= 0 {
        return "No case access".to_string();
    }

    let mut labels = capability_slugs
        .iter()
        .filter_map(|slug| CaseCapability::from_slug(slug))
        .map(CaseCapability::label)
        .collect::<Vec<_>>();
    labels.sort_unstable();
    labels.dedup();

    let case_word = if assignment_count == 1 {
        "case"
    } else {
        "cases"
    };
    if labels.is_empty() {
        format!("{assignment_count} {case_word}")
    } else {
        format!("{assignment_count} {case_word} · {}", labels.join(", "))
    }
}

fn directory_role_filter(group: UserDirectoryRoleGroup) -> &'static str {
    match group {
        UserDirectoryRoleGroup::Volunteer => "u.role = 'volunteer'",
        UserDirectoryRoleGroup::Client => "u.role = 'client'",
        UserDirectoryRoleGroup::Other => "u.role IN ('operations_admin', 'site_admin')",
        UserDirectoryRoleGroup::Deactivated => "u.role = 'deactivated'",
    }
}

/// Count of users (used to decide whether to seed).
pub async fn count() -> Result<i64, sqlx::Error> {
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(pool())
        .await?;
    Ok(n)
}

/// Allocate a fresh user id.
///
/// Unlike most records, a user id is addressable in a URL (`/profile/<id>`), so
/// it is drawn from the CSPRNG rather than the shared sequence: a sequential
/// `u-5` would let anyone walk the whole user table and read off how many
/// accounts exist and the order they signed up in.
pub fn next_id() -> String {
    ids::opaque("u")
}

/// Whether a user with this email (case-insensitive) already exists.
pub async fn email_exists(email: &str) -> Result<bool, sqlx::Error> {
    let exists: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM users WHERE lower(email) = lower($1) LIMIT 1")
            .bind(email)
            .fetch_optional(pool())
            .await?;
    Ok(exists.is_some())
}

/// What can go wrong changing an account's primary email. The `Display` text is
/// what the admin reads.
#[derive(Debug)]
pub enum EmailChangeError {
    Database(sqlx::Error),
    NotFound,
    Taken,
}

impl std::fmt::Display for EmailChangeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "{error}"),
            Self::NotFound => write!(formatter, "That account no longer exists."),
            Self::Taken => write!(
                formatter,
                "Another account already uses that email address."
            ),
        }
    }
}

impl From<sqlx::Error> for EmailChangeError {
    fn from(error: sqlx::Error) -> Self {
        // A race on the case-insensitive email index reads as a plain message.
        if let sqlx::Error::Database(database) = &error {
            if database.constraint().is_some_and(|constraint| {
                constraint == "users_email_lower_idx" || constraint == "users_email_key"
            }) {
                return Self::Taken;
            }
        }
        Self::Database(error)
    }
}

/// Replace a user's primary email inside `tx`, auditing the change. Returns the
/// previous address, or `None` when it already matched (case-insensitively).
pub async fn set_email_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: &str,
    new_email: &str,
    actor: &str,
) -> Result<Option<String>, EmailChangeError> {
    let current: Option<String> =
        sqlx::query_scalar("SELECT email FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;
    let Some(current) = current else {
        return Err(EmailChangeError::NotFound);
    };
    if current.eq_ignore_ascii_case(new_email) {
        return Ok(None);
    }

    let taken: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM users WHERE lower(email) = lower($1) AND id <> $2 LIMIT 1",
    )
    .bind(new_email)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await?;
    if taken.is_some() {
        return Err(EmailChangeError::Taken);
    }

    sqlx::query("UPDATE users SET email = $1 WHERE id = $2")
        .bind(new_email)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    audit::record_in_transaction(
        tx,
        audit::Entity::User,
        user_id,
        actor,
        "email",
        &current,
        new_email,
    )
    .await?;
    Ok(Some(current))
}

/// Replace a user's primary email in its own transaction. Used by the admin
/// user screen; the volunteer approval path uses [`set_email_in`] so the change
/// lands with the approval.
pub async fn set_email(
    user_id: &str,
    new_email: &str,
    actor_id: &str,
    actor: &str,
) -> Result<Option<String>, EmailChangeError> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_id).await?;
    let previous = set_email_in(&mut tx, user_id, new_email, actor).await?;
    tx.commit().await?;
    Ok(previous)
}

/// Overwrite a user's password hash. Used by the self-service password-reset
/// flow after a valid reset token is consumed.
pub async fn set_password_hash(user_id: &str, password_hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(password_hash)
        .bind(user_id)
        .execute(pool())
        .await?;
    Ok(())
}

/// Insert a user with a pre-computed password hash. Used by registration and by
/// the initial seed. The caller supplies the id (or use [`next_id`]).
#[allow(clippy::too_many_arguments)]
pub async fn insert(
    id: &str,
    first_name: &str,
    last_name: &str,
    email: &str,
    phone: &str,
    home_address: &str,
    password_hash: &str,
    role: AccountRole,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    insert_in(
        &mut tx,
        id,
        first_name,
        last_name,
        email,
        phone,
        home_address,
        password_hash,
        role,
    )
    .await?;
    tx.commit().await
}

/// Insert a user as part of a larger transaction.
#[allow(clippy::too_many_arguments)]
pub async fn insert_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: &str,
    first_name: &str,
    last_name: &str,
    email: &str,
    phone: &str,
    home_address: &str,
    password_hash: &str,
    role: AccountRole,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO users (id, first_name, last_name, email, phone, home_address, password_hash, role)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(first_name)
    .bind(last_name)
    .bind(email)
    .bind(phone)
    .bind(home_address)
    .bind(password_hash)
    .bind(role.slug())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A single user's summary (id + display name) by id, or `None` if no such user
/// exists. The name falls back to the id when unset.
pub async fn summary(
    id: &str,
) -> Result<Option<crate::server_fns::users::UserSummary>, sqlx::Error> {
    use crate::server_fns::users::UserSummary;

    let row: Option<(String, Option<String>, Option<String>, String, bool)> = sqlx::query_as(
        "SELECT id, first_name, last_name, role, information_management_access
         FROM users
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool())
    .await?;

    let Some((id, first_name, last_name, role, information_management_access)) = row else {
        return Ok(None);
    };
    let role = AccountRole::from_slug(&role).ok_or_else(|| {
        sqlx::Error::Decode(format!("invalid account role slug: {role:?}").into())
    })?;

    Ok(Some(UserSummary {
        first_name: first_name.unwrap_or_else(|| id.clone()),
        last_name: last_name.unwrap_or_else(|| id.clone()),
        id,
        role,
        information_management_access,
    }))
}

/// Case-insensitive search over users, returning up to `limit` id + display name
/// summaries. Empty search returns the first `limit` users. Metacharacters in
/// the search term are escaped so user input is matched literally.
pub async fn search_user_summaries(
    query: &str,
    limit: i64,
) -> Result<Vec<crate::server_fns::users::UserSummary>, sqlx::Error> {
    use crate::server_fns::users::UserSummary;

    let limit = limit.clamp(1, 50);

    let pattern = escaped_like_pattern(query);

    let rows: Vec<(String, Option<String>, Option<String>, String, bool)> = sqlx::query_as(
        "SELECT id, first_name, last_name, role, information_management_access
         FROM users
         WHERE role <> 'deactivated'
           AND ($1::text IS NULL
            OR id ILIKE $1
            OR first_name ILIKE $1
            OR last_name ILIKE $1
            OR (first_name || ' ' || last_name) ILIKE $1
            OR email ILIKE $1)
         ORDER BY first_name NULLS LAST, id
         LIMIT $2",
    )
    .bind(&pattern)
    .bind(limit)
    .fetch_all(pool())
    .await?;

    rows.into_iter()
        .map(
            |(id, first_name, last_name, role, information_management_access)| {
                let role = AccountRole::from_slug(&role).ok_or_else(|| {
                    sqlx::Error::Decode(format!("invalid account role slug: {role:?}").into())
                })?;

                Ok(UserSummary {
                    first_name: first_name.unwrap_or_else(|| id.clone()),
                    last_name: last_name.unwrap_or_else(|| id.clone()),
                    id,
                    role,
                    information_management_access,
                })
            },
        )
        .collect()
}

/// Whether a user currently has any capability assignment on a case. Used to
/// distinguish a brand-new case assignment (worth an email) from an edit to an
/// existing one.
pub async fn is_assigned(user_id: &str, case_id: &str) -> Result<bool, sqlx::Error> {
    let exists: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM case_assignments WHERE user_id = $1 AND case_id = $2 LIMIT 1",
    )
    .bind(user_id)
    .bind(case_id)
    .fetch_optional(pool())
    .await?;
    Ok(exists.is_some())
}

async fn lock_capability_target(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_optional(&mut **transaction)
        .await?;
    Ok(())
}

/// Serialize role changes before callers lock any role-dependent rows. Callers
/// that already hold another row lock must acquire this first to avoid deadlocks.
pub async fn lock_role_changes_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(), sqlx::Error> {
    const ROLE_CHANGE_LOCK: i64 = 6_109_425_781;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(ROLE_CHANGE_LOCK)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Change a user's role inside the caller's transaction, keeping the subtype
/// tables in step. This is the only code that may change `users.role`.
///
/// Maintains `role = 'volunteer'` ⟺ an approved `volunteers` row, and
/// `role = 'client'` ⟹ a `clients` row. Losing the volunteer role revokes rather
/// than deletes, so the agreement they accepted survives. No-ops when unchanged.
pub async fn set_role_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: &str,
    role: AccountRole,
    actor: &str,
) -> Result<bool, sqlx::Error> {
    // Two concurrent demotions must not both observe a second site admin.
    lock_role_changes_in(tx).await?;

    let current: Option<String> =
        sqlx::query_scalar("SELECT role FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;
    let Some(current) = current else {
        return Ok(false);
    };
    if current == role.slug() {
        return Ok(false);
    }

    let current_role = AccountRole::from_slug(&current).ok_or_else(|| {
        sqlx::Error::Decode(format!("invalid account role slug: {current:?}").into())
    })?;
    if current_role == AccountRole::SiteAdmin && role != AccountRole::SiteAdmin {
        // Deactivated site admins are excluded for free: deactivating moves the
        // account off `site_admin`, so it cannot prop this count up. Someone who
        // cannot sign in must not be what keeps the site administrable.
        let site_admin_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = $1")
                .bind(AccountRole::SiteAdmin.slug())
                .fetch_one(&mut **tx)
                .await?;
        if site_admin_count <= 1 {
            return Err(sqlx::Error::Protocol(
                "You cannot demote the final site admin.".to_string(),
            ));
        }
    }

    sqlx::query("UPDATE users SET role = $1 WHERE id = $2")
        .bind(role.slug())
        .bind(user_id)
        .execute(&mut **tx)
        .await?;

    // Reconcile the volunteer record with the new role.
    let was_volunteer = current_role == AccountRole::Volunteer;
    match role {
        AccountRole::Volunteer => {
            sqlx::query(
                "INSERT INTO volunteers (user_id, status, agreement_version, decided_by_name)
                 VALUES ($1, 'approved', '', $2)
                 ON CONFLICT (user_id) DO UPDATE SET
                     status = 'approved',
                     decided_by_name = EXCLUDED.decided_by_name,
                     decided_at = now()",
            )
            .bind(user_id)
            .bind(actor)
            .execute(&mut **tx)
            .await?;
            // A volunteer belongs in the contact directory, so the CRM record
            // follows the role in the same transaction.
            contacts::ensure_volunteer_in(tx, user_id, actor).await?;
        }
        _ if was_volunteer => {
            sqlx::query(
                "UPDATE volunteers SET
                     status = 'revoked',
                     decided_by_name = $2,
                     decided_at = now()
                 WHERE user_id = $1",
            )
            .bind(user_id)
            .bind(actor)
            .execute(&mut **tx)
            .await?;
        }
        _ => {}
    }

    if role == AccountRole::Client {
        clients::insert_in(tx, user_id).await?;
    }

    audit::record_in_transaction(
        tx,
        audit::Entity::User,
        user_id,
        actor,
        "role",
        &current,
        role.slug(),
    )
    .await?;
    Ok(true)
}

/// Change a user's role in its own transaction, for callers not already in one.
pub async fn set_role(user_id: &str, role: AccountRole, actor: &str) -> Result<bool, sqlx::Error> {
    let mut tx = pool().begin().await?;
    let changed = set_role_in(&mut tx, user_id, role, actor).await?;
    tx.commit().await?;
    Ok(changed)
}

/// Retire an account, or restore a retired one.
///
/// Deactivation routes through [`set_role_in`], so it inherits the advisory
/// lock, the "you cannot demote the final site admin" guard, the volunteer and
/// client subtype reconciliation, and the role audit entry, rather than
/// reimplementing any of them. The restore target is stored first so the
/// `account_deactivations` row and the role change commit together.
///
/// Sessions and trusted devices are dropped in the same transaction, so the
/// account cannot keep acting on a browser it is already signed in on.
pub async fn set_deactivated(
    user_id: &str,
    deactivated: bool,
    reason: &str,
    actor_user_id: &str,
    actor: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool().begin().await?;

    // Serialize against concurrent role changes before locking the user row,
    // matching the lock order every other role-dependent path takes.
    lock_role_changes_in(&mut tx).await?;
    let current: Option<String> =
        sqlx::query_scalar("SELECT role FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(current) = current else {
        return Err(sqlx::Error::RowNotFound);
    };
    let current_role = AccountRole::from_slug(&current).ok_or_else(|| {
        sqlx::Error::Decode(format!("invalid account role slug: {current:?}").into())
    })?;

    if deactivated == current_role.is_deactivated() {
        return Ok(false);
    }

    if deactivated {
        // Written before the role changes, so `previous_role` records what the
        // account actually held rather than the state we are moving it to.
        deactivations::record_in(&mut tx, user_id, current_role, reason, actor_user_id, actor)
            .await?;
        set_role_in(&mut tx, user_id, AccountRole::Deactivated, actor).await?;

        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM trusted_devices WHERE user_id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    } else {
        let previous_role = deactivations::lock_previous_role_in(&mut tx, user_id)
            .await?
            // A deactivated account with no live record cannot be restored
            // safely: there is no role to restore it to.
            .ok_or_else(|| {
                sqlx::Error::Protocol(
                    "This account has no deactivation record to restore from.".to_string(),
                )
            })?;
        set_role_in(&mut tx, user_id, previous_role, actor).await?;
        deactivations::record_reactivation_in(&mut tx, user_id, actor).await?;
    }

    // A second entry beside the role change, so the Change Log states the
    // account-status transition in the reader's own words.
    audit::record_in_transaction_by(
        &mut tx,
        audit::Entity::User,
        user_id,
        actor_user_id,
        actor,
        "account status",
        if deactivated { "active" } else { "deactivated" },
        if deactivated { "deactivated" } else { "active" },
    )
    .await?;

    tx.commit().await?;
    Ok(true)
}

/// Change the shared information-area permission inside an existing transaction.
pub async fn set_information_management_access_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: &str,
    enabled: bool,
    actor_user_id: &str,
    actor: &str,
) -> Result<bool, sqlx::Error> {
    let current: Option<bool> = sqlx::query_scalar(
        "SELECT information_management_access FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(current) = current else {
        return Err(sqlx::Error::RowNotFound);
    };
    if current == enabled {
        return Ok(false);
    }

    sqlx::query("UPDATE users SET information_management_access = $2 WHERE id = $1")
        .bind(user_id)
        .bind(enabled)
        .execute(&mut **tx)
        .await?;
    audit::record_in_transaction_by(
        tx,
        audit::Entity::User,
        user_id,
        actor_user_id,
        actor,
        "information_management_access",
        if current { "granted" } else { "denied" },
        if enabled { "granted" } else { "denied" },
    )
    .await?;
    Ok(true)
}

/// Grant or revoke the shared information-area permission and audit the change.
pub async fn set_information_management_access(
    user_id: &str,
    enabled: bool,
    actor_user_id: &str,
    actor: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool().begin().await?;
    let changed =
        set_information_management_access_in(&mut tx, user_id, enabled, actor_user_id, actor)
            .await?;
    tx.commit().await?;
    Ok(changed)
}

/// Remove a user's assignment to a case entirely.
pub async fn unassign(user_id: &str, case_id: &str, actor: &str) -> Result<(), sqlx::Error> {
    let mut transaction = pool().begin().await?;
    lock_capability_target(&mut transaction, user_id).await?;
    sqlx::query("DELETE FROM case_assignments WHERE user_id = $1 AND case_id = $2")
        .bind(user_id)
        .bind(case_id)
        .execute(&mut *transaction)
        .await?;
    audit::record_in_transaction(
        &mut transaction,
        audit::Entity::User,
        user_id,
        actor,
        &format!("case:{case_id}"),
        "assigned",
        "removed",
    )
    .await?;
    transaction.commit().await
}

/// Toggle a single capability for a user on a case.
pub async fn toggle_capability(
    user_id: &str,
    case_id: &str,
    cap: CaseCapability,
    enabled: bool,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut transaction = pool().begin().await?;
    lock_capability_target(&mut transaction, user_id).await?;
    if enabled {
        sqlx::query(
            "INSERT INTO case_assignments (user_id, case_id, capability) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(case_id)
        .bind(cap.slug())
        .execute(&mut *transaction)
        .await?;
    } else {
        sqlx::query(
            "DELETE FROM case_assignments WHERE user_id = $1 AND case_id = $2 AND capability = $3",
        )
        .bind(user_id)
        .bind(case_id)
        .bind(cap.slug())
        .execute(&mut *transaction)
        .await?;
    }
    let (old, new) = if enabled {
        ("", cap.slug())
    } else {
        (cap.slug(), "")
    };
    audit::record_in_transaction(
        &mut transaction,
        audit::Entity::User,
        user_id,
        actor,
        &format!("case:{case_id}:{}", cap.slug()),
        old,
        new,
    )
    .await?;
    transaction.commit().await
}

/// Replace a user's capability set on a case (adds the assignment if missing).
pub async fn assign_capabilities(
    user_id: &str,
    case_id: &str,
    capabilities: &[CaseCapability],
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    assign_capabilities_in(&mut tx, user_id, case_id, capabilities, actor).await?;
    tx.commit().await
}

/// Replace a user's case capabilities inside an existing transaction.
pub async fn assign_capabilities_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: &str,
    case_id: &str,
    capabilities: &[CaseCapability],
    actor: &str,
) -> Result<(), sqlx::Error> {
    lock_capability_target(tx, user_id).await?;
    sqlx::query("DELETE FROM case_assignments WHERE user_id = $1 AND case_id = $2")
        .bind(user_id)
        .bind(case_id)
        .execute(&mut **tx)
        .await?;
    for cap in capabilities {
        sqlx::query(
            "INSERT INTO case_assignments (user_id, case_id, capability) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(case_id)
        .bind(cap.slug())
        .execute(&mut **tx)
        .await?;
    }

    let summary = capabilities
        .iter()
        .map(|c| c.slug())
        .collect::<Vec<_>>()
        .join(", ");
    audit::record_in_transaction(
        tx,
        audit::Entity::User,
        user_id,
        actor,
        &format!("case:{case_id}"),
        "",
        &summary,
    )
    .await?;
    Ok(())
}

/// Whether `viewer_id` and `other_id` work at least one case together — the
/// basis for profile visibility. A user counts as being on a case when they
/// hold the `view_case` capability on it or own it. Stops at the first match
/// rather than listing the cases, since only the yes/no answer is needed.
pub async fn shares_case(viewer_id: &str, other_id: &str) -> Result<bool, sqlx::Error> {
    // The capability slug is an internal constant (never user input), so
    // interpolating it into the SQL is safe.
    let on_case = format!(
        "(c.owner_id = $ID OR EXISTS (SELECT 1 FROM case_assignments a \
          WHERE a.case_id = c.id AND a.user_id = $ID AND a.capability = '{}'))",
        CaseCapability::ViewCase.slug()
    );
    let sql = format!(
        "SELECT 1 FROM cases c WHERE {} AND {} LIMIT 1",
        on_case.replace("$ID", "$1"),
        on_case.replace("$ID", "$2"),
    );

    let found: Option<i32> = sqlx::query_scalar(&sql)
        .bind(viewer_id)
        .bind(other_id)
        .fetch_optional(pool())
        .await?;
    Ok(found.is_some())
}

/// Overwrite a user's own profile details, recording one audit entry per field
/// that actually changed. No-ops for a user id that does not exist.
pub async fn update_profile(
    user_id: &str,
    edit: &ProfileEdit,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let current: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT first_name, last_name, phone, home_address FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool())
    .await?;
    let Some((first_name, last_name, phone, home_address)) = current else {
        return Ok(());
    };

    sqlx::query(
        "UPDATE users
         SET first_name = $1, last_name = $2, phone = $3, home_address = $4
         WHERE id = $5",
    )
    .bind(&edit.first_name)
    .bind(&edit.last_name)
    .bind(&edit.phone)
    .bind(&edit.home_address)
    .bind(user_id)
    .execute(pool())
    .await?;

    let changes = [
        ("first_name", first_name, &edit.first_name),
        ("last_name", last_name, &edit.last_name),
        ("phone", phone, &edit.phone),
        ("home_address", home_address, &edit.home_address),
    ];
    for (field, old, new) in changes {
        if &old != new {
            audit::record(
                pool(),
                audit::Entity::User,
                user_id,
                actor,
                field,
                &old,
                new,
            )
            .await?;
        }
    }
    Ok(())
}

/// A single user by id, with their per-case capability assignments.
pub async fn get(id: &str) -> Result<Option<User>, sqlx::Error> {
    let row = sqlx::query_as::<_, UserRow>(
        "SELECT id, first_name, last_name, email, phone, home_address, role,
                information_management_access
         FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool())
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    let assignment_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT case_id, capability FROM case_assignments WHERE user_id = $1 ORDER BY case_id",
    )
    .bind(id)
    .fetch_all(pool())
    .await?;

    let mut grouped: BTreeMap<String, Vec<CaseCapability>> = BTreeMap::new();
    for (case_id, cap) in assignment_rows {
        if let Some(c) = CaseCapability::from_slug(&cap) {
            grouped.entry(case_id).or_default().push(c);
        }
    }
    let assignments = grouped
        .into_iter()
        .map(|(case_id, capabilities)| CaseAssignment {
            case_id,
            capabilities,
        })
        .collect();

    let mut user = row.into_user(assignments);
    // Only the retired accounts carry this, so the extra read is skipped for
    // everyone else.
    if user.role.is_deactivated() {
        user.deactivation = deactivations::get(id).await?;
    }
    Ok(Some(user))
}

/// Resolve a signed-in user (with capabilities) from a session token hash.
/// Scoped to the *one* session matching the token — the two queries (the
/// session's user, and that user's assignments) are independent, so they run
/// concurrently for a single effective round-trip without a fan-out JOIN.
///
/// Returns `None` when there is no live (unexpired) session for the token.
pub async fn resolve_by_session_token(token_hash: &str) -> Result<Option<User>, sqlx::Error> {
    // The session's user (exactly one row, or none if the token is unknown/expired).
    let user_fut = sqlx::query_as::<_, UserRow>(
        "SELECT u.id, u.first_name, u.last_name, u.email, u.phone, u.home_address, u.role,
                u.information_management_access
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1 AND s.expires_at > now()
           -- A retired account holds no session: an already-signed-in browser
           -- is logged out on its very next request.
           AND u.role <> 'deactivated'",
    )
    .bind(token_hash)
    .fetch_optional(pool());

    // That same user's capability assignments (each a small `(case_id, capability)`
    // row), scoped through the identical session predicate.
    let assignments_fut = sqlx::query_as::<_, (String, String)>(
        "SELECT case_id, capability FROM case_assignments
         WHERE user_id = (SELECT user_id FROM sessions
                          WHERE token_hash = $1 AND expires_at > now())
         ORDER BY case_id",
    )
    .bind(token_hash)
    .fetch_all(pool());

    let (row, assignment_rows) = tokio::try_join!(user_fut, assignments_fut)?;
    let Some(row) = row else {
        return Ok(None);
    };

    let mut grouped: BTreeMap<String, Vec<CaseCapability>> = BTreeMap::new();
    for (case_id, cap) in assignment_rows {
        if let Some(c) = CaseCapability::from_slug(&cap) {
            grouped.entry(case_id).or_default().push(c);
        }
    }
    let assignments = grouped
        .into_iter()
        .map(|(case_id, capabilities)| CaseAssignment {
            case_id,
            capabilities,
        })
        .collect();

    Ok(Some(row.into_user(assignments)))
}

/// Resolve a login attempt: fetch the auth-ready [`User`] (id, role, name,
/// capabilities) *and* the stored password hash for the account with this email
/// (case-insensitive). The user row and the assignments load concurrently for a
/// single effective round-trip. Returns `None` when no such account exists.
pub async fn authenticate(email: &str) -> Result<Option<(User, String)>, sqlx::Error> {
    #[derive(sqlx::FromRow)]
    struct AuthRow {
        id: String,
        first_name: String,
        last_name: String,
        email: String,
        phone: String,
        home_address: String,
        role: String,
        information_management_access: bool,
        password_hash: String,
    }

    // The account row (with the password hash), or none if the email is unknown.
    let user_fut = sqlx::query_as::<_, AuthRow>(
        "SELECT id, first_name, last_name, email, phone, home_address, role,
                information_management_access, password_hash
         FROM users WHERE lower(email) = lower($1)",
    )
    .bind(email)
    .fetch_optional(pool());

    // That account's capability assignments, scoped through the same email predicate.
    let assignments_fut = sqlx::query_as::<_, (String, String)>(
        "SELECT case_id, capability FROM case_assignments
         WHERE user_id = (SELECT id FROM users WHERE lower(email) = lower($1))
         ORDER BY case_id",
    )
    .bind(email)
    .fetch_all(pool());

    let (row, assignment_rows) = tokio::try_join!(user_fut, assignments_fut)?;
    let Some(row) = row else {
        return Ok(None);
    };

    let mut grouped: BTreeMap<String, Vec<CaseCapability>> = BTreeMap::new();
    for (case_id, cap) in assignment_rows {
        if let Some(c) = CaseCapability::from_slug(&cap) {
            grouped.entry(case_id).or_default().push(c);
        }
    }
    let assignments = grouped
        .into_iter()
        .map(|(case_id, capabilities)| CaseAssignment {
            case_id,
            capabilities,
        })
        .collect();

    let password_hash = row.password_hash.clone();
    let user = UserRow {
        id: row.id,
        first_name: row.first_name,
        last_name: row.last_name,
        email: row.email,
        phone: row.phone,
        home_address: row.home_address,
        role: row.role,
        information_management_access: row.information_management_access,
    }
    .into_user(assignments);
    Ok(Some((user, password_hash)))
}

/// One page of users (ordered by id), each with their assignments, plus the
/// total number of users matching the search. `search`, when non-blank, matches
/// a user's id, first/last name, full name ("first last"), or email
/// case-insensitively. `limit` is clamped so a caller can never request an
/// unbounded scan.
pub async fn page(offset: i64, limit: i64, search: &str) -> Result<Page<User>, sqlx::Error> {
    let limit = limit.clamp(1, 100);
    let offset = offset.max(0);

    let pattern = escaped_like_pattern(search);

    // The same predicate drives the count and the page fetch. A NULL pattern
    // (no search term) matches every row. Retired accounts are excluded: this
    // backs the admin case-access picker, which must not offer a dead account.
    const FILTER: &str = "WHERE role <> 'deactivated'
           AND ($1::text IS NULL
           OR id ILIKE $1
           OR first_name ILIKE $1
           OR last_name ILIKE $1
           OR (first_name || ' ' || last_name) ILIKE $1
           OR email ILIKE $1)";

    let count_sql = format!("SELECT count(*) FROM users {FILTER}");
    let page_sql = format!(
        "SELECT id, first_name, last_name, email, phone, home_address, role,
                information_management_access
         FROM users {FILTER} ORDER BY last_name, first_name, id LIMIT $2 OFFSET $3"
    );

    let total_fut = sqlx::query_scalar::<_, i64>(&count_sql)
        .bind(&pattern)
        .fetch_one(pool());
    let rows_fut = sqlx::query_as::<_, UserRow>(&page_sql)
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool());
    let (total, rows) = tokio::try_join!(total_fut, rows_fut)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let assignment_rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT case_id, capability FROM case_assignments WHERE user_id = $1 ORDER BY case_id",
        )
        .bind(&row.id)
        .fetch_all(pool())
        .await?;

        let mut grouped: BTreeMap<String, Vec<CaseCapability>> = BTreeMap::new();
        for (case_id, cap) in assignment_rows {
            if let Some(c) = CaseCapability::from_slug(&cap) {
                grouped.entry(case_id).or_default().push(c);
            }
        }
        let assignments = grouped
            .into_iter()
            .map(|(case_id, capabilities)| CaseAssignment {
                case_id,
                capabilities,
            })
            .collect();

        items.push(row.into_user(assignments));
    }
    Ok(Page { items, total })
}

/// One grouped page of the admin user directory, filtered by exact role buckets.
pub async fn directory_page(
    offset: i64,
    limit: i64,
    search: &str,
    role_group: UserDirectoryRoleGroup,
    activity: Option<Activity>,
    current_version: &str,
) -> Result<Page<UserDirectoryItem>, sqlx::Error> {
    let limit = limit.clamp(1, 1_000);
    let offset = offset.max(0);
    let pattern = escaped_like_pattern(search);
    let role_filter = directory_role_filter(role_group);
    let active = active_sql();
    // Only staff accounts carry the label, so the filter keeps staff roles only.
    let staff = AccountRole::STAFF_ROLES_SQL;
    let activity_filter = match activity {
        None => "true".to_string(),
        Some(Activity::Active) => format!("(u.role IN {staff} AND {active})"),
        Some(Activity::Inactive) => format!("(u.role IN {staff} AND NOT {active})"),
    };

    // A volunteer's role (e.g. "Legal Intern"), their skills and areas of focus
    // (e.g. "mental health") and their ticked specialties (e.g. "Legal") match
    // too, so staff can find volunteers by what they do.
    const SEARCH: &str = "($1::text IS NULL
               OR u.id ILIKE $1
               OR u.first_name ILIKE $1
               OR u.last_name ILIKE $1
               OR (u.first_name || ' ' || u.last_name) ILIKE $1
               OR u.email ILIKE $1
               OR EXISTS (SELECT 1 FROM volunteers rv
                          WHERE rv.user_id = u.id
                            AND (rv.volunteer_role ILIKE $1
                                 OR rv.skills_focus ILIKE $1
                                 OR array_to_string(rv.specialties, ', ') ILIKE $1)))";

    let count_sql = format!(
        "SELECT count(*) FROM users u WHERE {role_filter} AND {SEARCH} AND {activity_filter}"
    );
    let page_sql = format!(
        "SELECT u.id, u.first_name, u.last_name, u.email, u.role,
                v.agreement_version,
                COUNT(DISTINCT ca.case_id)::bigint AS assignment_count,
                array_agg(DISTINCT ca.capability) FILTER (WHERE ca.capability IS NOT NULL) AS assignment_capabilities,
                {active} AS active,
                {LAST_ACTIVE_SQL} AS last_active
         FROM users u
         LEFT JOIN volunteers v ON v.user_id = u.id
         LEFT JOIN case_assignments ca ON ca.user_id = u.id
         WHERE {role_filter} AND {SEARCH} AND {activity_filter}
         GROUP BY u.id, u.first_name, u.last_name, u.email, u.role, v.agreement_version
         ORDER BY u.last_name, u.first_name, u.id
         LIMIT $2 OFFSET $3"
    );

    let total_fut = sqlx::query_scalar::<_, i64>(&count_sql)
        .bind(&pattern)
        .fetch_one(pool());
    let rows_fut = sqlx::query_as::<_, DirectoryRow>(&page_sql)
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool());
    let (total, rows) = tokio::try_join!(total_fut, rows_fut)?;

    let items = rows
        .into_iter()
        .map(|row| row.into_item(current_version))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Page { items, total })
}

/// One page of volunteer accounts for the admin "Volunteers" tab: the
/// `volunteer` role only, with the same optional search as [`page`]. Case
/// assignments are not fetched — the list does not show them.
///
/// Left-joins the `volunteers` record to report whether each person has
/// accepted the agreement currently in force. `current_version` is passed in to
/// keep this a pure query.
pub async fn volunteers_page(
    offset: i64,
    limit: i64,
    search: &str,
    current_version: &str,
) -> Result<Page<VolunteerListItem>, sqlx::Error> {
    let limit = limit.clamp(1, 100);
    let offset = offset.max(0);

    let pattern = escaped_like_pattern(search);

    let active = active_sql();

    // A NULL pattern (no search term) matches every volunteer.
    const FILTER: &str = "WHERE u.role = 'volunteer'
           AND ($1::text IS NULL
                OR u.first_name ILIKE $1
                OR u.last_name ILIKE $1
                OR (u.first_name || ' ' || u.last_name) ILIKE $1
                OR u.email ILIKE $1)";

    let count_sql = format!("SELECT count(*) FROM users u {FILTER}");
    let page_sql = format!(
        "SELECT u.id, u.first_name, u.last_name, u.email,
                COALESCE(v.agreement_version, '') AS agreement_version,
                {active} AS active,
                COALESCE({LAST_ACTIVE_SQL}, '') AS last_active
         FROM users u
         LEFT JOIN volunteers v ON v.user_id = u.id
         {FILTER} ORDER BY u.last_name, u.first_name, u.id LIMIT $2 OFFSET $3"
    );

    let total_fut = sqlx::query_scalar::<_, i64>(&count_sql)
        .bind(&pattern)
        .fetch_one(pool());
    let rows_fut =
        sqlx::query_as::<_, (String, String, String, String, String, bool, String)>(&page_sql)
            .bind(&pattern)
            .bind(limit)
            .bind(offset)
            .fetch_all(pool());
    let (total, rows) = tokio::try_join!(total_fut, rows_fut)?;

    let items = rows
        .into_iter()
        .map(
            |(id, first_name, last_name, email, agreement_version, active, last_active)| {
                VolunteerListItem {
                    id,
                    first_name,
                    last_name,
                    email,
                    agreement: if agreement_version == current_version {
                        AgreementStatus::Completed
                    } else {
                        AgreementStatus::Outstanding
                    },
                    activity: Some(activity_of(Some(active))),
                    last_active,
                }
            },
        )
        .collect();
    Ok(Page { items, total })
}
