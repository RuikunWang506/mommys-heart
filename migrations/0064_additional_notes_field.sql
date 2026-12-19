-- Additional notes are for staff only (Julianne, Dec 19). Notes saved where the
-- client can see them move to Volunteer only > Intake; where a case already has a
-- volunteer-only one, the shared text is added to the end of it instead.
UPDATE case_properties v
SET value = btrim(v.value || E'\n\n' || s.value)
FROM case_properties s
WHERE v.case_id = s.case_id
  AND v.visibility = 'volunteer_only' AND lower(btrim(v.key)) = 'additional notes'
  AND s.visibility = 'shared' AND lower(btrim(s.key)) = 'additional notes'
  AND btrim(s.value) <> '';

DELETE FROM case_properties s
WHERE s.visibility = 'shared' AND lower(btrim(s.key)) = 'additional notes'
  AND EXISTS (
      SELECT 1 FROM case_properties v
      WHERE v.case_id = s.case_id AND v.visibility = 'volunteer_only'
        AND lower(btrim(v.key)) = 'additional notes'
  );

WITH moving AS (
    SELECT case_id, ord, row_number() OVER (PARTITION BY case_id ORDER BY ord) AS n
    FROM case_properties
    WHERE visibility = 'shared' AND lower(btrim(key)) = 'additional notes'
)
UPDATE case_properties p
SET visibility = 'volunteer_only',
    section = 'Intake',
    ord = (SELECT coalesce(max(q.ord), -1) FROM case_properties q
           WHERE q.case_id = p.case_id AND q.visibility = 'volunteer_only') + m.n
FROM moving m
WHERE p.case_id = m.case_id AND p.visibility = 'shared' AND p.ord = m.ord;

-- Every other case gets a blank one, as new cases now do.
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
