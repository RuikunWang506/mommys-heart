//! Queries behind [`crate::server_fns::duplicates`]: groups of cases with the
//! same name, and groups of contacts that share a name, email, or phone number.
//! Read-only; nothing here changes a record.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::server::db::pool;
use crate::server_fns::cases::CaseStatus;
use crate::server_fns::contacts::ContactType;
use crate::server_fns::duplicates::{
    DuplicateCase, DuplicateCaseGroup, DuplicateContact, DuplicateContactGroup, MatchReason,
};

/// A contact's identity columns, read from the linked account when there is one
/// (`ct` is the contact row, `u` the optional account).
const FIRST: &str = "COALESCE(CASE WHEN u.id IS NULL THEN ct.first_name ELSE u.first_name END, '')";
const LAST: &str = "COALESCE(CASE WHEN u.id IS NULL THEN ct.last_name ELSE u.last_name END, '')";
const EMAIL: &str = "COALESCE(CASE WHEN u.id IS NULL THEN ct.email ELSE u.email END, '')";
const PHONE: &str = "COALESCE(CASE WHEN u.id IS NULL THEN ct.phone ELSE u.phone END, '')";

/// SQL that turns a name into a comparison key: trimmed, lower-case, and with
/// runs of whitespace collapsed, so "Silva  Appeal " matches "silva appeal".
fn name_key(column: &str) -> String {
    format!("lower(regexp_replace(btrim({column}), '\\s+', ' ', 'g'))")
}

/// Words dropped before comparing names, so "Rivera custody case" and "Rivera"
/// are compared on the person's name alone.
const FILLER_WORDS: &[&str] = &["case", "matter", "file", "client", "re", "the", "of", "for"];

/// A name as lower-case words without punctuation or filler words.
pub fn name_words(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !FILLER_WORDS.contains(word))
        .map(str::to_string)
        .collect()
}

/// Whether two names look like the same person: the shorter has at least two
/// words, starts with the same word, and every word of it appears in the longer
/// in order ("Ana Silva" and "Ana Maria Silva Reyes").
pub fn names_match(a: &[String], b: &[String]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if short.len() < 2 || short[0] != long[0] {
        return false;
    }
    let mut rest = long.iter();
    short
        .iter()
        .all(|word| rest.any(|candidate| candidate == word))
}

/// What a case is compared on: its own name, its client contacts' names, and
/// the client's own account when a client filed it, plus their emails and phones.
struct CaseIdentity {
    case: DuplicateCase,
    names: Vec<Vec<String>>,
    emails: Vec<String>,
    phones: Vec<String>,
}

