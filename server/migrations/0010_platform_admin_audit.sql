CREATE TABLE platform_admin_audit (
    id uuid PRIMARY KEY,
    time timestamptz NOT NULL,
    operator text NOT NULL,
    action jsonb NOT NULL,
    target jsonb NOT NULL,
    org_id uuid,
    user_id uuid,
    login text,
    event_id uuid,
    reason text,
    details jsonb NOT NULL DEFAULT '{}',
    operation_key uuid,
    UNIQUE (operator, operation_key),
    CHECK (operation_key IS NULL OR reason IS NULL)
);

CREATE INDEX platform_admin_audit_operator ON platform_admin_audit (operator, id DESC);
CREATE INDEX platform_admin_audit_org ON platform_admin_audit (org_id, id DESC) WHERE org_id IS NOT NULL;
CREATE INDEX platform_admin_audit_user ON platform_admin_audit (user_id, id DESC) WHERE user_id IS NOT NULL;
CREATE INDEX platform_admin_audit_login ON platform_admin_audit (login, id DESC) WHERE login IS NOT NULL;
CREATE INDEX platform_admin_audit_action ON platform_admin_audit (action, id DESC);
