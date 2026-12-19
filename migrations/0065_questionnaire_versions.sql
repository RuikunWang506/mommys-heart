-- Every submitted version of a case questionnaire, so earlier answers can be
-- viewed and restored. History starts when this ships; the answers in place
-- then are kept as the first version the next time someone submits.
CREATE TABLE questionnaire_versions (
    id            BIGSERIAL PRIMARY KEY,
    case_id       TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
    -- The questionnaire's property section.
    section       TEXT NOT NULL,
    -- `[[key, value], ...]` in form order, without the completed marker.
    answers       JSONB NOT NULL CHECK (jsonb_typeof(answers) = 'array'),
    saved_by      TEXT NOT NULL DEFAULT '',
    saved_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- The version this one restored, if it was a restore.
    restored_from BIGINT REFERENCES questionnaire_versions(id) ON DELETE SET NULL
);

CREATE INDEX questionnaire_versions_case_idx ON questionnaire_versions (case_id, section, id);
