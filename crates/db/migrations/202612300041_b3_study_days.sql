-- A study item can hold the XP and the counts of one day (PLAN B6.2).
ALTER TABLE study_items
    DROP CONSTRAINT study_items_kind_check,
    ADD CONSTRAINT study_items_kind_check
        CHECK (kind IN ('lesson','card','answer','setting','note','round','day'));
