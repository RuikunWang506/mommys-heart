-- ---------------------------------------------------------------------------
-- An approved volunteer's role and skills, copied onto their contact record so
-- the Contacts directory can be searched and filtered by what volunteers do.
--
-- At runtime `contacts::sync_volunteer_profile_in` keeps this in step whenever
-- a volunteer's details are saved. This backfills the volunteers approved
-- before that existed, by the same rules: the role fills only a blank title,
-- and the role and skills go in "Volunteer role" and "Skills and area of focus"
-- properties (capped at the 500 characters the contact form accepts, and not
-- added to a contact already holding the 60 properties the form allows).
-- ---------------------------------------------------------------------------

UPDATE contacts c
SET job_title = btrim(v.volunteer_role),
    updated_at = now()
FROM volunteers v
WHERE v.user_id = c.user_id
  AND v.status = 'approved'
  AND btrim(v.volunteer_role) <> ''
  AND btrim(c.job_title) = '';

-- `copy` lists what to copy: one row per contact for each of "Volunteer role"
-- and "Skills and area of focus". A property with the same name (matched the
-- way the contact form matches it) takes the new value in place.
WITH copy AS (
    SELECT c.id AS contact_id, p.key, p.position, left(btrim(p.value), 500) AS value
    FROM contacts c
    JOIN volunteers v ON v.user_id = c.user_id
    CROSS JOIN LATERAL (
        VALUES ('Volunteer role', 0, v.volunteer_role),
               ('Skills and area of focus', 1, v.skills_focus)
    ) AS p(key, position, value)
    WHERE v.status = 'approved'
      AND btrim(p.value) <> ''
)
UPDATE contact_properties cp
SET value = copy.value
FROM copy
WHERE cp.contact_id = copy.contact_id
  AND lower(regexp_replace(btrim(cp.key), '\s+', ' ', 'g')) = lower(copy.key)
  AND cp.value <> copy.value;

-- Otherwise it is appended after the contact's existing properties, while the
-- contact stays within the form's limit of 60.
WITH copy AS (
    SELECT c.id AS contact_id, p.key, p.position, left(btrim(p.value), 500) AS value
    FROM contacts c
    JOIN volunteers v ON v.user_id = c.user_id
    CROSS JOIN LATERAL (
        VALUES ('Volunteer role', 0, v.volunteer_role),
               ('Skills and area of focus', 1, v.skills_focus)
    ) AS p(key, position, value)
    WHERE v.status = 'approved'
      AND btrim(p.value) <> ''
)
INSERT INTO contact_properties (contact_id, ord, key, value, section)
SELECT copy.contact_id,
       coalesce((SELECT max(cp.ord) FROM contact_properties cp
                 WHERE cp.contact_id = copy.contact_id), -1)
         + row_number() OVER (PARTITION BY copy.contact_id ORDER BY copy.position),
       copy.key,
       copy.value,
       'Volunteer'
FROM copy
WHERE NOT EXISTS (
          SELECT 1 FROM contact_properties cp
          WHERE cp.contact_id = copy.contact_id
            AND lower(regexp_replace(btrim(cp.key), '\s+', ' ', 'g')) = lower(copy.key)
      )
  AND (SELECT count(*) FROM contact_properties cp WHERE cp.contact_id = copy.contact_id)
      + (SELECT count(*) FROM copy other
         WHERE other.contact_id = copy.contact_id AND other.position <= copy.position)
      <= 60;