/// Every case still in play. Declined and withdrawn cases are left out: they are
/// how a duplicate is resolved, so a resolved pair drops off the list.
async fn case_identities() -> Result<Vec<CaseIdentity>, sqlx::Error> {
    type Row = (
        String,
        String,
        String,
        Option<String>,
        Vec<String>,
        Vec<String>,
        Vec<String>,
        i64,
        i64,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT c.id, c.name, c.status,
                btrim(concat_ws(' ', u.first_name, u.last_name)) AS filed_by,
                COALESCE((
                    SELECT array_agg(btrim(concat_ws(' ', ct.first_name, ct.last_name))
                                     ORDER BY ct.last_name, ct.first_name)
                           FILTER (WHERE btrim(concat_ws(' ', ct.first_name, ct.last_name)) <> '')
                    FROM case_contacts cc
                    JOIN contacts ct ON ct.id = cc.contact_id
                    WHERE cc.case_id = c.id AND cc.role = 'client'
                ), '{}'::text[]) AS clients,
                -- A staff member files many cases, so only a client owner's
                -- own email and phone say who the client is.
                ARRAY(
                    SELECT DISTINCT lower(btrim(e)) FROM (
                        SELECT ct.email AS e FROM case_contacts cc
                        JOIN contacts ct ON ct.id = cc.contact_id
                        WHERE cc.case_id = c.id AND cc.role = 'client'
                        UNION ALL
                        SELECT u.email WHERE u.role = 'client'
                    ) emails WHERE btrim(coalesce(e, '')) <> ''
                ) AS emails,
                ARRAY(
                    SELECT DISTINCT right(regexp_replace(p, '\\D', '', 'g'), 10) FROM (
                        SELECT ct.phone AS p FROM case_contacts cc
                        JOIN contacts ct ON ct.id = cc.contact_id
                        WHERE cc.case_id = c.id AND cc.role = 'client'
                        UNION ALL
                        SELECT ct.mobile FROM case_contacts cc
                        JOIN contacts ct ON ct.id = cc.contact_id
                        WHERE cc.case_id = c.id AND cc.role = 'client'
                        UNION ALL
                        SELECT u.phone WHERE u.role = 'client'
                    ) phones WHERE length(regexp_replace(coalesce(p, ''), '\\D', '', 'g')) >= 7
                ) AS phones,
                (SELECT count(*) FROM case_notes n
                  WHERE n.case_id = c.id AND n.state <> 'discarded') AS note_count,
                (SELECT count(*) FROM messages m WHERE m.case_id = c.id) AS message_count,
                (SELECT max(m.sent_at) FROM messages m WHERE m.case_id = c.id) AS last_message
         FROM cases c
         LEFT JOIN users u ON u.id = c.owner_id
         WHERE c.status NOT IN ('declined', 'withdrawn')
         ORDER BY length(c.id), c.id",
    )
    .fetch_all(pool())
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                name,
                status,
                filed_by,
                clients,
                emails,
                phones,
                note_count,
                message_count,
                last_message,
            )| {
                let filed_by = filed_by.unwrap_or_default();
                let mut names = vec![name_words(&name)];
                names.extend(clients.iter().map(|client| name_words(client)));
                CaseIdentity {
                    names,
                    emails,
                    phones,
                    case: DuplicateCase {
                        id,
                        name,
                        status: CaseStatus::from_slug(&status).unwrap_or(CaseStatus::Open),
                        filed_by,
                        clients,
                        note_count,
                        message_count,
                        last_message,
                    },
                }
            },
        )
        .collect())
}

/// Why two cases look like the same client, if they do.
fn case_match(a: &CaseIdentity, b: &CaseIdentity) -> Vec<MatchReason> {
    let mut reasons = Vec::new();
    if a.names
        .iter()
        .any(|x| b.names.iter().any(|y| names_match(x, y)))
    {
        reasons.push(MatchReason::Name);
    }
    if a.emails.iter().any(|e| b.emails.contains(e)) {
        reasons.push(MatchReason::Email);
    }
    if a.phones.iter().any(|p| b.phones.contains(p)) {
        reasons.push(MatchReason::Phone);
    }
    reasons
}

/// Groups of cases that may be for the same client: similar names (theirs or
/// their clients'), or a client email or phone number in common.
pub async fn case_groups() -> Result<Vec<DuplicateCaseGroup>, sqlx::Error> {
    let cases = case_identities().await?;
    let n = cases.len();
    let mut pairs: HashMap<(usize, usize), Vec<MatchReason>> = HashMap::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let found = case_match(&cases[i], &cases[j]);
            if !found.is_empty() {
                pairs.insert((i, j), found);
            }
        }
    }
    let linked = |a: usize, b: usize| pairs.contains_key(&(a.min(b), a.max(b)));

    // Every case in a group matches every other, so A like B and B like C doesn't
    // put A with C; a case can be in more than one group.
    let mut keys: Vec<(usize, usize)> = pairs.keys().copied().collect();
    keys.sort_unstable();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, j) in keys {
        if groups.iter().any(|g| g.contains(&i) && g.contains(&j)) {
            continue;
        }
        let mut group = vec![i, j];
        for k in 0..n {
            if !group.contains(&k) && group.iter().all(|&m| linked(m, k)) {
                group.push(k);
            }
        }
        group.sort_unstable();
        groups.push(group);
    }
    Ok(groups
        .into_iter()
        .map(|group| {
            let mut reasons = BTreeSet::new();
            for (x, &a) in group.iter().enumerate() {
                for &b in &group[x + 1..] {
                    reasons.extend(pairs[&(a, b)].iter().copied());
                }
            }
            DuplicateCaseGroup {
                reasons: reasons.into_iter().collect(),
                cases: group.into_iter().map(|i| cases[i].case.clone()).collect(),
                dismissed: false,
            }
        })
        .collect())
}

