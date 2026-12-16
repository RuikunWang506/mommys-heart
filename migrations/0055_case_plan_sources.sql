ALTER TABLE case_plan_actions
    ADD COLUMN source_kind  TEXT NOT NULL DEFAULT 'staff',
    ADD COLUMN source_id    TEXT,
    ADD COLUMN source_label TEXT NOT NULL DEFAULT '',
    ADD CONSTRAINT case_plan_actions_source_kind_check
        CHECK (source_kind IN ('staff', 'note', 'ai_plan')),
    ADD CONSTRAINT case_plan_actions_source_id_check
        CHECK ((source_kind = 'staff') = (source_id IS NULL));
