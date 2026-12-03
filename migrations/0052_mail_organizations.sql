-- ---------------------------------------------------------------------------
-- People and organizations in one contact directory.
--
-- 1. Donor and Vendor become organization kinds, matching the contact types of
--    the same name, so a donor company or a vendor can be filtered (and mailed)
--    alongside donor and vendor people.
-- 2. A group email can go to organizations at their main address. Such a
--    recipient has no contact, so it is recorded against the organization;
--    `contact_id` stays empty for it, which also keeps it out of the contact
--    outreach history.
-- ---------------------------------------------------------------------------

ALTER TABLE organizations DROP CONSTRAINT organizations_kind_check;
ALTER TABLE organizations ADD CONSTRAINT organizations_kind_check CHECK (kind IN (
    'funder', 'donor', 'vendor', 'partner', 'service_provider', 'government',
    'court', 'employer', 'other'
));

ALTER TABLE contact_mail_recipients
    ADD COLUMN organization_id TEXT REFERENCES organizations(id) ON DELETE SET NULL;
