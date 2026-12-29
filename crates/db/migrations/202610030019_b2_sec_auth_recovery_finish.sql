-- The finishing code cannot be a sign-in code or the code which began the wait.
ALTER TABLE email_codes DROP CONSTRAINT email_codes_purpose_check;
ALTER TABLE email_codes ADD CONSTRAINT email_codes_purpose_check
    CHECK (purpose IN ('signin','email_change','step_up','recovery','recovery_finish'));
