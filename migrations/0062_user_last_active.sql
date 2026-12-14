-- When each account last used the CRM: set at sign-in and, at most hourly,
-- while a signed-in session is used. Drives the Active / Inactive label.
ALTER TABLE users ADD COLUMN last_active_at TIMESTAMPTZ;

-- Start from the newest sign-in still on record, so the label is useful on day one.
UPDATE users u
SET last_active_at = s.latest
FROM (SELECT user_id, max(created_at) AS latest FROM sessions GROUP BY user_id) s
WHERE s.user_id = u.id;
