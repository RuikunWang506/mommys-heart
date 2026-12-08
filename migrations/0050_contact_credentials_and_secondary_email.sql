-- Two optional fields on a contact, both owned by the CRM record rather than a
-- linked account:
--
-- * credentials: degrees and licenses written after the person's name, such as
--   "MD", "JD" or "LMSW, LCSW", so the directory can show "Jane Doe, LMSW".
-- * secondary_email: a second address, typically a personal one beside a work
--   one. It is shown, searched and exported, but mail is still sent to the main
--   email and duplicate checks still compare the main email only.
ALTER TABLE contacts
    ADD COLUMN IF NOT EXISTS credentials TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS secondary_email TEXT NOT NULL DEFAULT '';
