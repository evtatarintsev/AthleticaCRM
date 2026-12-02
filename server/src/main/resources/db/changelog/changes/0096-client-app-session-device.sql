--liquibase formatted sql

--changeset dev:0096-client-app-session-device
-- Сеанс кабинета хранит User-Agent и IP последнего обращения, как сеанс CRM; название считается при чтении.
ALTER TABLE client_app_sessions ADD COLUMN user_agent TEXT NULL;
ALTER TABLE client_app_sessions ADD COLUMN ip TEXT NULL;
ALTER TABLE client_app_sessions DROP COLUMN name;
--rollback ALTER TABLE client_app_sessions ADD COLUMN name TEXT NULL;
--rollback ALTER TABLE client_app_sessions DROP COLUMN ip;
--rollback ALTER TABLE client_app_sessions DROP COLUMN user_agent;
