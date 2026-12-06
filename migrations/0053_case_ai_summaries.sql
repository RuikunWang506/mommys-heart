-- AI case summaries and proposed action plans (phase 1).
--
-- Each generation is a new, numbered version for its case; nothing is updated
-- in place except a version's own status while it is being generated, its
-- review mark, and the staff decision on each proposed action. A newer version
-- never overwrites an older one, so the history stays intact.
--
-- What is stored is the model's output and a manifest of the records it was
-- given (kind, id, label, date): never the prompt or the source text itself,
-- which already live in their own tables under their own access rules.
CREATE TABLE case_ai_summaries (
    id                  TEXT PRIMARY KEY,
    case_id             TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
    version             INTEGER NOT NULL,
    status              TEXT NOT NULL,
    -- Which generator wrote it: an Azure OpenAI deployment name, or 'demo'
    -- for the offline generator used in development and tests.
    generator           TEXT NOT NULL,
    prompt_version      TEXT NOT NULL,
    requested_by_id     TEXT REFERENCES users(id) ON DELETE SET NULL,
    requested_by_name   TEXT NOT NULL,
    requested_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at        TIMESTAMPTZ,
    -- A hash of every source record's content, so "has anything changed since
    -- this version?" is one comparison and an unchanged case is not re-sent.
    sources_fingerprint TEXT NOT NULL,
    -- JSON text: the source manifest and the summary sections.
    sources             TEXT NOT NULL DEFAULT '[]',
    sections            TEXT NOT NULL DEFAULT '[]',
    error               TEXT NOT NULL DEFAULT '',
    reviewed_by_name    TEXT NOT NULL DEFAULT '',
    reviewed_at         TIMESTAMPTZ,
    CONSTRAINT case_ai_summaries_status_check
        CHECK (status IN ('generating', 'ready', 'failed')),
    CONSTRAINT case_ai_summaries_version_unique UNIQUE (case_id, version)
);

-- At most one generation in flight per case: a second Refresh while the first
-- is still running fails on this index instead of starting a duplicate.
CREATE UNIQUE INDEX case_ai_summaries_one_generating_idx
    ON case_ai_summaries (case_id) WHERE status = 'generating';

CREATE TABLE case_ai_actions (
    id                TEXT PRIMARY KEY,
    summary_id        TEXT NOT NULL REFERENCES case_ai_summaries(id) ON DELETE CASCADE,
    case_id           TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
    ord               INTEGER NOT NULL,
    title             TEXT NOT NULL,
    -- The proposal as generated: need, rationale, evidence, priority, area,
    -- reviewer role, suggested follow-up and open questions.
    detail            TEXT NOT NULL,
    decision          TEXT NOT NULL DEFAULT 'proposed',
    decision_reason   TEXT NOT NULL DEFAULT '',
    decided_by_id     TEXT REFERENCES users(id) ON DELETE SET NULL,
    decided_by_name   TEXT NOT NULL DEFAULT '',
    decided_at        TIMESTAMPTZ,
    -- Set when an approved proposal was added to the approved case plan.
    plan_action_id    TEXT REFERENCES case_plan_actions(id) ON DELETE SET NULL,
    CONSTRAINT case_ai_actions_decision_check
        CHECK (decision IN ('proposed', 'approved', 'deferred', 'rejected')),
    CONSTRAINT case_ai_actions_title_check CHECK (btrim(title) <> ''),
    CONSTRAINT case_ai_actions_ord_unique UNIQUE (summary_id, ord)
);

CREATE INDEX case_ai_actions_case_idx ON case_ai_actions (case_id, decision);
