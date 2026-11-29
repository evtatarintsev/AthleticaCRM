--liquibase formatted sql

--changeset dev:0095-medical-certificates

-- Настройка «Медицинские справки» организации. Строки нет — настройка выключена.
CREATE TABLE medical_certificate_settings (
    org_id     UUID        PRIMARY KEY REFERENCES organizations (id) ON DELETE CASCADE,
    enabled    BOOLEAN     NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Текущая справка клиента. Строки нет — справки нет. Документ справки — обычный документ клиента;
-- справка на проверке — только файл, в «Документы» он попадает при подтверждении.
CREATE TABLE client_medical_certificates (
    client_id         UUID        PRIMARY KEY REFERENCES clients (id) ON DELETE CASCADE,
    org_id            UUID        NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    valid_until       DATE,
    doc_id            UUID        REFERENCES client_docs (id) ON DELETE SET NULL,
    pending_upload_id UUID        REFERENCES uploads (id),
    pending_task_id   UUID        REFERENCES tasks (id) ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED,
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_client_medical_certificates_org ON client_medical_certificates (org_id);

-- Файл может загрузить сотрудник или аккаунт кабинета клиента — ровно один из них.
ALTER TABLE uploads ALTER COLUMN uploaded_by DROP NOT NULL;
ALTER TABLE uploads ADD COLUMN uploaded_by_client_account UUID REFERENCES client_app_accounts (id);
ALTER TABLE uploads ADD CONSTRAINT chk_uploads_single_author
    CHECK ((uploaded_by IS NULL) <> (uploaded_by_client_account IS NULL));
