-- An approved volunteer gets a contact at approval, so they show in Contacts and
-- Send contact mail even if they never set up a login. Existing approvals are
-- backfilled at startup by `volunteer_applicants::start_contact_backfill`.
ALTER TABLE volunteer_applicants
    -- The contact made or reused at approval; setup links the new account to it.
    ADD COLUMN contact_id       TEXT REFERENCES contacts(id) ON DELETE SET NULL,
    -- Whether approval made the contact, so a withdrawal archives only its own.
    ADD COLUMN contact_created  BOOLEAN NOT NULL DEFAULT false,
    -- Off the waiting list without withdrawing them; can be undone.
    ADD COLUMN login_not_needed BOOLEAN NOT NULL DEFAULT false;
