//! Organization persistence (SSR only): the outside bodies the foundation deals
//! with.
//!
//! Organizations are archived, never deleted: contacts and grants reference them
//! with `ON DELETE RESTRICT`, so retiring one must not erase the history that
//! points at it.

use crate::server::db::{audit, ids, organization_properties, pool, property_filters};
use crate::server_fns::organizations::{
    ActiveOrganizationSummary, Organization, OrganizationFilters, OrganizationInput,
    OrganizationKind,
};
use crate::server_fns::pagination::Page;
use crate::server_fns::property_filters::PropertySubject;

#[derive(sqlx::FromRow)]
struct OrganizationRow {
    id: String,
    name: String,
    kind: String,
    website: String,
    phone: String,
    email: String,
    address: String,
    description: String,
    archived: bool,
    contact_count: i64,
}

impl From<OrganizationRow> for Organization {
    fn from(row: OrganizationRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            kind: OrganizationKind::from_slug(&row.kind).unwrap_or_default(),
            website: row.website,
            phone: row.phone,
            email: row.email,
            address: row.address,
            description: row.description,
            archived: row.archived,
            contact_count: row.contact_count,
            filtered_properties: Vec::new(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct ActiveOrganizationRow {
    id: String,
    name: String,
    kind: String,
}

impl From<ActiveOrganizationRow> for ActiveOrganizationSummary {
    fn from(row: ActiveOrganizationRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            kind: OrganizationKind::from_slug(&row.kind).unwrap_or_default(),
        }
    }
}

fn escaped_like_pattern(query: &str) -> Option<String> {
    let term = query.trim();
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

/// The `SELECT` list every read shares, including the joined contact count.
const SELECT_COLUMNS: &str = "o.id, o.name, o.kind, o.website, o.phone, o.email, o.address,
     o.description, o.archived,
     (SELECT count(*) FROM contacts c WHERE c.organization_id = o.id) AS contact_count";

/// One page of the directory. Archived rows are excluded unless asked for, so
/// pickers get only organizations that can still be chosen.
pub async fn page(
    filters: &OrganizationFilters,
    offset: i64,
    limit: i64,
) -> Result<Page<Organization>, sqlx::Error> {
    let keyword = filters.keyword.trim();
    let kind = filters.kind.map(|k| k.slug()).unwrap_or_default();
    // A typed word also matches a property value, so "Boston" finds an
    // organization whose Location says so without building a filter first.
    let property_search_sql =
        property_filters::keyword_match_sql(PropertySubject::Organization, "o.id", 3);
    let property_filter_sql =
        property_filters::predicate_sql(PropertySubject::Organization, "o.id", 4);
    let filters_json = property_filters::to_json(&filters.property_filters);

    let where_sql = format!(
        "WHERE ($1 OR NOT o.archived)
           AND ($2 = '' OR o.kind = $2)
           AND ($3 = '' OR o.name ILIKE '%' || $3 || '%' OR o.email ILIKE '%' || $3 || '%'
                {property_search_sql})
           {property_filter_sql}"
    );

    let total: i64 =
        sqlx::query_scalar(&format!("SELECT count(*) FROM organizations o {where_sql}"))
            .bind(filters.include_archived)
            .bind(kind)
            .bind(keyword)
            .bind(&filters_json)
            .fetch_one(pool())
            .await?;

    let rows = sqlx::query_as::<_, OrganizationRow>(&format!(
        "SELECT {SELECT_COLUMNS} FROM organizations o {where_sql}
         ORDER BY o.archived ASC, lower(o.name) ASC
         OFFSET $5 LIMIT $6"
    ))
    .bind(filters.include_archived)
    .bind(kind)
    .bind(keyword)
    .bind(&filters_json)
    .bind(offset.max(0))
    .bind(limit.clamp(1, 200))
    .fetch_all(pool())
    .await?;

    let mut items: Vec<Organization> = rows.into_iter().map(Into::into).collect();
    // The values behind the active chips, so each card can name why it matched.
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let keys: Vec<String> = filters
        .property_filters
        .iter()
        .map(|filter| filter.key.clone())
        .collect();
    let matched = property_filters::values_for(PropertySubject::Organization, &ids, &keys).await?;
    for item in &mut items {
        item.filtered_properties = matched.get(&item.id).cloned().unwrap_or_default();
    }

    Ok(Page { items, total })
}

pub async fn get(id: &str) -> Result<Option<Organization>, sqlx::Error> {
    let row = sqlx::query_as::<_, OrganizationRow>(&format!(
        "SELECT {SELECT_COLUMNS} FROM organizations o WHERE o.id = $1"
    ))
    .bind(id)
    .fetch_optional(pool())
    .await?;
    Ok(row.map(Into::into))
}

/// Active organizations for typeahead pickers, with only the fields the picker needs.
pub async fn search_active(
    query: &str,
    limit: i64,
) -> Result<Vec<ActiveOrganizationSummary>, sqlx::Error> {
    let limit = limit.clamp(1, 50);
    let pattern = escaped_like_pattern(query);

    let rows = sqlx::query_as::<_, ActiveOrganizationRow>(
        "SELECT id, name, kind FROM organizations
         WHERE NOT archived
           AND ($1::text IS NULL OR name ILIKE $1 OR email ILIKE $1)
         ORDER BY lower(name) ASC, seq DESC
         LIMIT $2",
    )
    .bind(&pattern)
    .bind(limit)
    .fetch_all(pool())
    .await?;

    Ok(rows.into_iter().map(Into::into).collect())
}

/// Create an organization and audit it in one transaction, so an unaudited row
/// can never exist.
pub async fn create(
    input: &OrganizationInput,
    actor_user_id: &str,
    actor: &str,
) -> Result<String, sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    let id = ids::next(&mut *tx, "org").await?;
    sqlx::query(
        "INSERT INTO organizations
             (id, name, kind, website, phone, email, address, description)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(&id)
    .bind(&input.name)
    .bind(input.kind.slug())
    .bind(&input.website)
    .bind(&input.phone)
    .bind(&input.email)
    .bind(&input.address)
    .bind(&input.description)
    .execute(&mut *tx)
    .await?;
    organization_properties::add_defaults_for_new_organization(&mut tx, &id).await?;
    audit::record_in_transaction(
        &mut tx,
        audit::Entity::Organization,
        &id,
        actor,
        "organization",
        "",
        "created",
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn update(
    id: &str,
    input: &OrganizationInput,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    let updated = sqlx::query(
        "UPDATE organizations
         SET name = $2, kind = $3, website = $4, phone = $5, email = $6,
             address = $7, description = $8, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&input.name)
    .bind(input.kind.slug())
    .bind(&input.website)
    .bind(&input.phone)
    .bind(&input.email)
    .bind(&input.address)
    .bind(&input.description)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(sqlx::Error::RowNotFound);
    }
    audit::record_in_transaction(
        &mut tx,
        audit::Entity::Organization,
        id,
        actor,
        "organization",
        "",
        "updated",
    )
    .await?;
    tx.commit().await
}

pub async fn set_archived(
    id: &str,
    archived: bool,
    actor_user_id: &str,
    actor: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    let updated =
        sqlx::query("UPDATE organizations SET archived = $2, updated_at = now() WHERE id = $1")
            .bind(id)
            .bind(archived)
            .execute(&mut *tx)
            .await?;
    if updated.rows_affected() == 0 {
        return Err(sqlx::Error::RowNotFound);
    }
    audit::record_in_transaction(
        &mut tx,
        audit::Entity::Organization,
        id,
        actor,
        "organization",
        "",
        if archived { "archived" } else { "restored" },
    )
    .await?;
    tx.commit().await
}

/// How many of an organization's people are considered for office details.
/// Most organizations have a handful; this only bounds a very large one.
const OFFICE_PEOPLE_LIMIT: i64 = 200;

#[derive(sqlx::FromRow)]
struct OfficePersonRow {
    id: String,
    first_name: String,
    last_name: String,
    preferred_name: String,
    job_title: String,
    email: String,
    phone: String,
    address: String,
    website: String,
    types: Vec<String>,
    has_account: bool,
    archived: bool,
}

/// The people filed under an organization who could fill its missing office
/// details. See [`crate::helpers::office_details`] for who counts.
pub async fn office_suggestions(
    organization_id: &str,
) -> Result<Vec<crate::server_fns::organizations::OfficeSuggestion>, sqlx::Error> {
    use crate::helpers::office_details::{suggest, AffiliatedPerson, OrganizationOffice};
    use crate::server_fns::contacts::ContactType;
    use crate::server_fns::organizations::OfficeSuggestion;

    let Some(org) = get(organization_id).await? else {
        return Err(sqlx::Error::RowNotFound);
    };
    let office = OrganizationOffice {
        address: org.address,
        phone: org.phone,
        website: org.website,
    };
    if !office.missing_any() {
        return Ok(Vec::new());
    }

    let people = sqlx::query_as::<_, OfficePersonRow>(
        "SELECT c.id, c.first_name, c.last_name, c.preferred_name, c.job_title,
                c.email, c.phone, c.address, c.website, c.types,
                (c.user_id IS NOT NULL AND c.user_id <> '') AS has_account, c.archived
         FROM contacts c
         WHERE c.organization_id = $1 AND NOT c.archived
         ORDER BY c.updated_at DESC, c.id
         LIMIT $2",
    )
    .bind(organization_id)
    .bind(OFFICE_PEOPLE_LIMIT)
    .fetch_all(pool())
    .await?;
    if people.is_empty() {
        return Ok(Vec::new());
    }

    let ids: Vec<String> = people.iter().map(|p| p.id.clone()).collect();
    let properties: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT contact_id, key, value FROM contact_properties
         WHERE contact_id = ANY($1) ORDER BY contact_id, ord",
    )
    .bind(&ids)
    .fetch_all(pool())
    .await?;

    let mut suggestions = Vec::new();
    for row in people {
        let person = AffiliatedPerson {
            types: row.types.iter().filter_map(|t| ContactType::from_slug(t)).collect(),
            has_account: row.has_account,
            archived: row.archived,
            email: row.email,
            phone: row.phone,
            address: row.address,
            website: row.website,
            properties: properties
                .iter()
                .filter(|(contact_id, _, _)| *contact_id == row.id)
                .map(|(_, key, value)| (key.clone(), value.clone()))
                .collect(),
        };
        let values = suggest(&office, &person);
        if values.is_empty() {
            continue;
        }
        let given = if row.preferred_name.trim().is_empty() {
            row.first_name.trim()
        } else {
            row.preferred_name.trim()
        };
        let contact_name = format!("{given} {}", row.last_name.trim()).trim().to_string();
        suggestions.push(OfficeSuggestion {
            contact_id: row.id,
            contact_name,
            job_title: row.job_title.trim().to_string(),
            values,
        });
    }
    Ok(suggestions)
}

/// Fill the organization's blank office fields with these values, leaving any
/// field that already has something in it. Each filled field is recorded in the
/// organization's change log. Returns the fields that were filled.
pub async fn fill_office(
    organization_id: &str,
    contact_name: &str,
    values: &[crate::helpers::office_details::OfficeValue],
    actor_user_id: &str,
    actor: &str,
) -> Result<Vec<crate::helpers::office_details::OfficeField>, sqlx::Error> {
    use crate::helpers::office_details::OfficeField;
    use crate::server_fns::crm::MAX_SHORT_TEXT;

    let mut tx = pool().begin().await?;
    audit::set_actor_in_transaction(&mut tx, actor_user_id).await?;
    let current: Option<(String, String, String)> = sqlx::query_as(
        "SELECT address, phone, website FROM organizations WHERE id = $1 FOR UPDATE",
    )
    .bind(organization_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((address, phone, website)) = current else {
        return Err(sqlx::Error::RowNotFound);
    };

    let mut filled = Vec::new();
    for value in values {
        let (column, existing) = match value.field {
            OfficeField::Address => ("address", &address),
            OfficeField::Phone => ("phone", &phone),
            OfficeField::Website => ("website", &website),
        };
        if !existing.trim().is_empty() || filled.contains(&value.field) {
            continue;
        }
        let new_value: String = value.value.trim().chars().take(MAX_SHORT_TEXT).collect();
        if new_value.is_empty() {
            continue;
        }
        sqlx::query(&format!(
            "UPDATE organizations SET {column} = $2, updated_at = now() WHERE id = $1"
        ))
        .bind(organization_id)
        .bind(&new_value)
        .execute(&mut *tx)
        .await?;
        audit::record_in_transaction(
            &mut tx,
            audit::Entity::Organization,
            organization_id,
            actor,
            column,
            "",
            &format!(
                "{new_value} (from {contact_name}\u{2019}s {})",
                value.source.trim_start_matches("their ")
            ),
        )
        .await?;
        filled.push(value.field);
    }
    tx.commit().await?;
    Ok(filled)
}
