-- Legacy argon2 hashes have no recoverable plaintext. Keep access until a
-- strong step-up replaces all codes; do not revoke a player's only method.
ALTER TABLE recovery_codes
    ADD COLUMN lookup_mac bytea,
    ADD COLUMN lookup_key_id smallint CHECK(lookup_key_id BETWEEN 0 AND 255),
    ADD CONSTRAINT recovery_lookup_pair CHECK((lookup_mac IS NULL AND lookup_key_id IS NULL) OR (octet_length(lookup_mac)=32 AND lookup_key_id IS NOT NULL));
CREATE UNIQUE INDEX recovery_codes_lookup ON recovery_codes(user_id,lookup_key_id,lookup_mac) WHERE used_at IS NULL AND lookup_mac IS NOT NULL;
