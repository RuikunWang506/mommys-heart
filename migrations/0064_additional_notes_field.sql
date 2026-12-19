-- Every case gets a volunteer-only "Additional notes" field under Intake, as new
-- cases now do. Cases that already have one, in any group, are left alone.
INSERT INTO case_properties (case_id, ord, key, value, section, visibility)
SELECT c.id,
       COALESCE((SELECT max(p.ord) + 1 FROM case_properties p
                 WHERE p.case_id = c.id AND p.visibility = 'volunteer_only'), 0),
       'Additional notes', '', 'Intake', 'volunteer_only'
FROM cases c
WHERE NOT EXISTS (
    SELECT 1 FROM case_properties p
    WHERE p.case_id = c.id AND lower(btrim(p.key)) = 'additional notes'
);
