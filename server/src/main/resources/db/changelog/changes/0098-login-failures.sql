--liquibase formatted sql

--changeset dev:0098-login-failures
CREATE TABLE login_failures
(
    login          TEXT PRIMARY KEY,
    failed_count   INT         NOT NULL,
    last_failed_at TIMESTAMPTZ NOT NULL
);
--rollback DROP TABLE login_failures;
