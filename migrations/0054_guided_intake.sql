CREATE TABLE case_intakes (
    case_id               TEXT PRIMARY KEY REFERENCES cases(id) ON DELETE CASCADE,
    mode                  TEXT NOT NULL,
    started_by_id         TEXT REFERENCES users(id) ON DELETE SET NULL,
    started_by_name       TEXT NOT NULL,
    started_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_to_triage_at     TIMESTAMPTZ,
    sent_to_triage_by_id  TEXT REFERENCES users(id) ON DELETE SET NULL,
    sent_to_triage_by_name TEXT NOT NULL DEFAULT '',
    markers               JSONB NOT NULL DEFAULT '{}'::jsonb,
    CONSTRAINT case_intakes_mode_check CHECK (mode IN ('phone', 'online')),
    CONSTRAINT case_intakes_markers_check CHECK (jsonb_typeof(markers) = 'object'),
    CONSTRAINT case_intakes_marker_values_check CHECK (NOT jsonb_path_exists(
        markers,
        'strict $.* ? (@.type() != "string" || (@ != "Unknown" && @ != "Declined" && @ != "Not yet assessed"))'
    )),
    CONSTRAINT case_intakes_sent_by_check CHECK (
        sent_to_triage_at IS NULL OR sent_to_triage_by_name <> ''
    )
);
