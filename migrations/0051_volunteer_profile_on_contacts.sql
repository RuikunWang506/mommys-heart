-- ---------------------------------------------------------------------------
-- An approved volunteer's role, skills and specialties, copied onto their
-- contact record so the Contacts directory can be searched, filtered and
-- emailed by what volunteers do.
--
-- 1. Specialties: a fixed list of areas a volunteer helps with (Legal, Tech,
--    ...), ticked on the application and the profile. Each one ticked files the
--    volunteer's contact under the matching "Volunteer Specialties"
--    subcategory. The category ids are fixed so the organization can rename
--    them without breaking the link (`specialty_category_id` in Rust).
-- 2. Role and skills: at runtime `contacts::sync_volunteer_profile_in` keeps
--    these in step whenever a volunteer's details are saved. The rest of this
--    file backfills the volunteers approved before that existed, by the same
--    rules: the role fills only a blank title, and the role and skills go in
--    "Volunteer role" and "Skills and area of focus" properties (capped at the
--    500 characters the contact form accepts, and not added to a contact
--    already holding the 60 properties the form allows).
-- ---------------------------------------------------------------------------

ALTER TABLE volunteers
    ADD COLUMN specialties TEXT[] NOT NULL DEFAULT '{}';
ALTER TABLE volunteer_applicants
    ADD COLUMN specialties TEXT[] NOT NULL DEFAULT '{}';

INSERT INTO contact_categories (id, name, parent_id, ord)
SELECT 'cc-volunteer-specialties', 'Volunteer Specialties', NULL,
       COALESCE((SELECT max(ord) + 1 FROM contact_categories WHERE parent_id IS NULL), 0)
ON CONFLICT DO NOTHING;

INSERT INTO contact_categories (id, name, parent_id, ord) VALUES
    ('cc-vs-legal', 'Legal', 'cc-volunteer-specialties', 0),
    ('cc-vs-social-services', 'Social Services', 'cc-volunteer-specialties', 1),
    ('cc-vs-mental-health', 'Mental Health', 'cc-volunteer-specialties', 2),
    ('cc-vs-career-building', 'Career Building', 'cc-volunteer-specialties', 3),
    ('cc-vs-supervised-visitation-safe-exchange', 'Supervised Visitation & Safe Exchange', 'cc-volunteer-specialties', 4),
    ('cc-vs-accounting-and-finance', 'Accounting and Finance', 'cc-volunteer-specialties', 5),
    ('cc-vs-tech', 'Tech', 'cc-volunteer-specialties', 6),
    ('cc-vs-outreach-events', 'Outreach & Events', 'cc-volunteer-specialties', 7),
    ('cc-vs-administration', 'Administration', 'cc-volunteer-specialties', 8),
    ('cc-vs-other', 'Other', 'cc-volunteer-specialties', 9)
ON CONFLICT DO NOTHING;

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
