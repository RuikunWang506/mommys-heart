CREATE TABLE closing_notes (
    id                TEXT PRIMARY KEY,
    case_id           TEXT NOT NULL REFERENCES cases(id) ON DELETE RESTRICT,
    state             TEXT NOT NULL DEFAULT 'draft',
    outcome           TEXT,
    content           JSONB NOT NULL DEFAULT '{}'::jsonb,
    author_id         TEXT NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    author_name       TEXT NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    finalized_by_id   TEXT REFERENCES users(id) ON DELETE RESTRICT,
    finalized_by_name TEXT NOT NULL DEFAULT '',
    finalized_at      TIMESTAMPTZ,
    seq               BIGSERIAL,
    CONSTRAINT closing_notes_state_check CHECK (state IN ('draft', 'finalized')),
    CONSTRAINT closing_notes_outcome_check CHECK (outcome IN (
        'services_completed', 'jurisdictional_referral', 'ineligible', 'referred_elsewhere',
        'client_withdrawal', 'unable_to_contact', 'incomplete_intake', 'capacity_limitations'
    )),
    CONSTRAINT closing_notes_content_check CHECK (jsonb_typeof(content) = 'object'),
    CONSTRAINT closing_notes_finalized_check CHECK (
        (state = 'draft' AND finalized_by_id IS NULL AND finalized_at IS NULL
            AND finalized_by_name = '')
        OR (state = 'finalized' AND outcome IS NOT NULL AND finalized_by_id IS NOT NULL
            AND finalized_at IS NOT NULL AND btrim(finalized_by_name) <> '')
    )
);

CREATE UNIQUE INDEX closing_notes_one_draft_idx ON closing_notes (case_id) WHERE state = 'draft';
CREATE INDEX closing_notes_case_id_idx ON closing_notes (case_id, seq);

CREATE FUNCTION prevent_finalized_closing_note_change() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.state <> 'draft' THEN
            RAISE EXCEPTION 'A closing note must start as a draft.';
        END IF;
        RETURN NEW;
    END IF;
    IF OLD.state = 'finalized' THEN
        RAISE EXCEPTION 'A finalized closing note cannot be changed or deleted.';
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER closing_notes_insert_as_draft
    BEFORE INSERT ON closing_notes
    FOR EACH ROW EXECUTE FUNCTION prevent_finalized_closing_note_change();

CREATE TRIGGER closing_notes_finalized_immutable
    BEFORE UPDATE ON closing_notes
    FOR EACH ROW EXECUTE FUNCTION prevent_finalized_closing_note_change();

CREATE TRIGGER closing_notes_no_delete_when_finalized
    BEFORE DELETE ON closing_notes
    FOR EACH ROW EXECUTE FUNCTION prevent_finalized_closing_note_change();
