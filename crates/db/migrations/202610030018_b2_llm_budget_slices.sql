ALTER TABLE llm_calls
    ADD COLUMN budget_purpose text CHECK(budget_purpose IN ('daily','jev','hints')),
    ADD COLUMN daily_date date,
    ADD COLUMN reserved_slice_micro_usd bigint NOT NULL DEFAULT 0 CHECK(reserved_slice_micro_usd >= 0),
    ADD COLUMN reserved_free_micro_usd bigint NOT NULL DEFAULT 0 CHECK(reserved_free_micro_usd >= 0);
-- Existing reservations remain in the global pool and consume free capacity.
UPDATE llm_calls SET reserved_free_micro_usd=reservation_micro_usd;
CREATE INDEX llm_calls_daily_date ON llm_calls(daily_date) WHERE daily_date IS NOT NULL;
CREATE TABLE llm_purpose_budget (
    date date NOT NULL REFERENCES llm_daily_budget(date),
    purpose text NOT NULL CHECK(purpose IN ('daily','jev','hints')),
    spent_slice_micro_usd bigint NOT NULL DEFAULT 0 CHECK(spent_slice_micro_usd>=0),
    reserved_slice_micro_usd bigint NOT NULL DEFAULT 0 CHECK(reserved_slice_micro_usd>=0),
    spent_free_micro_usd bigint NOT NULL DEFAULT 0 CHECK(spent_free_micro_usd>=0),
    reserved_free_micro_usd bigint NOT NULL DEFAULT 0 CHECK(reserved_free_micro_usd>=0),
    PRIMARY KEY(date,purpose)
);
