--liquibase formatted sql

--changeset dev:0096-ledger-postings-account-amount
-- Балансы счетов (список клиентов, кассы) суммируются из индекса без чтения таблицы проводок.
DROP INDEX idx_ledger_postings_account;
CREATE INDEX idx_ledger_postings_account ON ledger_postings (account_id) INCLUDE (amount);
--rollback DROP INDEX idx_ledger_postings_account;
--rollback CREATE INDEX idx_ledger_postings_account ON ledger_postings (account_id);
