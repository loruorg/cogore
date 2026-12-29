ALTER TABLE shares
    ADD COLUMN public boolean NOT NULL DEFAULT false,
    ADD COLUMN report jsonb,
    ADD COLUMN percentile jsonb,
    ADD COLUMN locale text NOT NULL DEFAULT 'en',
    ADD COLUMN title text,
    ADD COLUMN title_status text NOT NULL DEFAULT 'pending' CHECK(title_status IN ('pending','approved','held','blocked')),
    ADD COLUMN content_version text,
    ADD COLUMN level_ref text,
    ADD COLUMN daily_number integer CHECK(daily_number > 0),
    ADD COLUMN seed text CHECK(seed ~ '^(0|[1-9][0-9]{0,19})$' AND seed::numeric <= 18446744073709551615),
    ADD COLUMN daily_closes_at timestamptz;
ALTER TABLE shares DROP CONSTRAINT shares_kind_check;
ALTER TABLE shares ADD CONSTRAINT shares_kind_check CHECK(kind IN ('run','daily','board','profile'));
-- Old runs have no provable version. Keep NULL rather than infer today's pack.
ALTER TABLE runs ADD COLUMN content_version text;
