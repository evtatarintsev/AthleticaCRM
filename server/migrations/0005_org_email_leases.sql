ALTER TABLE org_emails
    ADD COLUMN lease_token uuid,
    ADD COLUMN leased_until timestamptz,
    ADD CONSTRAINT ck_org_emails_lease CHECK (
        (lease_token IS NULL AND leased_until IS NULL)
        OR (status = 'PENDING' AND lease_token IS NOT NULL AND leased_until IS NOT NULL)
    );
