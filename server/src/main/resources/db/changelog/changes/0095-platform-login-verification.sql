--liquibase formatted sql

--changeset dev:0095-client-app-codes-outcome
-- Строка client_app_codes — попытка подтверждения входа: код в Telegram или звонок (CALL, без кода, с check_id sms.ru).
-- channel теперь — запрошенный способ, outcome — исход отправки. У старых строк channel NULL означает «не доставлено»,
-- outcome NULL — исход не записывался; их не переписываем, поэтому обязательность channel — только для новых строк.
ALTER TABLE client_app_codes
    ALTER COLUMN code_hash DROP NOT NULL,
    ADD COLUMN outcome           TEXT        NULL,
    ADD COLUMN failure_reason    TEXT        NULL,
    ADD COLUMN check_id          TEXT        NULL,
    ADD COLUMN confirmed_at      TIMESTAMPTZ NULL,
    ADD COLUMN status_checked_at TIMESTAMPTZ NULL,
    ADD COLUMN charged_org_id    UUID        NULL REFERENCES organizations (id) ON DELETE SET NULL;

ALTER TABLE client_app_codes DROP CONSTRAINT ck_client_app_codes_channel;
ALTER TABLE client_app_codes
    ADD CONSTRAINT ck_client_app_codes_channel CHECK (channel IN ('TELEGRAM', 'SMS', 'CALL'));
ALTER TABLE client_app_codes
    ADD CONSTRAINT ck_client_app_codes_channel_required CHECK (channel IS NOT NULL) NOT VALID;
ALTER TABLE client_app_codes
    ADD CONSTRAINT ck_client_app_codes_outcome CHECK (outcome IN ('PENDING', 'SENT', 'NO_PAYER', 'UNDELIVERABLE', 'PROVIDER_ERROR'));
ALTER TABLE client_app_codes
    ADD CONSTRAINT ck_client_app_codes_code_hash CHECK (channel = 'CALL' OR code_hash IS NOT NULL);
ALTER TABLE client_app_codes
    ADD CONSTRAINT ck_client_app_codes_check_id CHECK (channel <> 'CALL' OR outcome <> 'SENT' OR check_id IS NOT NULL);

--rollback ALTER TABLE client_app_codes DROP CONSTRAINT ck_client_app_codes_check_id;
--rollback ALTER TABLE client_app_codes DROP CONSTRAINT ck_client_app_codes_code_hash;
--rollback ALTER TABLE client_app_codes DROP CONSTRAINT ck_client_app_codes_outcome;
--rollback ALTER TABLE client_app_codes DROP CONSTRAINT ck_client_app_codes_channel_required;
--rollback ALTER TABLE client_app_codes DROP CONSTRAINT ck_client_app_codes_channel;
--rollback ALTER TABLE client_app_codes ADD CONSTRAINT ck_client_app_codes_channel CHECK (channel IN ('TELEGRAM', 'SMS'));
--rollback ALTER TABLE client_app_codes DROP COLUMN outcome, DROP COLUMN failure_reason, DROP COLUMN check_id, DROP COLUMN confirmed_at, DROP COLUMN status_checked_at, DROP COLUMN charged_org_id;

--changeset dev:0095-login-verification-operation runInTransaction:false
-- Списание за подтверждение входа в кабинет клиента (код в Telegram или звонок).
ALTER TYPE org_balance_operation_type ADD VALUE IF NOT EXISTS 'login_verification';

--changeset dev:0095-drop-telegram-gateway-integrations
-- Коды входа отправляет аккаунт Gateway платформы. Перед деплоем таблицу выгружают (pg_dump -t telegram_gateway_integrations).
DROP TABLE telegram_gateway_integrations;
DELETE FROM role_permissions WHERE permission_key = 'CAN_MANAGE_TELEGRAM_GATEWAY';
DELETE FROM employee_permission_overrides WHERE permission_key = 'CAN_MANAGE_TELEGRAM_GATEWAY';
