ALTER TABLE sessions ADD COLUMN step_up_method text
    CHECK (step_up_method IN ('email','totp','passkey'));
-- Old step-up records have no method and cannot grant admin access.
