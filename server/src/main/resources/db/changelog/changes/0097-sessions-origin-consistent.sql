--liquibase formatted sql

--changeset dev:0097-sessions-origin-consistent
ALTER TABLE sessions
    ADD CONSTRAINT sessions_origin_consistent
        CHECK ((origin_slot_id IS NULL) = (origin_date IS NULL));
