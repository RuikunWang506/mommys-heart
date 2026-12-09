-- A client whose general intake marks email as unsafe must never be in a group
-- email, so their client contact is set to "do not contact".
WITH flagged AS (
    UPDATE contacts c
    SET do_not_contact = TRUE, updated_at = now()
    WHERE NOT c.do_not_contact
      AND EXISTS (
          SELECT 1
          FROM case_contacts cc
          JOIN case_properties p ON p.case_id = cc.case_id
          WHERE cc.contact_id = c.id
            AND cc.role = 'client'
            AND p.key = 'Unsafe contact methods'
            AND 'email' = ANY (string_to_array(lower(replace(p.value, ' ', '')), ','))
      )
    RETURNING c.id
)
INSERT INTO audit_log (id, entity_type, entity_id, actor, field, old_value, new_value, at)
SELECT
    'cl-' || nextval('app_id_seq'),
    'contact',
    flagged.id,
    'Intake backfill',
    'do_not_contact',
    'false',
    'true (intake: email is unsafe)',
    to_char(now(), 'YYYY-MM-DD HH24:MI')
FROM flagged;

-- Values the general intake copied into a client's contact, as hashes, so a value
-- the intake later withholds can be found and removed even after it changed.
CREATE TABLE contact_intake_copies (
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    field TEXT NOT NULL,
    value_hash TEXT NOT NULL,
    PRIMARY KEY (contact_id, field, value_hash)
);
