ALTER TABLE case_notes
    ADD COLUMN contact_status TEXT NOT NULL DEFAULT '',
    ADD COLUMN participants   TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN form_version   SMALLINT NOT NULL DEFAULT 1;

ALTER TABLE case_notes ALTER COLUMN form_version SET DEFAULT 2;

ALTER TABLE case_notes
    DROP CONSTRAINT case_notes_total_minutes_check,
    ADD CONSTRAINT case_notes_total_minutes_check
        CHECK (state = 'draft' OR total_minutes IS NULL OR total_minutes > 0),
    ADD CONSTRAINT case_notes_contact_status_check
        CHECK (contact_status = '' OR contact_status IN (
            'completed', 'attempted', 'voicemail', 'no_response'
        )),
    ADD CONSTRAINT case_notes_participants_check
        CHECK (participants <@ ARRAY[
            'client', 'provider', 'attorney', 'agency_representative', 'other'
        ]::text[]),
    ADD CONSTRAINT case_notes_form_version_check
        CHECK (form_version IN (1, 2)),
    DROP CONSTRAINT case_notes_finalized_required_check,
    ADD CONSTRAINT case_notes_finalized_required_check
        CHECK (state <> 'finalized' OR (form_version = 1 AND (
            author_user_id <> ''
            AND author <> ''
            AND author_role_snapshot <> ''
            AND activity_date IS NOT NULL
            AND start_time IS NOT NULL
            AND end_time IS NOT NULL
            AND total_minutes IS NOT NULL
            AND primary_interaction <> ''
            AND contact_category <> ''
            AND cardinality(service_areas) > 0
            AND purpose <> ''
            AND actions_taken <> ''
            AND outcome_response <> ''
            AND urgency <> ''
            AND (urgency = 'routine' OR urgency_details <> '')
            AND (next_steps <> '' OR next_steps_not_applicable)
            AND narrative <> ''
            AND signature_name <> ''
            AND accuracy_confirmed
            AND signature_signed_at <> ''
            AND signature_signed_at_utc IS NOT NULL
            AND finalized_at <> ''
            AND finalized_at_utc IS NOT NULL
        )) OR (form_version = 2 AND (
            author_user_id <> ''
            AND author <> ''
            AND author_role_snapshot <> ''
            AND activity_date IS NOT NULL
            AND start_time IS NOT NULL
            AND primary_interaction <> ''
            AND contact_status <> ''
            AND narrative <> ''
            AND signature_name <> ''
            AND accuracy_confirmed
            AND signature_signed_at <> ''
            AND signature_signed_at_utc IS NOT NULL
            AND finalized_at <> ''
            AND finalized_at_utc IS NOT NULL
        )));

CREATE TABLE case_note_follow_ups (
    id                  TEXT PRIMARY KEY,
    note_id             TEXT NOT NULL REFERENCES case_notes(id) ON DELETE RESTRICT,
    ord                 INTEGER NOT NULL,
    title               TEXT NOT NULL DEFAULT '',
    assignee_id         TEXT NOT NULL DEFAULT '',
    assignee_name       TEXT NOT NULL DEFAULT '',
    due_on              DATE,
    case_plan_action_id TEXT REFERENCES case_plan_actions(id) ON DELETE RESTRICT,
    UNIQUE (note_id, ord)
);

CREATE OR REPLACE FUNCTION prevent_settled_case_note_follow_up_change()
RETURNS trigger AS $$
DECLARE
    parent_id TEXT;
    parent_state TEXT;
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.note_id IS DISTINCT FROM OLD.note_id THEN
        RAISE EXCEPTION 'a follow-up cannot move to another case note';
    END IF;
    IF TG_OP = 'INSERT' THEN
        parent_id := NEW.note_id;
    ELSE
        parent_id := OLD.note_id;
    END IF;
    SELECT state INTO parent_state FROM case_notes WHERE id = parent_id;

    IF parent_state IS DISTINCT FROM 'draft' THEN
        RAISE EXCEPTION 'follow-ups of a % case note cannot change', parent_state;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER case_note_follow_ups_draft_only
BEFORE INSERT OR UPDATE OR DELETE ON case_note_follow_ups
FOR EACH ROW EXECUTE FUNCTION prevent_settled_case_note_follow_up_change();
