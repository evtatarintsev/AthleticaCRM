ALTER TABLE domain_events ADD CONSTRAINT uq_domain_events_org_id UNIQUE (org_id, id);
ALTER TABLE org_emails ADD CONSTRAINT uq_org_emails_org_id UNIQUE (org_id, id);

CREATE TABLE business_processes (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    org_id uuid NOT NULL REFERENCES organizations (id),
    event_type text NOT NULL,
    name text NOT NULL,
    draft_definition jsonb NOT NULL,
    draft_layout jsonb NOT NULL,
    draft_revision bigint NOT NULL DEFAULT 0 CHECK (draft_revision >= 0),
    template_key text,
    template_revision integer CHECK (template_revision > 0),
    created_by uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT uq_bp_processes_org_id_event_type UNIQUE (org_id, id, event_type),
    CONSTRAINT chk_bp_processes_template CHECK ((template_key IS NULL) = (template_revision IS NULL)),
    CONSTRAINT fk_bp_processes_author FOREIGN KEY (org_id, created_by) REFERENCES employees (org_id, id)
);

CREATE TABLE business_process_versions (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    org_id uuid NOT NULL,
    process_id uuid NOT NULL,
    event_type text NOT NULL,
    version_number integer NOT NULL CHECK (version_number > 0),
    start_node_id uuid NOT NULL,
    definition jsonb NOT NULL,
    layout jsonb NOT NULL,
    published_by uuid,
    published_at timestamptz NOT NULL,
    CONSTRAINT uq_bp_versions_org_process_id UNIQUE (org_id, process_id, id),
    CONSTRAINT uq_bp_versions_org_id_event_type UNIQUE (org_id, id, event_type),
    CONSTRAINT uq_bp_versions_number UNIQUE (org_id, process_id, version_number),
    CONSTRAINT fk_bp_versions_process FOREIGN KEY (org_id, process_id, event_type)
        REFERENCES business_processes (org_id, id, event_type),
    CONSTRAINT fk_bp_versions_author FOREIGN KEY (org_id, published_by) REFERENCES employees (org_id, id),
    CONSTRAINT chk_bp_versions_start_node CHECK ((definition->>'startNodeId')::uuid IS NOT DISTINCT FROM start_node_id)
);

CREATE FUNCTION reject_business_process_version_update() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    RAISE EXCEPTION 'Опубликованная версия бизнес-процесса неизменяема'
        USING ERRCODE = '23514', CONSTRAINT = 'chk_bp_versions_immutable';
END;
$$;

CREATE TRIGGER business_process_versions_immutable
    BEFORE UPDATE ON business_process_versions
    FOR EACH ROW EXECUTE FUNCTION reject_business_process_version_update();

CREATE TABLE business_process_bindings (
    org_id uuid NOT NULL REFERENCES organizations (id),
    event_type text NOT NULL,
    active_version_id uuid,
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    PRIMARY KEY (org_id, event_type),
    CONSTRAINT fk_bp_bindings_version FOREIGN KEY (org_id, active_version_id, event_type)
        REFERENCES business_process_versions (org_id, id, event_type)
);

CREATE TABLE business_process_runs (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    org_id uuid NOT NULL,
    source_event_id uuid NOT NULL,
    process_id uuid NOT NULL,
    version_id uuid NOT NULL,
    state text NOT NULL CHECK (state IN ('READY', 'WAITING_EMAIL', 'FAILED', 'SUCCEEDED')),
    current_node_id uuid,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    created_at timestamptz NOT NULL,
    started_at timestamptz,
    finished_at timestamptz,
    CONSTRAINT uq_bp_runs_org_id UNIQUE (org_id, id),
    CONSTRAINT uq_bp_runs_source_event UNIQUE (org_id, source_event_id),
    CONSTRAINT fk_bp_runs_source_event FOREIGN KEY (org_id, source_event_id) REFERENCES domain_events (org_id, id),
    CONSTRAINT fk_bp_runs_version FOREIGN KEY (org_id, process_id, version_id)
        REFERENCES business_process_versions (org_id, process_id, id)
);

CREATE INDEX idx_bp_runs_ready ON business_process_runs (next_attempt_at, id) WHERE state = 'READY';
CREATE INDEX idx_bp_runs_waiting_email ON business_process_runs (id) WHERE state = 'WAITING_EMAIL';
CREATE INDEX idx_bp_runs_org_history ON business_process_runs (org_id, created_at DESC, id DESC);
CREATE INDEX idx_bp_runs_process_history ON business_process_runs (org_id, process_id, created_at DESC, id DESC);

CREATE TABLE business_process_steps (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    org_id uuid NOT NULL,
    run_id uuid NOT NULL,
    node_id uuid NOT NULL,
    state text NOT NULL CHECK (state IN ('PENDING', 'WAITING_EMAIL', 'FAILED', 'SUCCEEDED')),
    attempt_count integer NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    last_failure_id uuid,
    result jsonb,
    email_id uuid,
    started_at timestamptz NOT NULL,
    finished_at timestamptz,
    CONSTRAINT uq_bp_steps_org_id UNIQUE (org_id, id),
    CONSTRAINT uq_bp_steps_run_node UNIQUE (org_id, run_id, node_id),
    CONSTRAINT fk_bp_steps_run FOREIGN KEY (org_id, run_id) REFERENCES business_process_runs (org_id, id),
    CONSTRAINT fk_bp_steps_email FOREIGN KEY (org_id, email_id) REFERENCES org_emails (org_id, id),
    CONSTRAINT chk_bp_steps_waiting_email CHECK (state <> 'WAITING_EMAIL' OR email_id IS NOT NULL)
);

CREATE INDEX idx_bp_steps_waiting_email ON business_process_steps (email_id) WHERE state = 'WAITING_EMAIL';

CREATE TABLE business_process_step_attempts (
    org_id uuid NOT NULL,
    step_id uuid NOT NULL,
    attempt_number integer NOT NULL CHECK (attempt_number > 0),
    started_at timestamptz NOT NULL,
    finished_at timestamptz,
    outcome text,
    input_values jsonb,
    error_code text,
    error_message text,
    PRIMARY KEY (org_id, step_id, attempt_number),
    CONSTRAINT fk_bp_step_attempts_step FOREIGN KEY (org_id, step_id) REFERENCES business_process_steps (org_id, id)
);

ALTER TABLE memberships
    ADD COLUMN expiration_reported_at timestamptz,
    ADD CONSTRAINT uq_memberships_org_id UNIQUE (org_id, id),
    DROP CONSTRAINT chk_memberships_close_reason,
    ADD CONSTRAINT chk_memberships_close_reason CHECK (close_reason IN ('MANUAL', 'LAST_SESSION', 'EXPIRY', 'BUSINESS_PROCESS'));

ALTER TABLE membership_events
    ADD COLUMN business_process_step_id uuid,
    DROP CONSTRAINT membership_events_membership_id_fkey,
    ADD CONSTRAINT membership_events_membership_id_fkey FOREIGN KEY (org_id, membership_id)
        REFERENCES memberships (org_id, id) ON DELETE CASCADE,
    ADD CONSTRAINT fk_membership_events_bp_step FOREIGN KEY (org_id, business_process_step_id)
        REFERENCES business_process_steps (org_id, id);

CREATE INDEX idx_membership_events_bp_step ON membership_events (org_id, business_process_step_id)
    WHERE business_process_step_id IS NOT NULL;
