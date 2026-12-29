-- Private bounded retention. No historical projection or source row is rewritten.
CREATE INDEX notice_record_batches_retention_page
    ON notice_record_batches(bucket,user_id,purpose);
CREATE INDEX notice_record_decisions_retention_page
    ON notice_record_decisions(bucket,source_run_id,recipient_id,purpose);
CREATE INDEX notice_record_sources_retention_page
    ON notice_record_sources(accepted_at,source_run_id);
CREATE INDEX notice_record_refs_source ON notice_record_refs(source_run_id);
CREATE INDEX friend_digest_selection_daily ON friend_digest_selection(user_id,purpose,bucket);
CREATE INDEX notice_record_sources_recipient_pin
    ON notice_record_sources(recipient_id,recipient_bucket,source_run_id)
    WHERE phase IN ('source','friends') AND recipient_id IS NOT NULL;

-- A source may have arbitrary recipient fan-out. Its deletion must never
-- delete those decisions through a cascade. Account deletion already removes
-- decisions first; ordinary source deletion fails until its children are gone.
ALTER TABLE notice_record_decisions
    DROP CONSTRAINT notice_record_decisions_source_run_id_fkey,
    ADD CONSTRAINT notice_record_decisions_source_no_cascade
        FOREIGN KEY(source_run_id) REFERENCES notice_record_sources(source_run_id)
        ON DELETE NO ACTION;
