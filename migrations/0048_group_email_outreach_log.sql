-- Each group email is logged on every recipient's outreach history. The entry
-- points at the mail task that sent it, and one entry per contact per task keeps
-- a retried finish from logging twice.
ALTER TABLE contact_communications
    ADD COLUMN mail_task_id TEXT REFERENCES contact_mail_tasks(id) ON DELETE SET NULL;

CREATE UNIQUE INDEX contact_communications_mail_task_idx
    ON contact_communications (mail_task_id, contact_id)
    WHERE mail_task_id IS NOT NULL;
