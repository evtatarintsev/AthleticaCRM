-- Секрет попытки входа звонком (issue #420): `request-call` выдаёт его запросившему, вход по звонку ищет попытку
-- по хэшу секрета. Хранится только SHA-256 секрета.

ALTER TABLE public.client_app_codes ADD COLUMN call_secret_hash text;

-- NOT VALID: звонки, запущенные до миграции, остаются без секрета, войти по ним нельзя.
ALTER TABLE public.client_app_codes
    ADD CONSTRAINT ck_client_app_codes_call_secret_hash
    CHECK (((channel <> 'CALL'::text) OR (outcome <> 'SENT'::text) OR (call_secret_hash IS NOT NULL))) NOT VALID;
