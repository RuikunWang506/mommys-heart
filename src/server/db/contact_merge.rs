//! Merging duplicate contacts (SSR only). One contact is kept; the others give
//! it their history and links and are then archived, never deleted, with a note
//! on both sides saying where each went.

use sqlx::{Postgres, Transaction};

use crate::server::db::{audit, ids, pool};
use crate::server_fns::duplicates::ContactMergePreview;

/// The fields a merge compares, as the directory shows them.
#[derive(sqlx::FromRow, Clone, Debug)]
struct MergeRow {
    id: String,
    user_id: Option<String>,
    archived: bool,
    display_name: String,
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    address: String,
    preferred_name: String,
    mobile: String,
    job_title: String,
    website: String,
    description: String,
    organization_id: Option<String>,
    organization_name: String,
    types: Vec<String>,
    do_not_contact: bool,
}

/// Identity fields are read from the linked account when there is one, so a
/// merge compares what the directory shows rather than stale contact columns.
const SELECT_ROWS: &str = "SELECT c.id, c.user_id, c.archived,
        coalesce(nullif(btrim(concat_ws(' ',
            CASE WHEN u.id IS NULL THEN c.first_name ELSE u.first_name END,
            CASE WHEN u.id IS NULL THEN c.last_name ELSE u.last_name END)), ''),
            nullif(o.name, ''), c.id) AS display_name,
        CASE WHEN u.id IS NULL THEN c.first_name ELSE u.first_name END AS first_name,
        CASE WHEN u.id IS NULL THEN c.last_name ELSE u.last_name END AS last_name,
        CASE WHEN u.id IS NULL THEN c.email ELSE u.email END AS email,
        CASE WHEN u.id IS NULL THEN c.phone ELSE u.phone END AS phone,
        c.address, c.preferred_name, c.mobile, c.job_title, c.website, c.description,
        c.organization_id, coalesce(o.name, '') AS organization_name,
        c.types, c.do_not_contact
     FROM contacts c
     LEFT JOIN users u ON u.id = c.user_id
     LEFT JOIN organizations o ON o.id = c.organization_id
     WHERE c.id = ANY($1::text[])";