/// Open cases whose name, or whose client's name, looks like `name`. Used to
/// warn before a new case is created; `except` leaves out the case itself.
pub async fn similar_cases(name: &str, except: &str) -> Result<Vec<DuplicateCase>, sqlx::Error> {
    let words = name_words(name);
    if words.len() < 2 {
        return Ok(Vec::new());
    }
    Ok(case_identities()
        .await?
        .into_iter()
        .filter(|identity| identity.case.id != except)
        .filter(|identity| {
            identity
                .names
                .iter()
                .any(|other| names_match(&words, other))
        })
        .map(|identity| identity.case)
        .take(10)
        .collect())
}

/// For each case waiting for review, the other cases that may be for the same
/// client, by name, email or phone. Requests with no match are left out.
pub async fn pending_duplicates() -> Result<Vec<(String, Vec<DuplicateCase>)>, sqlx::Error> {
    let cases = case_identities().await?;
    Ok(cases
        .iter()
        .filter(|this| this.case.status == CaseStatus::PendingReview)
        .filter_map(|this| {
            let similar: Vec<DuplicateCase> = cases
                .iter()
                .filter(|other| {
                    other.case.id != this.case.id && !case_match(this, other).is_empty()
                })
                .map(|other| other.case.clone())
                .take(10)
                .collect();
            (!similar.is_empty()).then(|| (this.case.id.clone(), similar))
        })
        .collect())
}

/// Groups of two or more active contacts connected by a shared name, email
/// address, or phone number (any of a contact's phone or mobile, compared by
/// their last ten digits). Contacts linked through a chain of matches land in
/// one group, with every reason that linked them.
pub async fn contact_groups() -> Result<Vec<DuplicateContactGroup>, sqlx::Error> {
    // A contact linked to an account takes its name, email and phone from the
    // account, as the contact directory shows it, so compare those values.
    let key = name_key(&format!("concat_ws(' ', {FIRST}, {LAST})"));
    let sql = format!(
        "WITH base AS (
             SELECT ct.id, {LAST} AS last_name,
                    {key} AS name_key,
                    lower(btrim({EMAIL})) AS email_key,
                    right(regexp_replace({PHONE}, '\\D', '', 'g'), 10) AS phone_key,
                    right(regexp_replace(ct.mobile, '\\D', '', 'g'), 10) AS mobile_key
             FROM contacts ct
             LEFT JOIN users u ON u.id = ct.user_id
             WHERE NOT ct.archived
         ),
         keys AS (
             SELECT id, 'name' AS kind, name_key AS k FROM base WHERE btrim(last_name) <> ''
             UNION SELECT id, 'email', email_key FROM base WHERE email_key <> ''
             UNION SELECT id, 'phone', phone_key FROM base WHERE length(phone_key) >= 7
             UNION SELECT id, 'phone', mobile_key FROM base WHERE length(mobile_key) >= 7
         ),
         dup AS (
             SELECT kind, k FROM keys GROUP BY kind, k HAVING count(DISTINCT id) > 1
         )
         SELECT keys.kind, keys.k, keys.id FROM keys JOIN dup USING (kind, k)
         ORDER BY keys.kind, keys.k, keys.id"
    );
    let matches: Vec<(String, String, String)> = sqlx::query_as(&sql).fetch_all(pool()).await?;
    if matches.is_empty() {
        return Ok(Vec::new());
    }

    // Union-find over contact ids, so A~B (same email) and B~C (same phone)
    // become one group rather than two overlapping ones.
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut ids: Vec<String> = Vec::new();
    for (_, _, id) in &matches {
        if !index.contains_key(id) {
            index.insert(id.clone(), ids.len());
            ids.push(id.clone());
        }
    }
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }

    // Each (kind, key) bucket, with the reason it stands for.
    let mut buckets: Vec<(MatchReason, Vec<usize>)> = Vec::new();
    let mut last: Option<(String, String)> = None;
    for (kind, k, id) in &matches {
        let reason = match kind.as_str() {
            "email" => MatchReason::Email,
            "phone" => MatchReason::Phone,
            _ => MatchReason::Name,
        };
        if last.as_ref() != Some(&(kind.clone(), k.clone())) {
            buckets.push((reason, Vec::new()));
            last = Some((kind.clone(), k.clone()));
        }
        if let Some((_, members)) = buckets.last_mut() {
            members.push(index[id]);
        }
    }
    for (_, members) in &buckets {
        for pair in members.windows(2) {
            let a = find(&mut parent, pair[0]);
            let b = find(&mut parent, pair[1]);
            if a != b {
                parent[b] = a;
            }
        }
    }

    let mut components: HashMap<usize, (BTreeSet<MatchReason>, Vec<usize>)> = HashMap::new();
    for (reason, members) in &buckets {
        let root = find(&mut parent, members[0]);
        components.entry(root).or_default().0.insert(*reason);
    }
    for i in 0..ids.len() {
        let root = find(&mut parent, i);
        components.entry(root).or_default().1.push(i);
    }

    let details = contact_details(&ids).await?;

    let mut groups: Vec<DuplicateContactGroup> = components
        .into_values()
        .map(|(reasons, members)| {
            let mut contacts: Vec<DuplicateContact> = members
                .into_iter()
                .filter_map(|i| details.get(&ids[i]).cloned())
                .collect();
            contacts.sort_by(|a, b| {
                a.name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then(a.id.cmp(&b.id))
            });
            DuplicateContactGroup {
                reasons: reasons.into_iter().collect(),
                contacts,
                dismissed: false,
            }
        })
        .filter(|group| group.contacts.len() > 1)
        .collect();
    groups.sort_by(|a, b| {
        let first = |g: &DuplicateContactGroup| {
            g.contacts
                .first()
                .map(|c| c.name.to_lowercase())
                .unwrap_or_default()
        };
        first(a).cmp(&first(b))
    });

    Ok(groups)
}

