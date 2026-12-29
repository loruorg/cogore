-- Reservations survive a process loss. Unknown charges consume their full reserve.
CREATE TABLE llm_daily_budget (
    date date PRIMARY KEY,
    spent_micro_usd bigint NOT NULL DEFAULT 0 CHECK (spent_micro_usd >= 0),
    reserved_micro_usd bigint NOT NULL DEFAULT 0 CHECK (reserved_micro_usd >= 0)
);
ALTER TABLE llm_calls ADD COLUMN budget_date date;
ALTER TABLE llm_calls ADD COLUMN reservation_micro_usd bigint NOT NULL DEFAULT 0;
ALTER TABLE llm_calls ADD COLUMN completed_at timestamptz;
CREATE INDEX llm_calls_budget_date ON llm_calls(budget_date);