/// The kept contact's values after the merge, and what was not kept.
#[derive(Clone, Debug, Default)]
struct Plan {
    first_name: String,
    last_name: String,
    email: String,
    phone: String,
    address: String,
    preferred_name: String,
    mobile: String,
    job_title: String,
    website: String,
    description: String,
    organization_id: Option<String>,
    types: Vec<String>,
    do_not_contact: bool,
    /// Labels of fields filled in from a merged contact.
    filled: Vec<String>,
    /// "Label: value" lines that differ from the kept values and are saved as a note.
    differing: Vec<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Keep the kept contact's values, fill its blanks from the others in order,
/// and list every other non-empty value that differs. Account-owned fields
/// (name, email, phone, address) are never filled on a linked contact.
fn plan(keep: &MergeRow, others: &[MergeRow]) -> Plan {
    let linked = keep.user_id.is_some();
    let mut plan = Plan {
        first_name: keep.first_name.clone(),
        last_name: keep.last_name.clone(),
        email: keep.email.clone(),
        phone: keep.phone.clone(),
        address: keep.address.clone(),
        preferred_name: keep.preferred_name.clone(),
        mobile: keep.mobile.clone(),
        job_title: keep.job_title.clone(),
        website: keep.website.clone(),
        description: keep.description.clone(),
        organization_id: keep.organization_id.clone(),
        types: keep.types.clone(),
        do_not_contact: keep.do_not_contact,
        ..Default::default()
    };
    for other in others {
        let fields: [(&str, &str, &mut String, bool); 10] = [
            (
                "First name",
                other.first_name.as_str(),
                &mut plan.first_name,
                true,
            ),
            (
                "Last name",
                other.last_name.as_str(),
                &mut plan.last_name,
                true,
            ),
            ("Email", other.email.as_str(), &mut plan.email, true),
            ("Phone", other.phone.as_str(), &mut plan.phone, true),
            ("Address", other.address.as_str(), &mut plan.address, true),
            (
                "Preferred name",
                other.preferred_name.as_str(),
                &mut plan.preferred_name,
                false,
            ),
            ("Mobile", other.mobile.as_str(), &mut plan.mobile, false),
            (
                "Job title",
                other.job_title.as_str(),
                &mut plan.job_title,
                false,
            ),
            ("Website", other.website.as_str(), &mut plan.website, false),
            (
                "Description",
                other.description.as_str(),
                &mut plan.description,
                false,
            ),
        ];
        for (label, value, kept, account_owned) in fields {
            if value.trim().is_empty() {
                continue;
            }
            if kept.trim().is_empty() && !(linked && account_owned) {
                *kept = value.to_string();
                plan.filled.push(label.to_string());
            } else if !same(kept, value) {
                plan.differing.push(format!("{label}: {}", value.trim()));
            }
        }

        match (&plan.organization_id, &other.organization_id) {
            (None, Some(id)) => {
                plan.organization_id = Some(id.clone());
                plan.filled.push("Organization".to_string());
            }
            (Some(kept), Some(id)) if kept != id => plan
                .differing
                .push(format!("Organization: {}", other.organization_name)),
            _ => {}
        }

        for kind in &other.types {
            if !plan.types.contains(kind) {
                plan.types.push(kind.clone());
            }
        }
        plan.do_not_contact |= other.do_not_contact;
    }
    plan.filled.dedup();
    let mut seen = std::collections::HashSet::new();
    plan.differing
        .retain(|line| seen.insert(line.to_lowercase()));
    plan
}

/// Load and check the contacts, kept first. Every id must be a live contact,
/// and only the kept one may sign in with an account.
async fn load(
    tx: Option<&mut Transaction<'_, Postgres>>,
    keep_id: &str,
    merge_ids: &[String],
) -> Result<(MergeRow, Vec<MergeRow>), String> {
    let mut all_ids = vec![keep_id.to_string()];
    all_ids.extend(merge_ids.iter().cloned());
    let sql = if tx.is_some() {
        format!("{SELECT_ROWS} FOR UPDATE OF c")
    } else {
        SELECT_ROWS.to_string()
    };
    let query = sqlx::query_as::<_, MergeRow>(&sql).bind(&all_ids);
    let rows = match tx {
        Some(tx) => query.fetch_all(&mut **tx).await,
        None => query.fetch_all(pool()).await,
    }
    .map_err(|e| e.to_string())?;

    let mut keep = None;
    let mut others = Vec::new();
    for id in &all_ids {
        let row = rows
            .iter()
            .find(|row| &row.id == id)
            .cloned()
            .ok_or("One of these contacts no longer exists. Check for duplicates again.")?;
        if row.archived {
            return Err(format!(
                "{} is archived. Restore it first, or leave it out of the merge.",
                row.display_name
            ));
        }
        if keep.is_none() {
            keep = Some(row);
        } else {
            others.push(row);
        }
    }
    let keep = keep.ok_or("Choose the contact to keep.")?;
    if let Some(other) = others.iter().find(|row| row.user_id.is_some()) {
        return Err(if keep.user_id.is_some() {
            format!(
                "{} and {} each sign in with their own account, so they can't be merged here.",
                keep.display_name, other.display_name
            )
        } else {
            format!(
                "{} signs in with an account, so keep that contact and merge the others into it.",
                other.display_name
            )
        });
    }
    Ok((keep, others))
}

/// What a merge would do, without changing anything.
pub async fn preview(keep_id: &str, merge_ids: &[String]) -> Result<ContactMergePreview, String> {
    let (keep, others) = load(None, keep_id, merge_ids).await?;
    let mut plan = plan(&keep, &others);
    let ids: Vec<String> = others.iter().map(|row| row.id.clone()).collect();
    plan.differing.extend(
        property_conflicts(pool(), &keep.id, &ids)
            .await
            .map_err(|e| e.to_string())?,
    );

    let count = |sql: &'static str| {
        let ids = ids.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .bind(ids)
                .fetch_one(pool())
                .await
                .map_err(|e| e.to_string())
        }
    };
    let communications = if logs_group_email(pool()).await.map_err(|e| e.to_string())? {
        // A group email the kept contact (or another merged one) already has is kept once.
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FILTER (WHERE mail_task_id IS NULL)
                  + count(DISTINCT mail_task_id) FILTER (
                        WHERE mail_task_id NOT IN (
                            SELECT mail_task_id FROM contact_communications
                            WHERE contact_id = $2 AND mail_task_id IS NOT NULL))
             FROM contact_communications WHERE contact_id = ANY($1)",
        )
        .bind(&ids)
        .bind(&keep.id)
        .fetch_one(pool())
        .await
        .map_err(|e| e.to_string())?
    } else {
        count("SELECT count(*) FROM contact_communications WHERE contact_id = ANY($1)").await?
    };
    let case_links =
        count("SELECT count(DISTINCT case_id) FROM case_contacts WHERE contact_id = ANY($1)")
            .await?;
    let funding_links = count(
        "SELECT (SELECT count(*) FROM grants WHERE program_officer_contact_id = ANY($1))
              + (SELECT count(*) FROM funding WHERE source_contact_id = ANY($1))",
    )
    .await?;
    let new_categories: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT category_id) FROM contact_category_assignments
         WHERE contact_id = ANY($1)
           AND category_id NOT IN (
               SELECT category_id FROM contact_category_assignments WHERE contact_id = $2)",
    )
    .bind(&ids)
    .bind(&keep.id)
    .fetch_one(pool())
    .await
    .map_err(|e| e.to_string())?;

    Ok(ContactMergePreview {
        kept_name: keep.display_name.clone(),
        merged_names: others.iter().map(|row| row.display_name.clone()).collect(),
        communications,
        case_links,
        funding_links,
        new_categories,
        filled_fields: plan.filled,
        differing: plan.differing,
        becomes_do_not_contact: plan.do_not_contact && !keep.do_not_contact,
    })
}

