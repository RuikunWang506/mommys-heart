-- Images shown inside a group email. Each is uploaded before the send, with no
-- task yet, and is attached to the task that sends it.
CREATE TABLE contact_mail_images (
    id             TEXT PRIMARY KEY,
    task_id        TEXT REFERENCES contact_mail_tasks(id) ON DELETE CASCADE,
    ord            INTEGER NOT NULL DEFAULT 0,
    file_name      TEXT NOT NULL,
    content_type   TEXT NOT NULL,
    data           BYTEA NOT NULL,
    uploaded_by_id TEXT NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX contact_mail_images_task ON contact_mail_images (task_id, ord);
