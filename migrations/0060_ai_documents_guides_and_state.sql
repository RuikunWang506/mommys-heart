-- The AI summary and plan can now cite uploaded case documents, and the plan can
-- cite the organization's guides.
ALTER TABLE ai_source_records DROP CONSTRAINT ai_source_records_kind_check;
ALTER TABLE ai_source_records ADD CONSTRAINT ai_source_records_kind_check CHECK (kind IN (
    'note', 'legacy_note', 'case_info', 'people', 'status_history', 'task', 'intake',
    'legal_memo', 'document', 'guide'
));

-- Guides the organization uploads for the AI plan to draw on, such as a court
-- guide or a list of resources. Only the extracted text is kept.
CREATE TABLE ai_guide_documents (
    id               TEXT PRIMARY KEY,
    title            TEXT NOT NULL,
    file_name        TEXT NOT NULL DEFAULT '',
    -- A two-letter state code, or '' for a guide that applies everywhere.
    state            TEXT NOT NULL DEFAULT '',
    body             TEXT NOT NULL,
    archived         BOOLEAN NOT NULL DEFAULT false,
    uploaded_by_id   TEXT REFERENCES users(id) ON DELETE SET NULL,
    uploaded_by_name TEXT NOT NULL DEFAULT '',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    seq              BIGSERIAL,
    CONSTRAINT ai_guide_documents_text_check CHECK (btrim(title) <> '' AND btrim(body) <> '')
);

-- The state a case's AI plan is written for, when staff set it by hand; '' means
-- it is read from the intake.
ALTER TABLE cases ADD COLUMN ai_state TEXT NOT NULL DEFAULT '';
