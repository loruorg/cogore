-- A GitHub account with the email of an existing account joins it only after a code.
ALTER TABLE email_codes DROP CONSTRAINT email_codes_purpose_check;
ALTER TABLE email_codes ADD CONSTRAINT email_codes_purpose_check
    CHECK (purpose IN ('signin','email_change','step_up','recovery','recovery_finish','github_link'));
