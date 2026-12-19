-- A child's medical needs was free text; it is now Yes / No, with the text as the
-- "If yes" follow-up. Children whose text is filled in get "Yes", so it still shows.
INSERT INTO case_properties (case_id, ord, key, value, section, visibility)
SELECT p.case_id,
       (SELECT max(q.ord) FROM case_properties q
        WHERE q.case_id = p.case_id AND q.visibility = p.visibility)
         + row_number() OVER (PARTITION BY p.case_id ORDER BY p.ord),
       regexp_replace(p.key, ' medical or developmental needs$', ' has medical or developmental needs'),
       'Yes', p.section, p.visibility
FROM case_properties p
WHERE p.section = 'Questionnaire: General intake'
  AND p.visibility = 'volunteer_only'
  AND p.key ~ '^Child [0-9]+ medical or developmental needs$'
  AND btrim(p.value) <> ''
  AND NOT EXISTS (
      SELECT 1 FROM case_properties h
      WHERE h.case_id = p.case_id AND h.visibility = p.visibility AND h.section = p.section
        AND h.key = regexp_replace(p.key, ' medical or developmental needs$',
                                   ' has medical or developmental needs')
  );