/// Display details for the given contacts, keyed by id.
async fn contact_details(ids: &[String]) -> Result<HashMap<String, DuplicateContact>, sqlx::Error> {
    type Row = (
        String,
        String,
        String,
        String,
        String,
        String,
        Vec<String>,
        bool,
        String,
        i64,
    );
    let rows: Vec<Row> = sqlx::query_as(
        &format!(
            "SELECT ct.id, {FIRST}, {LAST}, {EMAIL}, {PHONE}, ct.mobile, ct.types,
                    u.id IS NOT NULL AS has_account,
                    to_char(ct.updated_at, 'YYYY-MM-DD') AS updated_on,
                    (SELECT count(*) FROM case_contacts cc WHERE cc.contact_id = ct.id) AS case_count
             FROM contacts ct
             LEFT JOIN users u ON u.id = ct.user_id
             WHERE ct.id = ANY($1)"
        ),
    )
    .bind(ids)
    .fetch_all(pool())
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                first,
                last,
                email,
                phone,
                mobile,
                types,
                has_account,
                updated_on,
                case_count,
            )| {
                let name = format!("{} {}", first.trim(), last.trim())
                    .trim()
                    .to_string();
                let phone = if phone.trim().is_empty() {
                    mobile
                } else {
                    phone
                };
                let contact = DuplicateContact {
                    id: id.clone(),
                    name,
                    email,
                    phone,
                    types: types
                        .iter()
                        .filter_map(|t| ContactType::from_slug(t))
                        .collect(),
                    case_count,
                    has_account,
                    updated_on,
                };
                (id, contact)
            },
        )
        .collect())
}

/// The id sets marked "not duplicates" for one kind (`"case"` or `"contact"`),
/// each sorted.
pub async fn dismissed_sets(kind: &str) -> Result<HashSet<Vec<String>>, sqlx::Error> {
    let rows: Vec<(Vec<String>,)> =
        sqlx::query_as("SELECT record_ids FROM duplicate_dismissals WHERE kind = $1")
            .bind(kind)
            .fetch_all(pool())
            .await?;
    Ok(rows.into_iter().map(|(ids,)| ids).collect())
}

/// Mark a group as not duplicates. `ids` must already be sorted and unique.
pub async fn dismiss(
    kind: &str,
    ids: &[String],
    actor_id: &str,
    actor_name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO duplicate_dismissals (kind, record_ids, dismissed_by_id, dismissed_by_name)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (kind, record_ids) DO NOTHING",
    )
    .bind(kind)
    .bind(ids)
    .bind(actor_id)
    .bind(actor_name)
    .execute(pool())
    .await?;
    Ok(())
}

/// Undo [`dismiss`], so the group is listed again.
pub async fn undismiss(kind: &str, ids: &[String]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM duplicate_dismissals WHERE kind = $1 AND record_ids = $2")
        .bind(kind)
        .bind(ids)
        .execute(pool())
        .await?;
    Ok(())
}