/// Merge `merge_ids` into `keep_id` in one transaction. Returns how many
/// contacts were merged in.
pub async fn merge(
    keep_id: &str,
    merge_ids: &[String],
    actor_user_id: &str,
    actor: &str,
) -> Result<usize, String> {
    let mut tx = pool().begin().await.map_err(|e| e.to_string())?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id)
        .await
        .map_err(|e| e.to_string())?;
    let (keep, others) = load(Some(&mut tx), keep_id, merge_ids).await?;
    let mut plan = plan(&keep, &others);
    let ids: Vec<String> = others.iter().map(|row| row.id.clone()).collect();
    plan.differing.extend(
        property_conflicts(&mut *tx, &keep.id, &ids)
            .await
            .map_err(|e| e.to_string())?,
    );
    merge_in(&mut tx, &keep, &others, &plan, actor_user_id, actor)
        .await
        .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(others.len())
}

async fn merge_in(
    tx: &mut Transaction<'_, Postgres>,
    keep: &MergeRow,
    others: &[MergeRow],
    plan: &Plan,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    // Account-owned columns stay as they are on a linked contact.
    sqlx::query(
        "UPDATE contacts
         SET first_name = CASE WHEN user_id IS NULL THEN $2 ELSE first_name END,
             last_name = CASE WHEN user_id IS NULL THEN $3 ELSE last_name END,
             email = CASE WHEN user_id IS NULL THEN $4 ELSE email END,
             phone = CASE WHEN user_id IS NULL THEN $5 ELSE phone END,
             address = CASE WHEN user_id IS NULL THEN $6 ELSE address END,
             preferred_name = $7, mobile = $8, job_title = $9, website = $10,
             description = $11, organization_id = $12, types = $13,
             do_not_contact = $14, updated_at = now()
         WHERE id = $1",
    )
    .bind(&keep.id)
    .bind(&plan.first_name)
    .bind(&plan.last_name)
    .bind(&plan.email)
    .bind(&plan.phone)
    .bind(&plan.address)
    .bind(&plan.preferred_name)
    .bind(&plan.mobile)
    .bind(&plan.job_title)
    .bind(&plan.website)
    .bind(&plan.description)
    .bind(&plan.organization_id)
    .bind(&plan.types)
    .bind(plan.do_not_contact)
    .execute(&mut **tx)
    .await?;

    for other in others {
        move_links(tx, &keep.id, &other.id).await?;
        copy_properties(tx, &keep.id, &other.id).await?;

        sqlx::query("UPDATE contacts SET archived = true, updated_at = now() WHERE id = $1")
            .bind(&other.id)
            .execute(&mut **tx)
            .await?;

        add_note(
            tx,
            &other.id,
            &format!("Merged into {} ({}).", keep.display_name, keep.id),
            actor_user_id,
            actor,
        )
        .await?;
        audit::record_in_transaction(
            tx,
            audit::Entity::Contact,
            &other.id,
            actor,
            "contact",
            "",
            &format!("merged into {}", keep.id),
        )
        .await?;
        audit::record_in_transaction(
            tx,
            audit::Entity::Contact,
            &keep.id,
            actor,
            "contact",
            "",
            &format!("merged in {}", other.id),
        )
        .await?;
    }

    let names = others
        .iter()
        .map(|row| format!("{} ({})", row.display_name, row.id))
        .collect::<Vec<_>>()
        .join(", ");
    let mut note = format!("Merged in {names} from the Possible duplicates page.");
    if !plan.differing.is_empty() {
        note.push_str("\n\nDetails that differed and were not kept:\n");
        note.push_str(
            &plan
                .differing
                .iter()
                .map(|line| format!("- {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    add_note(tx, &keep.id, &note, actor_user_id, actor).await
}

/// Whether group emails are logged per contact (#15's `mail_task_id`, with one
/// entry per task and contact), so a merge must not move a duplicate.
async fn logs_group_email<'e, E: sqlx::PgExecutor<'e>>(executor: E) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
                        WHERE table_schema = current_schema()
                          AND table_name = 'contact_communications'
                          AND column_name = 'mail_task_id')",
    )
    .fetch_one(executor)
    .await
}

/// Point everything that refers to `from` at `to`. History and links move;
/// categories are added to the kept contact.
async fn move_links(
    tx: &mut Transaction<'_, Postgres>,
    to: &str,
    from: &str,
) -> Result<(), sqlx::Error> {
    // Where group emails are logged per contact, an email both contacts received
    // stays once, on the kept one.
    if logs_group_email(&mut **tx).await? {
        sqlx::query(
            "DELETE FROM contact_communications dropped
             WHERE dropped.contact_id = $2 AND dropped.mail_task_id IS NOT NULL
               AND EXISTS (SELECT 1 FROM contact_communications kept
                           WHERE kept.contact_id = $1
                             AND kept.mail_task_id = dropped.mail_task_id)",
        )
        .bind(to)
        .bind(from)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query("UPDATE contact_communications SET contact_id = $1 WHERE contact_id = $2")
        .bind(to)
        .bind(from)
        .execute(&mut **tx)
        .await?;

    // A role the kept contact already holds on a case is not duplicated; if the
    // dropped link was the case's primary contact, the kept link takes that over.
    let dropped_primary: Vec<String> = sqlx::query_scalar::<_, Option<String>>(
        "DELETE FROM case_contacts m
         USING case_contacts k
         WHERE m.contact_id = $2 AND k.contact_id = $1
           AND k.case_id = m.case_id AND k.role = m.role
         RETURNING CASE WHEN m.is_primary THEN k.id END",
    )
    .bind(to)
    .bind(from)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .flatten()
    .collect();
    if !dropped_primary.is_empty() {
        sqlx::query("UPDATE case_contacts SET is_primary = true WHERE id = ANY($1)")
            .bind(&dropped_primary)
            .execute(&mut **tx)
            .await?;
    }
    sqlx::query("UPDATE case_contacts SET contact_id = $1 WHERE contact_id = $2")
        .bind(to)
        .bind(from)
        .execute(&mut **tx)
        .await?;

    for sql in [
        "UPDATE grants SET program_officer_contact_id = $1 WHERE program_officer_contact_id = $2",
        "UPDATE funding SET source_contact_id = $1 WHERE source_contact_id = $2",
        "UPDATE contact_mail_recipients SET contact_id = $1 WHERE contact_id = $2",
        "INSERT INTO contact_category_assignments (contact_id, category_id)
         SELECT $1, category_id FROM contact_category_assignments WHERE contact_id = $2
         ON CONFLICT DO NOTHING",
    ] {
        sqlx::query(sql)
            .bind(to)
            .bind(from)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// Property values that differ from the kept contact's, as "key: value" lines.
async fn property_conflicts<'e, E: sqlx::PgExecutor<'e>>(
    executor: E,
    keep_id: &str,
    other_ids: &[String],
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT btrim(m.key) || ': ' || btrim(m.value)
         FROM contact_properties m
         JOIN contact_properties k
           ON k.contact_id = $1 AND lower(btrim(k.key)) = lower(btrim(m.key))
         WHERE m.contact_id = ANY($2)
           AND btrim(k.value) <> '' AND btrim(m.value) <> ''
           AND lower(btrim(k.value)) <> lower(btrim(m.value))",
    )
    .bind(keep_id)
    .bind(other_ids)
    .fetch_all(executor)
    .await
}

/// Add the merged contact's properties to the kept one: a key the kept contact
/// lacks is added, and a blank value is filled. Conflicting values are listed in
/// the merge note and stay on the archived record.
async fn copy_properties(
    tx: &mut Transaction<'_, Postgres>,
    to: &str,
    from: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE contact_properties k
         SET value = m.value
         FROM contact_properties m
         WHERE k.contact_id = $1 AND m.contact_id = $2
           AND lower(btrim(k.key)) = lower(btrim(m.key))
           AND btrim(k.value) = '' AND btrim(m.value) <> ''",
    )
    .bind(to)
    .bind(from)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO contact_properties (contact_id, ord, key, value, section)
         SELECT $1,
                (SELECT coalesce(max(ord), -1) FROM contact_properties WHERE contact_id = $1)
                    + row_number() OVER (ORDER BY m.ord),
                m.key, m.value, m.section
         FROM contact_properties m
         WHERE m.contact_id = $2
           AND NOT EXISTS (
               SELECT 1 FROM contact_properties k
               WHERE k.contact_id = $1 AND lower(btrim(k.key)) = lower(btrim(m.key)))",
    )
    .bind(to)
    .bind(from)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn add_note(
    tx: &mut Transaction<'_, Postgres>,
    contact_id: &str,
    body: &str,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO contact_communications (id, contact_id, kind, body, author_id, author_name)
         VALUES ($1, $2, 'note', $3, $4, $5)",
    )
    .bind(ids::opaque("comm"))
    .bind(contact_id)
    .bind(body)
    .bind(actor_user_id)
    .bind(actor)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
