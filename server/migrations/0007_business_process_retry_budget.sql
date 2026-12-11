ALTER TABLE business_process_steps
    ADD COLUMN attempt_count_at_retry integer NOT NULL DEFAULT 0,
    ADD CONSTRAINT chk_bp_steps_attempt_count_at_retry
        CHECK (attempt_count_at_retry BETWEEN 0 AND attempt_count);
